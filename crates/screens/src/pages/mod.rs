// SPDX-License-Identifier: AGPL-3.0-only
//! The pages of the tab "Home".

mod add;
mod configuration;
mod devices;
mod load;
mod machine;
mod processors;

use crate::icon::Icon;
use crate::session::Scope;
use egui::Ui;
use gui_model::DeviceKind;

/// Shows the path to the page, which is the first part of each page.
pub type Path<'a> = &'a dyn Fn(&mut Ui, &mut Scope);

/// A page of the tab "Home". It keeps the texts and the selections of the user.
pub trait Page {
    /// Shows the page.
    ///
    /// - `ui`: the part of the window at the right of the tree.
    /// - `scope`: the machine and the host.
    /// - `path`: shows the path to the page.
    fn show(&mut self, ui: &mut Ui, scope: &mut Scope, path: Path);

    /// Returns the CPU whose registers the page shows.
    fn registers(&self) -> Option<u16> {
        None
    }
}

/// The groups of devices in the tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    /// All devices.
    All,
    /// Disks.
    Disks,
    /// Tape drives.
    Tapes,
    /// Card readers, card punches and printers.
    Cards,
    /// Typewriter consoles.
    Consoles,
    /// 3270 terminals.
    Terminals,
    /// Network adapters.
    Networks,
}

impl Group {
    /// All groups, in the sequence of the tree.
    pub const ALL: [Self; 7] = [
        Self::All,
        Self::Disks,
        Self::Tapes,
        Self::Cards,
        Self::Consoles,
        Self::Terminals,
        Self::Networks,
    ];

    /// Returns the kinds of the devices. An empty list is for all kinds.
    pub fn kinds(self) -> &'static [DeviceKind] {
        match self {
            Self::All => &[],
            Self::Disks => &[DeviceKind::Disk],
            Self::Tapes => &[DeviceKind::Tape],
            Self::Cards => &[DeviceKind::Reader, DeviceKind::Punch, DeviceKind::Printer],
            Self::Consoles => &[DeviceKind::Console],
            Self::Terminals => &[DeviceKind::Terminal],
            Self::Networks => &[DeviceKind::Network],
        }
    }

    /// Returns the name.
    fn name(self) -> &'static str {
        match self {
            Self::All => "Devices",
            Self::Disks => "Disks",
            Self::Tapes => "Tape drives",
            Self::Cards => "Cards and printers",
            Self::Consoles => "Consoles",
            Self::Terminals => "Terminals",
            Self::Networks => "Network adapters",
        }
    }

    /// Returns the icon.
    pub fn icon(self) -> Icon {
        self.kinds().first().map_or(Icon::Devices, |kind| Icon::of(*kind))
    }
}

/// The address of a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The complete machine.
    Machine,
    /// The CPUs.
    Processors,
    /// A group of devices.
    Devices(Group),
    /// The form for a new device.
    AddDevice,
    /// The properties of the machine.
    Configuration,
    /// The start of an operating system.
    Load,
}

impl Place {
    /// Makes the page.
    pub fn page(self) -> Box<dyn Page> {
        match self {
            Self::Machine => Box::new(machine::MachinePage),
            Self::Processors => Box::new(processors::Processors::default()),
            Self::Devices(group) => Box::new(devices::Devices::new(group)),
            Self::AddDevice => Box::new(add::AddDevice::new()),
            Self::Configuration => Box::new(configuration::Configuration::default()),
            Self::Load => Box::new(load::Load::default()),
        }
    }

    /// Returns the name.
    ///
    /// - `machine`: the name of the machine.
    pub fn name(self, machine: &str) -> String {
        match self {
            Self::Machine => machine,
            Self::Processors => "Processors",
            Self::Devices(group) => group.name(),
            Self::AddDevice => "Add a device",
            Self::Configuration => "Configuration",
            Self::Load => "Load",
        }
        .to_owned()
    }

    /// Returns the page above this one in the path.
    pub fn parent(self) -> Option<Self> {
        match self {
            Self::Machine => None,
            Self::Devices(group) if group != Group::All => Some(Self::Devices(Group::All)),
            Self::AddDevice => Some(Self::Devices(Group::All)),
            _ => Some(Self::Machine),
        }
    }

    /// Returns the item of the tree that is selected while this page is open.
    pub fn tree_item(self) -> Self {
        match self {
            Self::Load => Self::Machine,
            Self::AddDevice => Self::Devices(Group::All),
            _ => self,
        }
    }
}
