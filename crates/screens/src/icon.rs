// SPDX-License-Identifier: AGPL-3.0-only
//! Line icons and the logo. The coordinates of the icons are in a square of 24 units.

use egui::{Color32, Painter, Rect, Response, Sense, Shape, Stroke, Ui, Vec2, vec2};
use gui_model::DeviceKind;

/// A picture with lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    /// A disk.
    Disk,
    /// A reel of tape.
    Tape,
    /// A punched card.
    Card,
    /// A printer.
    Printer,
    /// A terminal.
    Terminal,
    /// A typewriter console.
    Console,
    /// A processor.
    Cpu,
    /// The complete machine.
    Machine,
    /// A list of devices.
    Devices,
    /// A network.
    Network,
    /// A good state.
    Good,
    /// Something waits.
    Wait,
    /// Something is not in use.
    Off,
    /// Something is wrong.
    Bad,
    /// A magnifying glass.
    Search,
    /// Sliders.
    Settings,
}

/// A part of an icon.
enum Part {
    /// Lines through these points.
    Lines(&'static [(f32, f32)]),
    /// A circle: its center and its radius.
    Circle(f32, f32, f32),
}

impl Icon {
    /// Returns the icon for a kind of device.
    ///
    /// - `kind`: the kind.
    pub fn of(kind: DeviceKind) -> Self {
        match kind {
            DeviceKind::Disk => Self::Disk,
            DeviceKind::Tape => Self::Tape,
            DeviceKind::Reader | DeviceKind::Punch => Self::Card,
            DeviceKind::Printer => Self::Printer,
            DeviceKind::Console => Self::Console,
            DeviceKind::Terminal => Self::Terminal,
            DeviceKind::Network => Self::Network,
            DeviceKind::Other => Self::Devices,
        }
    }

