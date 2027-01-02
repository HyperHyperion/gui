// SPDX-License-Identifier: AGPL-3.0-only
//! The tab with a 3270 terminal. The library of OpenPCOMM does the protocol.

mod keys;
mod view;

use crate::device_tab::DeviceTab;
use crate::parts::{self, Look};
use crate::theme::Theme;
use egui::{Align, RichText, Stroke, ViewportCommand, WidgetInfo, vec2};
use egui::{CentralPanel, EventFilter, Frame, Layout, Margin, Panel, Role, Sense, Ui};
use gui_model::Machine;
use gui_protocol::{Signal, Transport};
use keys::Input;
use openpcomm_core::keyboard::{Inhibit, Key, OperatorInfo};
use openpcomm_core::screen::Block;
use openpcomm_core::session::PasteFlow;
use openpcomm_core::session3270::{Options3270, Session3270};
use openpcomm_core::time::Instant;
use view::{GROUND, Grid, TEXT};

/// The keys below the screen, for a keyboard without them and for a mouse.
const KEYS: [(&str, Key); 8] = [
    ("Enter", Key::Enter),
    ("Clear", Key::Clear),
    ("Attn", Key::Attention),
    ("Reset", Key::Reset),
    ("PA1", Key::Pa(1)),
    ("PA2", Key::Pa(2)),
    ("PA3", Key::Pa(3)),
    ("Erase field", Key::EraseEndOfField),
];

/// A 3270 terminal that is connected to a device of the machine.
pub struct Terminal {
    /// The number of the device, such as `0C0`.
    device: String,
    connection: Box<dyn Transport<Vec<u8>>>,
    session: Session3270,
    /// The reason after the connection ended.
    closed: Option<String>,
    /// The two corners of the selected cells: each a row and a column.
    selection: Option<((usize, usize), (usize, usize))>,
    /// True until the screen gets the keys for the first time.
    wants_focus: bool,
}

impl Terminal {
    /// Connects a terminal to a device.
    ///
    /// - `device`: the number of the device, such as `0C0`.
    /// - `connection`: the connection to the terminal port.
    pub fn new(device: &str, connection: Box<dyn Transport<Vec<u8>>>) -> Self {
        let options = Options3270 { lu_names: vec![device.to_owned()], ..Options3270::default() };
        let mut session = Session3270::new_3270(options);
        session.connected(Instant::now());
        let device = device.to_owned();
        Self { device, connection, session, closed: None, selection: None, wants_focus: true }
    }

    /// Sends the output of the session.
    fn send(&mut self) {
        let output = self.session.take_output();
        if !output.is_empty() {
            self.connection.send(output);
        }
    }

