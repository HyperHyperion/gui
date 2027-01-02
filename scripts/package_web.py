#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
"""Build the web version, and write its files to a directory.

Usage: package_web.py DIRECTORY

The directory is the one for the command `httproot` of the emulator. The program needs the target
`wasm32-unknown-unknown` of Rust, and `wasm-bindgen` in the version of `Cargo.lock`.
"""

import json
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TARGET = "wasm32-unknown-unknown"


def run(*command):
    """Run a command in the repository. command: the program and its arguments."""
    subprocess.run(command, check=True, cwd=ROOT)


def package(directory):
    """Build all files of the web version.

    directory: receives the files. The function makes it if it does not exist.
    """
    run("cargo", "build", "--locked", "-p", "gui-web", "--profile", "web", "--target", TARGET)
    metadata = subprocess.run(
        ["cargo", "metadata", "--no-deps", "--format-version", "1"],
        check=True, capture_output=True, text=True, cwd=ROOT,
    )
    target = Path(json.loads(metadata.stdout)["target_directory"])
    program = target / TARGET / "web" / "gui_web.wasm"
    shutil.copytree(ROOT / "crates/web/site", directory, dirs_exist_ok=True)
    run("wasm-bindgen", "--target", "web", "--no-typescript", "--remove-name-section", "--out-dir", str(directory), str(program))
    shutil.copy(ROOT / "LICENSE", directory / "LICENSE.txt")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    package(Path(sys.argv[1]).resolve())
