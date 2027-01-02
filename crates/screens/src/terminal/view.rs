// SPDX-License-Identifier: AGPL-3.0-only
//! Draws the cells of a 3270 screen.

use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, Ui, Vec2, pos2, vec2};
use openpcomm_core::screen::{Block, Color, DisplayCell, Screen};

/// The background. It is dark in the two themes, because the colors of 3270 programs need this.
pub const GROUND: Color32 = Color32::from_rgb(0x1F, 0x21, 0x24);
/// Text without a color from the host.
pub const TEXT: Color32 = Color32::from_rgb(0xF0, 0xF2, 0xF4);

/// The largest font.
const MAX_FONT: f32 = 24.0;
/// The height of a row, as a part of the height of the font.
const ROW_HEIGHT: f32 = 1.25;

/// The position and the size of the cells on the window.
#[derive(Clone, Copy)]
pub struct Grid {
    origin: Pos2,
    cell: Vec2,
    font: f32,
    rows: usize,
    columns: usize,
}

impl Grid {
    /// Selects the largest font that shows all cells, and puts the cells in the center.
    ///
    /// - `ui`: the part of the window.
    /// - `area`: the area for the cells.
    /// - `screen`: the 3270 screen.
    pub fn new(ui: &Ui, area: Rect, screen: &dyn Screen) -> Self {
        let (rows, columns) = (screen.rows(), screen.columns());
        // The width of one character in a font of one point.
        let sample = "0".repeat(80);
        let width = |font: f32| {
            let text = ui.painter().layout_no_wrap(sample.clone(), FontId::monospace(font), TEXT);
            text.size().x / 80.0
        };
        let by_width = area.width() / columns as f32 / (width(16.0) / 16.0);
        let by_height = area.height() / rows as f32 / ROW_HEIGHT;
        // Without the steps, each change of the size of the window makes a new font.
        let font = ((by_width.min(by_height).min(MAX_FONT) * 2.0).floor() / 2.0).max(4.0);
        let cell = vec2(width(font), font * ROW_HEIGHT);
        let size = vec2(cell.x * columns as f32, cell.y * rows as f32);
        Self { origin: area.center() - size / 2.0, cell, font, rows, columns }
    }

    /// Returns the area of some cells of one row.
    ///
    /// - `row`, `column`: the first cell.
    /// - `count`: the number of cells.
    fn rect(&self, row: usize, column: usize, count: usize) -> Rect {
        let corner = self.origin + vec2(column as f32 * self.cell.x, row as f32 * self.cell.y);
        Rect::from_min_size(corner, vec2(count as f32 * self.cell.x, self.cell.y))
    }

    /// Returns the row and the column of the cell at a position of the window. Outside the screen,
    /// it is the nearest cell.
    ///
    /// - `position`: the position.
    pub fn cell_at(&self, position: Pos2) -> (usize, usize) {
        let distance = (position - self.origin) / self.cell;
        let limit = |value: f32, count: usize| (value.max(0.0) as usize).min(count - 1);
        (limit(distance.y, self.rows), limit(distance.x, self.columns))
    }

    /// Draws the cells, the selection and the cursor.
    ///
    /// - `painter`: the painter.
    /// - `screen`: the 3270 screen.
    /// - `selection`: the selected cells.
    /// - `has_focus`: true if the keys go to this terminal.
    pub fn paint(
        &self,
        painter: &Painter,
        screen: &dyn Screen,
        selection: Option<Block>,
        has_focus: bool,
    ) {
        for (row, cells) in screen.cells().chunks(self.columns).enumerate() {
            let mut column = 0;
            while column < cells.len() {
                let length = run_length(&cells[column..]);
                self.paint_run(painter, row, column, &cells[column..column + length]);
                column += length;
            }
        }
        if let Some(block) = selection {
            for row in block.row..block.row + block.rows {
                let area = self.rect(row, block.column, block.columns);
                painter.rect_filled(area, 0.0, TEXT.gamma_multiply(0.3));
            }
        }
        let (row, column) = (screen.cursor() / self.columns, screen.cursor() % self.columns);
        let cursor = self.rect(row, column, 1);
        if has_focus {
            painter.rect_filled(cursor, 0.0, TEXT);
            let cell = DisplayCell { foreground: Color::Black, ..screen.cells()[screen.cursor()] };
            self.paint_text(painter, cursor, &[cell], GROUND);
        } else {
            painter.rect_stroke(cursor, 0.0, Stroke::new(1.0, TEXT), egui::StrokeKind::Inside);
        }
    }