    /// Returns the parts of the picture.
    fn parts(self) -> &'static [Part] {
        use Part::{Circle, Lines};
        const SCREEN: Part =
            Lines(&[(3.0, 4.0), (21.0, 4.0), (21.0, 17.0), (3.0, 17.0), (3.0, 4.0)]);
        const RING: Part = Circle(12.0, 12.0, 9.0);
        match self {
            Self::Disk => &[
                Lines(&[
                    (4.0, 6.0),
                    (4.6, 4.6),
                    (7.6, 3.3),
                    (12.0, 3.0),
                    (16.4, 3.3),
                    (19.4, 4.6),
                    (20.0, 6.0),
                    (19.4, 7.4),
                    (16.4, 8.7),
                    (12.0, 9.0),
                    (7.6, 8.7),
                    (4.6, 7.4),
                    (4.0, 6.0),
                ]),
                Lines(&[
                    (4.0, 6.0),
                    (4.0, 18.0),
                    (4.6, 19.4),
                    (7.6, 20.7),
                    (12.0, 21.0),
                    (16.4, 20.7),
                    (19.4, 19.4),
                    (20.0, 18.0),
                    (20.0, 6.0),
                ]),
                Lines(&[
                    (4.0, 12.0),
                    (4.6, 13.4),
                    (7.6, 14.7),
                    (12.0, 15.0),
                    (16.4, 14.7),
                    (19.4, 13.4),
                    (20.0, 12.0),
                ]),
            ],
            Self::Tape => &[
                RING,
                Circle(12.0, 12.0, 2.2),
                Circle(12.0, 6.6, 1.2),
                Circle(7.3, 14.8, 1.2),
                Circle(16.7, 14.8, 1.2),
            ],
            Self::Card => &[
                Lines(&[
                    (3.0, 9.0),
                    (7.0, 5.0),
                    (21.0, 5.0),
                    (21.0, 19.0),
                    (3.0, 19.0),
                    (3.0, 9.0),
                ]),
                Lines(&[(8.0, 10.0), (8.0, 14.0)]),
                Lines(&[(12.0, 10.0), (12.0, 14.0)]),
                Lines(&[(16.0, 10.0), (16.0, 14.0)]),
            ],
            Self::Printer => &[
                Lines(&[(6.0, 9.0), (6.0, 3.0), (18.0, 3.0), (18.0, 9.0)]),
                Lines(&[
                    (6.0, 17.0),
                    (3.0, 17.0),
                    (3.0, 9.0),
                    (21.0, 9.0),
                    (21.0, 17.0),
                    (18.0, 17.0),
                ]),
                Lines(&[(6.0, 14.0), (18.0, 14.0), (18.0, 21.0), (6.0, 21.0), (6.0, 14.0)]),
            ],
            Self::Terminal => {
                &[SCREEN, Lines(&[(8.0, 21.0), (16.0, 21.0)]), Lines(&[(12.0, 17.0), (12.0, 21.0)])]
            }
            Self::Console => &[
                SCREEN,
                Lines(&[(7.0, 8.0), (10.0, 11.0), (7.0, 14.0)]),
                Lines(&[(12.0, 14.0), (17.0, 14.0)]),
            ],
            Self::Cpu => &[
                Lines(&[(6.0, 6.0), (18.0, 6.0), (18.0, 18.0), (6.0, 18.0), (6.0, 6.0)]),
                Lines(&[(9.0, 9.0), (15.0, 9.0), (15.0, 15.0), (9.0, 15.0), (9.0, 9.0)]),
                Lines(&[(9.0, 2.0), (9.0, 6.0)]),
                Lines(&[(15.0, 2.0), (15.0, 6.0)]),
                Lines(&[(9.0, 18.0), (9.0, 22.0)]),
                Lines(&[(15.0, 18.0), (15.0, 22.0)]),
                Lines(&[(2.0, 9.0), (6.0, 9.0)]),
                Lines(&[(2.0, 15.0), (6.0, 15.0)]),
                Lines(&[(18.0, 9.0), (22.0, 9.0)]),
                Lines(&[(18.0, 15.0), (22.0, 15.0)]),
            ],
            Self::Machine => &[
                Lines(&[(5.0, 3.0), (19.0, 3.0), (19.0, 21.0), (5.0, 21.0), (5.0, 3.0)]),
                Lines(&[(5.0, 8.0), (19.0, 8.0)]),
                Lines(&[(5.0, 13.0), (19.0, 13.0)]),
                Lines(&[(8.0, 17.0), (16.0, 17.0)]),
            ],
            Self::Devices => &[
                Lines(&[(4.0, 3.0), (20.0, 3.0), (20.0, 21.0), (4.0, 21.0), (4.0, 3.0)]),
                Lines(&[(7.0, 8.0), (17.0, 8.0)]),
                Lines(&[(7.0, 12.0), (17.0, 12.0)]),
                Lines(&[(7.0, 16.0), (17.0, 16.0)]),
            ],
            Self::Network => &[
                Lines(&[(9.0, 3.0), (15.0, 3.0), (15.0, 8.0), (9.0, 8.0), (9.0, 3.0)]),
                Lines(&[(3.0, 16.0), (9.0, 16.0), (9.0, 21.0), (3.0, 21.0), (3.0, 16.0)]),
                Lines(&[(15.0, 16.0), (21.0, 16.0), (21.0, 21.0), (15.0, 21.0), (15.0, 16.0)]),
                Lines(&[(12.0, 8.0), (12.0, 12.0)]),
                Lines(&[(6.0, 16.0), (6.0, 12.0), (18.0, 12.0), (18.0, 16.0)]),
            ],
            Self::Settings => &[
                Lines(&[(3.0, 8.0), (12.5, 8.0)]),
                Circle(15.0, 8.0, 2.5),
                Lines(&[(17.5, 8.0), (21.0, 8.0)]),
                Lines(&[(3.0, 16.0), (6.5, 16.0)]),
                Circle(9.0, 16.0, 2.5),
                Lines(&[(11.5, 16.0), (21.0, 16.0)]),
            ],
            Self::Good => &[RING, Lines(&[(7.5, 12.5), (10.5, 15.5), (16.5, 8.5)])],
            Self::Wait => &[RING, Lines(&[(12.0, 6.5), (12.0, 12.0), (16.0, 14.5)])],
            Self::Off => &[RING, Lines(&[(8.0, 12.0), (16.0, 12.0)])],
            Self::Bad => &[
                Lines(&[
                    (8.3, 3.0),
                    (15.7, 3.0),
                    (21.0, 8.3),
                    (21.0, 15.7),
                    (15.7, 21.0),
                    (8.3, 21.0),
                    (3.0, 15.7),
                    (3.0, 8.3),
                    (8.3, 3.0),
                ]),
                Lines(&[(12.0, 7.0), (12.0, 13.0)]),
                Lines(&[(12.0, 15.5), (12.0, 17.0)]),
            ],
            Self::Search => &[Circle(10.5, 10.5, 6.5), Lines(&[(15.5, 15.5), (21.0, 21.0)])],
        }
    }

