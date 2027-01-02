#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
"""Build the desktop program for Windows, and put it in a ZIP file with its licenses.

Usage: package_desktop.py DIRECTORY

The directory receives the file `hyperhyperion-gui-x86_64-pc-windows-msvc.zip`. Use this script on
Windows. It needs the tool `cargo-about`.
"""

import shutil
import sys
import tempfile
from pathlib import Path

from notices import metadata, run, write_notices

TARGET = "x86_64-pc-windows-msvc"
# The name has no version. Thus the download address stays the same.
NAME = f"hyperhyperion-gui-{TARGET}"


def package(directory):
    """Build the program and write the ZIP file.

    directory: receives the file. The function makes it if it does not exist.
    """
    run("cargo", "build", "--locked", "--release", "-p", "gui-desktop", "--target", TARGET)
    program = Path(metadata()["target_directory"]) / TARGET / "release" / "hyperhyperion-gui.exe"
    directory.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as work:
        contents = Path(work) / NAME
        contents.mkdir()
        shutil.copy(program, contents)
        write_notices("desktop", TARGET, contents)
        print(shutil.make_archive(str(directory / NAME), "zip", work, NAME))


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    package(Path(sys.argv[1]).resolve())
