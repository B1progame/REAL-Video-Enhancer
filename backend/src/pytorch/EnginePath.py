"""Where TensorRT engine files are written.

Engine names include the model, GPU, library versions and input shape, so they
can be very long. Windows refuses paths over 260 characters unless long paths
are switched on, which they usually are not.
"""

import hashlib
import os

# Leaves room below Windows' 260 limit for the drive prefix and the terminator.
MAX_PATH_LENGTH = 230


def engine_path(parent: str, name: str, appendix: str, windows: bool | None = None) -> str:
    windows = os.name == "nt" if windows is None else windows
    separator = "\\" if windows else "/"
    path = parent.rstrip("\\/") + separator + name + appendix
    if not windows or len(path) <= MAX_PATH_LENGTH:
        return path
    # Keep the start of the name for people, a hash so engines stay distinct, and
    # the tail the old-engine cleanup looks for.
    digest = hashlib.sha1(name.encode("utf-8")).hexdigest()[:12]
    marker = f"_{digest}_tensorrt{appendix}"
    room = max(16, MAX_PATH_LENGTH - len(parent.rstrip("\\/")) - 1 - len(marker))
    return parent.rstrip("\\/") + separator + name[:room] + marker
