// SPDX-License-Identifier: AGPL-3.0-only
//! The parts that the screens share.

use crate::icon::Icon;
use crate::theme::{Font, Theme};
use egui::{
    Align, Button, Color32, CornerRadius, FontId, Frame, Layout, Margin, Panel, Rect, Response,
};
use egui::{ComboBox, Modal};
use egui::{RichText, Role, Sense, Stroke, StrokeKind, TextEdit, Ui, WidgetInfo, pos2, vec2};
use egui_extras::{Column, TableBuilder};

/// The height of buttons and fields.
const HEIGHT: f32 = 36.0;

/// The appearance of a button.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// A usual button.
    Normal,
    /// The task that the screen suggests.
    Main,
    /// A task that can destroy data.
    Danger,
    /// A button on a background with a different color. The value is the color of the text.
    On(Color32),
}

/// Shows a button.
///
/// - `ui`: the part of the window.
/// - `text`: the text.
/// - `look`: the appearance.
pub fn button(ui: &mut Ui, text: &str, look: Look) -> Response {
    let theme = Theme::of(ui);
    let (fill, ink, edge) = match look {
        Look::Normal => (theme.background, theme.text, theme.border),
        Look::Main => (theme.button, theme.button_text, theme.button),
        Look::Danger => (Theme::DANGER, Color32::WHITE, Theme::DANGER),
        Look::On(ink) => (Color32::TRANSPARENT, ink, ink),
    };
    ui.scope(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;
        for (state, light) in [
            (&mut widgets.inactive, 0.0),
            (&mut widgets.hovered, 0.12),
            (&mut widgets.active, 0.24),
        ] {
            state.weak_bg_fill = fill.lerp_to_gamma(ink, light);
            state.bg_stroke = Stroke::new(1.0, edge);
        }
        let text = RichText::new(text).font(Font::Bold.size(14.0)).color(ink);
        ui.add(Button::new(text).min_size(vec2(0.0, HEIGHT)))
    })
    .inner
}

/// Returns the width of some buttons and of the distances before them.
///
/// - `ui`: the part of the window.
/// - `texts`: the texts of the buttons.
pub fn buttons_width(ui: &Ui, texts: &[&str]) -> f32 {
    let spacing = ui.spacing();
    let margins = 2.0 * spacing.button_padding.x + spacing.item_spacing.x;
    let width = |text: &&str| {
        let font = Font::Bold.size(14.0);
        ui.painter().layout_no_wrap((*text).to_owned(), font, Color32::BLACK).size().x + margins
    };
    texts.iter().map(width).sum()
}

/// Shows a field for one line of text.
///
/// - `ui`: the part of the window.
/// - `text`: the text.
/// - `label`: the name for a screen reader. It is also the hint in an empty field.
/// - `width`: the width.
pub fn field(ui: &mut Ui, text: &mut String, label: &str, width: f32) -> Response {
    field_with_hint(ui, text, label, label, width)
}

/// Shows a field for one line of text with a hint.
///
/// - `ui`: the part of the window.
/// - `text`: the text.
/// - `label`: the name for a screen reader.
/// - `hint`: the text in an empty field.
/// - `width`: the width.
pub fn field_with_hint(
    ui: &mut Ui,
    text: &mut String,
    label: &str,
    hint: &str,
    width: f32,
) -> Response {
    edit(ui, text, label, hint, Margin::symmetric(10, 0), width)
}

/// Shows a field for one line of text, with all its properties.
///
/// - `ui`: the part of the window.
/// - `text`: the text.
/// - `label`: the name for a screen reader.
/// - `hint`: the text in an empty field.
/// - `margin`: the distances between the text and the edges.
/// - `width`: the width.
fn edit(
    ui: &mut Ui,
    text: &mut String,
    label: &str,
    hint: &str,
    margin: Margin,
    width: f32,
) -> Response {
    let hint = RichText::new(hint).font(FontId::proportional(14.0)).color(Theme::of(ui).muted);
    let edit = TextEdit::singleline(text)
        .font(FontId::monospace(13.0))
        .hint_text(hint)
        .align(egui::Align2::LEFT_CENTER)
        .margin(margin)
        .min_size(vec2(0.0, HEIGHT))
        .desired_width(width);
    let response = ui.add(edit);
    let value = text.clone();
    response.widget_info(|| {
        let mut info = WidgetInfo::labeled(Role::TextInput, true, label);
        info.current_text_value = Some(value.clone());
        info
    });
    response
}

