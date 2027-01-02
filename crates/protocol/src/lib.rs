// SPDX-License-Identifier: AGPL-3.0-only
//! The control protocol of HyperHyperion.
//!
//! [`Client`] sends a [`Request`] and returns immediately. The answers and the events come as
//! [`Message`] values. Thus a window never waits for the emulator.
//!
//! This crate does not open connections. A program gives the client a [`Transport`], such as a
//! process, a socket or a WebSocket. The crate also operates in a browser.

mod client;
mod protocol;

pub use client::{Client, Message, Signal, Transport};
pub use protocol::{
    Cpu, Device, Error, Event, EventKind, Hello, Output, Properties, PropertyRule, Registers, Tape,
};
pub use protocol::{Reply, Request};
