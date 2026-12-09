"""The WebP joiner keeps every frame's picture as encoded and times them as asked."""

import struct
import unittest

from animate_webp import FrameError, animate


def still(width, height, marker=b"x"):
    """A still lossless WebP of `width` × `height`; its picture data is a stand-in."""
    bits = (width - 1) | ((height - 1) << 14)
    payload = b"\x2f" + struct.pack("<I", bits) + marker
    chunk = b"VP8L" + struct.pack("<I", len(payload)) + payload + b"\0" * (len(payload) & 1)
    return b"RIFF" + struct.pack("<I", 4 + len(chunk)) + b"WEBP" + chunk


def chunks(data):
    at, found = 12, []
    while at < len(data):
        fourcc = data[at : at + 4]
        (size,) = struct.unpack("<I", data[at + 4 : at + 8])
        found.append((fourcc, data[at + 8 : at + 8 + size]))
        at += 8 + size + (size & 1)
    return found


def u24(data):
    return int.from_bytes(data, "little")


class AnimateTests(unittest.TestCase):
    def test_frames_play_in_order_at_the_frame_rate_and_loop_for_ever(self):
        frames = [still(300, 480, bytes([n])) for n in range(3)]
        animation = animate(frames, 125, last_ms=1000)
        self.assertEqual(animation[:4], b"RIFF")
        self.assertEqual(struct.unpack("<I", animation[4:8])[0], len(animation) - 8)
        found = chunks(animation)
        self.assertEqual([fourcc for fourcc, _ in found], [b"VP8X", b"ANIM"] + [b"ANMF"] * 3)
        header = found[0][1]
        self.assertTrue(header[0] & 0x02, "marked as an animation")
        self.assertEqual((u24(header[4:7]) + 1, u24(header[7:10]) + 1), (300, 480))
        self.assertEqual(struct.unpack("<H", found[1][1][4:6])[0], 0, "loops for ever")
        durations = [u24(payload[12:15]) for _, payload in found[2:]]
        self.assertEqual(durations, [125, 125, 1125], "the last frame holds the loop's pause")
        for n, (_, payload) in enumerate(found[2:]):
            self.assertIn(bytes([n]), payload[16:], "each frame's picture, unchanged")

    def test_a_frame_like_the_one_before_lengthens_it(self):
        frames = [still(4, 4, b"a"), still(4, 4, b"a"), still(4, 4, b"b")]
        found = chunks(animate(frames, 100))
        durations = [u24(payload[12:15]) for fourcc, payload in found if fourcc == b"ANMF"]
        self.assertEqual(durations, [200, 100])

    def test_frames_must_share_one_size(self):
        with self.assertRaises(FrameError):
            animate([still(4, 4), still(5, 4)], 100)

    def test_only_webp_frames_are_taken(self):
        with self.assertRaises(FrameError):
            animate([b"\x89PNG\r\n\x1a\n" + b"\0" * 20], 100)
        with self.assertRaises(FrameError):
            animate([], 100)


if __name__ == "__main__":
    unittest.main()
