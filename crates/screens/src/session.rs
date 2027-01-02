// SPDX-License-Identifier: AGPL-3.0-only
//! The window of one machine: the header, the tabs, and the page of the open tab.

use crate::home::Home;
use crate::host::{Abilities, Host};
use crate::icon;
use crate::messages::Messages;
use crate::pages::Place;
use crate::parts::{self, Look};
use crate::theme::{Font, Theme};
use egui::{
    Align, Color32, Context, Frame, Layout, Margin, Modal, Panel, RichText, Ui, ViewportCommand,
    vec2,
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
    /// The page that opens next.
    pub next: Option<Destination>,
}

/// A place in the window of a machine.
pub enum Destination {
    /// A page of the tab "Home".
    Home(Place),
    /// The tab with the messages.
    Messages,
}

/// The tabs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Home,
    Messages,
}

/// The one who started the emulator.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    /// This window. The emulator ends with the window.
    Window,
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
            is_ending: false,
        }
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
        let is_open = self.show_header(ui, host.abilities());
        let mut scope = Scope { name: &self.name, machine: &mut self.machine, host, next: None };
        match self.tab {
            Tab::Home => self.home.show(ui, &mut scope),
            Tab::Messages => self.messages.show(ui, &mut scope),
        }
        match scope.next {
            Some(Destination::Home(place)) => self.open(place),
            Some(Destination::Messages) => self.tab = Tab::Messages,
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
            && self.owner == Owner::Window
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
                for (tab, name) in [(Tab::Home, "Home"), (Tab::Messages, "Messages")] {
                    if parts::tab(ui, name, self.tab == tab, quiet).clicked() {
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
        let answer = Modal::new(egui::Id::unique("end")).frame(Frame::popup(ui.style()).inner_margin(24)).show(ui.ctx(), |ui| {
            ui.set_width(440.0);
            ui.label(parts::bold("Shut down the machine", 17.0));
            ui.label(match self.machine.is_running() {
                true => "First, shut down the operating system with its own commands. If you end the emulator now, programs can lose data.",
                false => "The emulator writes the data of all devices to the files, and then it ends.",
            });
            ui.horizontal(|ui| {
                let look = if self.machine.is_running() { Look::Danger } else { Look::Main };
                let is_confirmed = parts::button(ui, "End the emulator", look).clicked();
                if is_confirmed {
                    self.machine.command("quit");
                }
                // The answer of the user, if there is one.
                let is_cancelled = parts::button(ui, "Cancel", Look::Normal).clicked();
                (is_confirmed || is_cancelled).then_some(is_confirmed)
            })
            .inner
        });
        let is_cancelled = answer.should_close() || answer.inner == Some(false);
        self.is_ending = answer.inner.is_none() && !is_cancelled;
        self.must_close &= !is_cancelled;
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
