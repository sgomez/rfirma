use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use super::*;
use crate::site::adapters::tls::CaFiles;
use crate::site::domain::local_ca::ChannelMark;
use crate::site::domain::protocol::NegotiatedCredential;

fn a_transport(folder: &std::path::Path, inbox: Inbox) -> LoopbackWss {
    let slot = |name: &str| {
        CaFiles::new(
            folder.join(format!("{name}.pem")),
            folder.join(format!("{name}.key")),
        )
    };
    let store = LocalCaStore::new(slot("serving"), slot("next"));
    store
        .write(&LocalCa::generate(ChannelMark::Native).expect("la CA local"))
        .expect("la CA local deberia guardarse");
    LoopbackWss::new(store, inbox)
}

fn no_operations() -> Inbox {
    Inbox::for_operations(|_, _, _| {})
}

fn serving() -> ChannelDuty {
    ChannelDuty::Serve(NegotiatedCredential::Absent)
}

fn a_free_port() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("puerto efimero");
    listener.local_addr().expect("atado").port()
}

fn situation_on(transport: &LoopbackWss, port: u16) -> Situation {
    transport
        .open(&ChannelLocation::Fixed(port), serving())
        .expect_err("el puerto esta ocupado")
        .situation()
}

#[test]
fn a_fixed_port_held_by_another_instance_is_told_apart_without_ending_its_errand() {
    let folder = tempfile::tempdir().expect("carpeta");
    let first_client_left = Arc::new(AtomicBool::new(false));
    let left = Arc::clone(&first_client_left);
    let transport = a_transport(
        folder.path(),
        no_operations().when_the_first_client_leaves(move || left.store(true, Ordering::SeqCst)),
    );
    let port = a_free_port();
    let mut channel = transport
        .open(&ChannelLocation::Fixed(port), serving())
        .expect("el puerto estaba libre");
    channel.start();

    assert_eq!(
        situation_on(&transport, port),
        Situation::ServedByAnotherInstance
    );

    std::thread::sleep(Duration::from_millis(200));
    assert!(
        !first_client_left.load(Ordering::SeqCst),
        "mirar quien ocupa el puerto no puede terminar el tramite que lo ocupa"
    );
}

#[test]
fn a_fixed_port_held_by_an_instance_with_another_local_ca_is_a_taken_port() {
    let (ours, theirs) = (
        tempfile::tempdir().expect("carpeta"),
        tempfile::tempdir().expect("carpeta"),
    );
    let port = a_free_port();
    let mut channel = a_transport(theirs.path(), no_operations())
        .open(&ChannelLocation::Fixed(port), serving())
        .expect("el puerto estaba libre");
    channel.start();

    assert_eq!(
        situation_on(&a_transport(ours.path(), no_operations()), port),
        Situation::NoDrawnPortIsFree
    );
}

#[test]
fn a_fixed_port_held_by_a_program_that_never_answers_is_a_taken_port() {
    let folder = tempfile::tempdir().expect("carpeta");
    let silent = std::net::TcpListener::bind("127.0.0.1:0").expect("puerto efimero");
    let port = silent.local_addr().expect("atado").port();

    assert_eq!(
        situation_on(&a_transport(folder.path(), no_operations()), port),
        Situation::NoDrawnPortIsFree
    );
}