/// Returns true if the user pressed the Enter key in a field.
///
/// - `ui`: the part of the window.
/// - `field`: the response of the field.
pub fn is_entered(ui: &Ui, field: &Response) -> bool {
    field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter))
}

/// Shows a field with a name above it.
///
/// - `ui`: the part of the window.
/// - `text`: the text.
/// - `label`: the name.
/// - `width`: the width.
pub fn named_field(ui: &mut Ui, text: &mut String, label: &str, width: f32) -> Response {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.label(bold(label, 14.0));
        edit(ui, text, label, "", Margin::symmetric(10, 0), width)
    })
    .inner
}

/// Shows a list with a name above it. The user selects one of its texts.
///
/// - `ui`: the part of the window. The list uses its full width.
/// - `label`: the name.
/// - `selected`: the index of the selected text.
/// - `texts`: the texts.
pub fn named_choice(ui: &mut Ui, label: &str, selected: &mut usize, texts: &[String]) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.label(bold(label, 14.0));
        ui.spacing_mut().interact_size.y = HEIGHT;
        let text = texts.get(*selected).cloned().unwrap_or_default();
        let list = ComboBox::from_id_salt(label)
            .width(ui.available_width())
            .selected_text(RichText::new(&text).size(14.0));
        let list = list.show_ui(ui, |ui| {
            for (index, text) in texts.iter().enumerate() {
                ui.selectable_value(selected, index, text);
            }
        });
        list.response.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::ComboBox, true, label);
            info.current_text_value = Some(text.clone());
            info
        });
    });
}

/// Shows two columns with the same width.
///
/// - `ui`: the part of the window.
/// - `contents`: adds the contents of the left column and of the right column.
pub fn pair(ui: &mut Ui, contents: impl FnOnce(&mut Ui, &mut Ui)) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 20.0;
        ui.columns_const(|[left, right]| contents(left, right));
    });
}

/// Shows a field for a choice, and a description below it.
///
/// - `ui`: the part of the window.
/// - `about`: the description.
/// - `field`: adds the field.
pub fn explained<R>(ui: &mut Ui, about: &str, field: impl FnOnce(&mut Ui) -> R) -> R {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        let result = field(ui);
        let muted = Theme::of(ui).muted;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(ui.spacing().icon_width + ui.spacing().icon_spacing);
            ui.label(RichText::new(about).size(14.0).color(muted));
        });
        result
    })
    .inner
}

/// Shows a window that asks the user before a task. The result is the answer: true for the task,
/// and false if the user does not want it.
///
/// - `ui`: the window.
/// - `title`: the heading.
/// - `action`: the text of the button that starts the task.
/// - `look`: the appearance of this button.
/// - `contents`: tells the user what the task does.
pub fn ask(
    ui: &Ui,
    title: &str,
    action: &str,
    look: Look,
    contents: impl FnOnce(&mut Ui),
) -> Option<bool> {
    let frame = Frame::popup(ui.style()).inner_margin(24);
    let window = Modal::new(egui::Id::unique("ask")).frame(frame).show(ui.ctx(), |ui| {
        ui.set_width(440.0);
        ui.label(bold(title, 17.0));
        contents(ui);
        ui.horizontal(|ui| {
            let is_confirmed = button(ui, action, look).clicked();
            let is_cancelled = button(ui, "Cancel", Look::Normal).clicked();
            (is_confirmed || is_cancelled).then_some(is_confirmed)
        })
        .inner
    });
    window.inner.or(window.should_close().then_some(false))
}

/// Shows the field that searches or filters a list.
///
/// - `ui`: the part of the window.
/// - `text`: the text.
/// - `label`: what the user can type.
pub fn search(ui: &mut Ui, text: &mut String, label: &str) -> Response {
    let response =
        edit(ui, text, label, label, Margin { left: 38, right: 10, top: 0, bottom: 0 }, 300.0);
    let center = response.rect.left_center() + vec2(20.0, 0.0);
    let icon = Rect::from_center_size(center, vec2(18.0, 18.0));
    Icon::Search.paint(ui.painter(), icon, Theme::of(ui).muted);
    response
}