    /// Shows the state of the connection and the tools. The result is false if the user closes the
    /// terminal.
    ///
    /// - `ui`: the tab.
    fn show_tools(&mut self, ui: &mut Ui) -> bool {
        let theme = Theme::of(ui);
        let frame = Frame::new().fill(theme.background).inner_margin(Margin::symmetric(24, 12));
        let mut is_open = true;
        Panel::top("tools").frame(frame).show_separator_line(false).show(ui, |ui| {
            ui.horizontal(|ui| {
                // The label is in the center from the start, and not only after the buttons.
                ui.set_height(36.0);
                ui.label(match &self.closed {
                    None => RichText::new(format!("Device {}", self.device)),
                    Some(reason) if reason.is_empty() => {
                        RichText::new("The connection ended").color(theme.error)
                    }
                    Some(reason) => {
                        RichText::new(format!("The connection ended: {reason}")).color(theme.error)
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let text = if self.closed.is_some() { "Close" } else { "Disconnect" };
                    is_open = !parts::button(ui, text, Look::Normal).clicked();
                    // A browser gives the clipboard only to Ctrl+V.
                    let can_paste = cfg!(not(target_arch = "wasm32"));
                    if can_paste && parts::button(ui, "Paste", Look::Normal).clicked() {
                        ui.ctx().send_viewport_cmd(ViewportCommand::RequestPaste);
                        self.wants_focus = true;
                    }
                    if parts::button(ui, "Copy", Look::Normal).clicked() {
                        self.copy(ui);
                        self.wants_focus = true;
                    }
                });
            });
        });
        is_open
    }

    /// Shows the buttons for the keys of the terminal.
    ///
    /// - `ui`: the tab.
    fn show_keys(&mut self, ui: &mut Ui) {
        let frame = Frame::new().fill(Theme::of(ui).background).inner_margin(Margin {
            left: 24,
            right: 24,
            top: 12,
            bottom: 14,
        });
        let mut pressed = None;
        Panel::bottom("keys").frame(frame).show_separator_line(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            let functions: Vec<_> =
                (1..=12).map(|number| (format!("PF{number}"), Key::Pf(number))).collect();
            let others: Vec<_> =
                KEYS.iter().map(|(name, key)| ((*name).to_owned(), *key)).collect();
            for row in [functions, others] {
                ui.columns(row.len(), |columns| {
                    for (ui, (name, key)) in columns.iter_mut().zip(&row) {
                        let button = ui.vertical_centered_justified(|ui| {
                            ui.spacing_mut().button_padding.x = 2.0;
                            parts::button(ui, name, Look::Normal)
                        });
                        if button.inner.clicked() {
                            pressed = Some(*key);
                        }
                    }
                });
            }
        });
        if let Some(key) = pressed {
            self.do_input(ui, Input::Key(key));
            self.wants_focus = true;
        }
    }

    /// Shows the operator information: the state of the keyboard and the position of the cursor.
    ///
    /// - `ui`: the tab.
    fn show_status(&self, ui: &mut Ui) {
        let info = self.session.info();
        let quiet = TEXT.gamma_multiply(0.75);
        let frame = Frame::new().fill(GROUND).inner_margin(Margin::symmetric(24, 8));
        Panel::bottom("status").frame(frame).show_separator_line(false).show(ui, |ui| {
            let top = ui.max_rect().top() - 8.0;
            ui.painter().hline(
                ui.max_rect().x_range().expand(24.0),
                top,
                Stroke::new(1.0, quiet.gamma_multiply(0.4)),
            );
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 40.0;
                let color = if info.inhibit == Inhibit::None { quiet } else { TEXT };
                ui.label(RichText::new(status(&info)).monospace().color(color));
                if info.insert {
                    ui.label(RichText::new("Insert").monospace().color(quiet));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let position = format!("Row {}, column {}", info.row, info.column);
                    ui.label(RichText::new(position).monospace().color(quiet));
                });
            });
        });
    }

    /// Shows the 3270 screen, and gives it the keys and the mouse.
    ///
    /// - `ui`: the area of the screen.
    fn show_screen(&mut self, ui: &mut Ui) {
        let (area, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let name = self.name();
        let text = self.session.screen().text();
        // A screen reader gets the text as the value of a text field.
        response.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::MultilineTextInput, true, &name);
            info.current_text_value = Some(text.clone());
            info
        });
        if std::mem::take(&mut self.wants_focus) || response.clicked() || response.drag_started() {
            response.request_focus();
        }
        let grid = Grid::new(ui, area, self.session.screen());
        self.use_mouse(&response, grid);
        if response.has_focus() {
            // These keys are for the host, and not for the movement between the parts of the window.
            let filter = EventFilter {
                tab: true,
                horizontal_arrows: true,
                vertical_arrows: true,
                escape: true,
            };
            ui.memory_mut(|memory| memory.set_focus_lock_filter(response.id, filter));
            let events = ui.input(|input| input.filtered_events(&filter));
            for input in keys::inputs(&events) {
                self.do_input(ui, input);
            }
        }
        let has_focus = response.has_focus();
        grid.paint(ui.painter(), self.session.screen(), self.selected(), has_focus);
    }

    /// Moves the cursor with a click, and selects cells with a drag.
    ///
    /// - `response`: the response of the screen.
    /// - `grid`: the position of the cells.
    fn use_mouse(&mut self, response: &egui::Response, grid: Grid) {
        let Some(position) = response.interact_pointer_pos() else { return };
        let cell = grid.cell_at(position);
        if response.clicked() {
            self.selection = None;
            self.session.point(cell.0 * self.session.screen().columns() + cell.1);
        } else if response.drag_started() {
            self.selection = Some((cell, cell));
        } else if response.dragged()
            && let Some((_, end)) = &mut self.selection
        {
            *end = cell;
        }
    }

    /// Returns the selected cells that are on the screen.
    fn selected(&self) -> Option<Block> {
        let screen = self.session.screen();
        let limit = |cell: (usize, usize)| {
            (cell.0.min(screen.rows() - 1), cell.1.min(screen.columns() - 1))
        };
        self.selection.map(|(start, end)| Block::between(limit(start), limit(end)))
    }

    /// Does one thing of the user.
    ///
    /// - `ui`: the tab.
    /// - `input`: the thing.
    fn do_input(&mut self, ui: &Ui, input: Input) {
        match input {
            Input::Copy => return self.copy(ui),
            Input::Key(key) => self.session.key(key),
            Input::Text(text) => {
                text.chars().for_each(|character| self.session.type_character(character))
            }
            Input::Paste(text) => {
                self.session.paste(&text, PasteFlow::default(), None);
            }
        }
        self.selection = None;
    }

    /// Copies the selected cells, or the complete screen if there is no selection.
    ///
    /// - `ui`: the tab.
    fn copy(&self, ui: &Ui) {
        let screen = self.session.screen();
        let text = self.selected().map_or_else(|| screen.text(), |block| screen.block_text(&block));
        ui.ctx().copy_text(text.replace("\r\n", "\n"));
    }
}

