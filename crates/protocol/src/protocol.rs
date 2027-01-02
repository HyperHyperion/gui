// SPDX-License-Identifier: AGPL-3.0-only
//! The messages of the control interface, version 1.

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use std::fmt;

/// The version of the protocol that this client uses.
const VERSION: u32 = 1;

/// The largest number of bytes of a printer that one answer can contain.
const OUTPUT_LIMIT: u32 = 256 * 1024;

/// A function of the emulator.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    /// Starts the conversation. It must be the first request.
    Hello {
        /// The token of a TCP port.
        token: Option<String>,
    },
    /// Asks for the events after the event with this number.
    Subscribe {
        /// The number of the last event that the client knows. Zero gives all events.
        after: u64,
    },
    /// Does an operator command.
    Command {
        /// The text of the command.
        line: String,
    },
    /// Asks for the state of the CPUs.
    Cpus,
    /// Asks for the registers of a CPU.
    Registers {
        /// The address of the CPU.
        cpu: u16,
    },
    /// Asks for the devices.
    Devices,
    /// Asks for the properties of the configuration.
    Properties,
    /// Asks for the rules for a change of each property.
    PropertyRules,
    /// Writes the configuration to a file.
    Save {
        /// The file. Its extension selects the format.
        file: String,
        /// True to replace a file.
        replace: bool,
    },
    /// Makes the file of an empty disk.
    CreateDisk {
        /// The new file.
        file: String,
        /// The type with the size, such as `3390-3`.
        kind: String,
        /// The name of the volume. It can be empty.
        volume: String,
        /// True to compress the data.
        compress: bool,
    },
    /// Makes the file of an empty tape.
    CreateTape {
        /// The new file. Its extension selects the format.
        file: String,
        /// The name of the tape. It can be empty.
        name: String,
    },
    /// Asks for a part of the text that a printer wrote.
    Output {
        /// The device, such as `0:000E`.
        device: String,
        /// The number of bytes before the part.
        offset: u64,
    },
    /// Types a line on a console of the machine.
    Type {
        /// The device, such as `0:0009`.
        device: String,
        /// The line.
        text: String,
    },
    /// Sends a command to the operating system through the service processor.
    Send {
        /// The command.
        text: String,
        /// True for an urgent command.
        urgent: bool,
    },
}

impl Request {
    /// Returns the name and the parameters of the method.
    fn method(&self) -> (&'static str, Value) {
        match self {
            Self::Hello { token: None } => ("hello", json!({"version": VERSION})),
            Self::Hello { token } => ("hello", json!({"version": VERSION, "token": token})),
            Self::Subscribe { after } => ("subscribe", json!({"after": after})),
            Self::Command { line } => ("command", json!({"line": line})),
            Self::Cpus => ("cpus", json!({})),
            Self::Registers { cpu } => ("registers", json!({"cpu": cpu})),
            Self::Devices => ("devices", json!({})),
            Self::Properties => ("properties", json!({})),
            Self::PropertyRules => ("property_rules", json!({})),
            Self::Save { file, replace } => ("save", json!({"file": file, "replace": replace})),
            Self::CreateDisk { file, kind, volume, compress } => {
                let compress = if *compress { "zlib" } else { "none" };
                let mut params = json!({"file": file, "type": kind, "compress": compress});
                add_text(&mut params, "volume", volume);
                ("create_disk", params)
            }
            Self::CreateTape { file, name } => {
                let mut params = json!({"file": file});
                add_text(&mut params, "name", name);
                ("create_tape", params)
            }
            Self::Output { device, offset } => {
                ("output", json!({"device": device, "offset": offset, "limit": OUTPUT_LIMIT}))
            }
            Self::Type { device, text } => ("type", json!({"device": device, "text": text})),
            Self::Send { text, urgent } => ("send", json!({"text": text, "urgent": urgent})),
        }
    }

    /// Returns the JSON text for the emulator, in one line.
    ///
    /// - `id`: the number that the answer will have.
    pub(crate) fn text(&self, id: u64) -> String {
        let (method, params) = self.method();
        json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string()
    }