    /// Draws the icon at a position.
    ///
    /// - `painter`: the painter.
    /// - `rect`: the square for the icon.
    /// - `color`: the color of the lines.
    pub fn paint(self, painter: &Painter, rect: Rect, color: Color32) {
        let scale = rect.width() / 24.0;
        let point = |x: f32, y: f32| rect.min + vec2(x, y) * scale;
        let stroke = Stroke::new(1.6 * scale, color);
        painter.extend(self.parts().iter().map(|part| match part {
            Part::Circle(x, y, radius) => {
                Shape::circle_stroke(point(*x, *y), radius * scale, stroke)
            }
            Part::Lines(points) => {
                Shape::line(points.iter().map(|(x, y)| point(*x, *y)).collect(), stroke)
            }
        }));
    }

    /// Adds the icon as a widget.
    ///
    /// - `ui`: the part of the window.
    /// - `size`: the width.
    /// - `color`: the color of the lines.
    pub fn show(self, ui: &mut Ui, size: f32, color: Color32) -> Response {
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
        self.paint(ui.painter(), rect, color);
        response
    }
}

/// The width of the logo in its own units.
const LOGO_SIZE: f32 = 54.0;

/// The rectangles of the letter at the back of the logo: left, top, right and bottom.
const LOGO_BACK: [[f32; 4]; 3] =
    [[0.0, 8.0, 14.0, 54.0], [26.0, 8.0, 40.0, 54.0], [14.0, 24.0, 26.0, 36.0]];

/// The rectangles of the letter at the front of the logo.
const LOGO_FRONT: [[f32; 4]; 3] =
    [[14.0, 0.0, 28.0, 46.0], [40.0, 0.0, 54.0, 46.0], [28.0, 16.0, 40.0, 28.0]];

/// The color of the letter at the back.
const LOGO_GREEN: Color32 = Color32::from_rgb(0x3D, 0xBB, 0x7F);

/// The color of the letter at the front on a light background.
const LOGO_INK: Color32 = Color32::from_rgb(0x10, 0x2A, 0x20);

/// Adds the logo.
///
/// - `ui`: the part of the window.
/// - `size`: the width.
/// - `is_on_dark`: true if the background is dark.
pub fn logo(ui: &mut Ui, size: f32, is_on_dark: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let front = if is_on_dark { Color32::WHITE } else { LOGO_INK };
    let point = |x: f32, y: f32| rect.min + vec2(x, y) * (size / LOGO_SIZE);
    for (parts, color) in [(LOGO_BACK, LOGO_GREEN), (LOGO_FRONT, front)] {
        for [left, top, right, bottom] in parts {
            let part = Rect::from_min_max(point(left, top), point(right, bottom));
            ui.painter().rect_filled(part, 0.0, color);
        }
    }
}

/// Returns the icon of the program: the logo on a white square. Each pixel has the bytes red,
/// green, blue and alpha.
///
/// - `size`: the width in pixels.
pub fn icon_pixels(size: usize) -> Vec<u8> {
    // The logo has a margin of one eighth of the square.
    let unit = |pixel: usize| ((pixel as f32 + 0.5) / size as f32 * 1.25 - 0.125) * LOGO_SIZE;
    let is_in = |parts: &[[f32; 4]], x: f32, y: f32| {
        parts.iter().any(|part| (part[0]..part[2]).contains(&x) && (part[1]..part[3]).contains(&y))
    };
    let color = |x: f32, y: f32| match () {
        () if is_in(&LOGO_FRONT, x, y) => LOGO_INK,
        () if is_in(&LOGO_BACK, x, y) => LOGO_GREEN,
        () => Color32::WHITE,
    };
    let pixels = (0..size * size).map(|index| color(unit(index % size), unit(index / size)));
    pixels.flat_map(|color| color.to_array()).collect()
}
