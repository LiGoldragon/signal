# Agent Instructions

Read `ARCHITECTURE.md`, `DESIGN.md`, and `NON_IDEAL_AGENTS.md` before
editing.

This repository owns the portable rkyv Signal frame, the wire framing that
carries it, and genuine cross-component vocabulary. It owns no operation
roots, no Nexus actors, no storage, and no runtime policy.

`ethos/signal.ethos` is the schema authority for the taxonomy, and
`ethos/library.ethos` for the traits (`Following`). The Nix gate's
`signal-generated` and `library-generated` checks generate from each with
the flake's pinned `ethos-zero` and compare the result with the checked-in
`src/generated/signal.rs` and `src/generated/library.rs`; regenerate by
writing that generator's output to that file. Rust names in the generated projection must remain encoded;
readable aliases create a competing authority and are forbidden.

`ComponentKind` is closed and partitioned. Insert real components within
their existing zones; do not append blindly or repartition without a major
version.

The exchange layer in `src/exchange.rs` and `src/accord.rs`, one exchange on
each connection, is the implemented protocol above the archive. Its greeting and exchange vocabulary
are wire contract. `DESIGN.md` is inherited reasoning from the archived legacy
`signal` repository, not specification.

The framing's byte order is big-endian and is a wire commitment: changing
it is a major version and breaks every peer at once.

This repository is under fast development and constantly breaking.

## Protos estate status

Stack: correct-new destination
Status: active component contract, current checkout legacy-wired
This checkout is not proof of correct-new adoption.
