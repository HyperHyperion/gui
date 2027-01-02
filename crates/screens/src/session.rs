// SPDX-License-Identifier: AGPL-3.0-only
//! The window of one machine: the header, the tabs, and the page of the open tab.

use crate::device_tab::DeviceTab;
use crate::home::Home;
use crate::host::{Abilities, Host};
use crate::icon;
use crate::messages::Messages;
use crate::pages::Place;
use crate::parts::{self, Look};
use crate::printer::Printer;
use crate::terminal::Terminal;
use crate::theme::{Font, Theme};
use egui::{
    Align, Color32, Context, Frame, Key, Layout, Margin, Modifiers, Panel, RichText, Ui,
    ViewportCommand, vec2,
};
use gui_model::{CpuState, Machine, Prompt};
use gui_protocol::Client;
use std::time::Duration;
use web_time::Instant;

/// The things that a page can use.
pub struct Scope<'a> {
    /// The name of the machine.
    pub name: &'a str,
    /// The machine.
    pub machine: &'a mut Machine,
    /// The computer or the browser.
    pub host: &'a mut dyn Host,
    /// The path of the configuration file, if this window started the emulator.
    pub configuration: Option<&'a str>,
    /// The names of the tabs that belong to devices.
    pub tabs: &'a [String],
    /// The page that opens next.
    pub next: Option<Destination>,
}

/// A place in the window of a machine.
pub enum Destination {
    /// A page of the tab "Home".
    Home(Place),
    /// The tab with the messages.
    Messages,
    /// A terminal that is connected to the device with this number.
    Terminal(String),
    /// The output of the device with this name and this address.
    Printer { name: String, address: String },
}

/// The tabs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Home,
    Messages,
    /// The tab of a device with this index.
    Device(usize),
}

/// The one who started the emulator.
#[derive(Clone, PartialEq, Eq)]
pub enum Owner {
    /// This window, with this configuration file. The emulator ends with the window.
    Window(String),
    /// The user. The emulator continues after the window closes.
    User,
}

/// The time between two connections to an emulator that ended.
const RETRY: Duration = Duration::from_secs(3);

/// The window of one machine.
pub struct Session {
    owner: Owner,
    /// The new connection after the old one ended, and the time when the window made it.
    again: Option<(Option<Machine>, Instant)>,
    /// True if the window closes after the emulator ended.
    must_close: bool,
    name: String,
    machine: Machine,
    tab: Tab,
    home: Home,
    messages: Messages,
    /// The tabs that belong to devices.
    devices: Vec<Box<dyn DeviceTab>>,
    /// True while the window asks if the emulator must end.
    is_ending: bool,
}

impl Session {
    /// Makes the window of a machine.
    ///
    /// - `name`: the name of the machine.
    /// - `machine`: the machine.
    /// - `owner`: the one who started the emulator.
    pub fn new(name: String, machine: Machine, owner: Owner) -> Self {
        let (home, messages) = (Home::default(), Messages::default());
        Self {
            owner,
            again: None,
            must_close: false,
            name,
            machine,
            tab: Tab::Home,
            home,
            messages,
            devices: Vec::new(),
            is_ending: false,
        }
    }

    /// Shows the page that adds a device. A new machine needs its disks first.
    pub fn add_device(&mut self) {
        self.open(Place::AddDevice);
    }

