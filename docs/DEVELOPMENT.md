# Development

This document tells how the GUI is built, and how to test it.

## Crates

| Crate | Contents | Operates in a browser |
| --- | --- | --- |
| `gui-protocol` | The requests, the answers and the events of the [control interface](https://github.com/HyperHyperion/core/blob/main/docs/CONTROL.md) | Yes |
| `gui-model` | The state of a machine: devices, CPUs, log, and the things that the operating system needs | Yes |
| `gui-screens` | The fonts, the colors and all screens | Yes |
| `gui-link` | The connections of the desktop program: a process or a TCP port | No |
| `gui-desktop` | The program `hyperhyperion-gui` | No |
| `gui-web` | The [page for the browser](WEB.md) | Only there |

A crate that operates in a browser must not use files, processes, sockets, threads or the clock of `std`. For the time, use the crate `web-time`.

## Conversation with the emulator

`gui_protocol::Client` sends requests and returns immediately. It gets its connection through the trait `Transport`, which carries JSON texts. `gui_link::Link` is the transport of the desktop program.

`gui_model::Machine` owns the client. Call `Machine::update` before you draw. It reads the new messages, and asks for the CPUs and the devices each second, because the speed has no events. After an event for a device or a CPU, it asks immediately.

Some tasks need more than one request. For example, a new disk needs a file, the command `attach`, and a new configuration file. `Machine::start_job` does such requests in their sequence, and stops at the first error. In the screens, the type `Task` starts the job and shows its error.

`Machine::watch_printer` selects the printer whose text the model reads. The model reads only the new part of the file.

The model finds requests of MVS in the lines of its console:

| Message | Meaning |
| --- | --- |
| `IEA101A` | MVS asks for the system parameters. |
| `IEF233A M`, `IEC501A M` | MVS asks for a tape. |
| `*01 text` | A program waits for the reply 1. |

## Screens

`gui_screens::App` draws the complete window with [egui](https://github.com/emilk/egui). It does not depend on a window system. A program calls `App::show` for each frame, and gives the app a `Host`. The trait `Host` contains the things that depend on the computer, such as the start of an emulator or the dialog for a file. `Host::abilities` tells which ones are possible, and the screens hide the others.

Each page of the tab "Home" implements the trait `Page`. To add a page:

1. Write a type that implements `Page` in `crates/screens/src/pages`.
2. Add its address to the enum `Place`.

A tab that belongs to one device, such as a terminal or the output of a printer, implements the trait `DeviceTab`.

The page "Configuration" gets its properties from the emulator. Thus it also shows the properties of a newer emulator. The table `NAMES` in `configuration.rs` gives them better names.

The parts that the pages share, such as buttons, fields and tables, are in `parts.rs`. The colors are in `theme.rs`. Use text or an icon together with each color that has a meaning.

Tables and the log draw only the visible rows.

## Terminal

The directory `crates/screens/src/terminal` contains the tab for a 3270 terminal. [PCOMM-rs](https://github.com/OpenPCOMM/PCOMM-rs) does the protocol, the screen and the keyboard state. Its crate `openpcomm-core` has no window and no network:

| Part | Task |
| --- | --- |
| `Host::open_terminal` | Opens the connection to the terminal port |
| `openpcomm_core` | Reads the 3270 data, and makes the answers |
| `view.rs` | Draws the cells |
| `keys.rs` | Connects the keys of the computer to the keys of the terminal |

The terminal gives the device number to the emulator as the LU name. Thus the user gets the selected device.

`Cargo.toml` contains a fixed commit of PCOMM-rs, because its interface can change. Terminals do not operate in a browser yet, because the library needs `std::time::Instant`.

## Tests

```
cargo test --workspace
```

The tests of `gui-screens` click on the parts of the window by their accessible names, and a substitute answers as the emulator. They do not need a display.

Some tests use the real emulator. Give its path, and add `--include-ignored`:

```
HYPERHYPERION=/path/of/hyperhyperion cargo test --workspace -- --include-ignored
```

For a pull request, CI tests only the changed crates and the crates that use them. `scripts/changed_crates.py` selects them. On `main`, CI tests all crates.

## Packages

After each merge to `main`, CI makes these files and puts them in the [latest build](https://github.com/HyperHyperion/gui/releases/tag/latest):

| File | Script |
| --- | --- |
| `hyperhyperion-gui-x86_64-pc-windows-msvc.zip` | `scripts/package_desktop.py` |
| `hyperhyperion-web.zip` | `scripts/package_web.py` |

Each file contains the license, the address of the source code, and the licenses of the libraries and the fonts. `scripts/notices.py` writes them with the tool [cargo-about](https://github.com/EmbarkStudios/cargo-about). If a library has a license that is not in `about.toml`, the package job fails. Before you add a license to this file, read the [licensing details](LICENSING.md).

The Windows program contains the C runtime library. `.cargo/config.toml` selects this.
