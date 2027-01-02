// SPDX-License-Identifier: AGPL-3.0-only
//! The machine and the conversation with its emulator.

use crate::job::Job;
use crate::printout::Printout;
use crate::{Cpu, CpuState, Device, DeviceKind, Line, LineKind, Log, Prompts};
use gui_protocol::{
    Client, Error, Event, EventKind, Message, Properties, PropertyRule, Registers, Reply, Request,
};
use serde_json::Value;
use std::collections::HashMap;
use web_time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The time between two questions for the CPUs and the devices. No event tells their changes.
const INTERVAL: Duration = Duration::from_secs(1);

/// A machine in an emulator.
pub struct Machine {
    client: Client,
    /// The lines of the emulator, of the operating system and of the user.
    pub log: Log,
    /// The things that the operating system needs.
    pub prompts: Prompts,
    /// The CPUs, from the lowest address.
    pub cpus: Vec<Cpu>,
    /// The devices, from the lowest number.
    pub devices: Vec<Device>,
    /// The properties of the configuration.
    pub properties: Properties,
    /// The registers of the CPU that [`Machine::watch_registers`] selected.
    pub registers: Option<(u16, Registers)>,
    /// The reason why the connection ended. It is empty if the emulator ended normally.
    pub closed: Option<String>,
    /// The rules for a change of each property.
    pub rules: Vec<PropertyRule>,
    job: Job,
    /// The text of the printers, by the address of the device.
    printouts: HashMap<String, Printout>,
    /// The printer whose text a window shows.
    watched_printer: Option<String>,
    /// The CPU whose registers a window shows.
    watched: Option<u16>,
    asked_at: Option<Instant>,
}

impl Machine {
    /// Starts the conversation.
    ///
    /// - `client`: the client. It did not send a request yet.
    /// - `token`: the token of a TCP port.
    pub fn new(mut client: Client, token: Option<String>) -> Self {
        client.send(Request::Hello { token });
        client.send(Request::Subscribe { after: 0 });
        client.send(Request::Properties);
        client.send(Request::PropertyRules);
        Self {
            client,
            log: Log::default(),
            prompts: Prompts::default(),
            cpus: Vec::new(),
            devices: Vec::new(),
            properties: Properties::new(),
            registers: None,
            closed: None,
            rules: Vec::new(),
            job: Job::default(),
            printouts: HashMap::new(),
            watched_printer: None,
            watched: None,
            asked_at: None,
        }
    }

    /// Reads the messages that are ready, and asks for the state of the CPUs and the devices at
    /// intervals.
    ///
    /// The result is the time until the next call is necessary.
    ///
    /// - `now`: the time.
    pub fn update(&mut self, now: Instant) -> Duration {
        while let Some(message) = self.client.receive() {
            self.read(message, now);
        }
        let age = self.asked_at.map(|time| now.saturating_duration_since(time));
        match age {
            Some(age) if age < INTERVAL => INTERVAL - age,
            _ => {
                self.asked_at = Some(now);
                self.ask();
                INTERVAL
            }
        }
    }

    /// Asks for the state of the CPUs and the devices, and for the registers that a window shows.
    fn ask(&mut self) {
        // The CPUs are last. Thus the devices are known if the CPUs are known.
        for request in [Request::Devices, Request::Cpus] {
            self.ask_one_time(request);
        }
        if let Some(cpu) = self.watched {
            self.ask_one_time(Request::Registers { cpu });
        }
        self.ask_for_output();
    }

    /// Asks for the next text of the printer that a window shows.
    fn ask_for_output(&mut self) {
        if let Some(device) = self.watched_printer.clone() {
            let offset = self.printouts.get(&device).map_or(0, Printout::offset);
            self.ask_one_time(Request::Output { device, offset });
        }
    }

    /// Sends a request, if the same one does not wait already. Thus a slow emulator does not
    /// get more and more requests.
    ///
    /// - `request`: the request.
    fn ask_one_time(&mut self, request: Request) {
        if self.closed.is_none() && !self.client.waits_for(&request) {
            self.client.send(request);
        }
    }

