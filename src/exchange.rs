//! The exchange layer: what rides above the rkyv archive and below a contract.
//!
//! Every exchange is one connection, dialed by the side that begins it. The
//! querying side connects, greets once to settle the contract, and puts its
//! one query; the answering side answers it and ends it. One query and one
//! response is an exchange that ends after one answer; a subscription is an
//! exchange that goes on answering. Nothing on the wire says which — both
//! sides know the contract, so the contract says. A querying side that wants
//! two exchanges dials two connections.
//!
//! What this layer deliberately does not carry, and why:
//!
//! - **No end-of-stream flag.** Vision's Signal is "fully typed with both
//!   sides knowing the full schema, nothing on the wire labeling itself". A
//!   peer that sent `Observe` knows its exchange streams; a peer that sent
//!   `Lock` knows its exchange ends. gRPC's `END_STREAM` and Varlink's
//!   `continues` exist because their payloads are not schema-bound; ours are.
//!   [`Delivery::End`] exists only for what the schema cannot say: the
//!   answering side dropping an exchange the peer still holds open.
//! - **No exchange identifier.** The connection is the exchange, so every
//!   frame on it belongs to its one exchange, and nothing names it. Two
//!   exchanges never share a connection, so neither waits behind the other.
//! - **No sequence numbers.** A stream socket delivers one connection's
//!   frames in order and drops none. `signal-frame`'s `LaneSequence` numbered
//!   what the transport already ordered.
//! - **No session epoch.** A reconnect is a new connection, and a
//!   subscription's own semantics — the state on open, then each change —
//!   make resumption unnecessary.
//! - **No subscription token, and no abandon.** The connection is the
//!   token: closing it is how a subscriber unsubscribes.
//! - **No cursor, demand credit or buffer bound.** A stream socket already
//!   applies backpressure, and a Nexus that must not block on a slow
//!   subscriber has exactly one thing to say that the socket cannot:
//!   that it fell behind.
//!   [`ExchangeFault::Lagged`](crate::ExchangeFault::Lagged) says it, and
//!   the recovery is to open the exchange again — which, by the subscription's
//!   own semantics, delivers the state on open. Reactive-streams credit and
//!   `signal-mind`'s `SubscriptionCursor`/`SubscriptionDemandCredit`/
//!   `SubscriptionBufferBound` are what a contract declares when the
//!   protocol will not say this one thing.
//! - **No batch.** `signal-frame` made a request a `NonEmpty` of payloads
//!   and a reply a `NonEmpty` of sub-replies; every receiver in the estate
//!   refused any length but one, and no site ever constructed anything but
//!   `Reply::committed(NonEmpty::single(SubReply::Ok(_)))`. One query opens
//!   one exchange.
//! - **No caller record.** Peer credentials taken at accept are the
//!   authority, and `signal-frame`'s own `Caller` doc called its contents
//!   advisory. A contract that wants to name a caller declares it.
//! - **No contract marker per frame.** A direct edge's contract is settled by
//!   which socket was connected to, verified once by the greeting. Only a
//!   router needs a per-frame discriminator, and that belongs to the router's
//!   own contract, which addresses a [`crate::ComponentKind`].

use crate::generated::signal::{Conclusion, Handshake, HandshakeReceipt};

/// What the querying side of a connection sends: its greeting, then its one
/// query.
///
/// Generic over the contract's query root, so one archive carries the
/// envelope and the query together — there is no nested encoding.
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq)]
pub enum Dispatch<Q> {
    /// Settle the contract: the connection's first frame.
    Greet(Handshake),
    /// The connection's one query, once the contract is settled.
    Query(Q),
}

/// What the answering side of a connection sends: the receipt of the
/// greeting, each answer, and the end.
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq)]
pub enum Delivery<R> {
    /// The answer to a greeting: the contract settled, or refused.
    Greeted(HandshakeReceipt),
    /// A response to the query. A one-answer exchange sends one; a
    /// subscription sends the state on open and then each change.
    Answer(R),
    /// The answering side has no more to say, and why.
    End(Conclusion),
}
