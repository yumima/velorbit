"""Draws Velorbit's mark and wordmark as SVG (R338), and the loading spinner's drawing.

The name is velo + orbit. The wordmark spells it vel·oo·rbit: the two o's are a bicycle's
wheels, joined by its frame, the shared o of velo and orbit drawn twice. The mark is that
bicycle alone on a rounded tile, the app's icon. Everything is monoline geometry with round
ends, x-height 100 units on a baseline at 0, so every size and colour comes from one source.
Rerun after changing the geometry:

    python3 scripts/brand/velorbit.py
"""

from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
BRAND = ROOT / "docs" / "brand"
APP_BRAND = ROOT / "app" / "assets" / "brand"

# Light backgrounds take the dark ink, dark ones the light ink; the frame is the app's accent.
INK = {"light": "#111418", "dark": "#F2F4F7"}
ACCENT = {"light": "#0A9BF5", "dark": "#2EB0FF"}

STROKE = 16.0  # the letters' and the wheels' line
FRAME = 12.0  # the bicycle's tubes, a little lighter than the letters
X = 100.0  # x-height
ASC = 150.0  # ascenders: l, b, t
GAP = 22.0  # between letters
R = X / 2  # a letter o's, and a wheel's, radius to the middle of its line


def num(value):
    return f"{value:.2f}".rstrip("0").rstrip(".")


def line(*points):
    return "M" + " L".join(f"{num(x)} {num(y)}" for x, y in points)


def arc_path(cx, cy, r, start, end):
    """An arc of the circle (cx, cy, r) from angle `start` to `end`, degrees, clockwise on
    screen (y down), as a path."""
    import math

    def at(a):
        t = math.radians(a)
        return cx + r * math.cos(t), cy + r * math.sin(t)

    sweep = (end - start) % 360 or 360
    (x0, y0), (x1, y1) = at(start), at(end)
    large = 1 if sweep > 180 else 0
    if sweep == 360:
        xm, ym = at(start + 180)
        return (
            f"M{num(x0)} {num(y0)} A{num(r)} {num(r)} 0 1 1 {num(xm)} {num(ym)}"
            f" A{num(r)} {num(r)} 0 1 1 {num(x0)} {num(y0)}"
        )
    return f"M{num(x0)} {num(y0)} A{num(r)} {num(r)} 0 {large} 1 {num(x1)} {num(y1)}"


def letters():
    """The wordmark's strokes, (path, role), and its width. Baseline y = 0, x-height y = -X."""
    paths = []
    x = 0.0

    def ink(d):
        paths.append((d, "ink"))

    # v
    ink(line((x, -X), (x + 42, 0), (x + 84, -X)))
    x += 84 + GAP
    # e: a circle open at the lower right, with its bar
    cx = x + R
    ink(arc_path(cx, -R, R, 30, 360))
    ink(line((x, -R), (x + 2 * R, -R)))
    x += 2 * R + GAP
    # l
    ink(line((x, -ASC), (x, 0)))
    x += GAP
    # oo: the bicycle, its wheels on the baseline.
    rear = (x + R, -R)
    paths += bike_parts(rear, 1.0)
    front = (rear[0] + WHEELBASE, -R)
    x = front[0] + R + GAP
    # r
    ink(line((x, -X), (x, 0)))
    ink(arc_path(x + R * 0.9, -X + R * 0.9, R * 0.9, 180, 300))
    x += R * 1.4 + GAP
    # b
    ink(line((x, -ASC), (x, 0)))
    ink(arc_path(x + R, -R, R, 0, 360))
    x += 2 * R + GAP
    # i, with its dot
    ink(line((x, -X), (x, 0)))
    paths.append((f"M{num(x)} {num(-X - 34)} h0", "dot"))
    x += GAP
    # t
    ink(line((x + 14, -ASC + 20), (x + 14, -18)) + f" Q{num(x + 14)} 0 {num(x + 38)} 0")
    ink(line((x - 6, -X), (x + 40, -X)))
    x += 40
    return paths, x


def wordmark_svg(theme, margin=24.0, title="Velorbit"):
    paths, width = letters()
    top = -ASC - margin
    height = ASC + 2 * margin
    body = [styled(paths, INK[theme], ACCENT[theme], 1.0)]
    return (
        '<svg xmlns="http://www.w3.org/2000/svg"'
        f' viewBox="{num(-margin)} {num(top)} {num(width + 2 * margin)} {num(height)}"'
        ' role="img" aria-labelledby="title">'
        f'<title id="title">{title}</title>' + "".join(body) + "</svg>\n"
    )


WHEELBASE = 2 * R + 46  # hub to hub: clear space between the wheels, as on a bicycle