    /// Changes the state for one message.
    ///
    /// - `message`: the message.
    /// - `now`: the time.
    fn read(&mut self, message: Message, now: Instant) {
        match message {
            Message::Event(event) => self.read_event(&event),
            Message::Reply(request, Ok(reply)) => {
                self.read_reply(&request, reply, now);
                self.continue_job(&request, None);
            }
            Message::Reply(request, Err(Error { message, .. })) => {
                self.write(LineKind::Error, &message);
                self.continue_job(&request, Some(&message));
            }
            Message::Lost(count) => {
                self.write(LineKind::Error, &format!("{count} messages are not in this list"));
            }
            Message::Closed(reason) => {
                reason.lines().for_each(|line| self.write(LineKind::Error, line));
                self.job.stop("The connection to the emulator ended");
                self.closed = Some(reason);
                self.prompts.clear();
            }
        }
    }

    /// Changes the state for an event.
    ///
    /// - `event`: the event.
    fn read_event(&mut self, event: &Event) {
        self.log.add_event(event);
        match event.kind {
            EventKind::Printed | EventKind::System => {
                event.text.lines().for_each(|line| self.prompts.read(line));
            }
            EventKind::Halted | EventKind::Device | EventKind::Cpu => self.ask(),
            _ => {}
        }
    }

    /// Changes the state for an answer.
    ///
    /// - `request`: the request.
    /// - `reply`: the answer.
    /// - `now`: the time.
    fn read_reply(&mut self, request: &Request, reply: Reply, now: Instant) {
        match reply {
            Reply::Done | Reply::Hello(_) => {}
            Reply::Lines(lines) => {
                lines.iter().for_each(|line| self.write(LineKind::Emulator, line));
                // Most commands change a device, a CPU or a property.
                self.ask();
                self.ask_one_time(Request::Properties);
            }
            Reply::Cpus(reports) => {
                let cpus = reports.into_iter().map(|report| {
                    let before = self.cpus.iter().find(|cpu| cpu.number == report.cpu);
                    Cpu::new(report, before, now)
                });
                self.cpus = cpus.collect();
            }
            Reply::Devices(reports) => {
                let devices: Vec<_> = reports.into_iter().map(Device::new).collect();
                self.prompts.examine(&self.devices, &devices);
                self.devices = devices;
            }
            Reply::Registers(registers) => {
                if let Request::Registers { cpu } = request
                    && self.watched == Some(*cpu)
                {
                    self.registers = Some((*cpu, *registers));
                }
            }
            Reply::Properties(properties) => self.properties = properties,
            Reply::PropertyRules(rules) => self.rules = rules,
            Reply::Output(part) => {
                let Request::Output { device, .. } = request else { return };
                if self.printouts.entry(device.clone()).or_default().add(&part) {
                    self.ask_for_output();
                }
            }
        }
    }

    /// Adds a line to the log, with the time of this computer.
    ///
    /// - `kind`: the source of the line.
    /// - `text`: the text.
    fn write(&mut self, kind: LineKind, text: &str) {
        let time = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        self.log.add(Line { time: time.as_millis() as u64, kind, text: text.to_owned() });
    }

    /// Does an operator command of the emulator.
    ///
    /// - `line`: the command.
    pub fn command(&mut self, line: &str) {
        self.write(LineKind::User, line);
        if line.trim_start().to_lowercase().starts_with("ipl") {
            // A new operating system does not know the old questions.
            self.prompts.clear();
        }
        self.client.send(Request::Command { line: line.to_owned() });
    }

    /// Starts requests that depend on each other, such as the commands that make a disk and attach
    /// it. The first error ends the job. A new job replaces the last one.
    ///
    /// - `requests`: the requests.
    pub fn start_job(&mut self, requests: Vec<Request>) {
        let first = self.job.start(requests);
        self.send_for_job(first);
    }

    /// Returns true if the job did not end.
    pub fn is_busy(&self) -> bool {
        self.job.is_active()
    }

    /// Returns the result of the job one time after its end.
    pub fn take_job_result(&mut self) -> Option<Result<(), String>> {
        self.job.take_result()
    }

    /// Gives an answer to the job, and sends its next request.
    ///
    /// - `request`: the request of the answer.
    /// - `error`: the reason if the request was not successful.
    fn continue_job(&mut self, request: &Request, error: Option<&str>) {
        let next = self.job.answer(request, error);
        self.send_for_job(next);
    }

