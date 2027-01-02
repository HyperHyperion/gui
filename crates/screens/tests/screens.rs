// SPDX-License-Identifier: AGPL-3.0-only
//! The user operates the screens, and a substitute for the emulator gets the commands.

mod emulator;

use egui::{Role, ViewportEvent, ViewportId};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use emulator::Emulator;
use gui_protocol::{Signal, Transport};
use gui_screens::{Abilities, App, Connection, Host};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::thread;
use std::time::{Duration, Instant};

/// A host that starts substitutes, and keeps the things that the screens asked for.
#[derive(Clone)]
struct Computer {
    emulator: Emulator,
    started: Rc<RefCell<Vec<String>>>,
    port: Rc<RefCell<Port>>,
}

impl Host for Computer {
    fn abilities(&self) -> Abilities {
        Abilities {
            start_emulator: true,
            make_machine: true,
            connect: true,
            choose_files: false,
            open_terminals: true,
        }
    }

    fn start(&mut self, _ctx: &egui::Context, configuration: &str) -> Connection {
        self.started.borrow_mut().push(configuration.to_owned());
        Ok(Box::new(self.emulator.clone()))
    }

    fn new_machine(&self, name: &str) -> Option<String> {
        (!name.is_empty()).then(|| format!("/new/{name}/machine.toml"))
    }

    fn make_machine(&mut self, path: &str, text: &str) -> Result<(), String> {
        assert!(text.contains("main_storage = \"16M\""), "{text}");
        self.started.borrow_mut().push(format!("make {path}"));
        Ok(())
    }

    fn keep_configuration(&mut self, path: &str) -> Result<String, String> {
        Ok(path.to_owned())
    }

    fn open_terminal(
        &mut self,
        _ctx: &egui::Context,
        port: u16,
    ) -> Option<Box<dyn Transport<Vec<u8>>>> {
        assert_eq!(port, 3270);
        Some(Box::new(TerminalSide(Rc::clone(&self.port))))
    }

    fn connect_again(&mut self, _ctx: &egui::Context) -> Option<Connection> {
        Some(Ok(Box::new(self.emulator.clone())))
    }
}

/// The terminal port of the emulator. It has the two directions of one connection.
#[derive(Default)]
struct Port {
    to_client: VecDeque<Signal<Vec<u8>>>,
    from_client: Vec<u8>,
}

/// The side of the terminal.
struct TerminalSide(Rc<RefCell<Port>>);

impl Transport<Vec<u8>> for TerminalSide {
    fn send(&mut self, message: Vec<u8>) {
        self.0.borrow_mut().from_client.extend(message);
    }

    fn receive(&mut self) -> Option<Signal<Vec<u8>>> {
        self.0.borrow_mut().to_client.pop_front()
    }
}

/// A connection that ends immediately.
struct Ended(Option<Signal>);

impl Transport for Ended {
    fn send(&mut self, _message: String) {}

    fn receive(&mut self) -> Option<Signal> {
        self.0.take()
    }
}

/// The window of a test.
struct Window {
    emulator: Emulator,
    started: Rc<RefCell<Vec<String>>>,
    port: Rc<RefCell<Port>>,
    harness: Harness<'static, Option<App>>,
}

impl Window {
    /// Opens the window.
    ///
    /// - `prepare`: changes the program before the first frame.
    fn new(prepare: impl FnOnce(&mut App, &Emulator) + 'static) -> Self {
        let (emulator, started, port) = (Emulator::new(), Rc::default(), Rc::default());
        let host = Computer {
            emulator: emulator.clone(),
            started: Rc::clone(&started),
            port: Rc::clone(&port),
        };
        let emulator_of_host = emulator.clone();
        let harness = Self::with_host(host, move |app| prepare(app, &emulator_of_host));
        Self { emulator, started, port, harness }
    }

    /// Opens a window with a different host.
    ///
    /// - `host`: the host.
    /// - `prepare`: changes the program before the first frame.
    fn with_host(
        host: impl Host + 'static,
        prepare: impl FnOnce(&mut App) + 'static,
    ) -> Harness<'static, Option<App>> {
        let mut parts = Some((host, prepare));
        Harness::builder().with_size([1280.0, 800.0]).build_ui_state(
            move |ui, app: &mut Option<App>| match app {
                Some(app) => app.show(ui),
                // The fonts are ready in the frame after this one.
                None => {
                    let (host, prepare) = parts.take().unwrap();
                    let mut new = App::new(ui.ctx(), host);
                    prepare(&mut new);
                    *app = Some(new);
                }
            },
            None,
        )
    }

    /// Opens the window of a machine.
    fn with_machine() -> Self {
        let mut window =
            Self::new(|app, emulator| app.open("MVS", emulator.clone(), Some("token".into())));
        window.wait("14 devices");
        window
    }

    /// Draws some frames.
    fn draw(&mut self) {
        self.harness.run_steps(4);
    }

    /// Draws until a text is visible.
    ///
    /// - `text`: the text.
    fn wait(&mut self, text: &str) {
        let limit = Instant::now() + Duration::from_secs(20);
        while self.harness.query_all_by_label_contains(text).next().is_none() {
            assert!(Instant::now() < limit, "the window does not show: {text}");
            self.draw();
            thread::sleep(Duration::from_millis(20));
        }
    }

    /// Clicks on a part.
    ///
    /// - `name`: the name of the part.
    fn click(&mut self, name: &str) {
        self.harness.get_all_by_label(name).next().unwrap().click();
        self.draw();
    }

    /// Types text into a field.
    ///
    /// - `name`: the name of the field.
    /// - `text`: the text.
    fn type_text(&mut self, name: &str, text: &str) {
        // The name above a field is a label with the same text.
        self.harness.get_by_role_and_label(Role::TextInput, name).click();
        self.draw();
        self.harness.get_by_role_and_label(Role::TextInput, name).type_text(text);
        self.draw();
    }
}