/// Shows a group of buttons. One of them is selected.
///
/// - `ui`: the part of the window.
/// - `value`: the selected value.
/// - `choices`: the values and their names.
pub fn choose<T: Copy + PartialEq>(ui: &mut Ui, value: &mut T, choices: &[(T, &str)]) {
    let theme = Theme::of(ui);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (index, (choice, name)) in choices.iter().enumerate() {
            let is_selected = value == choice;
            let (font, ink) = match is_selected {
                true => (Font::Bold.size(14.0), theme.background),
                false => (FontId::proportional(14.0), theme.text),
            };
            let text = ui.painter().layout_no_wrap((*name).to_owned(), font, ink);
            let size = vec2(text.size().x + 24.0, HEIGHT);
            let (left, right) =
                (4 * u8::from(index == 0), 4 * u8::from(index + 1 == choices.len()));
            let corners = CornerRadius { nw: left, sw: left, ne: right, se: right };
            let response =
                clickable(ui, size, Role::RadioButton, is_selected, name, |ui, rect, response| {
                    let fill = match is_selected {
                        true => theme.text,
                        false if response.hovered() => theme.surface,
                        false => theme.background,
                    };
                    let edge = Stroke::new(1.0, theme.muted);
                    ui.painter().rect(rect, corners, fill, edge, StrokeKind::Inside);
                    ui.painter().galley(rect.center() - text.size() / 2.0, text, ink);
                });
            if response.clicked() {
                *value = *choice;
            }
        }
    });
}

/// Returns text in the bold font.
///
/// - `text`: the text.
/// - `size`: the size.
pub fn bold(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).font(Font::Bold.size(size))
}

/// Shows an area that the user can click. The caller draws it.
///
/// - `ui`: the part of the window.
/// - `size`: the size.
/// - `role`: the kind of the area for a screen reader.
/// - `is_selected`: true if the area is the selected one of its group.
/// - `name`: the name for a screen reader.
/// - `paint`: draws the area.
pub fn clickable(
    ui: &mut Ui,
    size: egui::Vec2,
    role: Role,
    is_selected: bool,
    name: &str,
    paint: impl FnOnce(&Ui, Rect, &Response),
) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::selected(role, true, is_selected, name));
    if ui.is_rect_visible(rect) {
        paint(ui, rect, &response);
        if response.has_focus() {
            let stroke = Stroke::new(2.0, Theme::of(ui).link);
            ui.painter().rect_stroke(rect, 4.0, stroke, StrokeKind::Inside);
        }
    }
    response
}

/// Shows a tab of the header.
///
/// - `ui`: the part of the window.
/// - `text`: the name.
/// - `is_selected`: true if the tab is open.
/// - `ink`: the color of the names of the other tabs.
pub fn tab(ui: &mut Ui, text: &str, is_selected: bool, ink: Color32) -> Response {
    let theme = Theme::of(ui);
    let (font, color) = match is_selected {
        true => (Font::Bold.size(15.0), theme.text),
        false => (FontId::proportional(15.0), ink),
    };
    let text_shape = ui.painter().layout_no_wrap(text.to_owned(), font, color);
    let size = vec2(text_shape.size().x + 36.0, 40.0);
    clickable(ui, size, Role::Tab, is_selected, text, |ui, rect, response| {
        let corners = CornerRadius { nw: 4, ne: 4, sw: 0, se: 0 };
        if is_selected {
            ui.painter().rect_filled(rect, corners, theme.background);
        } else if response.hovered() {
            ui.painter().rect_filled(rect, corners, ink.gamma_multiply(0.15));
        }
        ui.painter().galley(rect.center() - text_shape.size() / 2.0, text_shape, color);
    })
}

/// Shows an icon and a word. Thus the color is not the only sign of a state.
///
/// - `ui`: the part of the window.
/// - `icon`: the icon.
/// - `text`: the word.
pub fn state(ui: &mut Ui, icon: Icon, text: &str) {
    let theme = Theme::of(ui);
    let (color, text) = match icon {
        Icon::Good => (theme.link, RichText::new(text).size(14.0)),
        Icon::Bad => (theme.error, bold(text, 14.0).color(theme.error)),
        Icon::Wait => (theme.text, bold(text, 14.0)),
        _ => (theme.muted, RichText::new(text).size(14.0).color(theme.muted)),
    };
    ui.spacing_mut().item_spacing.x = 8.0;
    icon.show(ui, 18.0, color);
    ui.label(text);
}

/// Shows the part at the bottom of a page. Call it before the other parts of the page.
///
/// - `ui`: the page.
/// - `title`: the heading.
/// - `contents`: adds the contents.
pub fn pane<R>(ui: &mut Ui, title: RichText, contents: impl FnOnce(&mut Ui) -> R) -> R {
    let theme = Theme::of(ui);
    let frame = Frame::new().fill(theme.background).inner_margin(Margin {
        left: 24,
        right: 24,
        top: 14,
        bottom: 16,
    });
    let shown = Panel::bottom("pane").frame(frame).show_separator_line(false).show(ui, |ui| {
        ui.label(title);
        contents(ui)
    });
    let edge = shown.response.rect;
    ui.painter().hline(edge.x_range(), edge.top() + 1.0, Stroke::new(2.0, theme.text));
    shown.inner
}

