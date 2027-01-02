// SPDX-License-Identifier: AGPL-3.0-only
//! The conversation with an emulator.

use crate::protocol::{Error, Event, Incoming, Reply, Request};
use serde::Deserialize;
use std::collections::HashMap;

/// Carries messages. A message of the protocol is one line of JSON, without a line end. For a
/// terminal, a message is a block of bytes.
///
/// The functions must not wait. A transport can use threads, or the events of a browser.
pub trait Transport<T = String> {
    /// Sends a message. If this is not possible, [`Signal::Closed`] tells it later.
    ///
    /// - `message`: the message.
    fn send(&mut self, message: T);

    /// Returns the next thing that came from the emulator, or `None` if there is nothing now.
    fn receive(&mut self) -> Option<Signal<T>>;
}

impl<T> Transport<T> for Box<dyn Transport<T>> {
    fn send(&mut self, message: T) {
        (**self).send(message);
    }

    fn receive(&mut self) -> Option<Signal<T>> {
        (**self).receive()
    }
}

/// Something that comes from a [`Transport`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Signal<T = String> {
    /// A message from the other side.
    Message(T),
    /// The connection ended. This is the last signal. The text is empty if there is no reason.
    Closed(String),
}

/// Something that comes from the emulator.
#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    /// The answer to a request.
    Reply(Request, Result<Reply, Error>),
    /// An event.
    Event(Event),
    /// The client did not get this number of events, because it was too slow.
    Lost(u64),
    /// The connection ended. This is the last message. The text is empty if there is no reason.
    Closed(String),
}

/// A conversation with an emulator. It ends when this object goes away.
pub struct Client {
    transport: Box<dyn Transport>,
    /// The requests that have no answer yet, by their number.
    waiting: HashMap<u64, Request>,
    last: u64,
}

impl Client {
    /// Starts a conversation.
    ///
    /// - `transport`: the connection.
    pub fn new(transport: impl Transport + 'static) -> Self {
        Self { transport: Box::new(transport), waiting: HashMap::new(), last: 0 }
    }

    /// Sends a request. The answer comes as a message.
    ///
    /// - `request`: the request.
    pub fn send(&mut self, request: Request) {
        self.last += 1;
        self.transport.send(request.text(self.last));
        self.waiting.insert(self.last, request);
    }

    /// Returns true if an equal request has no answer yet.
    ///
    /// - `request`: the request.
    pub fn waits_for(&self, request: &Request) -> bool {
        self.waiting.values().any(|waiting| waiting == request)
    }

    /// Returns the next message, or `None` if there is no message now.
    pub fn receive(&mut self) -> Option<Message> {
        loop {
            match self.transport.receive()? {
                Signal::Closed(reason) => return Some(Message::Closed(reason)),
                Signal::Message(text) => {
                    // An unknown message can come from a newer emulator.
                    if let Some(message) = self.read(&text) {
                        return Some(message);
                    }
                }
            }
        }
    }

    /// Makes a message from a text. The result is `None` for a text that this client does not
    /// know.
    ///
    /// - `text`: the JSON text.
    fn read(&mut self, text: &str) -> Option<Message> {
        /// The parameters of the notification `lost`.
        #[derive(Deserialize)]
        struct Lost {
            count: u64,
        }
        match serde_json::from_str(text).ok()? {
            Incoming::Notification { method, params } => match method.as_str() {
                "event" => serde_json::from_value(params).ok().map(Message::Event),
                "lost" => {
                    let lost: Option<Lost> = serde_json::from_value(params).ok();
                    lost.map(|lost| Message::Lost(lost.count))
                }
                _ => None,
            },
            Incoming::Answer(answer) => {
                let request = self.waiting.remove(&answer.id?)?;
                let reply = request.answer(answer);
                Some(Message::Reply(request, reply))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::EventKind;
    use std::collections::VecDeque;

    /// A transport that gives prepared signals.
    struct Recorded(VecDeque<Signal>);

    impl Transport for Recorded {
        fn send(&mut self, _: String) {}

        fn receive(&mut self) -> Option<Signal> {
            self.0.pop_front()
        }
    }

    #[test]
    fn answers_find_their_requests() {
        // The second answer is first. An event, unknown messages and a loss are between them.
        let signals = [
            r#"{"jsonrpc":"2.0","id":2,"result":["ready"]}"#,
            r#"{"jsonrpc":"2.0","method":"event","params":{"number":1,"time":5,"type":"rang","text":"bell","device":"0:0009"}}"#,
            r#"{"jsonrpc":"2.0","method":"something new","params":{}}"#,
            "this is not JSON",
            r#"{"jsonrpc":"2.0","method":"lost","params":{"count":12}}"#,
            r#"{"jsonrpc":"2.0","id":1,"error":{"code":1,"message":"no CPUs"}}"#,
        ];
        let mut signals: VecDeque<_> =
            signals.into_iter().map(|text| Signal::Message(text.into())).collect();
        signals.push_back(Signal::Closed("the end".into()));
        let mut client = Client::new(Recorded(signals));
        let command = Request::Command { line: "devlist".into() };
        client.send(Request::Cpus);
        client.send(command.clone());
        assert!(client.waits_for(&Request::Cpus));

        let reply = Ok(Reply::Lines(vec!["ready".into()]));
        assert_eq!(client.receive(), Some(Message::Reply(command, reply)));
        let Some(Message::Event(event)) = client.receive() else { panic!("there is no event") };
        assert_eq!((event.kind, event.device.as_deref()), (EventKind::Rang, Some("0:0009")));
        assert_eq!(client.receive(), Some(Message::Lost(12)));
        let Some(Message::Reply(Request::Cpus, Err(error))) = client.receive() else { panic!() };
        assert_eq!(error.message, "no CPUs");
        assert!(!client.waits_for(&Request::Cpus));
        assert_eq!(client.receive(), Some(Message::Closed("the end".into())));
        assert_eq!(client.receive(), None);
    }
}
