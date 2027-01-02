#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
"""Print the cargo arguments for the crates that a pull request affects.

Usage: changed_crates.py BASE

The affected crates are the changed ones and all crates that use them. The result is
`--workspace` if a file for all crates changed, and empty if no crate changed.
"""

import json
import subprocess
import sys
from pathlib import Path

COMMON = (".cargo/", "Cargo.toml", "Cargo.lock", ".github/", "scripts/")


def output(*command):
    """Run a command and return its output. command: the program and its arguments."""
    return subprocess.run(command, check=True, capture_output=True, text=True).stdout


def arguments(files, packages, root):
    """Return the cargo arguments.

    files: the changed files, relative to the root.
    packages: the list `packages` of `cargo metadata`.
    root: the directory of the repository.
    """
    if any(file.startswith(COMMON) for file in files):
        return "--workspace"
    folders = {p["name"]: Path(p["manifest_path"]).parent.relative_to(root) for p in packages}
    affected = {name for name, folder in folders.items() if any(folder in Path(f).parents for f in files)}
    size = -1
    while size != len(affected):
        size = len(affected)
        affected |= {p["name"] for p in packages if affected & {d["name"] for d in p["dependencies"]}}
    return " ".join(f"-p {name}" for name in sorted(affected))


if __name__ == "__main__":
    metadata = json.loads(output("cargo", "metadata", "--no-deps", "--format-version", "1"))
    changed = output("git", "diff", "--name-only", f"{sys.argv[1]}...HEAD").splitlines()
    print(arguments(changed, metadata["packages"], Path(metadata["workspace_root"])))