/// Shows the part of a page above the pane.
///
/// - `ui`: the page.
/// - `contents`: adds the contents.
pub fn body<R>(ui: &mut Ui, contents: impl FnOnce(&mut Ui) -> R) -> R {
    let frame = Frame::new().fill(Theme::of(ui).background).inner_margin(Margin::symmetric(24, 14));
    // Without its own identifier, a field loses the keyboard when the pane comes or goes.
    let builder = egui::UiBuilder::new().scope_id(egui::Id::unique("body"));
    ui.scope_builder(builder, |ui| {
        egui::CentralPanel::default().frame(frame).show(ui, contents).inner
    })
    .inner
}

/// A table whose rows the user can select.
pub struct Table<'a> {
    /// The name of each column, and its part of the width.
    pub columns: &'a [(&'a str, f32)],
    /// The name of each row for a screen reader.
    pub rows: &'a [String],
    /// The index of the selected row.
    pub selected: Option<usize>,
}

impl Table<'_> {
    /// The width of the column with the radio buttons.
    const MARK: f32 = 40.0;
    /// The distance between the parts of a cell and its edges.
    const MARGIN: f32 = 6.0;

    /// Shows the table. The result is the index of the row that the user selected now.
    ///
    /// - `ui`: the part of the window.
    /// - `height`: the largest height.
    /// - `cell`: adds the contents of a cell. It gets the indexes of the row and of the column.
    pub fn show(
        &self,
        ui: &mut Ui,
        height: f32,
        mut cell: impl FnMut(&mut Ui, usize, usize),
    ) -> Option<usize> {
        let theme = Theme::of(ui);
        let total: f32 = self.columns.iter().map(|column| column.1).sum();
        let width = ui.available_width() - Self::MARK;
        let mut clicked = None;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            let mut table = TableBuilder::new(ui)
                .id_salt("table")
                .sense(Sense::click())
                .striped(false)
                .cell_margin(Margin::ZERO)
                .edge_margin(false)
                .cell_layout(Layout::left_to_right(Align::Center))
                .max_scroll_height(height - 32.0)
                .auto_shrink([false, true])
                .column(Column::exact(Self::MARK));
            for (_, part) in self.columns {
                table = table.column(Column::exact(width * part / total).clip(true));
            }
            table
                .header(32.0, |mut header| {
                    header.col(|ui| underline(ui, theme));
                    for (name, _) in self.columns {
                        header.col(|ui| {
                            underline(ui, theme);
                            ui.add_space(Self::MARGIN);
                            ui.label(bold(*name, 14.0).color(theme.muted));
                        });
                    }
                })
                .body(|body| {
                    body.rows(30.0, self.rows.len(), |mut row| {
                        let index = row.index();
                        let is_selected = self.selected == Some(index);
                        for column in 0..=self.columns.len() {
                            row.col(|ui| {
                                if is_selected {
                                    ui.painter().rect_filled(ui.max_rect(), 0.0, theme.surface);
                                }
                                underline(ui, theme);
                                ui.add_space(Self::MARGIN);
                                ui.spacing_mut().item_spacing.x = 10.0;
                                // A click on the text must also select the row.
                                ui.style_mut().interaction.selectable_labels = false;
                                match column.checked_sub(1) {
                                    Some(column) => cell(ui, index, column),
                                    None => {
                                        if mark(ui, is_selected, &self.rows[index]).clicked() {
                                            clicked = Some(index);
                                        }
                                    }
                                }
                            });
                        }
                        if row.response().clicked() {
                            clicked = Some(index);
                        }
                    });
                });
        });
        clicked
    }
}

/// Shows the radio button of a row.
///
/// - `ui`: the cell.
/// - `is_selected`: true if the row is selected.
/// - `name`: the name of the row.
fn mark(ui: &mut Ui, is_selected: bool, name: &str) -> Response {
    let response = ui.radio(is_selected, "");
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, is_selected, name));
    response
}

/// Draws the line below a cell.
///
/// - `ui`: the cell.
/// - `theme`: the colors.
fn underline(ui: &Ui, theme: Theme) {
    let rect = ui.max_rect();
    let y = rect.bottom() - 0.5;
    ui.painter().line_segment(
        [pos2(rect.left(), y), pos2(rect.right(), y)],
        Stroke::new(1.0, theme.border),
    );
}
