// SPDX-License-Identifier: AGPL-3.0-only
//! The tab with the output of a printer.

use crate::device_tab::DeviceTab;
use crate::parts::{self, Look};
use crate::theme::Theme;
use egui::{Align, CentralPanel, Frame, Label, Layout, Margin, Panel, RichText, ScrollArea, Ui};
use egui::{Stroke, TextStyle, pos2, vec2};
use gui_model::{Machine, PrintLine, Printout};

/// The number of characters in a line of the paper.
const COLUMNS: f32 = 132.0;
/// The number of lines in a stripe of the paper.
const STRIPE: usize = 3;
/// The distance between the text and the edges of the paper.
const MARGIN: f32 = 40.0;

/// The tab with the output of a printer or of a card punch.
pub struct Printer {
    /// The address of the device.
    address: String,
    name: String,
    search: String,
}

impl Printer {
    /// Makes the tab.
    ///
    /// - `name`: the name of the tab.
    /// - `address`: the address of the device.
    pub fn new(name: String, address: String) -> Self {
        Self { address, name, search: String::new() }
    }

    /// Shows the field for a search, and the name of the file. The result is false if the user
    /// closes the tab.
    ///
    /// - `ui`: the tab.
    /// - `machine`: the machine.
    fn show_tools(&mut self, ui: &mut Ui, machine: &Machine) -> bool {
        let theme = Theme::of(ui);
        let frame = Frame::new().fill(theme.background).inner_margin(Margin::symmetric(24, 12));
        let tools = Panel::top("tools").frame(frame).show_separator_line(false).show(ui, |ui| {
            ui.horizontal(|ui| {
                parts::search(ui, &mut self.search, "Find in the output");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let is_open = !parts::button(ui, "Close", Look::Normal).clicked();
                    let device =
                        machine.devices.iter().find(|device| device.address == self.address);
                    if let Some(device) = device {
                        let file = RichText::new(&device.source).monospace().color(theme.muted);
                        ui.add(Label::new(file).truncate());
                    }
                    is_open
                })
                .inner
            })
            .inner
        });
        tools.inner
    }
}

impl DeviceTab for Printer {
    fn name(&self) -> String {
        self.name.clone()
    }

    fn printer(&self) -> Option<&str> {
        Some(&self.address)
    }

    fn show(&mut self, ui: &mut Ui, machine: &Machine) -> bool {
        let is_open = self.show_tools(ui, machine);
        let frame = Frame::new().fill(Theme::of(ui).border).inner_margin(Margin {
            left: 24,
            right: 0,
            top: 0,
            bottom: 0,
        });
        CentralPanel::default().frame(frame).show(ui, |ui| {
            let printout = machine.printout(&self.address);
            let lines = printout.map_or(Vec::new(), |printout| printout.find(&self.search));
            if lines.is_empty() {
                ui.add_space(20.0);
                ui.label(match self.search.is_empty() {
                    true => "The printer wrote nothing yet.",
                    false => "No line contains this text.",
                });
            } else {
                let is_cut = printout.is_some_and(|printout: &Printout| printout.is_cut);
                show_paper(ui, &lines, is_cut);
            }
        });
        is_open
    }
}

/// Shows the lines on striped paper. It draws only the visible ones.
///
/// - `ui`: the part of the window.
/// - `lines`: the lines.
/// - `is_cut`: true if the file has more lines before the first one.
fn show_paper(ui: &mut Ui, lines: &[&PrintLine], is_cut: bool) {
    let theme = Theme::of(ui);
    let font = TextStyle::Monospace.resolve(ui.style());
    let character = ui.fonts_mut(|fonts| fonts.glyph_width(&font, '0'));
    let width = COLUMNS * character + 2.0 * MARGIN;
    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
    let indent = ((ui.available_width() - width) / 2.0).max(0.0);
    let area = ScrollArea::both().auto_shrink(false).stick_to_bottom(true);
    // The first row tells the user that there are more lines.
    let count = lines.len() + usize::from(is_cut);
    area.show_rows(ui, 20.0, count, |ui, rows| {
        for row in rows {
            let index = row.checked_sub(usize::from(is_cut));
            ui.horizontal(|ui| {
                ui.set_height(20.0);
                ui.add_space(indent);
                let left = ui.cursor().left();
                let paper =
                    egui::Rect::from_min_size(pos2(left, ui.max_rect().top()), vec2(width, 20.0));
                let is_dark = index.is_some_and(|index| (index / STRIPE).is_multiple_of(2));
                let fill = if is_dark { theme.surface } else { theme.background };
                ui.painter().rect_filled(paper, 0.0, fill);
                ui.add_space(MARGIN);
                let Some(index) = index else {
                    let text = "The file has more lines. The window shows only the newest ones.";
                    ui.label(RichText::new(text).color(theme.muted));
                    return;
                };
                let line = lines[index];
                if line.starts_page && index > 0 {
                    let edge = [paper.left_top(), paper.right_top()];
                    let stroke = Stroke::new(1.0, theme.muted);
                    ui.painter().extend(egui::Shape::dashed_line(&edge, stroke, 6.0, 4.0));
                }
                ui.add(Label::new(RichText::new(&line.text).monospace()).extend());
                // All rows have the same width. Thus the position of the text does not change.
                let rest = paper.right() - ui.cursor().left();
                ui.add_space(rest.max(0.0));
            });
        }
    });
}
