// SPDX-License-Identifier: AGPL-3.0-only
//! The Support Element as a page of the web server of the emulator.
//!
//! The screens are in `gui-screens`. This crate starts them in a canvas, and `transport` connects
//! them to the emulator.
#![cfg(target_arch = "wasm32")]

mod transport;

use eframe::egui::{Context, Ui};
use eframe::{Frame, WebOptions, WebRunner};
use gui_protocol::Transport;
use gui_screens::{Abilities, App, Host};
use transport::WebTransport;
use wasm_bindgen::prelude::*;

/// The name of the machine until the emulator gives a better one.
const MACHINE: &str = "HyperHyperion";

/// The browser. It has only one machine, which is the one of the server.
struct Browser;

impl Host for Browser {
    fn abilities(&self) -> Abilities {
        Abilities::default()
    }

    fn connect_again(&mut self, context: &Context) -> Option<Result<Box<dyn Transport>, String>> {
        Some(connect(context).map(|transport| Box::new(transport) as Box<dyn Transport>))
    }
}

/// The screens as a program of `eframe`.
struct Page(App);

impl eframe::App for Page {
    fn ui(&mut self, ui: &mut Ui, _: &mut Frame) {
        self.0.show(ui);
    }
}

/// Connects to the emulator.
///
/// - `context`: draws the screens again when a message comes.
fn connect(context: &Context) -> Result<WebTransport, String> {
    let context = context.clone();
    WebTransport::connect(move || context.request_repaint())
        .map_err(|error| format!("The browser refuses the connection: {error:?}"))
}

/// Starts the screens in a canvas.
///
/// - `canvas`: the canvas.
#[wasm_bindgen]
pub async fn start(canvas: web_sys::HtmlCanvasElement) -> Result<(), JsValue> {
    let create = |creation: &eframe::CreationContext<'_>| {
        let context = &creation.egui_ctx;
        let mut app = App::new(context, Browser);
        app.open(MACHINE, connect(context)?, None);
        Ok(Box::new(Page(app)) as Box<dyn eframe::App>)
    };
    WebRunner::new().start(canvas, WebOptions::default(), Box::new(create)).await
}
