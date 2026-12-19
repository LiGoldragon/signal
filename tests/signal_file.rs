use std::{
    fs,
    io::{Cursor, ErrorKind, Write},
    path::PathBuf,
};

use signal::{
    ContractDigest, Contracted, Handshake, HostName, NetworkEndpoint, NetworkPort, SignalFile,
    SignalFileReading, SignalFileRefusal, SignalFileWriting,
};

/// A directory of the test's own, removed when the test is done.
struct Directory {
    path: PathBuf,
}

impl Directory {
    fn named(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("signal-file-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("directory");
        Self { path }
    }

    fn file(&self, name: &str) -> SignalFile {
        SignalFile::from(self.path.join(name))
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn endpoint() -> NetworkEndpoint {
    NetworkEndpoint {
        host_name: HostName("prometheus.goldragon.criome".into()),
        network_port: NetworkPort(7474),
    }
}

#[test]
fn a_signal_file_begins_with_its_types_digest_in_little_endian() {
    let mut bytes = Vec::new();
    bytes.write_signal_file(&endpoint()).expect("write");
    let digest = <NetworkEndpoint as Contracted>::CONTRACT_DIGEST;
    assert_eq!(bytes[..8], digest.0.to_le_bytes());
}

#[test]
fn a_signal_file_round_trips_through_a_path() {
    let directory = Directory::named("round-trip");
    let file = directory.file("source-matrix.signal");
    file.write(&endpoint()).expect("write");
    assert_eq!(file.read::<NetworkEndpoint>().expect("read"), endpoint());
}

#[test]
fn a_signal_file_round_trips_through_a_byte_stream() {
    let mut bytes = Vec::new();
    bytes.write_signal_file(&endpoint()).expect("write");
    let read: NetworkEndpoint = Cursor::new(bytes).read_signal_file().expect("read");
    assert_eq!(read, endpoint());
}

#[test]
fn a_file_of_another_digest_is_refused_as_foreign_with_the_digest_found() {
    let directory = Directory::named("foreign");
    let file = directory.file("matrix");
    file.write(&endpoint()).expect("write");
    let refusal = file.read::<Handshake>().expect_err("refusal");
    match refusal {
        SignalFileRefusal::Foreign { found } => {
            assert_eq!(found, <NetworkEndpoint as Contracted>::CONTRACT_DIGEST);
            assert_ne!(found, <Handshake as Contracted>::CONTRACT_DIGEST);
        }
        other => panic!("expected a foreign digest, found {other:?}"),
    }
}

#[test]
fn a_foreign_file_is_refused_before_its_value_is_read() {
    let found = ContractDigest(0x0123_4567_89ab_cdef);
    let bytes = found.0.to_le_bytes().to_vec();
    let refusal = Cursor::new(bytes)
        .read_signal_file::<NetworkEndpoint>()
        .expect_err("refusal");
    assert!(matches!(refusal, SignalFileRefusal::Foreign { found: seen } if seen == found));
}

#[test]
fn trailing_bytes_are_refused_at_a_path() {
    let directory = Directory::named("trailing");
    let file = directory.file("matrix");
    file.write(&endpoint()).expect("write");
    fs::OpenOptions::new()
        .append(true)
        .open(file.path())
        .expect("open")
        .write_all(&[0])
        .expect("append");
    assert!(matches!(
        file.read::<NetworkEndpoint>(),
        Err(SignalFileRefusal::TrailingBytes)
    ));
}

#[test]
fn a_second_signal_file_on_the_same_byte_source_is_trailing_bytes() {
    let mut bytes = Vec::new();
    bytes.write_signal_file(&endpoint()).expect("write");
    bytes.write_signal_file(&endpoint()).expect("write again");
    assert!(matches!(
        Cursor::new(bytes).read_signal_file::<NetworkEndpoint>(),
        Err(SignalFileRefusal::TrailingBytes)
    ));
}

#[test]
fn a_truncated_file_is_refused() {
    let mut bytes = Vec::new();
    bytes.write_signal_file(&endpoint()).expect("write");
    for length in [0, 4, 8, 10, bytes.len() - 1] {
        let refusal = Cursor::new(bytes[..length].to_vec())
            .read_signal_file::<NetworkEndpoint>()
            .expect_err("refusal");
        assert!(
            matches!(
                refusal,
                SignalFileRefusal::Unreadable(ErrorKind::UnexpectedEof)
                    | SignalFileRefusal::Unframed(_)
            ),
            "length {length}: {refusal:?}"
        );
    }
}

#[test]
fn a_truncated_file_at_a_path_is_refused() {
    let directory = Directory::named("truncated");
    let file = directory.file("matrix");
    file.write(&endpoint()).expect("write");
    let bytes = fs::read(file.path()).expect("bytes");
    fs::write(file.path(), &bytes[..bytes.len() - 3]).expect("truncate");
    assert!(file.read::<NetworkEndpoint>().is_err());
}

#[test]
fn an_absent_file_is_refused_as_unreadable_not_found() {
    let directory = Directory::named("absent");
    let refusal = directory
        .file("matrix")
        .read::<NetworkEndpoint>()
        .expect_err("refusal");
    assert!(matches!(
        refusal,
        SignalFileRefusal::Unreadable(ErrorKind::NotFound)
    ));
}

#[test]
fn only_the_startup_read_discards_the_staged_write() {
    let directory = Directory::named("startup");
    let file = directory.file("matrix");
    file.write(&endpoint()).expect("write final");
    let staged = NetworkEndpoint {
        network_port: NetworkPort(7475),
        ..endpoint()
    };
    let next = SignalFile::from(file.next_path());
    next.write(&staged).expect("write staged");

    assert_eq!(file.read::<NetworkEndpoint>().expect("read"), endpoint());
    assert_eq!(
        next.read::<NetworkEndpoint>().expect("staged remains"),
        staged
    );
    assert_eq!(
        file.read_at_startup::<NetworkEndpoint>().expect("start"),
        endpoint()
    );
    assert!(!next.path().exists());
}

#[test]
fn a_cleanup_error_does_not_prevent_reading_the_final_file() {
    let directory = Directory::named("cleanup-error");
    let file = directory.file("matrix");
    file.write(&endpoint()).expect("write final");
    fs::create_dir(file.next_path()).expect("block file removal");

    assert_eq!(
        file.read_at_startup::<NetworkEndpoint>().expect("start"),
        endpoint()
    );
    assert!(file.next_path().is_dir());
}

#[test]
fn the_next_file_does_not_remain_after_a_write() {
    let directory = Directory::named("next");
    let file = directory.file("matrix");
    file.write(&endpoint()).expect("write");
    file.write(&endpoint()).expect("write again");
    assert!(!file.next_path().exists());
    assert!(file.path().exists());
    assert_eq!(file.next_path().file_name().expect("name"), "matrix.next");
}

#[test]
fn a_write_replaces_the_file_whole() {
    let directory = Directory::named("replace");
    let file = directory.file("matrix");
    file.write(&endpoint()).expect("write");
    let handshake = Handshake {
        contract_digest: ContractDigest(7),
    };
    file.write(&handshake).expect("write the other type");
    assert_eq!(file.read::<Handshake>().expect("read"), handshake);
    assert!(matches!(
        file.read::<NetworkEndpoint>(),
        Err(SignalFileRefusal::Foreign { .. })
    ));
}

#[test]
fn a_failed_write_leaves_neither_a_next_file_nor_a_changed_file() {
    let directory = Directory::named("failed");
    let file = directory.file("matrix");
    file.write(&endpoint()).expect("write");
    let before = fs::read(file.path()).expect("bytes");
    let refusal = file
        .write_within(&endpoint(), signal::FrameCapacity::from(1))
        .expect_err("refusal");
    assert!(matches!(refusal, SignalFileRefusal::Unframed(_)));
    assert!(!file.next_path().exists());
    assert_eq!(fs::read(file.path()).expect("bytes"), before);
}
