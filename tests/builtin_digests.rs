use signal::{ContractDigest, Contracted, Handshake};
use std::collections::BTreeMap;
use std::marker::PhantomData;

struct Count;

impl Contracted for Count {
    const CONTRACT_DIGEST: ContractDigest =
        Handshake::of_source("Library\n[]\n[ Count.Integer ]").contract_digest;
}

struct Kept<T>(PhantomData<T>);

impl<T: Contracted> Contracted for Kept<T> {
    const CONTRACT_DIGEST: ContractDigest =
        Handshake::composed(named("Kept"), &[T::CONTRACT_DIGEST]);
}

const fn named(source: &str) -> ContractDigest {
    Handshake::of_source(source).contract_digest
}

#[test]
fn handwritten_head_takes_bare_string_and_applied_vector_digests() {
    assert_eq!(
        Kept::<String>::CONTRACT_DIGEST,
        Handshake::composed(named("Kept"), &[named("String")])
    );
    assert_eq!(
        Kept::<Vec<Count>>::CONTRACT_DIGEST,
        Handshake::composed(
            named("Kept"),
            &[Handshake::composed(
                named("Vector"),
                &[Count::CONTRACT_DIGEST]
            )]
        )
    );
}

#[test]
fn other_builtins_take_their_names_and_arguments_in_written_order() {
    let integer = named("Integer");
    let boolean = named("Boolean");
    assert_eq!(i64::CONTRACT_DIGEST, integer);
    assert_eq!(bool::CONTRACT_DIGEST, boolean);
    assert_eq!(
        Option::<bool>::CONTRACT_DIGEST,
        Handshake::composed(named("Option"), &[boolean])
    );
    assert_eq!(
        BTreeMap::<i64, bool>::CONTRACT_DIGEST,
        Handshake::composed(named("Map"), &[integer, boolean])
    );
    assert_eq!(
        Result::<bool, i64>::CONTRACT_DIGEST,
        Handshake::composed(named("Result"), &[boolean, integer])
    );
}

#[cfg(feature = "datom")]
#[test]
fn decimal_takes_its_bare_name() {
    assert_eq!(datom_codec::Decimal::CONTRACT_DIGEST, named("Decimal"));
}
