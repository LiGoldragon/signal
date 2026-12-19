# signal — architecture

## Center

`signal` is the one repository every component depends on. It holds what
every signal needs in common: the portable rkyv frame, the framing that
carries it on a socket, and the vocabulary in which components recognize
one another.

The source is meant to be read and thought through, not hidden behind a
compiler. The Ethos spelling of the taxonomy is the human, agent,
harness, and GUI surface; the Rust projection carries only encoded
identities.

## The portable frame — `src/portable.rs`

`Signal<T>` is a contract value's rkyv bytes with the target contract
carried in its type. `Signalizable` forms one, `ByteViewable` exposes its
peer-wire bytes, and `Restorable<T>` validates and restores the value.
Each kind is implemented once, generically: any rkyv-serializable type is
`Signalizable`, and any `Signal<T>` whose `T` is archived and checkable is
`Restorable<T>`. A contract crate declares its types and inherits all
three.

## The framing — `src/frame.rs`

A Signal frame is a four-byte big-endian length prefix followed by that
many body bytes, with a `FrameCapacity` — 8 MiB by default — refusing
anything larger before a body is allocated. `Framable` prefixes peer-wire
bytes; `FrameReading` and `FrameWriting` carry whole frames over blocking
byte streams. `AsyncFrameReading` and `AsyncFrameWriting`, which carry them
over `tokio` streams, live in the `signal-transport` crate, so a contract
crate builds this one without `tokio`.

Byte order is big-endian. Before this crate held the framing, Orchestrate
hand-rolled a little-endian prefix in its transport while Lojix took a
big-endian one from `triad-runtime`; the two were silently incompatible.
Big-endian is kept, following `triad-runtime`, the legacy signal
architecture document, and network byte order. `triad-runtime` keeps its
own streaming path.

## The signal file — `src/signal_file.rs`

A signal file is a value of one type kept in a file: the digest of the type,
`Contracted::CONTRACT_DIGEST`, in eight little-endian bytes, and then the
value as one frame, exactly what `FrameWriting::write_frame` writes. It is
read the way a peer is greeted: the digest first, and a file whose digest is
not the type's own is refused as `SignalFileRefusal::Foreign`, carrying the
digest found. There is no upgrade and no reading as one type and then
another. The value after the digest is read under the frame's bounds,
`MAXIMUM_SIGNAL_BYTES` and `MAXIMUM_SIGNAL_DEPTH`, and restored as frames are.
Any bytes after that one frame are refused as `SignalFileRefusal::TrailingBytes`.

`SignalFileWriting` and `SignalFileReading` are borne by any blocking byte
sink and source. `SignalFile` is the file at one path: it writes whole to a
sibling ending `.next`, syncs it and renames it into place. A startup read
discards the sibling before reading only the final path; ordinary reads
leave the sibling alone. A cleanup error is reported without stopping the
read.
Its types are written by hand, as the framing's are, since they hold a path
and an I/O error kind; the digest it carries is the generated
`ContractDigest`.

## The taxonomy — `ethos/signal.ethos`, `src/generated/`, `src/taxonomy.rs`

- `ComponentKind`: one closed roster partitioned into Core, Messaging,
  Interaction, Platform, and Aggregate zones with room for local growth.
- `AuthorizedObjectKind` and `AuthorizedObjectInterest`: the shared
  four-rung narrowing lattice.
- `Differentiator`, `AuthorizedObjectReference`, and
  `ComponentClassification`: the common classification shapes.
- `StandardSocket`: typed local and network reachability.

Only genuine cross-component standards belong here. There are no
operation roots, Nexus actors, runtime policy, or storage.

## The exchange layer — `ethos/signal.ethos`, `src/exchange.rs`, `src/accord.rs`

Above the archive, the layer that carries one exchange: a query, and its
answers and end.

