//! Contract identity.
//!
//! A contract identifies itself by a digest of the wire it carries: the
//! digest of each type its Signal reaches, its own or brought in, so a change
//! anywhere in what the contract reaches moves its greeting. `signal-frame` identified a contract by a
//! hand-allocated `ContractId` paired with a `WireRevision` — two registry
//! numbers no registry maintained, which router then never read. A digest
//! needs no registry: a contract computes its own identity from the
//! artefacts that define it, and two peers agree exactly when those agree.
//! This follows the estate's standing rule that identity is trait-borne and
//! an encoded form fingerprints itself.
//!
//! A type's digest and a Signal's greeting are two things, per ethos-digest
//! 0.3.0. Every type, `Input` too, bears its own digest, the same wherever it
//! is named, as [`Contracted::CONTRACT_DIGEST`]. The greeting is the Signal's
//! alone, borne apart from `Input`'s digest, as [`Greeting::GREETING`]: the
//! digest of `Input` composed with that of `Output`.
//!
//! The digest is FNV-1a, computed in a `const fn`, so a contract's identity
//! is fixed when it is compiled rather than hashed at every connection — and
//! the crate every component depends on gains no dependency to carry it. A
//! cryptographic digest was considered and is not warranted: this detects
//! two peers built from different sources, and nothing here defends against
//! a peer choosing its own bytes.
//!
//! Each type's digest is composed by [`Handshake::composed`] from the digest
//! of its own declaration and the digest of each type it names, each already
//! composed the same way, so the composition is transitive by construction.
//! ethos-zero emits a [`Contracted`] impl beside every type it generates, and
//! no digest of a whole namespace or file; a type written by hand bears its
//! [`Contracted::CONTRACT_DIGEST`] by hand, and one that bears none does not
//! build where a declaration names it.
//!
//! Because the digest is exact, a mismatch is a refusal and never a
//! negotiation. There is no accepted-range, no minor-version tolerance and no
//! compatibility path: two peers built from different sources do not talk.

use std::collections::BTreeMap;

use crate::generated::signal::{ContractDigest, Handshake, HandshakeReceipt};

/// A type that bears its own digest: the digest of its declaration, composed
/// with the digest of each type it names. Every type bears one wherever it is
/// reached, a contract's `Input` as much as any other, and a type written by
/// hand bears it by hand.
///
/// The exception noted here, per the no-namespace rule: the capability takes
/// no receiver, because a type's identity belongs to the type and not to any
/// one value of it. The implementor is nonetheless data-bearing, so this is a
/// trait on a real noun and not a namespace.
pub trait Contracted {
    /// The type's own digest, which ethos-zero emits in the type's impl.
    const CONTRACT_DIGEST: ContractDigest;
}

// When a handwritten head needs a built-in's digest, the bare Ethos name
// stands for the built-in. Applied built-ins compose that name with their
// argument digests in the order written.
impl Contracted for String {
    const CONTRACT_DIGEST: ContractDigest = Handshake::of_source("String").contract_digest;
}

impl Contracted for i64 {
    const CONTRACT_DIGEST: ContractDigest = Handshake::of_source("Integer").contract_digest;
}

#[cfg(feature = "datom")]
impl Contracted for datom_codec::Decimal {
    const CONTRACT_DIGEST: ContractDigest = Handshake::of_source("Decimal").contract_digest;
}

impl Contracted for bool {
    const CONTRACT_DIGEST: ContractDigest = Handshake::of_source("Boolean").contract_digest;
}

impl<T: Contracted> Contracted for Vec<T> {
    const CONTRACT_DIGEST: ContractDigest = Handshake::composed(
        Handshake::of_source("Vector").contract_digest,
        &[T::CONTRACT_DIGEST],
    );
}

impl<K: Contracted, V: Contracted> Contracted for BTreeMap<K, V> {
    const CONTRACT_DIGEST: ContractDigest = Handshake::composed(
        Handshake::of_source("Map").contract_digest,
        &[K::CONTRACT_DIGEST, V::CONTRACT_DIGEST],
    );
}

impl<T: Contracted> Contracted for Option<T> {
    const CONTRACT_DIGEST: ContractDigest = Handshake::composed(
        Handshake::of_source("Option").contract_digest,
        &[T::CONTRACT_DIGEST],
    );
}

impl<T: Contracted, E: Contracted> Contracted for Result<T, E> {
    const CONTRACT_DIGEST: ContractDigest = Handshake::composed(
        Handshake::of_source("Result").contract_digest,
        &[T::CONTRACT_DIGEST, E::CONTRACT_DIGEST],
    );
}

/// A Signal's greeting, borne apart from the digest of its `Input`: the
/// digest of `Input` composed with the digest of `Output`, so a change in
/// either moves it. ethos-zero emits the impl on `Input`, with
/// `GREETING = Handshake::composed(Input's CONTRACT_DIGEST, &[Output's
/// CONTRACT_DIGEST])`; a crate that is not Ethos-made writes it by hand.
///
/// It is neither a supertrait of [`Contracted`] nor the reverse: a type that
/// names `Input` takes in `Input`'s digest, never the greeting.
pub trait Greeting {
    /// The Signal's greeting digest.
    const GREETING: ContractDigest;

    /// The greeting this side opens a connection with.
    fn greeting() -> Handshake {
        Handshake {
            contract_digest: Self::GREETING,
        }
    }

    /// The receipt this side answers a peer's greeting with. A digest that
    /// does not match is refused, and the refusal carries this side's own
    /// greeting so the mismatch is legible from either end.
    fn receipt(greeting: &Handshake) -> HandshakeReceipt {
        if greeting.contract_digest == Self::GREETING {
            HandshakeReceipt::Greeted(Self::GREETING)
        } else {
            HandshakeReceipt::ContractMismatch(Self::GREETING)
        }
    }
}

/// An FNV-1a digest as it absorbs bytes. Its basis and prime are named here
/// so the digest is legible as the published algorithm rather than as
/// constants.
#[derive(Clone, Copy)]
struct Absorbing(u64);

impl Absorbing {
    const BASIS: Self = Self(0xcbf2_9ce4_8422_2325);
    const PRIME: u64 = 0x0000_0100_0000_01b3;

    const fn absorbed(self, bytes: &[u8]) -> Self {
        let mut digest = self.0;
        let mut at = 0;
        while at < bytes.len() {
            digest ^= bytes[at] as u64;
            digest = digest.wrapping_mul(Self::PRIME);
            at += 1;
        }
        Self(digest)
    }

    /// The digest taken as a signed 64-bit integer, two's complement.
    const fn digest(self) -> ContractDigest {
        ContractDigest(self.0 as i64)
    }
}

// The exception taken here: constructors, and ones that must be `const` so a
// contract's identity is settled at compile time.
impl Handshake {
    /// The greeting of `source`'s digest: FNV-1a over its UTF-8 bytes.
    pub const fn of_source(source: &str) -> Self {
        Self {
            contract_digest: Absorbing::BASIS.absorbed(source.as_bytes()).digest(),
        }
    }

    /// A namespace's digest: FNV-1a over the eight little-endian bytes of
    /// `own`, its own declaration's digest, then over those of each of
    /// `imports`, the digests of the namespaces it imports, in the order it
    /// imports them.
    pub const fn composed(own: ContractDigest, imports: &[ContractDigest]) -> ContractDigest {
        let mut absorbing = Absorbing::BASIS.absorbed(&own.0.to_le_bytes());
        let mut at = 0;
        while at < imports.len() {
            absorbing = absorbing.absorbed(&imports[at].0.to_le_bytes());
            at += 1;
        }
        absorbing.digest()
    }
}