impl DeviceTab for Terminal {
    fn name(&self) -> String {
        format!("Terminal {}", self.device)
    }

    /// Reads the data from the host and sends the answers.
    fn update(&mut self) {
        while let Some(signal) = self.connection.receive() {
            match signal {
                Signal::Message(data) => self.session.receive(&data, Instant::now()),
                Signal::Closed(reason) => {
                    self.session.disconnected();
                    self.closed = Some(reason);
                }
            }
            self.send();
        }
    }

    fn show(&mut self, ui: &mut Ui, _machine: &Machine) -> bool {
        if self.session.take_alarm() {
            ui.ctx().send_viewport_cmd(ViewportCommand::RequestUserAttention(
                egui::UserAttentionType::Informational,
            ));
        }
        let is_open = self.show_tools(ui);
        self.show_keys(ui);
        self.show_status(ui);
        CentralPanel::default()
            .frame(Frame::new().fill(GROUND).inner_margin(8))
            .show(ui, |ui| self.show_screen(ui));
        self.send();
        is_open
    }
}

/// Returns the state of the keyboard, and the next step of the user.
///
/// - `info`: the information of the session.
fn status(info: &OperatorInfo) -> &'static str {
    match info.inhibit {
        Inhibit::None => "Ready",
        Inhibit::NotConnected => "Not connected",
        Inhibit::Wait => "The system works",
        Inhibit::System => "The system locked the keyboard. Press Reset.",
        Inhibit::ProtectedField => "You cannot type here. Press Reset.",
        Inhibit::NumericOnly => "This field accepts only numbers. Press Reset.",
        Inhibit::FieldFull => "The field is full. Press Reset.",
        Inhibit::WrongSet => "The field does not accept this character. Press Reset.",
        Inhibit::NotSupported => "This key has no function here. Press Reset.",
        Inhibit::OperatorError => "The screen shows an error. Press Reset.",
    }
}
