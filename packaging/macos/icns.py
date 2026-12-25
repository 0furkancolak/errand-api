#!/usr/bin/env python3
"""Writes icon.icns from PNG files named 16.png to 1024.png.

Usage: icns.py FOLDER_WITH_PNGS icon.icns
"""

import pathlib
import struct
import sys

# The type tells macOS the size, and for the "@2x" types also the density.
SIZE_OF_TYPE = {
    b"icp4": 16,
    b"icp5": 32,
    b"ic07": 128,
    b"ic08": 256,
    b"ic09": 512,
    b"ic10": 1024,
    b"ic11": 32,
    b"ic12": 64,
    b"ic13": 256,
    b"ic14": 512,
}
HEADER_BYTES = 8


def block(kind, content):
    return kind + struct.pack(">I", HEADER_BYTES + len(content)) + content


def main():
    folder, target = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
    images = [block(kind, (folder / f"{size}.png").read_bytes()) for kind, size in SIZE_OF_TYPE.items()]
    target.write_bytes(block(b"icns", b"".join(images)))


main()
