#!/usr/bin/env python3
"""Joins WebP frames of one size into an animated WebP, with Python's standard library only.

Godot saves each frame of a recording as a WebP of its own (`Image.save_webp`); an animation
is those frames' encoded pictures, unchanged, in the container's ANMF chunks under a VP8X
header and an ANIM chunk (https://developers.google.com/speed/webp/docs/riff_container).
Frames identical to the one before are merged into it, so a still moment costs nothing.

Usage: animate_webp.py OUTPUT FRAME... [--fps 8] [--last-ms 1500]
"""

import argparse
import struct
import sys
from pathlib import Path

ANIMATION = 0x02
ALPHA = 0x10
# Frames replace what was there rather than blending onto it, and are not disposed of.
NO_BLEND = 0x02
LONGEST_MS = 0xFFFFFF


class FrameError(ValueError):
    """A frame that is no WebP, or not the size of the others."""


def _chunks(data: bytes):
    """The (fourcc, payload) chunks of a RIFF WEBP file."""
    if len(data) < 12 or data[:4] != b"RIFF" or data[8:12] != b"WEBP":
        raise FrameError("not a WebP file")
    at = 12
    while at + 8 <= len(data):
        fourcc = data[at : at + 4]
        (size,) = struct.unpack("<I", data[at + 4 : at + 8])
        payload = data[at + 8 : at + 8 + size]
        if len(payload) != size:
            raise FrameError(f"chunk {fourcc!r} cut short")
        yield fourcc, payload
        at += 8 + size + (size & 1)


def _chunk(fourcc: bytes, payload: bytes) -> bytes:
    return fourcc + struct.pack("<I", len(payload)) + payload + (b"\0" if len(payload) & 1 else b"")


def _u24(value: int) -> bytes:
    return struct.pack("<I", value)[:3]


def _size(fourcc: bytes, payload: bytes) -> tuple[int, int]:
    if fourcc == b"VP8 ":
        if len(payload) < 10 or payload[3:6] != b"\x9d\x01\x2a":
            raise FrameError("lossy frame without its start code")
        width, height = struct.unpack("<HH", payload[6:10])
        return width & 0x3FFF, height & 0x3FFF
    if fourcc == b"VP8L":
        if len(payload) < 5 or payload[0] != 0x2F:
            raise FrameError("lossless frame without its signature")
        (bits,) = struct.unpack("<I", payload[1:5])
        return (bits & 0x3FFF) + 1, ((bits >> 14) & 0x3FFF) + 1
    raise FrameError(f"no picture in {fourcc!r}")


def frame(data: bytes) -> tuple[tuple[int, int], bytes, bool]:
    """A still WebP's size, its picture's chunks as an ANMF carries them, and whether it has
    an alpha channel."""
    picture = b""
    size = None
    alpha = False
    for fourcc, payload in _chunks(data):
        if fourcc == b"ANIM" or fourcc == b"ANMF":
            raise FrameError("already an animation")
        if fourcc == b"ALPH":
            alpha = True
            picture += _chunk(fourcc, payload)
        elif fourcc in (b"VP8 ", b"VP8L"):
            size = _size(fourcc, payload)
            alpha = alpha or fourcc == b"VP8L"
            picture += _chunk(fourcc, payload)
    if size is None:
        raise FrameError("no picture")
    return size, picture, alpha


def animate(frames: list[bytes], frame_ms: int, last_ms: int = 0) -> bytes:
    """An endlessly looping animation of `frames`, each shown `frame_ms`, the last `last_ms`
    longer, so the loop pauses before it starts again."""
    if not frames:
        raise FrameError("no frames")
    shown: list[tuple[bytes, int]] = []
    canvas = None
    alpha = False
    for data in frames:
        size, picture, has_alpha = frame(data)
        if canvas is None:
            canvas = size
        elif size != canvas:
            raise FrameError(f"frame of {size}, not {canvas} like the first")
        alpha = alpha or has_alpha
        if shown and shown[-1][0] == picture:
            shown[-1] = (picture, shown[-1][1] + frame_ms)
        else:
            shown.append((picture, frame_ms))
    shown[-1] = (shown[-1][0], shown[-1][1] + last_ms)
    width, height = canvas
    body = _chunk(
        b"VP8X",
        bytes([ANIMATION | (ALPHA if alpha else 0), 0, 0, 0]) + _u24(width - 1) + _u24(height - 1),
    )
    # A transparent background, looping for ever.
    body += _chunk(b"ANIM", b"\0\0\0\0" + struct.pack("<H", 0))
    for picture, duration in shown:
        header = _u24(0) + _u24(0) + _u24(width - 1) + _u24(height - 1)
        header += _u24(min(duration, LONGEST_MS)) + bytes([NO_BLEND])
        body += _chunk(b"ANMF", header + picture)
    return b"RIFF" + struct.pack("<I", 4 + len(body)) + b"WEBP" + body


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("output", type=Path)
    parser.add_argument("frames", type=Path, nargs="+")
    parser.add_argument("--fps", type=float, default=8.0)
    parser.add_argument("--last-ms", type=int, default=1500)
    args = parser.parse_args(argv)
    frames = [path.read_bytes() for path in sorted(args.frames)]
    try:
        animation = animate(frames, round(1000 / args.fps), args.last_ms)
    except FrameError as error:
        print(f"animate_webp: {error}", file=sys.stderr)
        return 1
    args.output.write_bytes(animation)
    print(f"{args.output}: {len(frames)} frames, {len(animation) // 1024} KiB")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