    /// Sends a request of the job. The log shows its command.
    ///
    /// - `request`: the request, or `None` at the end of the job.
    fn send_for_job(&mut self, request: Option<Request>) {
        match request {
            Some(Request::Command { line }) => self.command(&line),
            Some(request) => self.client.send(request),
            None => {}
        }
    }

    /// Selects the printer whose text comes into [`Machine::printout`] at intervals.
    ///
    /// - `device`: the address of the device, or `None` if no window shows a printer.
    pub fn watch_printer(&mut self, device: Option<&str>) {
        if self.watched_printer.as_deref() != device {
            self.watched_printer = device.map(str::to_owned);
            self.ask_for_output();
        }
    }

    /// Returns the text of a printer, as far as it is known.
    ///
    /// - `device`: the address of the device.
    pub fn printout(&self, device: &str) -> Option<&Printout> {
        self.printouts.get(device)
    }

    /// Sends a line to the operating system: to its console, or to the service processor if the
    /// machine has no console in the window.
    ///
    /// - `line`: the line.
    /// - `urgent`: true for an urgent command of the service processor.
    pub fn tell_system(&mut self, line: &str, urgent: bool) {
        self.write(LineKind::User, line);
        self.prompts.answer(line);
        let text = line.to_owned();
        let request = match self.window_console() {
            Some(console) => Request::Type { device: console.address.clone(), text },
            None => Request::Send { text, urgent },
        };
        self.client.send(request);
    }

    /// Puts a file into a device.
    ///
    /// - `device`: the address of the device, such as `0:0480`.
    /// - `file`: the name of the file.
    pub fn insert(&mut self, device: &str, file: &str) {
        self.command(&format!("devinit {} {}", crate::short_number(device), quoted(file)));
    }

    /// Returns the text of a property of the configuration, or `None` if it has no value.
    ///
    /// - `name`: the section and the name, such as `machine.cpus`.
    pub fn property(&self, name: &str) -> Option<String> {
        let (section, name) = name.split_once('.')?;
        match self.properties.get(section)?.get(name)? {
            Value::String(text) => Some(text.clone()),
            value => Some(value.to_string()),
        }
    }

    /// Returns the TCP port for the terminals.
    pub fn terminal_port(&self) -> u16 {
        /// The port of the emulator if the configuration has none.
        const USUAL: u16 = 3270;
        self.property("console.port").and_then(|port| port.parse().ok()).unwrap_or(USUAL)
    }

    /// Selects the CPU whose registers come into [`Machine::registers`] at intervals.
    ///
    /// - `cpu`: the address of the CPU, or `None` if no window shows registers.
    pub fn watch_registers(&mut self, cpu: Option<u16>) {
        if self.watched != cpu {
            self.watched = cpu;
            self.registers = None;
            if let Some(cpu) = cpu {
                self.ask_one_time(Request::Registers { cpu });
            }
        }
    }

    /// Returns the first console whose lines come as events.
    pub fn window_console(&self) -> Option<&Device> {
        self.devices.iter().find(|device| device.is_window_console)
    }

    /// Returns the first CPU that cannot continue.
    pub fn halted_cpu(&self) -> Option<&Cpu> {
        self.cpus.iter().find(|cpu| cpu.state == CpuState::Halted)
    }

    /// Returns true if a CPU does instructions or waits for an interruption.
    pub fn is_running(&self) -> bool {
        let states = [CpuState::Running, CpuState::Waiting];
        self.closed.is_none() && self.cpus.iter().any(|cpu| states.contains(&cpu.state))
    }

    /// Returns the speed of all CPUs in million instructions each second.
    pub fn mips(&self) -> f64 {
        self.cpus.iter().map(|cpu| cpu.mips).sum()
    }

    /// Returns the devices of some kinds.
    ///
    /// - `kinds`: the kinds. An empty list gives all devices.
    pub fn devices_of<'a>(&'a self, kinds: &'a [DeviceKind]) -> impl Iterator<Item = &'a Device> {
        let is_wanted = |device: &&Device| kinds.is_empty() || kinds.contains(&device.kind);
        self.devices.iter().filter(is_wanted)
    }
}

/// Returns a file name for a command. A name with a space needs quotation marks.
///
/// - `file`: the name.
pub fn quoted(file: &str) -> String {
    let file = file.trim();
    if file.contains(char::is_whitespace) { format!("\"{file}\"") } else { file.to_owned() }
}
