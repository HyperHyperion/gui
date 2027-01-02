# Development

This document tells how the GUI is built, and how to test it.

## Crates

| Crate | Contents | Operates in a browser |
| --- | --- | --- |
| `gui-protocol` | The requests, the answers and the events of the [control interface](https://github.com/HyperHyperion/core/blob/main/docs/CONTROL.md) | Yes |
| `gui-model` | The state of a machine: devices, CPUs, log, and the things that the operating system needs | Yes |
| `gui-link` | The connections of the desktop program: a process or a TCP port | No |

A crate that operates in a browser must not use files, processes, sockets, threads or the clock of `std`. For the time, use the crate `web-time`.

## Conversation with the emulator

`gui_protocol::Client` sends requests and returns immediately. It gets its connection through the trait `Transport`, which carries JSON texts. `gui_link::Link` is the transport of the desktop program.

`gui_model::Machine` owns the client. Call `Machine::update` before you draw. It reads the new messages, and asks for the CPUs and the devices each second, because the control interface has no events for their changes.

The model finds requests of MVS in the lines of its console:

| Message | Meaning |
| --- | --- |
| `IEA101A` | MVS asks for the system parameters. |
| `IEF233A M`, `IEC501A M` | MVS asks for a tape. |
| `*01 text` | A program waits for the reply 1. |

## Tests

```
cargo test --workspace
```

Some tests use the real emulator. Give its path, and add `--include-ignored`:

```
HYPERHYPERION=/path/of/hyperhyperion cargo test --workspace -- --include-ignored
```

For a pull request, CI tests only the changed crates and the crates that use them. `scripts/changed_crates.py` selects them. On `main`, CI tests all crates.
