# Support Element in the browser

This document tells how to use the web version of the Support Element, and how it is built. The web version has the screens of the desktop program.

## Use the page

1. Get `hyperhyperion-web.zip` from the [latest build](https://github.com/HyperHyperion/gui/releases/tag/latest), and extract it.
2. Put these statements into the configuration file of the machine, with the path of the directory:

   ```
   http root /path/of/hyperhyperion-web
   httpport 8081
   ```

3. Start the emulator, and open `http://localhost:8081/`.

The page controls the machine of this emulator only. If the emulator stops, the page connects again after you start it. File names in the page are names on the computer of the emulator.

The page can open 3270 terminals, as [Use a terminal](USE.md#use-a-terminal) tells. The data go through the web server. Thus the page does not need the terminal port, and the port does not have to be open to other computers. To paste text, press Ctrl+V.

To use the page from a different computer, set a password: `httpport 8081 auth user password`. The data are not encrypted. Thus use a tunnel, such as SSH, or a different server that adds encryption. The [web server](https://github.com/HyperHyperion/core/blob/main/docs/WEB.md) has more rules.

**CAUTION: a person who can open the page can use all operator commands.**

## Design

| Part | Task |
| --- | --- |
| Web server of the emulator | Gives the files of the page, examines the password, and opens the WebSockets `/control` and `/terminal` |
| `crates/web/site` | The page. It loads the program and shows a message if this is not possible. |
| `crates/web` (`gui-web`) | Starts the screens in a canvas. `WebTransport` carries the messages of the control interface as text, and the Telnet data of a terminal as bytes. Each terminal has its own WebSocket. |

The page and the emulator have different licenses. Thus the emulator does not contain the page. It only reads the files from the directory.

## Build

Install the target of Rust and the tools `wasm-bindgen` and `cargo-about`. The tool `wasm-bindgen` must have the version of `wasm-bindgen` in `Cargo.lock`:

```
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.132 --locked
cargo install cargo-about --features cli --locked
python3 scripts/package_web.py hyperhyperion-web
```

CI publishes the page after each merge to `main`.