Every exchange is one connection, dialed by the side that begins it. The
connection is greeted once, first. Ethos Zero gives each type, including
`Input` and `Output`, its own `Contracted::CONTRACT_DIGEST`: it passes the
digest of the canonical declaration and the digests of the types it names,
as given inside this type and in the order written, to `Handshake::composed`.
Outside a recursive group, a referenced type gives its own digest, not its
namespace’s. Inside the group, a referenced type’s contribution depends on
which types are already on the current path: re-entering one contributes its
name instead.

The Signal's greeting is separate from the digest of its `Input`. Ethos
Zero gives `Input` a `Greeting::GREETING` by passing its type digest and
the single `Output` type digest to `Handshake::composed`. This `const fn`
fixes the greeting at compile time; declarations reached by neither type
do not enter it. `Greeting::greeting()` opens a connection with it, and
`Greeting::receipt()` answers a mismatch with a typed refusal, never a
negotiation. Neither trait is a supertrait of the other.

After the greeting the connection carries its one query. Every frame on
it belongs to that one exchange, so no frame names an exchange, and two
exchanges never wait behind each other. `Dispatch<Q>` is what the querying
side sends — `Greet`, then `Query`; `Delivery<R>` is what the answering side
sends — `Greeted`, each `Answer`, then `End` with its `Conclusion`. Both
are generic over the contract's root, so one archive carries the envelope
and the contract value together. Closing the connection abandons the
exchange.

Whether an exchange takes one answer or goes on answering is not on the
wire: both sides know the contract. A subscription is an exchange that
goes on answering, its first answer the state on open. A contract whose
exchange streams must send that first answer even when the state is
empty, or a peer cannot tell an empty state from a state not yet sent.

`ExchangeFault` is the closed vocabulary of what goes wrong at this layer,
distinct from a contract's own refusals, which are ordinary response
variants: a query before the greeting, a greeting or a query after the
query, and an unreadable query.

## The subscription stream — `src/stream.rs`

A Signal whose output answers with a stream generates an `Output` variant
holding one `Frame<State, Change>` and a capability yielding a
`Stream<State, Change>`. `Opened` carries the whole state and comes first and
once; `Changed` carries one change. The answering side keeps no queue for a
subscriber, so nothing falls behind and no frame says it did: a slow
subscriber misses what came between, and is never given anything but the
newest. A subscription is one exchange: each
frame is sent as one `Delivery::Answer`, and the stream's end is the
exchange's `Delivery::End` with its `Conclusion`, so the frame has no end
of its own.
`Frame` bears the derives of every generated Output; `Stream` is never a wire
value. The two are generic and so written once in Rust, as `Vector` is; every
other type here is declared in `ethos/signal.ethos`.

The state a subscriber holds bears `Following`: `after` folds one change into
the state and yields the state after it, putting each newest `Changed` in the
older's place. The answering side tells the state whole at `Opened` and then
each newest, and folds by it no more. It is declared in
`ethos/library.ethos`, a Library root, because a Signal root holds no traits
section, and generated into `src/generated/library.rs`. It lives apart from
`ethos/signal.ethos`.

## Authority and projection

`ethos/signal.ethos` is the canonical schema source, and `ethos/library.ethos`
the source of the traits. The Nix gate generates from each with the pinned
`ethos-zero` and compares the result byte for byte with the checked-in
`src/generated/signal.rs` and `src/generated/library.rs`, so neither
projection can drift from its source. The check is in Nix, not in `build.rs`:
`links = "signal"` admits one Signal in a Cargo graph, and a generator that
reaches Signal could not be built into Signal's own build.

## Evolution

Adding a real component inserts it into the appropriate reserved zone. Do
not append blindly or repartition zones; repartitioning is a major-version
event. Schema decisions must remain independent of Rust, LLVM, and the
current OS.

The exchange layer, one exchange on each connection since 12.0.0, is the
implemented protocol above the rkyv archive.
`DESIGN.md` carries, verbatim, the four sections of the archived legacy
`signal` repository's architecture document that are worth inheriting. They
are inherited reasoning, not specification.
