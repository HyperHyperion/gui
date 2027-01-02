// SPDX-License-Identifier: AGPL-3.0-only
//! The colors and the fonts of HyperHyperion.

use egui::epaint::text::{FontData, FontDefinitions};
use egui::{
    Color32, Context, CornerRadius, FontFamily, FontId, Stroke, TextStyle, Ui, Visuals, vec2,
};
use std::sync::Arc;

/// The colors of the light or of the dark theme.
#[derive(Clone, Copy)]
pub struct Theme {
    /// The background of the page.
    pub background: Color32,
    /// The background of the header and of selected rows.
    pub surface: Color32,
    /// Text.
    pub text: Color32,
    /// Text that is less important, and the edges of fields.
    pub muted: Color32,
    /// Lines between parts.
    pub border: Color32,
    /// Links and icons of a good state.
    pub link: Color32,
    /// The button for the task that the screen suggests.
    pub button: Color32,
    /// The text on this button.
    pub button_text: Color32,
    /// Errors.
    pub error: Color32,
}

impl Theme {
    /// The background of the header if a CPU halted, and of buttons for dangerous tasks.
    pub const DANGER: Color32 = Color32::from_rgb(0xA3, 0x21, 0x1A);

    const LIGHT: Self = Self {
        background: Color32::WHITE,
        surface: Color32::from_rgb(0xF2, 0xF3, 0xF4),
        text: Color32::from_rgb(0x1A, 0x1C, 0x1E),
        muted: Color32::from_rgb(0x56, 0x5B, 0x60),
        border: Color32::from_rgb(0xD8, 0xDB, 0xDE),
        link: Color32::from_rgb(0x0B, 0x6E, 0x45),
        button: Color32::from_rgb(0x10, 0x2A, 0x20),
        button_text: Color32::WHITE,
        error: Color32::from_rgb(0xB3, 0x26, 0x1E),
    };

    const DARK: Self = Self {
        background: Color32::from_rgb(0x16, 0x18, 0x1A),
        surface: Color32::from_rgb(0x22, 0x25, 0x28),
        text: Color32::from_rgb(0xE8, 0xEA, 0xEC),
        muted: Color32::from_rgb(0xA7, 0xAC, 0xB1),
        border: Color32::from_rgb(0x38, 0x3C, 0x41),
        link: Color32::from_rgb(0x6F, 0xD6, 0xA3),
        button: Color32::from_rgb(0xDD, 0xF0, 0xE0),
        button_text: Color32::from_rgb(0x10, 0x2A, 0x20),
        error: Color32::from_rgb(0xFF, 0x9A, 0x8C),
    };

    /// Returns the colors that a part of the window uses.
    ///
    /// - `ui`: the part.
    pub fn of(ui: &Ui) -> Self {
        Self::select(ui.visuals().dark_mode)
    }

    /// Returns one of the two themes.
    ///
    /// - `is_dark`: true for the dark theme.
    fn select(is_dark: bool) -> Self {
        if is_dark { Self::DARK } else { Self::LIGHT }
    }

    /// Changes the colors of egui to the colors of this theme.
    ///
    /// - `visuals`: the colors of egui.
    fn apply(self, visuals: &mut Visuals) {
        visuals.panel_fill = self.background;
        visuals.window_fill = self.background;
        visuals.window_stroke = Stroke::new(1.0, self.border);
        visuals.extreme_bg_color = self.background;
        visuals.text_edit_bg_color = Some(self.background);
        visuals.faint_bg_color = self.surface;
        visuals.hyperlink_color = self.link;
        visuals.error_fg_color = self.error;
        visuals.weak_text_color = Some(self.muted);
        visuals.selection.bg_fill = self.link.gamma_multiply(0.3);
        visuals.selection.stroke = Stroke::new(1.5, self.link);
        let widgets = &mut visuals.widgets;
        widgets.noninteractive.fg_stroke = Stroke::new(1.0, self.text);
        widgets.noninteractive.bg_stroke = Stroke::new(1.0, self.border);
        for (state, fill, edge) in [
            (&mut widgets.inactive, self.background, self.muted),
            (&mut widgets.hovered, self.surface, self.text),
            (&mut widgets.active, self.border, self.text),
            (&mut widgets.open, self.surface, self.text),
        ] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.bg_stroke = Stroke::new(1.0, edge);
            state.fg_stroke = Stroke::new(1.5, self.text);
            state.corner_radius = CornerRadius::same(4);
            state.expansion = 0.0;
        }
    }
}

/// The fonts that are not in the standard families of egui.
#[derive(Clone, Copy)]
pub enum Font {
    /// The heading of the page.
    Heading,
    /// Text that is more important.
    Bold,
    /// Code that is more important.
    BoldCode,
}

impl Font {
    /// Returns the name of the family.
    fn name(self) -> &'static str {
        match self {
            Self::Heading => "heading",
            Self::Bold => "bold",
            Self::BoldCode => "bold-code",
        }
    }

    /// Returns the font with a size.
    ///
    /// - `size`: the size in points.
    pub fn size(self, size: f32) -> FontId {
        FontId::new(size, FontFamily::Name(self.name().into()))
    }
}

/// Gives egui the fonts, the colors and the distances of HyperHyperion.
///
/// - `ctx`: the context of the window.
pub fn install(ctx: &Context) {
    ctx.set_fonts(fonts());
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        ctx.style_mut_of(theme, |style| {
            Theme::select(theme == egui::Theme::Dark).apply(&mut style.visuals);
            style.text_styles = [
                (TextStyle::Body, FontId::proportional(15.0)),
                (TextStyle::Button, FontId::proportional(14.0)),
                (TextStyle::Small, FontId::proportional(13.0)),
                (TextStyle::Heading, Font::Bold.size(17.0)),
                (TextStyle::Monospace, FontId::monospace(13.0)),
            ]
            .into();
            style.spacing.item_spacing = vec2(10.0, 10.0);
            style.spacing.button_padding = vec2(14.0, 8.0);
            style.spacing.interact_size.y = 20.0;
            style.spacing.window_margin = egui::Margin::same(20);
            style.spacing.icon_width = 18.0;
            style.spacing.icon_spacing = 10.0;
        });
    }
}

/// Returns the fonts. The fonts of egui have the characters that the other fonts do not have.
fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let named = |font: Font| FontFamily::Name(font.name().into());
    let files: [(&str, &'static [u8], FontFamily, FontFamily); 5] = [
        (
            "hanken-grotesk-400",
            include_bytes!("../fonts/hanken-grotesk-400.ttf"),
            FontFamily::Proportional,
            FontFamily::Proportional,
        ),
        (
            "hanken-grotesk-700",
            include_bytes!("../fonts/hanken-grotesk-700.ttf"),
            named(Font::Bold),
            FontFamily::Proportional,
        ),
        (
            "martian-mono-800",
            include_bytes!("../fonts/martian-mono-800.ttf"),
            named(Font::Heading),
            FontFamily::Monospace,
        ),
        (
            "martian-mono-condensed-600",
            include_bytes!("../fonts/martian-mono-condensed-600.ttf"),
            named(Font::BoldCode),
            FontFamily::Monospace,
        ),
        (
            "martian-mono-condensed-400",
            include_bytes!("../fonts/martian-mono-condensed-400.ttf"),
            FontFamily::Monospace,
            FontFamily::Monospace,
        ),
    ];
    for (name, data, family, others) in files {
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_static(data)));
        let mut list = fonts.families.get(&others).cloned().unwrap_or_default();
        list.insert(0, name.into());
        fonts.families.insert(family, list);
    }
    fonts
}
