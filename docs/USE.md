# Use

This document tells how to get and start the desktop program.

## Get the program for Windows

1. Get `hyperhyperion-gui-x86_64-pc-windows-msvc.zip` from the [latest build](https://github.com/HyperHyperion/gui/releases/tag/latest), and extract it.
2. Get `hyperhyperion-x86_64-pc-windows-msvc.zip` from the [latest build of the emulator](https://github.com/HyperHyperion/core/releases/tag/latest), and extract it.
3. Copy `hyperhyperion.exe` and `wintun.dll` into the directory of `hyperhyperion-gui.exe`.
4. Start `hyperhyperion-gui.exe`.

The program is for 64-bit Intel and AMD processors, and needs a graphics driver with OpenGL. It has no digital signature. Thus Windows can show a warning at the first start.

For Linux and macOS, build the program.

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

## Make a new machine

On the first screen, select "Make a new machine". The form writes the file `HyperHyperion/NAME/machine.toml` in your home directory, and starts the machine. Then the window shows the page "Add a device" for the first disk.

HyperHyperion does not contain an operating system. Use your own disk files.

## Change a machine

| Task | Page |
| --- | --- |
| Add a device, or make an empty disk or tape | "Devices", then "Add a device" |
| Remove a device | "Devices": select the device |
| Change the CPUs, the storage, the clock or the ports | "Configuration" |

Some changes need stopped CPUs. Then the page shows a button that stops them.

If the window started the emulator, a change can also go to the configuration file. The emulator writes the complete file again. The new file does not have the comments, the variables and the included files of the old one. The first time, the window copies the old file to a file with the additional extension `.old`.

For a Hyperion configuration file, this function is off until you select it.

New files are in the directory of the machine, if you do not type a path.

## Read the output of a printer

On the page "Devices", select a printer or a card punch, and then "Show the output". The tab shows new lines immediately while you are at the end of the text. For a large file, it shows the last 4 MB.

## Connect to an emulator that runs

Start the emulator with its [control interface](https://github.com/HyperHyperion/core/blob/main/docs/CONTROL.md) on a TCP port. Then type the address and the token on the first screen.

If you close the window, an emulator that the window started ends. An emulator that you connected to continues.

## Start a system for Hyperion

The program accepts Hyperion configuration files. The file names in a configuration are relative to the directory of the file. If this directory has the name `conf`, they are relative to the directory above it, as in TK4-.

The emulator gets the environment variables of the program, such as `HERCULES_RC`. For TK4-, this command starts MVS without questions:

```
HERCULES_RC=scripts/ipl.rc hyperhyperion-gui tk4-/conf/tk4-.cnf
```

## Use a terminal

On the page "Terminals", select a free device and open the terminal. Each terminal has its own tab. These are its keys:

| Key | Function |
| --- | --- |
| F1 to F12 | PF1 to PF12 |
| Shift and F1 to F12 | PF13 to PF24 |
| Alt and 1, 2 or 3 | PA1, PA2 or PA3 |
| Page Up, Page Down | PF7, PF8 |
| Esc, or Ctrl+R | Reset |
| Ctrl+L | Clear |
| Ctrl+A | Attention |
| Ctrl+S | System request |
| Ctrl+E | Erase to the end of the field |
| Ctrl+U | Erase all input |
| Ctrl+D | Duplicate |
| Ctrl+F | Field mark |
| Shift+Enter | New line |
| End | The end of the field |
| Ctrl and an arrow key | The next or the previous word |
| Ctrl+C, Ctrl+V | Copy, paste |

Move the mouse with the button pressed to select text. Without a selection, Ctrl+C copies the complete screen.

Ctrl+Tab opens the next tab of the window.
