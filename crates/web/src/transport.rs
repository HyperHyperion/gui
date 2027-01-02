// SPDX-License-Identifier: AGPL-3.0-only

//! The connection of the page to the web server of the emulator.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use gui_protocol::{Signal, Transport};
use js_sys::{ArrayBuffer, Uint8Array};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{BinaryType, CloseEvent, MessageEvent, WebSocket};

/// The contents of a WebSocket.
pub trait Payload: Sized + 'static {
    /// The address on the web server.
    const PATH: &'static str;

    /// Sends this message.
    ///
    /// - `socket`: the connection. It is open.
    fn send(&self, socket: &WebSocket) -> Result<(), JsValue>;

    /// Reads a message. The result is `None` if it has a different type.
    ///
    /// - `data`: the data from the browser.
    fn read(data: JsValue) -> Option<Self>;
}

/// The control interface.
impl Payload for String {
    const PATH: &'static str = "/control";

    fn send(&self, socket: &WebSocket) -> Result<(), JsValue> {
        socket.send_with_str(self)
    }

    fn read(data: JsValue) -> Option<Self> {
        data.as_string()
    }
}

/// A terminal.
impl Payload for Vec<u8> {
    const PATH: &'static str = "/terminal";

    fn send(&self, socket: &WebSocket) -> Result<(), JsValue> {
        socket.send_with_u8_array(self)
    }

    fn read(data: JsValue) -> Option<Self> {
        data.dyn_ref::<ArrayBuffer>().map(|buffer| Uint8Array::new(buffer).to_vec())
    }
}

/// The data that the functions of the browser and the program use.
struct State<T> {
    /// The messages from the emulator that the program did not read yet.
    received: VecDeque<Signal<T>>,
    /// The messages that wait until the connection is open.
    waiting: Vec<T>,
    /// Tells the program that there is a new message.
    wake: Box<dyn Fn()>,
}

impl<T> State<T> {
    /// Keeps a signal for the program, and wakes the program.
    ///
    /// - `signal`: the signal.
    fn receive(&mut self, signal: Signal<T>) {
        self.received.push_back(signal);
        (self.wake)();
    }
}

/// A connection through a WebSocket. It closes when the value drops.
pub struct WebTransport<T = String> {
    socket: WebSocket,
    state: Rc<RefCell<State<T>>>,
    /// The browser calls these functions. They must exist as long as the socket.
    _on_open: Closure<dyn FnMut()>,
    _on_message: Closure<dyn FnMut(MessageEvent)>,
    _on_close: Closure<dyn FnMut(CloseEvent)>,
}

impl<T: Payload> WebTransport<T> {
    /// Connects to the server that the page comes from.
    ///
    /// - `wake`: the transport calls this function for each new signal.
    pub fn connect(wake: impl Fn() + 'static) -> Result<Self, JsValue> {
        let location = web_sys::window().ok_or("there is no window")?.location();
        // A page with encryption can use only a WebSocket with encryption.
        let scheme = if location.protocol()? == "https:" { "wss" } else { "ws" };
        let socket = WebSocket::new(&format!("{scheme}://{}{}", location.host()?, T::PATH))?;
        socket.set_binary_type(BinaryType::Arraybuffer);
        let state = Rc::new(RefCell::new(State {
            received: VecDeque::new(),
            waiting: Vec::<T>::new(),
            wake: Box::new(wake),
        }));

        let (opened, sender) = (Rc::clone(&state), socket.clone());
        let on_open = Closure::<dyn FnMut()>::new(move || {
            for message in opened.borrow_mut().waiting.drain(..) {
                // If this is not successful, the browser also closes the connection.
                let _ = message.send(&sender);
            }
        });
        let changed = Rc::clone(&state);
        let on_message = Closure::<dyn FnMut(_)>::new(move |event: MessageEvent| {
            if let Some(message) = T::read(event.data()) {
                changed.borrow_mut().receive(Signal::Message(message));
            }
        });
        let closed = Rc::clone(&state);
        let on_close = Closure::<dyn FnMut(_)>::new(move |event: CloseEvent| {
            closed.borrow_mut().receive(Signal::Closed(describe(&event)));
        });
        socket.set_onopen(Some(on_open.as_ref().unchecked_ref()));
        socket.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
        socket.set_onclose(Some(on_close.as_ref().unchecked_ref()));
        Ok(Self { socket, state, _on_open: on_open, _on_message: on_message, _on_close: on_close })
    }
}

/// Describes the end of a connection for the user.
///
/// - `event`: the data from the browser.
fn describe(event: &CloseEvent) -> String {
    let reason = event.reason();
    if reason.is_empty() {
        "The connection to the emulator ended".to_owned()
    } else {
        format!("The connection to the emulator ended: {reason}")
    }
}

impl<T: Payload> Transport<T> for WebTransport<T> {
    fn send(&mut self, message: T) {
        if self.socket.ready_state() == WebSocket::CONNECTING {
            self.state.borrow_mut().waiting.push(message);
        } else {
            // If the connection ended, the program also gets `Signal::Closed`.
            let _ = message.send(&self.socket);
        }
    }

    fn receive(&mut self) -> Option<Signal<T>> {
        self.state.borrow_mut().received.pop_front()
    }
}

impl<T> Drop for WebTransport<T> {
    fn drop(&mut self) {
        // The browser must not call a function that does not exist anymore.
        self.socket.set_onopen(None);
        self.socket.set_onmessage(None);
        self.socket.set_onclose(None);
        let _ = self.socket.close();
    }
}
