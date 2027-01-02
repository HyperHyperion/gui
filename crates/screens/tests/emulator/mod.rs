// SPDX-License-Identifier: AGPL-3.0-only
//! A substitute for an emulator with an operating system, without a process or a network.

use gui_protocol::{Signal, Transport};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

/// The time of the first event, in milliseconds.
const START: u64 = 1_798_880_000_000;

/// The state of the substitute.
#[derive(Default)]
struct State {
    signals: VecDeque<Signal>,
    requests: Vec<(String, Value)>,
    psw: String,
    instructions: u64,
    tape: String,
    events: u64,
}

/// A substitute for an emulator. All copies are the same emulator.
#[derive(Clone)]
pub struct Emulator(Rc<RefCell<State>>);

impl Emulator {
    /// Makes an emulator with two CPUs and with the usual devices of MVS.
    pub fn new() -> Self {
        let state = State { psw: "070C000000012F5A".into(), tape: "*".into(), ..State::default() };
        Self(Rc::new(RefCell::new(state)))
    }

    /// Prints a line on the console of the operating system.
    ///
    /// - `text`: the line.
    pub fn print(&self, text: &str) {
        let mut state = self.0.borrow_mut();
        state.events += 1;
        let params = json!({"number": state.events, "time": START + state.events * 1700,
            "type": "printed", "text": text, "device": "0:0009"});
        let event = json!({"jsonrpc": "2.0", "method": "event", "params": params});
        state.signals.push_back(Signal::Message(event.to_string()));
    }

    /// Changes the PSW of CPU 0.
    ///
    /// - `psw`: the hexadecimal digits.
    #[allow(dead_code, reason = "not all users of this module change the PSW")]
    pub fn set_psw(&self, psw: &str) {
        self.0.borrow_mut().psw = psw.into();
    }

    /// Returns the lines that the emulator got with a method since the last call.
    ///
    /// - `method`: `command` or `type`.
    /// - `field`: the parameter with the line.
    #[allow(dead_code, reason = "not all users of this module look at the lines")]
    pub fn take(&self, method: &str, field: &str) -> Vec<String> {
        let requests = std::mem::take(&mut self.0.borrow_mut().requests);
        let lines = requests.iter().filter(|(name, _)| name == method);
        lines.map(|(_, params)| params[field].as_str().unwrap().to_owned()).collect()
    }
}

impl Transport for Emulator {
    fn send(&mut self, message: String) {
        let mut state = self.0.borrow_mut();
        let request: Value = serde_json::from_str(&message).unwrap();
        let (method, params) = (request["method"].as_str().unwrap(), &request["params"]);
        let result = match method {
            "hello" => json!({"program": "Test", "program_version": "1", "last_event": 0}),
            "cpus" => {
                state.instructions += 23_000_000;
                json!([
                    {"cpu": 0, "architecture": "S/370", "started": true,
                     "instructions": state.instructions, "psw": state.psw},
                    {"cpu": 1, "architecture": "S/370", "started": true,
                     "instructions": 0, "psw": "070E000000000000"}])
            }
            "devices" => devices(&state.tape),
            "registers" => {
                let list = |step: u64| -> Vec<String> {
                    (0..16).map(|number| format!("{:08X}", number * step)).collect()
                };
                json!({"general": list(0x1234), "control": list(0xE0),
                       "access": list(0), "prefix": "00000000", "float": ["41100000 00000000"]})
            }
            "properties" => {
                json!({"machine": {"cpus": 2, "main_storage": "16M"}, "console": {"port": 3270}})
            }
            "command" => {
                let line = params["line"].as_str().unwrap();
                if let Some(file) = line.strip_prefix("devinit 480 ") {
                    state.tape = file.trim_matches('"').to_owned();
                }
                json!(["HHC01603I done"])
            }
            _ => Value::Null,
        };
        state.requests.push((method.to_owned(), params.clone()));
        let answer = json!({"jsonrpc": "2.0", "id": request["id"], "result": result});
        state.signals.push_back(Signal::Message(answer.to_string()));
    }

    fn receive(&mut self) -> Option<Signal> {
        self.0.borrow_mut().signals.pop_front()
    }
}

/// Returns the devices.
///
/// - `tape`: the file in the tape drive.
fn devices(tape: &str) -> Value {
    let list = [
        ("0009", "CON", "3215-C", "*syscons", true),
        ("000C", "RDR", "3505", "jcl/*.jcl", true),
        ("000D", "PCH", "3525", "pch/punch00d.txt", true),
        ("000E", "PRT", "1403", "prt/print00e.txt", true),
        ("00C0", "DSP", "3270", "192.168.1.20", true),
        ("00C1", "DSP", "3270", "", false),
        ("00C2", "DSP", "3270", "", false),
        ("0131", "DASD", "2314", "dasd/sort01.131 [203 cyls]", true),
        ("0148", "DASD", "3350", "dasd/mvsres.148 [560 cyls]", true),
        ("0149", "DASD", "3350", "dasd/smp000.149 [560 cyls]", true),
        ("0160", "DASD", "3340", "dasd/page00.160 [696 cyls]", true),
        ("0190", "DASD", "3390", "dasd/tso001.190 [1113 cyls]", true),
        ("0480", "TAPE", "3420", tape, tape != "*"),
        ("0481", "TAPE", "3420", "*", false),
    ];
    list.iter()
        .map(|(number, class, model, description, enabled)| {
            json!({"device": format!("0:{number}"), "class": class, "type": model,
                   "description": description, "enabled": enabled, "console": *class == "CON"})
        })
        .collect()
}