#[test]
fn a_configuration_file_starts_a_machine() {
    let mut window = Window::new(|_, _| {});
    window.draw();
    window.type_text("Configuration file", "/machines/tk4/machine.toml");
    window.click("Start this file");
    window.wait("14 devices");
    assert_eq!(*window.started.borrow(), ["/machines/tk4/machine.toml"]);
    // The directory gives the name.
    window.wait("tk4");

    // The emulator ends with the window, and thus the window asks first.
    let input = window.harness.input_mut();
    input.viewports.entry(ViewportId::ROOT).or_default().events.push(ViewportEvent::Close);
    window.wait("End the emulator");
}

#[test]
fn a_tape_goes_into_the_drive() {
    let mut window = Window::with_machine();
    window.emulator.print("*IEF233A M 480,BACKUP,,BACKUP,DUMP");
    window.wait("Drive 480: the system asks for tape BACKUP");
    window.type_text("Tape file", "tapes/backup.het");
    window.click("Put in drive");
    window.wait("tapes/backup.het");
    assert_eq!(window.emulator.take("command", "line"), ["devinit 480 tapes/backup.het"]);
}

#[test]
fn a_reply_goes_to_the_system() {
    let mut window = Window::with_machine();
    window.click("Messages");
    window.emulator.print("IEA101A SPECIFY SYSTEM PARAMETERS FOR RELEASE 03.8 .VS2");
    window.wait("MVS asks for the system parameters");
    window.type_text("Command", "clpa");
    window.click("Send reply");
    assert_eq!(window.emulator.take("type", "text"), ["r 0,clpa"]);
    window.wait("r 0,clpa");
}

#[test]
fn the_filter_and_the_search_work() {
    let mut window = Window::with_machine();
    window.type_text("Filter by number, type or file", "3350");
    window.wait("2 devices");
    window.click("Messages");
    window.emulator.print("$HASP493 JES2 COLD START IS IN PROGRESS");
    window.emulator.print("IKT005I TCAS IS INITIALIZED");
    window.wait("IKT005I");
    window.type_text("Find in the messages", "hasp");
    assert!(window.harness.query_by_label_contains("IKT005I").is_none());
    window.wait("$HASP493");
}

#[test]
fn the_window_loads_a_system() {
    let mut window = Window::with_machine();
    window.click("Load");
    window.click("Disk 148");
    window.click("Clear main storage first");
    window.click("Load from disk 148");
    assert_eq!(window.emulator.take("command", "line"), ["ipl 148 clear"]);
}

#[test]
fn a_halted_cpu_shows_its_code_and_its_registers() {
    let mut window = Window::with_machine();
    window.emulator.set_psw("000A000000000AAA");
    window.wait("CPU 00 halted");
    window.click("Processors");
    window.wait("wait code AAA");
    window.wait("0001110C");
}

#[test]
fn the_end_of_the_emulator_needs_an_answer() {
    let mut window = Window::with_machine();
    window.click("Shut down");
    window.click("Cancel");
    assert!(window.emulator.take("command", "line").is_empty());
    window.click("Shut down");
    window.click("End the emulator");
    assert_eq!(window.emulator.take("command", "line"), ["quit"]);
}

#[test]
fn the_window_connects_again() {
    let mut window = Window::new(|app, _| {
        app.open("MVS", Ended(Some(Signal::Closed("the connection ended".into()))), None);
    });
    window.wait("14 devices");
}

