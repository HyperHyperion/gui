# SPDX-License-Identifier: AGPL-3.0-only
"""The license files that each package for users contains.

The tool `cargo-about` must be installed.
"""

import json
import shutil
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REPOSITORY = "https://github.com/HyperHyperion/gui"

SOURCE = """\
HyperHyperion GUI, development build
Commit: {commit}

This build is not a stable release.

The license is the AGPL-3.0-only. See the file LICENSE.txt.
You can get the complete source code of this build without charge:
{repository}/tree/{commit}

The terminal is PCOMM-rs, which has the same license. This is its source code:
{terminal}
"""

INTRODUCTION = """\
This program contains the Rust standard library, which is under the Apache License, version 2.0,
or the MIT license. It also contains PCOMM-rs, and the fonts and the libraries below."""

SEPARATOR = f"\n\n{'=' * 80}\n\n"


def run(*command):
    """Run a command in the repository. command: the program and its arguments."""
    subprocess.run(command, check=True, cwd=ROOT)


def output(*command):
    """Return the output of a command in the repository. command: the program and its arguments."""
    # Without the encoding, Python on Windows uses a different one than cargo and git.
    return subprocess.run(command, check=True, capture_output=True, encoding="utf-8", cwd=ROOT).stdout


def metadata():
    """Return the data of `cargo metadata` about this workspace and its libraries."""
    return json.loads(output("cargo", "metadata", "--locked", "--format-version", "1"))


def library_licenses(crate, target):
    """Return the license texts of the libraries that a program contains.

    crate: the directory of the program in `crates`.
    target: the target of Rust.
    """
    with tempfile.TemporaryDirectory() as work:
        result = Path(work) / "licenses.txt"
        run(
            "cargo", "about", "generate", "--locked", "--fail", "--target", target,
            "--manifest-path", f"crates/{crate}/Cargo.toml", "--output-file", str(result), "about.hbs",
        )
        return result.read_text(encoding="utf-8")


def write_notices(crate, target, directory):
    """Write LICENSE.txt, SOURCE.txt and THIRD-PARTY.txt.

    crate: the directory of the program in `crates`.
    target: the target of Rust.
    directory: receives the files.
    """
    terminal = next(package for package in metadata()["packages"] if package["name"] == "openpcomm-core")
    address, _, revision = terminal["source"].removeprefix("git+").partition("#")
    source = SOURCE.format(
        commit=output("git", "rev-parse", "HEAD").strip(),
        repository=REPOSITORY,
        terminal=f"{address.partition('?')[0]}/tree/{revision}",
    )
    # PCOMM-rs contains parts of other projects, and has one file about them.
    terminal_notices = Path(terminal["manifest_path"]).parents[2] / "THIRD-PARTY.md"
    fonts = sorted((ROOT / "crates/screens/fonts").glob("*LICENSE*"))
    texts = [INTRODUCTION, *(file.read_text(encoding="utf-8").strip() for file in [terminal_notices, *fonts])]
    texts.append(library_licenses(crate, target))

    shutil.copy(ROOT / "LICENSE", directory / "LICENSE.txt")
    (directory / "SOURCE.txt").write_text(source, encoding="utf-8")
    (directory / "THIRD-PARTY.txt").write_text(SEPARATOR.join(texts), encoding="utf-8")
