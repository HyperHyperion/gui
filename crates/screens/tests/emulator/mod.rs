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
    devices: Vec<Value>,
    events: u64,
    /// The text of the printer 00E.
    printed: String,
}

/// A substitute for an emulator. All copies are the same emulator.
#[derive(Clone)]
pub struct Emulator(Rc<RefCell<State>>);

impl Emulator {
    /// Makes an emulator with two CPUs and with the usual devices of MVS.
    pub fn new() -> Self {
        let state =
            State { psw: "070C000000012F5A".into(), devices: devices(), ..State::default() };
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

    /// Writes text on the printer 00E.
    ///
    /// - `text`: the text.
    #[allow(dead_code, reason = "not all users of this module print")]
    pub fn write(&self, text: &str) {
        self.0.borrow_mut().printed.push_str(text);
    }

    /// Changes the PSW of CPU 0.
    ///
    /// - `psw`: the hexadecimal digits.
    #[allow(dead_code, reason = "not all users of this module change the PSW")]
    pub fn set_psw(&self, psw: &str) {
        self.0.borrow_mut().psw = psw.into();
    }

    /// Returns the parameters of all requests with a method.
    ///
    /// - `method`: the method.
    #[allow(dead_code, reason = "not all users of this module look at the requests")]
    pub fn requests(&self, method: &str) -> Vec<Value> {
        let state = self.0.borrow();
        let requests = state.requests.iter().filter(|(name, _)| name == method);
        requests.map(|(_, params)| params.clone()).collect()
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
            "devices" => json!(state.devices),
            "registers" => {
                let list = |step: u64| -> Vec<String> {
                    (0..16).map(|number| format!("{:08X}", number * step)).collect()
                };
                json!({"general": list(0x1234), "control": list(0xE0),
                       "access": list(0), "prefix": "00000000", "float": ["41100000 00000000"]})
            }
            "properties" => {
                json!({"machine": {"architecture": "S/370", "cpus": 2, "main_storage": "16M"},
                       "clock": {"time_zone": "+0100"}, "console": {"port": 3270}})
            }
            "property_rules" => rules(),
            "create_disk" | "create_tape" => json!({"files": [params["file"]]}),
            "save" => json!({"notes": []}),
            "output" => {
                let offset = params["offset"].as_u64().unwrap() as usize;
                let size = state.printed.len();
                json!({"text": state.printed[offset..], "offset": offset, "next": size, "size": size})
            }
            "command" => {
                let line = params["line"].as_str().unwrap();
                if let Some(file) = line.strip_prefix("devinit 480 ") {
                    let tape = state.devices.iter_mut().find(|one| one["device"] == "0:0480");
                    let tape = tape.unwrap();
                    (tape["medium"], tape["empty"]) = (file.trim_matches('"').into(), false.into());
                } else if let Some(text) = line.strip_prefix("attach ") {
                    let words: Vec<_> = text.split(' ').collect();
                    state.devices.push(device(words[0], "DASD", words[1], words[2]));
                } else if let Some(number) = line.strip_prefix("detach ") {
                    let address = format!("0:{number:0>4}");
                    state.devices.retain(|one| one["device"] != address.as_str());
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

/// Returns the rules for some properties.
fn rules() -> Value {
    let list = [
        ("machine.architecture", "archlvl", true),
        ("machine.cpus", "numcpu", true),
        ("machine.main_storage", "mainsize", true),
        ("machine.model", "cpumodel", false),
        ("machine.legacy_sense_id", "legacysenseid", false),
        ("clock.epoch", "sysepoch", false),
        ("clock.time_zone", "tzoffset", false),
        ("console.address", "cnslport", false),
        ("console.port", "cnslport", false),
        ("console.new_thing", "newthing", false),
    ];
    list.iter()
        .map(|(property, command, needs_stopped_cpus)| {
            json!({"property": property, "command": command,
                   "needs_stopped_cpus": needs_stopped_cpus})
        })
        .collect()
}

/// Returns the devices.
fn devices() -> Vec<Value> {
    [
        ("0009", "CON", "3215-C", ""),
        ("000C", "RDR", "3505", "jcl/*.jcl"),
        ("000D", "PCH", "3525", "pch/punch00d.txt"),
        ("000E", "PRT", "1403", "prt/print00e.txt"),
        ("00C0", "DSP", "3270", "192.168.1.20"),
        ("00C1", "DSP", "3270", ""),
        ("00C2", "DSP", "3270", ""),
        ("0131", "DASD", "2314", "dasd/sort01.131"),
        ("0148", "DASD", "3350", "dasd/mvsres.148"),
        ("0149", "DASD", "3350", "dasd/smp000.149"),
        ("0160", "DASD", "3340", "dasd/page00.160"),
        ("0190", "DASD", "3390", "dasd/tso001.190"),
        ("0480", "TAPE", "3420", ""),
        ("0481", "TAPE", "3420", ""),
    ]
    .iter()
    .map(|(number, class, model, source)| device(number, class, model, source))
    .collect()
}

/// Returns a device.
///
/// - `number`: the number.
/// - `class`: the class.
/// - `model`: the type.
/// - `source`: the file, or the address of a client. It can be empty.
fn device(number: &str, class: &str, model: &str, source: &str) -> Value {
    let source = Some(source).filter(|source| !source.is_empty());
    let (client, medium) = if class == "DSP" { (source, None) } else { (None, source) };
    json!({"device": format!("0:{number:0>4}"), "class": class, "type": model,
           "medium": medium, "client": client, "empty": class == "TAPE" && source.is_none(),
           "console": class == "CON", "has_output": matches!(class, "PRT" | "PCH")})
}