#[test]
fn a_terminal_shows_the_host_and_sends_the_keys() {
    let mut window = Window::with_machine();
    window.click("Terminal 0C1");
    window.click("Open the terminal");

    // The host asks for the type of the terminal, and then it starts the 3270 mode.
    let host = Rc::clone(&window.port);
    let send = |data: &[u8]| {
        host.borrow_mut().to_client.push_back(Signal::Message(data.to_vec()));
    };
    send(b"\xff\xfd\x18\xff\xfa\x18\x01\xff\xf0");
    window.draw();
    let answer = std::mem::take(&mut host.borrow_mut().from_client);
    let answer = String::from_utf8_lossy(&answer).into_owned();
    assert!(answer.contains("IBM-3279-2-E@0C1"), "{answer:?}");

    // Erase the screen, write LOGON in EBCDIC, and start an input field with the cursor.
    send(b"\xff\xfd\x19\xff\xfb\x19\xff\xfd\x00\xff\xfb\x00");
    send(b"\xf5\xc3\x11\x40\x40\x1d\x60\xd3\xd6\xc7\xd6\xd5\x1d\x40\x13\xff\xef");
    window.draw();
    let mut screens = window.harness.query_all_by_label("Terminal 0C1");
    assert!(screens.any(|node| node.value().is_some_and(|text| text.contains(" LOGON"))));
    drop(screens);

    host.borrow_mut().from_client.clear();
    window.harness.event(egui::Event::Text("ab".into()));
    window.harness.key_press(egui::Key::Enter);
    window.draw();
    // The key Enter, the address of the cursor, the address of the field and its characters.
    let record = host.borrow().from_client.clone();
    assert_eq!(record, b"\x7d\x40\xc9\x11\x40\xc7\x81\x82\xff\xef", "{record:x?}");

    window.click("Disconnect");
    window.wait("14 devices");
}

/// A host that cannot connect again.
struct Simple(Abilities);

impl Host for Simple {
    fn abilities(&self) -> Abilities {
        self.0
    }
}

#[test]
fn a_browser_cannot_close_its_machine() {
    let is_closable = |abilities| {
        let mut window = Window::with_host(Simple(abilities), |app| {
            app.open("MVS", Ended(Some(Signal::Closed("the connection ended".into()))), None);
        });
        window.run_steps(4);
        assert!(window.query_by_label("Home").is_some());
        window.query_by_label("Close").is_some()
    };
    assert!(is_closable(Abilities { connect: true, ..Abilities::default() }));
    assert!(!is_closable(Abilities::default()));
}

#[test]
fn a_new_machine_gets_its_disk() {
    let mut window = Window::new(|_, _| {});
    window.draw();
    window.click("Make a new machine");
    window.type_text("Name", "test");
    window.click("Make machine");
    window.wait("Add a device");
    let path = "/new/test/machine.toml";
    assert_eq!(*window.started.borrow(), [format!("make {path}"), path.to_owned()]);

    // The machine has a disk 190 already.
    window.wait("attach 191 3350 disk-191.cckd");
    window.type_text("Volume name (optional)", "work01");
    window.click("Add disk");
    window.wait("disk-191.cckd");
    let disk = window.emulator.requests("create_disk");
    assert_eq!((&disk[0]["type"], &disk[0]["volume"]), (&"3350".into(), &"WORK01".into()));
    window.wait("6 devices");
    assert_eq!(window.emulator.requests("save")[0]["file"], path);
    assert_eq!(window.emulator.take("command", "line"), ["attach 191 3350 disk-191.cckd"]);
}

#[test]
fn a_device_goes_away_after_a_question() {
    let mut window = Window::with_machine();
    window.click("Disk 160");
    window.click("Remove device");
    window.click("Cancel");
    window.click("Remove device");
    window.click("Remove the device");
    window.wait("13 devices");
    assert_eq!(window.emulator.take("command", "line"), ["detach 160"]);
    // The window does not know the configuration file of an emulator that it did not start.
    assert!(window.emulator.requests("save").is_empty());
}

#[test]
fn the_output_of_a_printer_grows() {
    let mut window = Window::with_machine();
    window.emulator.write("FIRST LINE\n");
    window.click("Printer 00E");
    window.click("Show the output");
    window.wait("FIRST LINE");
    window.emulator.write("\u{c}SECOND LINE\n");
    window.wait("SECOND LINE");
    window.type_text("Find in the output", "second");
    assert!(window.harness.query_by_label("FIRST LINE").is_none());
    window.click("Close");
    window.wait("14 devices");
}

#[test]
fn the_configuration_changes() {
    let mut window = Window::with_machine();
    window.click("Configuration");
    window.wait("new thing");
    window.type_text("CPU type", "3");
    // The pane is visible now. The field must keep the keyboard.
    window.harness.event(egui::Event::Text("033".into()));
    window.draw();
    window.type_text("Address", "127.0.0.1");
    window.click("Change the machine");
    window.draw();
    let lines = window.emulator.take("command", "line");
    assert_eq!(lines, ["cpumodel 3033", "cnslport 127.0.0.1:3270"]);

    // The emulator of the test keeps the old values.
    window.type_text("CPUs", "4");
    window.wait("This change needs stopped CPUs");
    window.click("Stop CPUs");
    assert_eq!(window.emulator.take("command", "line"), ["stopall"]);
}