    /// Reads the result of this request.
    ///
    /// - `result`: the member `result` of the answer.
    fn reply(&self, result: Value) -> Result<Reply, serde_json::Error> {
        /// Reads a result and puts it into a reply. `make`: the variant.
        fn read<T: DeserializeOwned>(
            value: Value,
            make: impl FnOnce(T) -> Reply,
        ) -> Result<Reply, serde_json::Error> {
            serde_json::from_value(value).map(make)
        }
        match self {
            Self::Hello { .. } => read(result, Reply::Hello),
            Self::Command { .. } => read(result, Reply::Lines),
            Self::Cpus => read(result, Reply::Cpus),
            Self::Registers { .. } => read(result, |r| Reply::Registers(Box::new(r))),
            Self::Devices => read(result, Reply::Devices),
            Self::Properties => read(result, Reply::Properties),
            Self::PropertyRules => read(result, Reply::PropertyRules),
            Self::Output { .. } => read(result, Reply::Output),
            Self::Save { .. } => read(result, |saved: Saved| Reply::Lines(saved.notes)),
            Self::Subscribe { .. }
            | Self::CreateDisk { .. }
            | Self::CreateTape { .. }
            | Self::Type { .. }
            | Self::Send { .. } => Ok(Reply::Done),
        }
    }

    /// Reads the answer to this request.
    ///
    /// - `answer`: the complete JSON object.
    pub(crate) fn answer(&self, answer: Answer) -> Result<Reply, Error> {
        match answer.error {
            Some(error) => Err(error),
            None => self
                .reply(answer.result)
                .map_err(|error| Error { code: 0, message: format!("unknown answer: {error}") }),
        }
    }
}

/// The result of a [`Request`].
#[derive(Clone, Debug, PartialEq)]
pub enum Reply {
    /// The request has no result.
    Done,
    /// The emulator accepted the client.
    Hello(Hello),
    /// The lines that a command wrote.
    Lines(Vec<String>),
    /// The state of the CPUs.
    Cpus(Vec<Cpu>),
    /// The registers of a CPU.
    Registers(Box<Registers>),
    /// The devices.
    Devices(Vec<Device>),
    /// The properties of the configuration.
    Properties(Properties),
    /// The rules for a change of each property.
    PropertyRules(Vec<PropertyRule>),
    /// A part of the text that a printer wrote.
    Output(Output),
}

/// Adds a parameter if its text is not empty.
///
/// - `params`: the JSON object.
/// - `name`: the name of the parameter.
/// - `text`: the text.
fn add_text(params: &mut Value, name: &str, text: &str) {
    if !text.is_empty() {
        params[name] = text.into();
    }
}

/// The answer after the emulator wrote the configuration.
#[derive(Deserialize)]
struct Saved {
    notes: Vec<String>,
}

/// How to change a property of the configuration.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct PropertyRule {
    /// The section and the name, such as `machine.cpus`.
    pub property: String,
    /// The operator command that changes it.
    pub command: String,
    /// True if the command operates only while all CPUs are stopped.
    pub needs_stopped_cpus: bool,
}

/// A part of the text that a printer wrote.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Output {
    /// The text. Each byte of the file is one character.
    pub text: String,
    /// The number of bytes before the next part.
    pub next: u64,
    /// The number of bytes in the file.
    pub size: u64,
}

/// The sections of the configuration, and the properties in each section.
pub type Properties = Map<String, Value>;

/// The program at the other end.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Hello {
    /// The name of the program.
    pub program: String,
    /// The version of the program.
    pub program_version: String,
    /// The number of the last event.
    pub last_event: u64,
}

/// The state of a CPU.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Cpu {
    /// The address of the CPU.
    pub cpu: u16,
    /// The architecture, such as `S/370`.
    pub architecture: String,
    /// True if the CPU is not stopped. It can wait.
    pub started: bool,
    /// The number of instructions that the CPU did.
    pub instructions: u64,
    /// The PSW: 16 or 32 hexadecimal digits.
    pub psw: String,
}

/// The registers of a CPU, as hexadecimal digits.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Registers {
    /// The general registers.
    pub general: Vec<String>,
    /// The control registers.
    pub control: Vec<String>,
    /// The access registers.
    pub access: Vec<String>,
    /// The floating-point registers.
    pub float: Vec<String>,
    /// The prefix register.
    pub prefix: String,
}

/// A device of the machine.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Device {
    /// The channel set and the number, such as `0:0480`.
    pub device: String,
    /// The class, such as `DASD`.
    pub class: String,
    /// The type, such as `3350`.
    #[serde(rename = "type")]
    pub kind: String,
    /// True if the lines of this console come as events.
    pub console: bool,
    /// The file, the address of a socket, or the program that the device uses.
    pub medium: Option<String>,
    /// The address of the person at a terminal.
    pub client: Option<String>,
    /// The tape in a drive.
    pub tape: Option<Tape>,
    /// The last error of the computer with the emulator.
    pub error: Option<String>,
    /// True if the operator stopped the device.
    #[serde(default)]
    pub stopped: bool,
    /// True for a reader without cards and for a drive without a tape.
    #[serde(default)]
    pub empty: bool,
    /// True if [`Request::Output`] can read the text of the device.
    #[serde(default)]
    pub has_output: bool,
}

