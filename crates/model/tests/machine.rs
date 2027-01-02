// SPDX-License-Identifier: AGPL-3.0-only
//! A machine with a small substitute for the emulator, and with the real one.

use gui_link::Link;
use gui_model::{CpuState, DeviceStatus, LineKind, Machine, Prompt};
use gui_protocol::Client;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};

/// A server that answers each request, and that a test can change.
struct Emulator {
    output: TcpStream,
    /// The requests that change something: the method and its parameters.
    requests: Receiver<(String, Value)>,
}

impl Emulator {
    /// Starts a server with one tape drive, and a machine that uses it.
    fn start() -> (Self, Machine) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let link = Link::connect(&listener.local_addr().unwrap().to_string(), || {}).unwrap();
        let (stream, _) = listener.accept().unwrap();
        let (sender, requests) = channel();
        let (input, mut output) = (stream.try_clone().unwrap(), stream.try_clone().unwrap());
        thread::spawn(move || {
            let mut tape = "*".to_owned();
            for line in BufReader::new(input).lines().map_while(Result::ok) {
                let request: Value = serde_json::from_str(&line).unwrap();
                let (method, params) = (request["method"].as_str().unwrap(), &request["params"]);
                let result = match method {
                    "hello" => json!({"program": "Test", "program_version": "1", "last_event": 0}),
                    "cpus" => json!([{"cpu": 0, "architecture": "S/370", "started": true,
                        "instructions": 0, "psw": "000A000000000AAA"}]),
                    "devices" => json!([
                        {"device": "0:0009", "class": "CON", "type": "3215-C", "enabled": true,
                         "description": "*syscons", "console": true},
                        {"device": "0:0480", "class": "TAPE", "type": "3420", "enabled": true,
                         "description": tape, "console": false}]),
                    "properties" => json!({"machine": {"cpus": 1}}),
                    "command" => {
                        let line = params["line"].as_str().unwrap();
                        if let Some(file) = line.strip_prefix("devinit 480 ") {
                            tape = file.to_owned();
                        }
                        json!(["done"])
                    }
                    _ => Value::Null,
                };
                if matches!(method, "command" | "type" | "send") {
                    let _ = sender.send((method.to_owned(), params.clone()));
                }
                let answer = json!({"jsonrpc": "2.0", "id": request["id"], "result": result});
                if send(&mut output, &answer).is_err() {
                    break;
                }
            }
        });
        (Self { output: stream, requests }, Machine::new(Client::new(link), None))
    }

    /// Prints a line on the console of the machine.
    ///
    /// - `text`: the line.
    fn print(&mut self, text: &str) {
        let event =
            json!({"number": 1, "time": 0, "type": "printed", "text": text, "device": "0:0009"});
        let event = json!({"jsonrpc": "2.0", "method": "event", "params": event});
        send(&mut self.output, &event).unwrap();
    }
}

/// Writes a message in one piece, because the answers and the events come from two threads.
///
/// - `output`: the connection.
/// - `message`: the message.
fn send(output: &mut TcpStream, message: &Value) -> std::io::Result<()> {
    output.write_all(format!("{message}\n").as_bytes())
}

/// Updates a machine until a condition is true.
///
/// - `machine`: the machine.
/// - `condition`: the condition.
fn wait(machine: &mut Machine, condition: impl Fn(&Machine) -> bool) {
    let limit = Instant::now() + Duration::from_secs(20);
    while !condition(machine) {
        assert!(Instant::now() < limit, "the condition does not become true: {:?}", machine.log);
        machine.update(Instant::now());
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_tape_closes_its_request() {
    let (mut emulator, mut machine) = Emulator::start();
    wait(&mut machine, |machine| !machine.devices.is_empty() && !machine.cpus.is_empty());
    assert_eq!(machine.halted_cpu().unwrap().wait_code(), "AAA");
    emulator.print("*IEF233A M 480,BACKUP,,BACKUP,DUMP");
    wait(&mut machine, |machine| !machine.prompts.open().is_empty());
    assert_eq!(machine.prompts.tape_for(&machine.devices[1]), Some("BACKUP"));

    machine.insert("0:0480", "my tapes/backup.het");
    wait(&mut machine, |machine| machine.prompts.open().is_empty());
    assert_eq!(machine.devices[1].status, DeviceStatus::Ready);
    assert_eq!(machine.devices[1].source, "my tapes/backup.het");
    let (_, params) = emulator.requests.recv().unwrap();
    assert_eq!(params["line"], "devinit 480 \"my tapes/backup.het\"");
}

#[test]
fn a_reply_goes_to_the_console() {
    let (mut emulator, mut machine) = Emulator::start();
    emulator.print("IEA101A SPECIFY SYSTEM PARAMETERS FOR RELEASE 03.8 .VS2");
    wait(&mut machine, |machine| {
        machine.window_console().is_some() && !machine.prompts.open().is_empty()
    });
    assert_eq!(machine.prompts.open(), [Prompt::Parameters]);
    machine.tell_system("r 0,clpa", false);
    assert!(machine.prompts.open().is_empty());
    let (method, params) = emulator.requests.recv().unwrap();
    assert_eq!(
        (method.as_str(), &params),
        ("type", &json!({"device": "0:0009", "text": "r 0,clpa"}))
    );
    assert_eq!(machine.log.lines().back().unwrap().kind, LineKind::User);
}

#[test]
fn the_end_of_the_emulator_is_visible() {
    let (emulator, mut machine) = Emulator::start();
    wait(&mut machine, |machine| !machine.devices.is_empty());
    emulator.output.shutdown(std::net::Shutdown::Both).unwrap();
    wait(&mut machine, |machine| machine.closed.is_some());
}

#[test]
#[ignore = "it needs the emulator in HYPERHYPERION"]
fn the_emulator_halts_and_gets_a_tape() {
    let program = std::env::var_os("HYPERHYPERION").expect("HYPERHYPERION must name the emulator");
    let directory = std::env::temp_dir().join(format!("gui-model-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let file = directory.join("machine.toml");
    let text = "[machine]\narchitecture = \"S/370\"\n[[device]]\nnumber = \"0148\"\ntype = \"3350\"\nargs = [\"d.cckd\"]\n\
                [[device]]\nnumber = \"0480\"\ntype = \"3420\"\n";
    std::fs::write(&file, text).unwrap();
    for arguments in [
        ["disk", "create", "d.cckd", "3350", "TEST01"].as_slice(),
        &["tape", "create", "my tape.het", "TAPE1"],
    ] {
        let status =
            std::process::Command::new(&program).args(arguments).current_dir(&directory).status();
        assert!(status.unwrap().success());
    }
    let link = Link::start(program.as_ref(), &file, || {}).unwrap();
    let mut machine = Machine::new(Client::new(link), None);
    wait(&mut machine, |machine| machine.devices.len() == 2);
    assert_eq!(machine.devices[0].source, "d.cckd");
    machine.insert("0:0480", "my tape.het");
    wait(&mut machine, |machine| machine.devices[1].source == "my tape.het");
    // The disk has no operating system. Thus the program on it halts the CPU.
    machine.command("ipl 148");
    wait(&mut machine, |machine| machine.halted_cpu().is_some());
    assert_eq!(machine.cpus[0].state, CpuState::Halted);
    machine.read_registers(0);
    wait(&mut machine, |machine| machine.registers.is_some());
    machine.command("quit");
    wait(&mut machine, |machine| machine.closed.is_some());
    assert_eq!(machine.closed.as_deref(), Some(""));
    std::fs::remove_dir_all(&directory).unwrap();
}
