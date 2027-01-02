#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
"""Build the web version, and write its files to a directory.

Usage: package_web.py DIRECTORY

The directory is the one for the command `httproot` of the emulator. The program needs the target
`wasm32-unknown-unknown` of Rust, `wasm-bindgen` in the version of `Cargo.lock`, and `cargo-about`.
"""

import shutil
import sys
from pathlib import Path

from notices import ROOT, metadata, run, write_notices

TARGET = "wasm32-unknown-unknown"


def package(directory):
    """Build all files of the web version.

    directory: receives the files. The function makes it if it does not exist.
    """
    run("cargo", "build", "--locked", "-p", "gui-web", "--profile", "web", "--target", TARGET)
    program = Path(metadata()["target_directory"]) / TARGET / "web" / "gui_web.wasm"
    shutil.copytree(ROOT / "crates/web/site", directory, dirs_exist_ok=True)
    run("wasm-bindgen", "--target", "web", "--no-typescript", "--remove-name-section", "--out-dir", str(directory), str(program))
    write_notices("web", TARGET, directory)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    package(Path(sys.argv[1]).resolve())