def bike_parts(rear, scale, spokes=False):
    """The bicycle as (path, role) strokes: the rear hub at `rear`, `scale` times the
    wordmark's size. The whole bicycle, wheels and frame (stays, tubes, fork, saddle and bar), is
    the accent, so the two o's read as one bicycle against the ink letters.
    It keeps to a road bicycle's lines: the bottom bracket a little below the hubs, the top tube
    level just above the wheels, the seat tube leaning back, the fork forward."""

    def p(x, y):
        return (rear[0] + x * scale, rear[1] + y * scale)

    w = WHEELBASE
    hub_r, hub_f = p(0, 0), p(w, 0)
    bb = p(w * 0.46, 7)
    seat = p(w * 0.33, -R - 6)
    head = p(w * 0.84, -R - 6)
    saddle = p(w * 0.30, -R - 18)
    bar = p(w * 0.86, -R - 20)
    parts = [
        (arc_path(*hub_r, R * scale, 0, 360), "wheel"),
        (arc_path(*hub_f, R * scale, 0, 360), "wheel"),
        (line(hub_r, bb, seat, hub_r), "frame"),
        (line(seat, head, bb), "frame"),
        (line(head, hub_f), "frame"),
        (line(seat, saddle), "frame"),
        (line((saddle[0] - 13 * scale, saddle[1]), (saddle[0] + 11 * scale, saddle[1])), "frame"),
        (line(head, bar, (bar[0] + 12 * scale, bar[1] - 2 * scale)), "frame"),
        (f"M{num(bb[0])} {num(bb[1])} h0", "crank"),
        (f"M{num(hub_r[0])} {num(hub_r[1])} h0", "hub"),
        (f"M{num(hub_f[0])} {num(hub_f[1])} h0", "hub"),
    ]
    if spokes:
        # Three spokes, as on a carbon wheel, drawn at rest: the spinner turns them about the hub.
        inner = (R - STROKE / 2 - 1) * scale
        for hub in (hub_r, hub_f):
            d = " ".join(
                line(hub, (hub[0] + inner * c, hub[1] + inner * s_))
                for c, s_ in ((0, -1), (0.866, 0.5), (-0.866, 0.5))
            )
            parts.insert(2, (d, f"spoke {num(hub[0])} {num(hub[1])}"))
    return parts


def styled(parts, theme_ink, theme_accent, scale):
    out = []
    for d, role in parts:
        if role == "ink":
            colour, width = theme_ink, STROKE
        elif role == "wheel":
            colour, width = theme_accent, STROKE
        elif role == "frame":
            colour, width = theme_accent, FRAME
        elif role == "crank":
            colour, width = theme_accent, FRAME * 1.9
        elif role.startswith("spoke"):
            _, cx, cy = role.split()
            out.append(
                f'<g transform="rotate(0 {cx} {cy})"><path d="{d}" fill="none"'
                f' stroke="{theme_ink}" stroke-width="{num(FRAME * 0.7 * scale)}"'
                ' stroke-linecap="round"/></g>'
            )
            continue
        elif role == "hub":
            colour, width = theme_accent, FRAME * 1.3
        else:  # the i's dot
            colour, width = theme_ink, STROKE * 1.25
        out.append(
            f'<path d="{d}" fill="none" stroke="{colour}" stroke-width="{num(width * scale)}"'
            ' stroke-linecap="round" stroke-linejoin="round"/>'
        )
    return "".join(out)


def mark_svg(theme, tile=True, spokes=True):
    """The app's icon: the bicycle on a rounded tile, 512 units square."""
    size = 512.0
    # The bicycle's extent around its rear hub, in wordmark units.
    left, right = -R - STROKE / 2, WHEELBASE + R + STROKE / 2
    top, bottom = -R - 20 - FRAME / 2, R + STROKE / 2
    scale = (size * 0.74) / (right - left)
    rear = (
        size / 2 - (left + right) / 2 * scale,
        size / 2 - (top + bottom) / 2 * scale,
    )
    on_tile = "dark" if theme == "dark" else "light"
    background = INK["light"] if theme == "dark" else INK["dark"]
    body = styled(bike_parts(rear, scale, spokes), INK[on_tile], ACCENT[on_tile], scale)
    tile_rect = (
        f'<rect width="{num(size)}" height="{num(size)}" rx="112" fill="{background}"/>'
        if tile
        else ""
    )
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {num(size)} {num(size)}"'
        ' role="img" aria-labelledby="title"><title id="title">Velorbit</title>' + tile_rect + body + "</svg>\n"
    )


SPINNER = ROOT / "app" / "ui" / "logo_spinner.gd"


def spinner_const():
    """The spinner's drawing (app/ui/logo_spinner.gd), the mark without its tile, its wheels'
    spokes turned by ANGLE degrees. The app holds it as text, because an exported app keeps an
    SVG only as the picture imported from it."""
    svg = mark_svg("dark", tile=False).strip().replace("rotate(0 ", "rotate(ANGLE ")
    chunks = [svg[i : i + 84] for i in range(0, len(svg), 84)]
    body = "\n\t+ ".join(f"'{c}'" for c in chunks)
    return f"const SVG: String = (\n\t{body}\n)\n"


def write_spinner():
    text = SPINNER.read_text()
    start = text.index("const SVG: String = (")
    end = text.index("\n)\n", start) + 3
    SPINNER.write_text(text[:start] + spinner_const() + text[end:])


def main():
    BRAND.mkdir(parents=True, exist_ok=True)
    APP_BRAND.mkdir(parents=True, exist_ok=True)
    for theme in ("light", "dark"):
        (BRAND / f"velorbit-wordmark-{theme}.svg").write_text(wordmark_svg(theme))
        (BRAND / f"velorbit-logo-{theme}.svg").write_text(mark_svg(theme))
    (APP_BRAND / "velorbit-wordmark-dark.svg").write_text(wordmark_svg("dark"))
    (APP_BRAND / "velorbit-logo-dark.svg").write_text(mark_svg("dark", tile=False))
    (ROOT / "app" / "icon.svg").write_text(mark_svg("dark"))
    write_spinner()


if __name__ == "__main__":
    main()
