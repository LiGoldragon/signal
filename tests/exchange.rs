//! The exchange layer, exercised as a wire: values are framed and read back
//! off a byte stream. A connection carries one exchange: its greeting, its
//! one query, and the answers and end of that query. Nothing here inspects
//! source text.

use std::io::Cursor;

use signal::{
    AuthorizedObjectInterest, AuthorizedObjectKind, ByteViewable, ComponentClassification,
    ComponentKind, ComponentObjectInterest, Conclusion, ContractDigest, Contracted, Delivery,
    Differentiator, Dispatch, ExchangeFault, FrameCapacity, FrameReading, FrameWriting, Handshake,
    HandshakeReceipt, Restorable, Signal, Signalizable,
};

/// A stand-in contract. Its query and response roots are real generated
/// taxonomy enums, derived exactly as a contract's roots are, so what the
/// generic envelope is proved against is the shape it will actually carry.
type Query = AuthorizedObjectInterest;
type Response = ComponentClassification;

/// The authored source of the stand-in contract.
const PING_SOURCE: &str = "Signal\n[]\n[]\n[]\n[ Ping.Integer ]\n";

/// The same shape with a different body — a peer built from another source.
const PONG_SOURCE: &str = "Signal\n[]\n[]\n[]\n[ Pong.Integer ]\n";

/// FNV-1a over exactly [`PING_SOURCE`]'s bytes, taken as a signed 64-bit
/// integer, computed in Python from the published algorithm — an oracle
/// outside the crate under test.
const PING_DIGEST: ContractDigest = ContractDigest(-501_540_396_992_439_027);

/// The same over [`PONG_SOURCE`], from the same oracle.
const PONG_DIGEST: ContractDigest = ContractDigest(-6_480_425_567_781_039_429);

struct Ping;
struct Pong;

impl Contracted for Ping {
    const CONTRACT_DIGEST: ContractDigest = Handshake::of_source(PING_SOURCE).contract_digest;
}

impl Contracted for Pong {
    const CONTRACT_DIGEST: ContractDigest = Handshake::of_source(PONG_SOURCE).contract_digest;
}

fn query() -> Query {
    AuthorizedObjectInterest::ComponentObject(ComponentObjectInterest {
        component_kind: ComponentKind::Orchestrate,
        authorized_object_kind: AuthorizedObjectKind::Operation,
    })
}

fn response() -> Response {
    ComponentClassification {
        differentiator: Differentiator {
            component_kind: ComponentKind::Orchestrate,
            authorized_object_kind: AuthorizedObjectKind::Operation,
        },
        authorized_object_interest: AuthorizedObjectInterest::AnyAuthorizedObject,
    }
}

/// Put a value on a byte stream the way a socket carries it, and read it back.
fn across_the_wire<T>(value: &T) -> T
where
    T: Signalizable,
    Signal<T>: Restorable<T>,
{
    let capacity = FrameCapacity::default();
    let mut wire = Vec::new();
    wire.write_frame(&value.signalize().expect("signalize"), capacity)
        .expect("write");
    let body = Cursor::new(wire).read_frame(capacity).expect("read");
    Signal::<T>::from(body.bytes().to_vec())
        .restore()
        .expect("restore")
}

#[test]
fn a_contract_is_identified_by_the_digest_it_carries() {
    assert_eq!(Ping::CONTRACT_DIGEST, PING_DIGEST);
    assert_eq!(Pong::CONTRACT_DIGEST, PONG_DIGEST);
    assert_eq!(
        Ping::greeting(),
        Handshake {
            contract_digest: PING_DIGEST
        }
    );
}

/// Composed in a constant, as ethos-zero emits a namespace's `DIGEST`; each
/// value is the same Python oracle's, over the eight little-endian bytes of
/// each digest in turn.
const PING_ALONE: ContractDigest = Handshake::composed(PING_DIGEST, &[]);
const PING_IMPORTING_PONG: ContractDigest = Handshake::composed(PING_DIGEST, &[PONG_DIGEST]);
const PONG_IMPORTING_PING: ContractDigest = Handshake::composed(PONG_DIGEST, &[PING_DIGEST]);
const PING_IMPORTING_PONG_THEN_PING: ContractDigest =
    Handshake::composed(PING_DIGEST, &[PONG_DIGEST, PING_DIGEST]);

#[test]
fn a_digest_is_composed_of_its_own_and_its_imports_in_order() {
    assert_eq!(PING_ALONE, ContractDigest(899_012_447_579_026_464));
    assert_eq!(
        PING_IMPORTING_PONG,
        ContractDigest(-6_008_432_609_496_819_231)
    );
    assert_eq!(
        PONG_IMPORTING_PING,
        ContractDigest(-6_224_387_475_803_763_167)
    );
    assert_eq!(
        PING_IMPORTING_PONG_THEN_PING,
        ContractDigest(5_891_784_567_542_636_772)
    );
}

#[test]
fn signals_own_digest_covers_its_library_as_well_as_its_taxonomy() {
    let taxonomy = signal::generated::signal::DIGEST;
    let library = signal::generated::library::DIGEST;
    assert_eq!(signal::DIGEST, Handshake::composed(taxonomy, &[library]));
    assert_ne!(signal::DIGEST, taxonomy);
    assert_ne!(signal::DIGEST, library);
}

/// The value every contract importing `:signal:` composes. It moves only
/// when Signal's Ethos or the generator's digest rule moves, and such a move
/// moves every importer's greeting.
#[test]
fn signals_own_digest_is_the_released_value() {
    assert_eq!(signal::DIGEST, ContractDigest(8_227_548_357_521_855_210));
}