    /// Shows the window. The result is false after the user closed it.
    ///
    /// - `ui`: the window.
    /// - `host`: the computer or the browser.
    pub fn show(&mut self, ui: &mut Ui, host: &mut dyn Host) -> bool {
        let wait = self.machine.update(Instant::now());
        ui.ctx().request_repaint_after(wait);
        if self.machine.closed.is_some() {
            self.connect_again(ui.ctx(), host);
        }
        self.check_close(ui.ctx());
        self.devices.iter_mut().for_each(|tab| tab.update());
        self.change_tab(ui);
        let is_open = self.show_header(ui, host.abilities());
        let open = match self.tab {
            Tab::Device(index) => self.devices.get(index),
            _ => None,
        };
        self.machine.watch_printer(open.and_then(|tab| tab.printer()));
        let tabs: Vec<_> = self.devices.iter().map(|tab| tab.name()).collect();
        let configuration = match &self.owner {
            Owner::Window(configuration) => Some(configuration.as_str()),
            Owner::User => None,
        };
        let mut scope = Scope {
            name: &self.name,
            machine: &mut self.machine,
            host,
            configuration,
            tabs: &tabs,
            next: None,
        };
        match self.tab {
            Tab::Home => self.home.show(ui, &mut scope),
            Tab::Messages => self.messages.show(ui, &mut scope),
            Tab::Device(index) => {
                if !self.devices[index].show(ui, scope.machine) {
                    self.devices.remove(index);
                    self.tab = Tab::Home;
                }
            }
        }
        match scope.next {
            Some(Destination::Home(place)) => self.open(place),
            Some(Destination::Messages) => self.tab = Tab::Messages,
            Some(Destination::Terminal(device)) => {
                let port = self.machine.terminal_port();
                self.open_tab(&format!("Terminal {device}"), |_| {
                    let connection = host.open_terminal(ui.ctx(), port)?;
                    Some(Box::new(Terminal::new(&device, connection)))
                });
            }
            Some(Destination::Printer { name, address }) => {
                self.open_tab(&name, |name| Some(Box::new(Printer::new(name, address))));
            }
            None => {}
        }
        if self.is_ending {
            self.ask_to_end(ui);
        }
        is_open
    }

    /// Connects again at intervals, if the host can do this. The window shows the old messages until
    /// the emulator answers.
    ///
    /// - `ctx`: the context of the window.
    /// - `host`: the computer or the browser.
    fn connect_again(&mut self, ctx: &Context, host: &mut dyn Host) {
        let now = Instant::now();
        if let Some((machine, time)) = &mut self.again {
            if let Some(new) = machine {
                new.update(now);
                if !new.cpus.is_empty() {
                    self.machine =
                        self.again.take().and_then(|again| again.0).expect("it is there");
                    return;
                }
            }
            if now.duration_since(*time) < RETRY {
                ctx.request_repaint_after(RETRY);
                return;
            }
        }
        if let Some(connection) = host.connect_again(ctx) {
            let machine =
                connection.ok().map(|transport| Machine::new(Client::new(transport), None));
            self.again = Some((machine, now));
            ctx.request_repaint_after(RETRY);
        }
    }

