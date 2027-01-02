// SPDX-License-Identifier: AGPL-3.0-only
//! Conversations with a small substitute for the emulator, and with the real one.

use gui_link::Link;
use gui_protocol::{Client, Message, Reply, Request};
use std::io::{BufRead, BufReader};
use std::net::{TcpListener, TcpStream};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// Starts a server for one client, and connects to it.
///
/// - `serve`: gets the reader and the writer of the server.
fn connect<T: Send + 'static>(
    serve: impl FnOnce(BufReader<TcpStream>, TcpStream) -> T + Send + 'static,
) -> (Link, JoinHandle<T>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let server = thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        serve(BufReader::new(stream.try_clone().unwrap()), stream)
    });
    (Link::connect(&address, || {}), server)
}

#[test]
fn the_connection_ends_with_the_client() {
    let (link, server) = connect(|reader, _writer| reader.lines().map_while(Result::ok).count());
    let mut client = Client::new(link);
    client.send(Request::Hello { token: None });
    drop(client);
    assert_eq!(server.join().unwrap(), 1);
}

#[test]
fn a_host_that_does_not_answer_is_an_error() {
    // The port is free again after the listener goes away.
    let address = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().to_string();
    let mut client = Client::new(Link::connect(&address, || {}));
    let Some(Message::Closed(reason)) = wait(&mut client) else { panic!("there is a host") };
    assert!(!reason.is_empty());
}

#[test]
fn a_program_that_does_not_exist_is_an_error() {
    assert!(Link::start("no such program".as_ref(), "machine.toml".as_ref(), || {}).is_err());
}

/// Waits for the next message. It returns `None` after the last one.
///
/// - `client`: the client.
fn wait(client: &mut Client) -> Option<Message> {
    for _ in 0..4_000 {
        if let Some(message) = client.receive() {
            return Some(message);
        }
        thread::sleep(Duration::from_millis(5));
    }
    None
}

/// Returns the emulator for the tests that need it: the value of `HYPERHYPERION`.
fn emulator() -> std::path::PathBuf {
    std::env::var_os("HYPERHYPERION").expect("HYPERHYPERION must name the emulator").into()
}

#[test]
#[ignore = "it needs the emulator in HYPERHYPERION"]
fn the_emulator_answers() {
    let directory = std::env::temp_dir().join(format!("gui-client-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let file = directory.join("machine.toml");
    std::fs::write(&file, "[machine]\ncpus = 2\n[[device]]\nnumber = \"0480\"\ntype = \"3420\"\n")
        .unwrap();
    let mut client = Client::new(Link::start(&emulator(), &file, || {}).unwrap());
    client.send(Request::Hello { token: None });
    client.send(Request::Subscribe { after: 0 });
    for request in
        [Request::Cpus, Request::Devices, Request::Registers { cpu: 1 }, Request::Properties]
    {
        client.send(request);
    }
    let mut replies = Vec::new();
    while replies.len() < 6 {
        if let Message::Reply(_, reply) = wait(&mut client).expect("the emulator does not answer") {
            replies.push(reply.unwrap());
        }
    }
    assert!(matches!(&replies[0], Reply::Hello(hello) if hello.program == "HyperHyperion"));
    assert!(matches!(&replies[2], Reply::Cpus(cpus) if cpus.len() == 2));
    assert!(matches!(&replies[3], Reply::Devices(_)));
    assert!(matches!(&replies[4], Reply::Registers(registers) if registers.general.len() == 16));
    // The emulator can answer before it has all devices.
    loop {
        client.send(Request::Devices);
        match wait(&mut client).expect("the emulator does not answer") {
            Message::Reply(_, Ok(Reply::Devices(devices))) if !devices.is_empty() => {
                assert_eq!(devices[0].device, "0:0480");
                break;
            }
            _ => thread::sleep(Duration::from_millis(5)),
        }
    }
    client.send(Request::Command { line: "quit".into() });
    let last = std::iter::from_fn(|| wait(&mut client))
        .find(|message| matches!(message, Message::Closed(_)));
    assert_eq!(last, Some(Message::Closed(String::new())));

    // The reason is the error message of the emulator.
    std::fs::write(&file, "nonsense = 1\n").unwrap();
    let mut client = Client::new(Link::start(&emulator(), &file, || {}).unwrap());
    let Some(Message::Closed(reason)) = wait(&mut client) else { panic!() };
    assert!(reason.contains("nonsense"), "{reason}");
    std::fs::remove_dir_all(&directory).unwrap();
}