#[test]
fn two_peers_built_from_the_same_source_settle_the_connection() {
    assert_eq!(
        Ping::receipt(&Ping::greeting()),
        HandshakeReceipt::Greeted(PING_DIGEST)
    );
}

#[test]
fn two_peers_built_from_different_sources_refuse_each_other() {
    assert_eq!(
        Ping::receipt(&Pong::greeting()),
        HandshakeReceipt::ContractMismatch(PING_DIGEST)
    );
    assert_ne!(Pong::CONTRACT_DIGEST, Ping::CONTRACT_DIGEST);
}

#[test]
fn a_greeting_crosses_the_wire_as_a_dispatch() {
    let sent: Dispatch<Query> = Dispatch::Greet(Ping::greeting());
    assert_eq!(across_the_wire(&sent), sent);
}

#[test]
fn the_connections_one_query_crosses_the_wire_whole() {
    let sent: Dispatch<Query> = Dispatch::Query(query());
    let received = across_the_wire(&sent);
    assert_eq!(received, sent);
    match received {
        Dispatch::Query(query_received) => assert_eq!(query_received, query()),
        other => panic!("a query arrived as {other:?}"),
    }
}

/// One connection carries one exchange from greeting to end: the receipt,
/// a subscription's state on open and each change, in order, and then its
/// end. Every frame belongs to the one exchange, so nothing on the wire
/// names it.
#[test]
fn a_subscription_answers_in_order_on_its_own_connection_then_ends() {
    let capacity = FrameCapacity::default();
    let sent: Vec<Delivery<Response>> = vec![
        Delivery::Greeted(HandshakeReceipt::Greeted(Ping::CONTRACT_DIGEST)),
        // the state on open
        Delivery::Answer(response()),
        // two changes
        Delivery::Answer(response()),
        Delivery::Answer(response()),
        Delivery::End(Conclusion::Completed),
    ];

    let mut wire = Vec::new();
    for delivery in &sent {
        wire.write_frame(&delivery.signalize().expect("signalize"), capacity)
            .expect("write");
    }

    let mut stream = Cursor::new(wire);
    let mut received = Vec::new();
    for _ in 0..sent.len() {
        let body = stream.read_frame(capacity).expect("read");
        let delivery: Delivery<Response> = Signal::from(body.bytes().to_vec())
            .restore()
            .expect("restore");
        received.push(delivery);
    }

    assert_eq!(received, sent);
    assert!(
        stream.read_frame(capacity).is_err(),
        "the stream held exactly the frames written"
    );
}

#[test]
fn a_subscriber_the_answering_side_could_not_keep_current_is_told_so() {
    let sent: Delivery<Response> = Delivery::End(Conclusion::Faulted(ExchangeFault::Lagged));
    assert_eq!(across_the_wire(&sent), sent);
}

#[test]
fn a_dispatch_after_the_query_ends_the_exchange_naming_what_came() {
    for fault in [
        ExchangeFault::GreetingExpected,
        ExchangeFault::GreetingRepeated,
        ExchangeFault::QueryRepeated,
        ExchangeFault::UnreadableQuery,
    ] {
        let sent: Delivery<Response> = Delivery::End(Conclusion::Faulted(fault.clone()));
        assert_eq!(across_the_wire(&sent), sent, "{fault:?}");
    }
}

#[test]
fn a_completed_exchange_and_a_faulted_one_are_distinct_on_the_wire() {
    let completed: Delivery<Response> = Delivery::End(Conclusion::Completed);
    let faulted: Delivery<Response> =
        Delivery::End(Conclusion::Faulted(ExchangeFault::QueryRepeated));
    assert_ne!(across_the_wire(&completed), across_the_wire(&faulted));
}

/// A contract root shaped like the one the exchange layer must actually
/// carry: `signal-orchestrate`'s `Observed(Locks(Vec<Lock>))`, a variant
/// holding a vector of structs that hold owned strings and a vector of their
/// own. `signal`'s own taxonomy has no vector type, so the shape is declared
/// here rather than left unproven until a consumer port discovers it.
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq)]
struct Held {
    identifier: i64,
    name: String,
    paths: Vec<String>,
}

#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq)]
enum Observed {
    Holdings(Vec<Held>),
    Nothing,
}

fn holdings() -> Observed {
    Observed::Holdings(vec![
        Held {
            identifier: 1341,
            name: String::from("F6db8dSignalExchangeProtocol"),
            paths: vec![String::from("/git/github.com/LiGoldragon/signal")],
        },
        Held {
            identifier: 1339,
            name: String::from("F6db8dExchangeProtocolDesign"),
            paths: Vec::new(),
        },
    ])
}

#[test]
fn the_envelope_carries_a_root_holding_a_vector_of_string_bearing_structs() {
    let sent: Delivery<Observed> = Delivery::Answer(holdings());
    match across_the_wire(&sent) {
        Delivery::Answer(response) => assert_eq!(response, holdings()),
        other => panic!("an observation arrived as {other:?}"),
    }
}

/// The state on open of a subscription whose state is empty must still be
/// answered, or a peer cannot tell an empty state from a state not yet sent.
/// The layer relies on position to mark the state on open, so this is the
/// obligation that reliance places on every streaming contract.
#[test]
fn an_empty_state_on_open_is_still_an_answer_and_not_an_absence() {
    let sent: Delivery<Observed> = Delivery::Answer(Observed::Nothing);
    let received = across_the_wire(&sent);
    assert_eq!(received, sent);
    match received {
        Delivery::Answer(response) => assert_eq!(response, Observed::Nothing),
        other => panic!("an empty state arrived as {other:?}"),
    }
}
