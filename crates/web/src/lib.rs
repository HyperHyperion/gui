// SPDX-License-Identifier: AGPL-3.0-only
//! The Support Element as a page of the web server of the emulator.
//!
//! [`transport`] is the connection to the emulator.
#![cfg(target_arch = "wasm32")]

mod transport;

use eframe::egui;
use gui_model::Machine;
use gui_protocol::Client;
use transport::WebTransport;
use wasm_bindgen::prelude::*;
use web_time::Instant;

struct Probe(Machine);
impl eframe::App for Probe {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let next = self.0.update(Instant::now());
        ui.ctx().request_repaint_after(next);
        ui.heading(format!("{} CPUs, closed {:?}", self.0.cpus.len(), self.0.closed));
        for device in &self.0.devices {
            ui.monospace(format!("{device:?}"));
        }
    }
}

/// Starts the screens in a canvas.
///
/// - `canvas`: the canvas.
#[wasm_bindgen]
pub async fn start(canvas: web_sys::HtmlCanvasElement) -> Result<(), JsValue> {
    let options = eframe::WebOptions::default();
    eframe::WebRunner::new()
        .start(
            canvas,
            options,
            Box::new(|cc| {
                let ctx = cc.egui_ctx.clone();
                let transport = WebTransport::connect(move || ctx.request_repaint())
                    .map_err(|e| format!("{e:?}"))?;
                Ok(Box::new(Probe(Machine::new(Client::new(transport), None))))
            }),
        )
        .await
}
