// SPDX-License-Identifier: AGPL-3.0-only
//! The screens of the GUI.
//!
//! [`App`] draws everything into an [`egui::Ui`]. A program gives it a [`Host`], which does the
//! things that depend on the computer, such as the start of an emulator. Thus the desktop program
//! and a browser show the same screens.

mod app;
mod file_field;
mod home;
mod host;
mod icon;
mod messages;
mod pages;
mod parts;
mod session;
mod start;
mod terminal;
mod theme;

pub use app::{App, machine_name};
pub use host::{Abilities, Connection, Host, MachineFile};
pub use icon::icon_pixels;
