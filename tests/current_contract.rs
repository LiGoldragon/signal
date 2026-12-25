use signal::{ComponentKind, HostName, NetworkEndpoint, NetworkPort, StandardSocket};

#[test]
fn shared_socket_taxonomy_archives_without_text_dependencies() {
    let socket = StandardSocket::NetworkEndpoint(NetworkEndpoint {
        host_name: HostName("mirror.test".into()),
        network_port: NetworkPort(443),
    });
    let bytes = rkyv::to_bytes::<rkyv::rancor::Error>(&socket).expect("archive shared socket");
    let restored = rkyv::from_bytes::<StandardSocket, rkyv::rancor::Error>(&bytes)
        .expect("restore shared socket");
    assert_eq!(restored, socket);
    assert_eq!(ComponentKind::Mirror, ComponentKind::Mirror);
}

#[cfg(feature = "datom")]
#[test]
fn shared_socket_taxonomy_round_trips_as_datom() {
    use datom_codec::{Actualizing, Budget, Datomizable, Potential};
    use protos::{Protosizable, ReaderBudget, Textualizable};
    use signal::SocketPath;
    let socket = StandardSocket::SocketPath(SocketPath("/tmp/mirror.sock".into()));
    let text = socket.datomize(vec![]).protosize().textualize();
    assert_eq!(text, "SocketPath./tmp/mirror.sock");
    let budget = || Budget {
        remaining: 1024,
        reader: ReaderBudget::try_from(1024).unwrap(),
        depth: 0,
        maximum_depth: 1024,
    };
    let restored = Potential::<StandardSocket>::from(text)
        .actualize(&mut budget())
        .expect("actualize shared socket");
    assert!(
        Potential::<StandardSocket>::from("SocketPath.«/tmp/mirror.sock»")
            .actualize(&mut budget())
            .is_err()
    );
    assert_eq!(restored, socket);
}