    /// Draws cells that have the same appearance.
    ///
    /// - `painter`: the painter.
    /// - `row`, `column`: the first cell.
    /// - `cells`: the cells.
    fn paint_run(&self, painter: &Painter, row: usize, column: usize, cells: &[DisplayCell]) {
        let area = self.rect(row, column, cells.len());
        let first = &cells[0];
        let (mut ink, mut ground) = (color(first.foreground), Color32::TRANSPARENT);
        if first.background != Color::Neutral {
            ground = color(first.background);
        }
        if first.reverse {
            (ink, ground) = (if ground.a() == 0 { GROUND } else { ground }, ink);
        }
        if ground.a() != 0 {
            painter.rect_filled(area, 0.0, ground);
        }
        self.paint_text(painter, area, cells, ink);
        if first.underline {
            painter.hline(area.x_range(), area.bottom() - 1.5, Stroke::new(1.0, ink));
        }
    }

    /// Draws the characters of some cells.
    ///
    /// - `painter`: the painter.
    /// - `area`: the area of the cells.
    /// - `cells`: the cells.
    /// - `ink`: the color.
    fn paint_text(&self, painter: &Painter, area: Rect, cells: &[DisplayCell], ink: Color32) {
        let text: String = cells.iter().map(|cell| cell.character).collect();
        if !text.trim().is_empty() {
            let position = pos2(area.left(), area.center().y);
            painter.text(position, Align2::LEFT_CENTER, text, FontId::monospace(self.font), ink);
        }
    }
}

/// Returns the number of cells that one text can contain. Other characters than ASCII can have a
/// different width, and thus each of them has its own text.
///
/// - `cells`: the cells. There must be one or more.
fn run_length(cells: &[DisplayCell]) -> usize {
    let first = &cells[0];
    if !first.character.is_ascii() {
        return if first.wide { cells.len().min(2) } else { 1 };
    }
    let look =
        |cell: &DisplayCell| (cell.foreground, cell.background, cell.reverse, cell.underline);
    cells.iter().take_while(|cell| cell.character.is_ascii() && look(cell) == look(first)).count()
}

/// Returns the color on the window for a color of the host.
///
/// - `color`: the color of the host.
fn color(color: Color) -> Color32 {
    match color {
        Color::Neutral | Color::White | Color::ProtectedIntense => TEXT,
        Color::BrightWhite => Color32::WHITE,
        Color::Blue | Color::ProtectedNormal => Color32::from_rgb(0x8A, 0xBE, 0xFF),
        Color::DeepBlue => Color32::from_rgb(0x6C, 0x9C, 0xF5),
        Color::Red | Color::InputIntense => Color32::from_rgb(0xFF, 0x8F, 0x85),
        Color::Pink => Color32::from_rgb(0xFF, 0xA3, 0xDE),
        Color::Purple => Color32::from_rgb(0xC9, 0xA3, 0xFF),
        Color::Green | Color::InputNormal => Color32::from_rgb(0x6F, 0xD6, 0xA3),
        Color::PaleGreen => Color32::from_rgb(0xB0, 0xEC, 0xC4),
        Color::Turquoise => Color32::from_rgb(0x66, 0xDD, 0xE6),
        Color::PaleTurquoise => Color32::from_rgb(0xB4, 0xEE, 0xF2),
        Color::Yellow => Color32::from_rgb(0xF2, 0xDF, 0x74),
        Color::Orange => Color32::from_rgb(0xFF, 0xB8, 0x6B),
        Color::Grey => Color32::from_rgb(0xB0, 0xB5, 0xBA),
        Color::Black => GROUND,
    }
}
