// SPDX-License-Identifier: AGPL-3.0-only
//! The tab "Home": the tree of the machine and the selected page.

use crate::icon::Icon;
use crate::pages::{Group, Page, Place};
use crate::parts;
use crate::session::{Destination, Scope};
use crate::theme::{Font, Theme};
use egui::{FontId, Frame, Margin, Panel, RichText, ScrollArea, Ui, vec2};

/// The tab "Home".
pub struct Home {
    place: Place,
    page: Box<dyn Page>,
}

impl Default for Home {
    fn default() -> Self {
        Self { place: Place::Devices(Group::All), page: Place::Devices(Group::All).page() }
    }
}

impl Home {
    /// Opens a page.
    ///
    /// - `place`: the page.
    pub fn open(&mut self, place: Place) {
        self.place = place;
        self.page = place.page();
    }

    /// Shows the tree and the page.
    ///
    /// - `ui`: the part of the window below the header.
    /// - `scope`: the machine and the host.
    pub fn show(&mut self, ui: &mut Ui, scope: &mut Scope) {
        scope.machine.watch_registers(self.page.registers());
        self.show_tree(ui, scope);
        let place = self.place;
        let path = |ui: &mut Ui, scope: &mut Scope| show_path(ui, scope, place);
        self.page.show(ui, scope, &path);
    }

    /// Shows the tree at the left.
    ///
    /// - `ui`: the part of the window below the header.
    /// - `scope`: the machine and the host.
    fn show_tree(&self, ui: &mut Ui, scope: &mut Scope) {
        let frame =
            Frame::new().fill(Theme::of(ui).background).inner_margin(Margin::symmetric(10, 14));
        let selected = self.place.tree_item();
        Panel::left("tree").exact_size(264.0).resizable(false).frame(frame).show(ui, |ui| {
            ScrollArea::vertical().show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                let mut item = |ui: &mut Ui, icon, place: Place, depth, count| {
                    let name = place.name(scope.name);
                    if show_item(ui, icon, &name, depth, count, place == selected) {
                        scope.next = Some(Destination::Home(place));
                    }
                };
                item(ui, Icon::Machine, Place::Machine, 0, None);
                item(ui, Icon::Cpu, Place::Processors, 1, Some(scope.machine.cpus.len()));
                for group in Group::ALL {
                    let count = scope.machine.devices_of(group.kinds()).count();
                    if count > 0 || group == Group::All {
                        let depth = if group == Group::All { 1 } else { 2 };
                        item(ui, group.icon(), Place::Devices(group), depth, Some(count));
                    }
                }
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);
                item(ui, Icon::Settings, Place::Configuration, 0, None);
            });
        });
    }
}

/// Shows an item of the tree. The result is true after a click.
///
/// - `ui`: the tree.
/// - `icon`: the icon.
/// - `name`: the name.
/// - `depth`: the level. The machine has the level 0.
/// - `count`: a number at the right.
/// - `is_selected`: true if the page of the item is open.
fn show_item(
    ui: &mut Ui,
    icon: Icon,
    name: &str,
    depth: u8,
    count: Option<usize>,
    is_selected: bool,
) -> bool {
    let theme = Theme::of(ui);
    let (ink, quiet, font) = match is_selected {
        true => (theme.background, theme.background, Font::Bold.size(15.0)),
        false => (theme.text, theme.muted, FontId::proportional(15.0)),
    };
    let size = vec2(ui.available_width(), 32.0);
    parts::clickable(ui, size, egui::Role::TreeItem, is_selected, name, |ui, rect, response| {
        let painter = ui.painter().with_clip_rect(rect);
        if is_selected {
            painter.rect_filled(rect, 4.0, theme.text);
        } else if response.hovered() {
            painter.rect_filled(rect, 4.0, theme.surface);
        }
        let left = rect.left_center() + vec2(10.0 + f32::from(depth) * 20.0, 0.0);
        let square = egui::Rect::from_center_size(left + vec2(9.5, 0.0), vec2(19.0, 19.0));
        icon.paint(&painter, square, ink);
        painter.text(left + vec2(29.0, 0.0), egui::Align2::LEFT_CENTER, name, font, ink);
        if let Some(count) = count {
            let right = rect.right_center() - vec2(10.0, 0.0);
            painter.text(
                right,
                egui::Align2::RIGHT_CENTER,
                count,
                FontId::proportional(14.0),
                quiet,
            );
        }
    })
    .clicked()
}

/// Shows the path to a page. Each part except the last one is a link.
///
/// - `ui`: the page.
/// - `scope`: the machine and the host.
/// - `place`: the page.
fn show_path(ui: &mut Ui, scope: &mut Scope, place: Place) {
    let mut places = vec![place];
    while let Some(parent) = places[0].parent() {
        places.insert(0, parent);
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for parent in &places[..places.len() - 1] {
            if ui.link(RichText::new(parent.name(scope.name)).size(14.0)).clicked() {
                scope.next = Some(Destination::Home(*parent));
            }
            ui.label(RichText::new("/").size(14.0).color(Theme::of(ui).muted));
        }
        ui.label(parts::bold(place.name(scope.name), 14.0));
    });
}
