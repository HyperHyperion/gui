// SPDX-License-Identifier: AGPL-3.0-only
//! The state of a machine, as the windows of the GUI show it.
//!
//! [`Machine`] gets the messages of the client and keeps the devices, the CPUs, the lines of the
//! log and the [`Prompt`] values, which tell what the machine needs from the operator. This crate
//! draws nothing. Thus the tests do not need a window.

mod cpu;
mod device;
mod job;
mod log;
mod machine;
mod printout;
mod prompt;

pub use cpu::{Cpu, CpuState};
pub use device::{Device, DeviceKind, DeviceStatus, short_number};
pub use log::{Line, LineKind, Log};
pub use machine::{Machine, quoted};
pub use printout::{PrintLine, Printout};
pub use prompt::{Prompt, Prompts};