/// The position of a tape in its drive.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Tape {
    /// True if programs cannot write on the tape.
    pub protected: bool,
    /// The number of the file at the head. The first one is 1.
    pub file: u64,
    /// The number of blocks before the head.
    pub block: u64,
}

/// The type of an [`Event`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    /// A message of the emulator.
    Message,
    /// Something was not successful.
    Error,
    /// A message of the operating system, through the service processor.
    System,
    /// A program printed a line on a console.
    Printed,
    /// A program waits for a line from a console.
    Asked,
    /// A program used the bell of a console.
    Rang,
    /// A CPU cannot continue.
    Halted,
    /// A device changed, or it is new, or it is not there now.
    Device,
    /// A CPU changed.
    Cpu,
    /// The system ended.
    Ended,
    /// An event of a newer emulator.
    #[serde(other)]
    Other,
}

/// Something that occurred in the emulator.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Event {
    /// The number of the event. Each event has a larger number than the one before.
    pub number: u64,
    /// The time in milliseconds after the start of 1970, UTC.
    pub time: u64,
    /// The type.
    #[serde(rename = "type")]
    pub kind: EventKind,
    /// The text for the user.
    #[serde(default)]
    pub text: String,
    /// The console, for the events of a console.
    pub device: Option<String>,
    /// The CPU that halted.
    pub cpu: Option<u16>,
}

/// The reason why a request was not successful.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Error {
    /// The code. Zero is an error of this client.
    pub code: i64,
    /// The text for the user.
    pub message: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

/// The answer to a request.
#[derive(Deserialize)]
pub(crate) struct Answer {
    /// The number of the request. It is `None` if the emulator could not read the request.
    pub id: Option<u64>,
    #[serde(default)]
    result: Value,
    error: Option<Error>,
}

/// A line from the emulator.
#[derive(Deserialize)]
#[serde(untagged)]
pub(crate) enum Incoming {
    /// A notification. It has the member `method`.
    Notification { method: String, params: Value },
    /// An answer.
    Answer(Answer),
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads an answer. `request`: the request. `text`: the JSON object.
    fn read(request: &Request, text: &str) -> Result<Reply, Error> {
        match serde_json::from_str(text).unwrap() {
            Incoming::Answer(answer) => request.answer(answer),
            Incoming::Notification { .. } => panic!("this is a notification"),
        }
    }

    #[test]
    fn a_request_is_one_line() {
        let request = Request::Command { line: "ipl 0148\nquit".into() };
        let line = request.text(7);
        assert_eq!(line.matches('\n').count(), 0);
        let value: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(value["id"], 7);
        assert_eq!(value["params"]["line"], "ipl 0148\nquit");
    }

    #[test]
    fn hello_has_a_token_only_if_there_is_one() {
        assert!(!Request::Hello { token: None }.text(1).contains("token"));
        assert!(Request::Hello { token: Some("secret".into()) }.text(1).contains("secret"));
    }

    #[test]
    fn results_have_types() {
        let text = r#"{"id":3,"result":[{"device":"0:0480","class":"TAPE","type":"3420",
            "enabled":true,"console":false,"empty":true,"new member":1}]}"#;
        let Ok(Reply::Devices(devices)) = read(&Request::Devices, text) else { panic!() };
        assert_eq!(devices[0].kind, "3420");
        let request = Request::Type { device: "0:0009".into(), text: String::new() };
        assert_eq!(read(&request, r#"{"id":4,"result":null}"#), Ok(Reply::Done));
    }

    #[test]
    fn errors_keep_their_text() {
        let text = r#"{"id":8,"error":{"code":1,"message":"no such command"}}"#;
        assert_eq!(read(&Request::Cpus, text).unwrap_err().to_string(), "no such command");
        assert_eq!(read(&Request::Cpus, r#"{"id":8,"result":5}"#).unwrap_err().code, 0);
    }

    #[test]
    fn an_unknown_event_type_is_not_an_error() {
        let text = r#"{"number":1,"time":2,"type":"new","text":"x"}"#;
        assert_eq!(serde_json::from_str::<Event>(text).unwrap().kind, EventKind::Other);
    }
}
