#!/usr/bin/env python3
"""A `RUSTC_WRAPPER` that names the PSP's crates alike in every folder.

Cargo mixes the absolute path of a crate outside the workspace, so all of `crates/`, into
`-C metadata`. That is part of every symbol's name, and the compiler's order and inlining go
by those: the same code in another folder gave functions of other sizes, which `race/places.txt`
then did not fit. Here the value is made from what the crate is instead of where it lies.
`PSP_RUSTC_WRAPPER` is the wrapper the machine has set up, called in turn.
"""

import hashlib
import os
import sys


def stable(args):
    if not any("mipsel-sony-psp" in arg for arg in args):
        return args
    what = [os.environ.get("CARGO_PKG_VERSION", "")]
    for before, arg in zip([""] + args, args):
        if before in ("--crate-name", "--crate-type", "--cfg", "--edition"):
            what.append(arg)
        elif arg == "force-unstable-if-unmarked":
            what.append("std")
    name = hashlib.sha256("\n".join(what).encode()).hexdigest()[:16]
    return [f"metadata={name}" if arg.startswith("metadata=") else arg for arg in args]


command = stable(sys.argv[1:])
if os.environ.get("PSP_RUSTC_WRAPPER"):
    command.insert(0, os.environ["PSP_RUSTC_WRAPPER"])
os.execvp(command[0], command)