    /// Asks the user first, if the window closes while its own emulator operates.
    ///
    /// - `ctx`: the context of the window.
    fn check_close(&mut self, ctx: &Context) {
        let is_open = self.machine.closed.is_none();
        if is_open
            && matches!(self.owner, Owner::Window(_))
            && ctx.input(|input| input.viewport().close_requested())
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.is_ending = true;
            self.must_close = true;
        } else if !is_open && self.must_close {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    /// Opens a page of the tab "Home".
    ///
    /// - `place`: the page.
    fn open(&mut self, place: Place) {
        self.tab = Tab::Home;
        self.home.open(place);
    }

    /// Opens the tab of a device. If it is not there, this function makes it.
    ///
    /// - `name`: the name of the tab.
    /// - `make`: makes the tab with this name. It can be impossible.
    fn open_tab(&mut self, name: &str, make: impl FnOnce(String) -> Option<Box<dyn DeviceTab>>) {
        let index = self.devices.iter().position(|tab| tab.name() == name).or_else(|| {
            self.devices.push(make(name.to_owned())?);
            Some(self.devices.len() - 1)
        });
        if let Some(index) = index {
            self.tab = Tab::Device(index);
        }
    }

    /// Returns all tabs and their names.
    fn tabs(&self) -> Vec<(Tab, String)> {
        let devices = self.devices.iter().enumerate();
        let devices = devices.map(|(index, tab)| (Tab::Device(index), tab.name()));
        [(Tab::Home, "Home".into()), (Tab::Messages, "Messages".into())]
            .into_iter()
            .chain(devices)
            .collect()
    }

    /// Opens the next tab after the keys Ctrl and Tab. A terminal uses the key Tab itself, and
    /// without this function, the keyboard cannot leave it.
    ///
    /// - `ui`: the window.
    fn change_tab(&mut self, ui: &Ui) {
        let (back, forward) = (Modifiers::CTRL | Modifiers::SHIFT, Modifiers::CTRL);
        let step = ui.input_mut(|input| match () {
            () if input.consume_key(back, Key::Tab) => -1,
            () if input.consume_key(forward, Key::Tab) => 1,
            () => 0,
        });
        let tabs = self.tabs();
        let index = tabs.iter().position(|(tab, _)| *tab == self.tab).unwrap_or(0) as isize;
        self.tab = tabs[(index + step).rem_euclid(tabs.len() as isize) as usize].0;
    }

    /// Shows the name, the state, the buttons and the tabs. The result is false if the user
    /// closes the window of a machine that ended.
    ///
    /// - `ui`: the window.
    /// - `abilities`: the things that the host can do.
    fn show_header(&mut self, ui: &mut Ui, abilities: Abilities) -> bool {
        let theme = Theme::of(ui);
        let is_bad = self.machine.halted_cpu().is_some() && self.machine.closed.is_none();
        let (ground, ink, quiet) = match is_bad {
            true => (Theme::DANGER, Color32::WHITE, Color32::WHITE),
            false => (theme.surface, theme.text, theme.muted),
        };
        let frame = Frame::new().fill(ground).inner_margin(Margin {
            left: 24,
            right: 24,
            top: 12,
            bottom: 0,
        });
        let mut is_open = true;
        Panel::top("header").frame(frame).show_separator_line(false).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.set_height(36.0);
                icon::logo(ui, 26.0, is_bad || ui.visuals().dark_mode);
                ui.label(RichText::new(&self.name).font(Font::Heading.size(17.0)).color(ink));
                let status = RichText::new(status(&self.machine)).color(ink);
                ui.label(if is_bad { status.font(Font::Bold.size(15.0)) } else { status });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if self.machine.closed.is_some() {
                        // A browser has only one machine. Without it, the first screen is empty.
                        if abilities.start_emulator || abilities.connect {
                            is_open = !parts::button(ui, "Close", Look::On(ink)).clicked();
                        }
                        return;
                    }
                    if parts::button(ui, "Shut down", Look::On(ink)).clicked() {
                        self.is_ending = true;
                    }
                    if parts::button(ui, "Load", Look::On(ink)).clicked() {
                        self.open(Place::Load);
                    }
                });
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 0.0);
                for (tab, name) in self.tabs() {
                    if parts::tab(ui, &name, self.tab == tab, quiet).clicked() {
                        self.tab = tab;
                    }
                }
            });
        });
        is_open
    }

    /// Asks if the emulator must end.
    ///
    /// - `ui`: the window.
    fn ask_to_end(&mut self, ui: &Ui) {
        let (look, text) = match self.machine.is_running() {
            true => (
                Look::Danger,
                "First, shut down the operating system with its own commands. If you end the emulator now, programs can lose data.",
            ),
            false => (
                Look::Main,
                "The emulator writes the data of all devices to the files, and then it ends.",
            ),
        };
        let answer = parts::ask(ui, "Shut down the machine", "End the emulator", look, |ui| {
            ui.label(text);
        });
        if answer == Some(true) {
            self.machine.command("quit");
        }
        self.is_ending = answer.is_none();
        self.must_close &= answer != Some(false);
    }
}

/// Returns the most important thing about a machine in some words.
///
/// - `machine`: the machine.
fn status(machine: &Machine) -> String {
    if machine.closed.is_some() {
        return "The emulator ended".into();
    }
    if let Some(cpu) = machine.halted_cpu() {
        return format!("CPU {:02X} halted", cpu.number);
    }
    match machine.prompts.open().last() {
        Some(Prompt::Tape { .. }) => return "Waits for a tape".into(),
        Some(_) => return "Waits for your reply".into(),
        None => {}
    }
    let has = |state| machine.cpus.iter().any(|cpu| cpu.state == state);
    if has(CpuState::Running) || machine.mips() >= 0.5 {
        format!("Running at {:.0} MIPS", machine.mips())
    } else if has(CpuState::Waiting) {
        "Waits for work".into()
    } else if machine.cpus.is_empty() {
        "Connects to the emulator".into()
    } else {
        "Stopped".into()
    }
}
