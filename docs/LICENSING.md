# Licensing details

## License

The GUI is under the [GNU Affero General Public License, version 3 only](../LICENSE). The SPDX identifier is `AGPL-3.0-only`. A [commercial license](../COMMERCIAL.md) is an alternative.

Put this line at the top of each source file:

```rust
// SPDX-License-Identifier: AGPL-3.0-only
```

Put this field in the `[package]` section of each `Cargo.toml` file:

```toml
license = "AGPL-3.0-only"
```

## The emulator

The [emulator](https://github.com/HyperHyperion/core) is under the Q Public License 1.0, which is not compatible with the AGPL. Obey these rules:

- Do not copy code from the emulator into this repository.
- Do not link the crates of the emulator into the GUI.
- Operate the emulator as a different process. Use only its [control interface](https://github.com/HyperHyperion/core/blob/main/docs/CONTROL.md) and its terminal port.

## Third-party code

All code in the GUI must be permitted under the AGPL and under the commercial license. Before you add code or a library from a different project, make sure that its license permits the two. Code that is available only under the GPL, the LGPL or the AGPL does not.

The fonts Hanken Grotesk and Martian Mono in `crates/screens/fonts` are under the SIL Open Font License 1.1. Their licenses are in the same directory.
