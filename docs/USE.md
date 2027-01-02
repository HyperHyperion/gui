# Use

This document tells how to build and start the desktop program.

## Build

Install [Rust](https://rustup.rs). Then build the program:

```
cargo build --release -p gui-desktop
```

The program is `target/release/hyperhyperion-gui`.

On Linux, the program needs OpenGL and the X11 or Wayland libraries of a usual desktop. For X11, the package `libxkbcommon-x11-0` must be installed. To choose files with a dialog, the program uses the desktop portal (`xdg-desktop-portal`).

## Start

```
hyperhyperion-gui [CONFIGURATION]
```

With a configuration file, the program starts this machine immediately. Without it, the first screen shows the last 8 machines.

The program searches for the emulator in this sequence:

1. The path in the environment variable `HYPERHYPERION`
2. The file `hyperhyperion` in the directory of the program
3. The directories in `PATH`

The list of machines is the file `hyperhyperion/machines.txt` in the directory for settings of the user.

## Connect to an emulator that runs

Start the emulator with its [control interface](https://github.com/HyperHyperion/core/blob/main/docs/CONTROL.md) on a TCP port. Then type the address and the token on the first screen.

If you close the window, an emulator that the window started ends. An emulator that you connected to continues.
