"""Builds the velo^orbit physics paper as HTML (MathML equations, SVG figures) from the JSON the
Rust data programs print (see README.md). Chrome prints it to PDF."""
import base64
import html
import json
import math
import sys

HERE = sys.argv[1]
REPO = sys.argv[2]
OUT = sys.argv[3] if len(sys.argv) > 3 else HERE
D = json.load(open(f"{HERE}/data.json"))
B = json.load(open(f"{HERE}/bedoin.json"))
L = json.load(open(f"{HERE}/loop.json"))["loop"]
SH = json.load(open(f"{HERE}/shift.json"))
LN = json.load(open(f"{HERE}/learn.json"))
TR = json.load(open(f"{HERE}/trim.json"))
# The closed loop as velo^orbit 0.9.7 rode it, before R382 (speed from cadence and gear at any
# difficulty) and R400 (trainer power at the hub); kept to compare.
L0 = {(r["difficulty"], r["bike"], r["mode"], r["power"]): r for r in json.load(open(f"{HERE}/loop_before.json"))["loop"]}
# Before R400 a trainer's hub power was taken as the pedals' (the 0.9.7 loop's "power_hub").
twice = (L0[(100.0, "default", "power_hub", 200.0)]["time_s"] / L0[(100.0, "default", "power_crank", 200.0)]["time_s"] - 1) * 100

C = ["#257de0", "#f47230", "#00b894", "#f2a600", "#ee7fac"]
DASH = ["", "6 3", "2 3", "8 3 2 3", "1 2"]
INK, MUTED, GRID = "#191919", "#666666", "#e4e4e4"

fig_no = [0]
tab_no = [0]


def esc(t):
    return html.escape(str(t))


def figure(svg, caption):
    fig_no[0] += 1
    return f'<figure>{svg}<figcaption><b>Figure {fig_no[0]}.</b> {caption}</figcaption></figure>'


def table(head, rows, caption, cls=""):
    tab_no[0] += 1
    h = "".join(f"<th>{c}</th>" for c in head)
    b = "".join("<tr>" + "".join(f"<td>{c}</td>" for c in r) + "</tr>" for r in rows)
    return (f'<table class="{cls}"><caption><b>Table {tab_no[0]}.</b> {caption}</caption>'
            f"<thead><tr>{h}</tr></thead><tbody>{b}</tbody></table>")


def nice_ticks(lo, hi, n=6):
    span = hi - lo
    step = 10 ** math.floor(math.log10(span / n))
    for m in (1, 2, 2.5, 5, 10):
        if span / (step * m) <= n:
            step *= m
            break
    t = math.ceil(lo / step) * step
    out = []
    while t <= hi + 1e-9:
        out.append(round(t, 10))
        t += step
    return out


def hms(t):
    t = round(t)
    return f"{t//3600}:{(t%3600)//60:02d}:{t%60:02d}"


def fmt(v):
    return f"{v:g}" if abs(v) >= 1 or v == 0 else f"{v:.2g}"


def line_chart(series, xlabel, ylabel, xr, yr, w=640, h=330, labels_at="end", extra="", legend=False):
    """series: list of dict(name, xs, ys, color, dash, width, marker, label_dy)."""
    ml, mr, mt, mb = 58, (24 if legend else 130), (34 if legend else 14), 44
    pw, ph = w - ml - mr, h - mt - mb
    X = lambda x: ml + (x - xr[0]) / (xr[1] - xr[0]) * pw
    Y = lambda y: mt + ph - (y - yr[0]) / (yr[1] - yr[0]) * ph
    s = [f'<svg viewBox="0 0 {w} {h}" width="100%" xmlns="http://www.w3.org/2000/svg" font-family="Inter, Helvetica, Arial, sans-serif">']
    for t in nice_ticks(*yr):
        s.append(f'<line x1="{ml}" x2="{ml+pw}" y1="{Y(t):.1f}" y2="{Y(t):.1f}" stroke="{GRID}" stroke-width="1"/>')
        s.append(f'<text x="{ml-8}" y="{Y(t)+4:.1f}" font-size="11" text-anchor="end" fill="{MUTED}">{fmt(t)}</text>')
    for t in nice_ticks(*xr):
        s.append(f'<text x="{X(t):.1f}" y="{mt+ph+17}" font-size="11" text-anchor="middle" fill="{MUTED}">{fmt(t)}</text>')
    s.append(f'<line x1="{ml}" x2="{ml+pw}" y1="{mt+ph}" y2="{mt+ph}" stroke="{MUTED}" stroke-width="1"/>')
    s.append(f'<text x="{ml+pw/2}" y="{h-6}" font-size="12" text-anchor="middle" fill="{INK}">{esc(xlabel)}</text>')
    s.append(f'<text transform="translate(14 {mt+ph/2}) rotate(-90)" font-size="12" text-anchor="middle" fill="{INK}">{esc(ylabel)}</text>')
    legend_x = [0]
    for i, se in enumerate(series):
        col = se.get("color", C[i % len(C)])
        pts = [(X(x), Y(y)) for x, y in zip(se["xs"], se["ys"]) if y is not None and yr[0] - 1e-9 <= y <= yr[1] + 1e-9]
        if se.get("marker"):
            for px, py in pts[:: se.get("every", 1)]:
                s.append(f'<circle cx="{px:.1f}" cy="{py:.1f}" r="4" fill="{col}" stroke="#fff" stroke-width="2"/>')
        else:
            d = "M" + " L".join(f"{px:.1f},{py:.1f}" for px, py in pts)
            s.append(f'<path d="{d}" fill="none" stroke="{col}" stroke-width="{se.get("width", 2)}" stroke-dasharray="{se.get("dash", DASH[i % len(DASH)])}" stroke-linejoin="round"/>')
        if legend and se.get("name"):
            lx = ml + 8 + legend_x[0]
            s.append(f'<line x1="{lx}" x2="{lx+22}" y1="12" y2="12" stroke="{col}" stroke-width="2.4" stroke-dasharray="{se.get("dash", DASH[i % len(DASH)])}"/>'
                     f'<text x="{lx+27}" y="16" font-size="11" fill="{INK}">{esc(se["name"])}</text>')
            legend_x[0] += 40 + 6.2 * len(se["name"])
        elif se.get("label") is not False and pts:
            lx, ly = pts[-1]
            ly += se.get("label_dy", 0)
            s.append(f'<text x="{lx+6:.1f}" y="{ly+4:.1f}" font-size="11" fill="{INK}">{esc(se["name"])}</text>')
    s.append("</svg>")
    return "".join(s)


def mi(t):
    return f'<math display="inline">{t}</math>'


def mb(t):
    return f'<math display="block">{t}</math>'


def img(path, width="100%"):
    data = base64.b64encode(open(path, "rb").read()).decode()
    return f'<img src="data:image/png;base64,{data}" style="width:{width}"/>'


# ----------------------------------------------------------------------------- figures

def force_diagram():
    w, h = 640, 300
    th = math.radians(14)
    ox, oy = 70, 250
    L = 520
    ex, ey = ox + L * math.cos(th), oy - L * math.sin(th)
    cx, cy = ox + 260 * math.cos(th), oy - 260 * math.sin(th)
    ux, uy = math.cos(th), -math.sin(th)   # along slope (uphill)
    nx, ny = math.sin(th), math.cos(th)    # into slope (down-normal)
    bx, by = cx - nx * 46, cy - ny * 46     # body centre above the road

    def arrow(x1, y1, x2, y2, col, label, lx=0, ly=0):
        a = math.atan2(y2 - y1, x2 - x1)
        hx1, hy1 = x2 - 9 * math.cos(a - 0.4), y2 - 9 * math.sin(a - 0.4)
        hx2, hy2 = x2 - 9 * math.cos(a + 0.4), y2 - 9 * math.sin(a + 0.4)
        return (f'<line x1="{x1:.1f}" y1="{y1:.1f}" x2="{x2:.1f}" y2="{y2:.1f}" stroke="{col}" stroke-width="2.2"/>'
                f'<path d="M{x2:.1f},{y2:.1f} L{hx1:.1f},{hy1:.1f} L{hx2:.1f},{hy2:.1f} Z" fill="{col}"/>'
                f'<text x="{x2+lx:.1f}" y="{y2+ly:.1f}" font-size="12" fill="{INK}">{label}</text>')

    s = [f'<svg viewBox="0 0 {w} {h}" width="100%" xmlns="http://www.w3.org/2000/svg" font-family="Inter, Helvetica, Arial, sans-serif">']
    s.append(f'<path d="M{ox},{oy} L{ex:.1f},{ey:.1f} L{ex:.1f},{oy} Z" fill="#f3f3f3" stroke="{MUTED}"/>')
    s.append(f'<path d="M{ox+60},{oy} A60,60 0 0,0 {ox+60*math.cos(th):.1f},{oy-60*math.sin(th):.1f}" fill="none" stroke="{MUTED}"/>')
    s.append(f'<text x="{ox+68}" y="{oy-6}" font-size="12" fill="{INK}">θ</text>')
    # bike: two wheels and a frame along the slope
    for d in (-34, 34):
        wx, wy = cx + ux * d - nx * 16, cy + uy * d - ny * 16
        s.append(f'<circle cx="{wx:.1f}" cy="{wy:.1f}" r="16" fill="none" stroke="{INK}" stroke-width="2"/>')
    fx1, fy1 = cx - ux * 34 - nx * 16, cy - uy * 34 - ny * 16
    fx2, fy2 = cx + ux * 34 - nx * 16, cy + uy * 34 - ny * 16
    s.append(f'<path d="M{fx1:.1f},{fy1:.1f} L{bx:.1f},{by:.1f} L{fx2:.1f},{fy2:.1f}" fill="none" stroke="{INK}" stroke-width="2"/>')
    s.append(f'<circle cx="{bx:.1f}" cy="{by:.1f}" r="4" fill="{INK}"/>')
    s.append(arrow(bx, by, bx + ux * 120, by + uy * 120, C[0], "F<tspan baseline-shift='sub' font-size='9'>drive</tspan> = ηP/v", 4, -4))
    s.append(arrow(bx, by, bx, by + 105, C[1], "mg", 6, 4))
    s.append(arrow(bx, by, bx - ux * 95, by - uy * 95, C[2], "mg sinθ", -70, 16))
    s.append(arrow(bx - nx * 14, by - ny * 14, bx - nx * 14 - ux * 70, by - ny * 14 - uy * 70, C[3], "½ρC<tspan baseline-shift='sub' font-size='9'>d</tspan>A v²", -100, -4))
    rx, ry = cx - ux * 34, cy - uy * 34
    s.append(arrow(rx, ry, rx - ux * 55, ry - uy * 55, C[4], "C<tspan baseline-shift='sub' font-size='9'>rr</tspan> mg cosθ", -110, 22))
    s.append("</svg>")
    return "".join(s)


def breakdown_chart():
    rows = D["breakdown"]
    parts = [("gravity", "Gravity", C[0]), ("rolling", "Rolling", C[1]), ("air", "Air", C[2]),
             ("bearings", "Bearings", C[3]), ("drivetrain", "Drivetrain", C[4])]
    w, h = 640, 40 + 46 * len(rows) + 40
    ml, mr = 130, 60
    pw = w - ml - mr
    mx = 260
    s = [f'<svg viewBox="0 0 {w} {h}" width="100%" xmlns="http://www.w3.org/2000/svg" font-family="Inter, Helvetica, Arial, sans-serif">']
    for t in range(0, mx + 1, 50):
        x = ml + t / mx * pw
        s.append(f'<line x1="{x:.1f}" x2="{x:.1f}" y1="30" y2="{h-30}" stroke="{GRID}"/><text x="{x:.1f}" y="{h-14}" font-size="11" text-anchor="middle" fill="{MUTED}">{t} W</text>')
    # legend
    lx = ml
    for key, name, col in parts:
        s.append(f'<rect x="{lx}" y="8" width="12" height="12" rx="2" fill="{col}"/><text x="{lx+16}" y="18" font-size="11" fill="{INK}">{name}</text>')
        lx += 22 + 7 * len(name) + 18
    for i, r in enumerate(rows):
        y = 36 + i * 46
        s.append(f'<text x="{ml-8}" y="{y+19}" font-size="12" text-anchor="end" fill="{INK}">{esc(r["label"])}</text>')
        x = ml
        for key, name, col in parts:
            wd = max(r[key], 0) / mx * pw
            if wd > 0.3:
                s.append(f'<rect x="{x:.1f}" y="{y}" width="{max(wd-2,0.6):.1f}" height="26" fill="{col}"/>')
            x += wd
        s.append(f'<text x="{x+6:.1f}" y="{y+18}" font-size="11" fill="{INK}">{r["total"]:.0f} W</text>')
    s.append("</svg>")
    return "".join(s)


def speed_power_chart():
    sp = D["speed_power"]
    names = [("aero", "Aero bars, 0.26 m²"), ("drops", "Drops, 0.30 m²"), ("hoods", "Hoods, 0.32 m²"), ("tops", "Tops, 0.37 m²")]
    series = [dict(name=n, xs=sp["power"], ys=sp[k], label_dy=dy) for (k, n), dy in zip(names, (-8, -2, 8, 10))]
    return line_chart(series, "Power at the pedals (W)", "Steady speed on the flat (km/h)", (50, 600), (15, 55), w=640, h=330)


def speed_grade_chart():
    sg = D["speed_grade"]
    names = [("tt_aero", "TT, aero bars"), ("drops", "Road, drops"), ("default", "Default"),
             ("gravel", "Gravel"), ("mtb", "Mountain, upright")]
    series = [dict(name=n, xs=sg["grade"], ys=sg[k], label_dy=dy) for (k, n), dy in zip(names, (-10, -2, 6, 14, 22))]
    return line_chart(series, "Road grade (%)", "Steady speed at 250 W (km/h)", (-6, 15), (0, 80), w=700, h=330, legend=True)


def trainer_diagram():
    w, h = 660, 250
    box = lambda x, y, bw, bh, t, sub="", col=INK: (
        f'<rect x="{x}" y="{y}" width="{bw}" height="{bh}" rx="8" fill="#fff" stroke="{col}" stroke-width="1.6"/>'
        f'<text x="{x+bw/2}" y="{y+bh/2-(6 if sub else -4)}" font-size="12.5" text-anchor="middle" fill="{INK}" font-weight="600">{t}</text>'
        + (f'<text x="{x+bw/2}" y="{y+bh/2+12}" font-size="11" text-anchor="middle" fill="{MUTED}">{sub}</text>' if sub else ""))
    ar = lambda x1, y1, x2, y2, t="", dy=-6: (
        f'<line x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}" stroke="{MUTED}" stroke-width="1.6" marker-end="url(#a)"/>'
        + (f'<text x="{(x1+x2)/2}" y="{(y1+y2)/2+dy}" font-size="10.5" text-anchor="middle" fill="{MUTED}">{t}</text>' if t else ""))
    s = [f'<svg viewBox="0 0 {w} {h}" width="100%" xmlns="http://www.w3.org/2000/svg" font-family="Inter, Helvetica, Arial, sans-serif">',
         f'<defs><marker id="a" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto"><path d="M0,0 L10,5 L0,10 Z" fill="{MUTED}"/></marker></defs>']
    s.append(box(6, 20, 110, 54, "Rider", "cadence c, torque"))
    s.append(box(146, 20, 130, 54, "Real gear", "42 × 18: rollout R"))
    s.append(box(306, 20, 140, 54, "Flywheel + brake", "v_f = R·c/60", C[0]))
    s.append(box(544, 20, 110, 54, "FTMS", "G′, Crr′, Cw′, w′"))
    s.append(ar(116, 47, 144, 47))
    s.append(ar(276, 47, 304, 47))
    s.append(ar(542, 38, 448, 38, "brake law", -6))
    s.append(ar(448, 60, 542, 60, "P, v_f, c", 16))
    s.append(box(146, 160, 150, 60, "Shifters", "left: chainring, right: cog", C[1]))
    s.append(box(336, 160, 318, 60, "velo^orbit", "virtual gear D, r = D/R, road at u = r·v_f", C[2]))
    s.append(ar(296, 190, 334, 190, "shift"))
    s.append(ar(599, 158, 599, 76, ""))
    s.append(f'<text x="590" y="112" font-size="10.5" text-anchor="end" fill="{MUTED}">G′ = 100·r·s·sinθ, Crr′ = r·s·Crr·cosθ</text>')
    s.append(f'<text x="590" y="126" font-size="10.5" text-anchor="end" fill="{MUTED}">Cw′ = r³·Cw, w′ = w/r</text>')
    s.append("</svg>")
    return "".join(s)


def gear_chart():
    gs = D["gears"]
    w, h = 660, 300
    ml, mr, mt, mb = 52, 16, 24, 54
    pw, ph = w - ml - mr, h - mt - mb
    mx = 10.0
    bw = pw / len(gs)
    s = [f'<svg viewBox="0 0 {w} {h}" width="100%" xmlns="http://www.w3.org/2000/svg" font-family="Inter, Helvetica, Arial, sans-serif">']
    for t in range(0, 11, 2):
        y = mt + ph - t / mx * ph
        s.append(f'<line x1="{ml}" x2="{ml+pw}" y1="{y:.1f}" y2="{y:.1f}" stroke="{GRID}"/><text x="{ml-8}" y="{y+4:.1f}" font-size="11" text-anchor="end" fill="{MUTED}">{t}</text>')
    for i, g in enumerate(gs):
        col = C[0] if g["ring"] == 50 else C[1]
        x = ml + i * bw + 1
        bh = g["dev"] / mx * ph
        y = mt + ph - bh
        s.append(f'<path d="M{x:.1f},{mt+ph} L{x:.1f},{y+4:.1f} Q{x:.1f},{y:.1f} {x+4:.1f},{y:.1f} L{x+bw-6:.1f},{y:.1f} Q{x+bw-2:.1f},{y:.1f} {x+bw-2:.1f},{y+4:.1f} L{x+bw-2:.1f},{mt+ph} Z" fill="{col}"/>')
        s.append(f'<text x="{x+bw/2-1:.1f}" y="{mt+ph+14}" font-size="9.5" text-anchor="middle" fill="{MUTED}">{g["n"]}</text>')
        s.append(f'<text transform="translate({x+bw/2+2:.1f} {mt+ph+22}) rotate(60)" font-size="8.5" fill="{MUTED}">{g["cog"]}</text>')
    s.append(f'<text x="{ml+pw/2}" y="{h-4}" font-size="12" text-anchor="middle" fill="{INK}">Gear number (cog teeth below)</text>')
    s.append(f'<text transform="translate(14 {mt+ph/2}) rotate(-90)" font-size="12" text-anchor="middle" fill="{INK}">Development (m per crank turn)</text>')
    s.append(f'<rect x="{ml+10}" y="6" width="12" height="12" rx="2" fill="{C[1]}"/><text x="{ml+26}" y="16" font-size="11" fill="{INK}">34-tooth inner chainring</text>')
    s.append(f'<rect x="{ml+190}" y="6" width="12" height="12" rx="2" fill="{C[0]}"/><text x="{ml+206}" y="16" font-size="11" fill="{INK}">50-tooth outer chainring</text>')
    y = mt + ph - D["rollout"] / mx * ph
    s.append(f'<line x1="{ml}" x2="{ml+pw}" y1="{y:.1f}" y2="{y:.1f}" stroke="{INK}" stroke-dasharray="5 3"/><text x="{ml+4}" y="{y-5:.1f}" font-size="11" fill="{INK}">Trainer rollout R = {D["rollout"]:.2f} m (42 × 18)</text>')
    s.append("</svg>")
    return "".join(s)


def force_chart():
    f = D["force"]
    series = []
    keys = [("g1", "gear 1 (34×34)"), ("g12", "gear 12 (34×15)"), ("g18", "gear 18 (50×17)"), ("g24", "gear 24 (50×11)")]
    for i, (k, n) in enumerate(keys):
        g = f[k]
        series.append(dict(name=f"{n}, r={g['r']:.2f}", xs=f["v"], ys=g["road"], color=C[i], dash="", label_dy=0))
        series.append(dict(name="", xs=f["v"], ys=g["trainer"], color=C[i], marker=True, every=6, label=False))
        series.append(dict(name="", xs=f["v"], ys=g["naive"], color=C[i], dash="4 3", width=1.4, label=False))
    return line_chart(series, "Flywheel speed v_f (m/s)", "Force at the flywheel (N)", (0, 15), (0, 300), w=660, h=360)


def limit_chart():
    # The FTMS caps as velo^orbit applies them (orqwa_physics::trainer_limited), on the (r, s) plane.
    cw = D["cw"]
    r_cw = (2.55 / cw) ** (1 / 3)
    w, h = 640, 300
    ml, mr, mt, mb = 58, 20, 14, 44
    pw, ph = w - ml - mr, h - mt - mb
    xr, yr = (0, 5), (0.5, 2.5)
    X = lambda x: ml + (x - xr[0]) / (xr[1] - xr[0]) * pw
    Y = lambda y: mt + ph - (y - yr[0]) / (yr[1] - yr[0]) * ph
    s = [f'<svg viewBox="0 0 {w} {h}" width="100%" xmlns="http://www.w3.org/2000/svg" font-family="Inter, Helvetica, Arial, sans-serif">',
         '<defs><pattern id="hatch" width="8" height="8" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><line x1="0" y1="0" x2="0" y2="8" stroke="#ec4647" stroke-width="2" opacity=".45"/></pattern></defs>']
    for t in nice_ticks(*yr):
        s.append(f'<line x1="{ml}" x2="{ml+pw}" y1="{Y(t):.1f}" y2="{Y(t):.1f}" stroke="{GRID}"/><text x="{ml-8}" y="{Y(t)+4:.1f}" font-size="11" text-anchor="end" fill="{MUTED}">{fmt(t)}</text>')
    for t in nice_ticks(*xr):
        s.append(f'<text x="{X(t):.1f}" y="{mt+ph+17}" font-size="11" text-anchor="middle" fill="{MUTED}">{fmt(t)}</text>')
    s.append(f'<rect x="{X(r_cw):.1f}" y="{mt}" width="{X(xr[1])-X(r_cw):.1f}" height="{ph}" fill="url(#hatch)"/>')
    s.append(f'<rect x="{X(r_cw)+6:.1f}" y="{Y(0.62)-13:.1f}" width="236" height="18" fill="#fff"/><text x="{X(r_cw)+10:.1f}" y="{Y(0.62):.1f}" font-size="11.5" fill="{INK}">Wind cap: r³·Cw &gt; 2.55, so r &gt; {r_cw:.2f}</text>')
    # Crr cap r*s*Crr > 0.0255: s = 6.375/r, beyond r=2.5 for s<=2.5
    pts = [(r, 0.0255 / 0.004 / r) for r in [x / 20 for x in range(40, 101)]]
    d = "M" + " L".join(f"{X(r):.1f},{Y(min(sv, 2.5)):.1f}" for r, sv in pts)
    s.append(f'<path d="{d}" fill="none" stroke="{INK}" stroke-width="1.6" stroke-dasharray="5 3"/>')
    s.append(f'<rect x="{X(3.55):.1f}" y="{Y(2.38)-13:.1f}" width="150" height="18" fill="#fff"/><text x="{X(3.6):.1f}" y="{Y(2.38):.1f}" font-size="11" fill="{INK}">Rolling cap: r·s·Crr = 0.0255</text>')
    for i, (lo, hi, name, yv) in enumerate([(0.43, 1.95, "Zwift Cog (42 × 18): gears 1–24", 0.75), (0.82, 3.74, "34 × 28 on the trainer", 1.25), (0.28, 1.27, "53 × 11 on the trainer", 1.75)]):
        s.append(f'<line x1="{X(lo):.1f}" x2="{X(hi):.1f}" y1="{Y(yv):.1f}" y2="{Y(yv):.1f}" stroke="{C[i]}" stroke-width="6" stroke-linecap="round"/>')
        s.append(f'<text x="{X(lo):.1f}" y="{Y(yv)-9:.1f}" font-size="11" fill="{INK}">{name}</text>')
    s.append(f'<text x="{ml+pw/2}" y="{h-6}" font-size="12" text-anchor="middle" fill="{INK}">Gear factor r = D / R</text>')
    s.append(f'<text transform="translate(14 {mt+ph/2}) rotate(-90)" font-size="12" text-anchor="middle" fill="{INK}">Mass factor s = m / m_t</text>')
    s.append("</svg>")
    return "".join(s), r_cw


def shifter_diagram():
    w, h = 660, 210
    s = [f'<svg viewBox="0 0 {w} {h}" width="100%" xmlns="http://www.w3.org/2000/svg" font-family="Inter, Helvetica, Arial, sans-serif">']

    def lever(x, title, up, down, col):
        out = [f'<rect x="{x}" y="20" width="270" height="170" rx="14" fill="#fff" stroke="{MUTED}"/>',
               f'<text x="{x+135}" y="42" font-size="13" font-weight="600" text-anchor="middle" fill="{INK}">{title}</text>',
               f'<path d="M{x+40},70 l24,-16 l24,16 z" fill="{col}"/><text x="{x+100}" y="68" font-size="12" fill="{INK}">{up[0]}</text><text x="{x+100}" y="84" font-size="11" fill="{MUTED}">{up[1]}</text>',
               f'<path d="M{x+40},130 l24,16 l24,-16 z" fill="{col}"/><text x="{x+100}" y="138" font-size="12" fill="{INK}">{down[0]}</text><text x="{x+100}" y="154" font-size="11" fill="{MUTED}">{down[1]}</text>']
        return "".join(out)

    s.append(lever(6, "Left shifter: front derailleur", ("Shift up", "outer chainring, harder"), ("Shift down", "inner chainring, easier"), C[1]))
    s.append(lever(384, "Right shifter: rear derailleur", ("Shift up", "larger cog, easier"), ("Shift down", "smaller cog, harder"), C[0]))
    s.append(f'<text x="330" y="110" font-size="11" text-anchor="middle" fill="{MUTED}">the other</text><text x="330" y="124" font-size="11" text-anchor="middle" fill="{MUTED}">derailleur stays</text>')
    s.append("</svg>")
    return "".join(s)


def calibration_diagram():
    w, h = 660, 218
    steps = [("Flat, 0 %", "10 s settle, 20 s pedalled", "R = median(v / (c/60))"),
             ("Checks", "spread ≤ 6 %, 1 ≤ R ≤ 12 m", "speed and cadence present"),
             ("Climb, 2 %", "10 s settle, 20 s pedalled", "m_t = median((P_t/v − Cw v²) / g(G+Crr))"),
             ("Result", "R kept per trainer id", "m_t if 30–250 kg")]
    s = [f'<svg viewBox="0 0 {w} {h}" width="100%" xmlns="http://www.w3.org/2000/svg" font-family="Inter, Helvetica, Arial, sans-serif">',
         f'<defs><marker id="b" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto"><path d="M0,0 L10,5 L0,10 Z" fill="{MUTED}"/></marker></defs>']
    bw = 150
    for i, (t, a, b) in enumerate(steps):
        x = 8 + i * (bw + 14)
        s.append(f'<rect x="{x}" y="40" width="{bw}" height="96" rx="8" fill="#fff" stroke="{C[i % 5]}" stroke-width="1.8"/>')
        s.append(f'<text x="{x+bw/2}" y="64" font-size="12.5" font-weight="600" text-anchor="middle" fill="{INK}">{esc(t)}</text>')
        s.append(f'<text x="{x+bw/2}" y="88" font-size="10.5" text-anchor="middle" fill="{MUTED}">{esc(a)}</text>')
        s.append(f'<text x="{x+bw/2}" y="108" font-size="9.6" text-anchor="middle" fill="{INK}">{esc(b)}</text>')
        if i < 3:
            s.append(f'<line x1="{x+bw}" y1="88" x2="{x+bw+12}" y2="88" stroke="{MUTED}" stroke-width="1.6" marker-end="url(#b)"/>')
    s.append(f'<text x="330" y="168" font-size="11" text-anchor="middle" fill="{MUTED}">Failure at any step (no speed, no cadence for 20 s, unsteady, implausible) keeps nothing; a dropout restarts the step.</text>')
    s.append(f'<text x="330" y="186" font-size="11" text-anchor="middle" fill="{MUTED}">Only pedalled time counts (cadence ≥ 50 rpm, speed ≥ 1.5 m/s).</text>')
    s.append(f'<text x="330" y="204" font-size="11" text-anchor="middle" fill="{MUTED}">Crr and Cw in m_t as FTMS carries them to the trainer, in steps of 0.0001 and 0.01 kg/m.</text>')
    s.append("</svg>")
    return "".join(s)


def calibration_chart():
    rows = [r for r in D["calibration"] if r["done"] >= 100]
    xs = [r["speed_noise"] * 100 for r in rows]
    series = [
        dict(name="rollout, mean", xs=xs, ys=[r["rollout_mean_err"] for r in rows], label_dy=4),
        dict(name="rollout, 95th pct", xs=xs, ys=[r["rollout_p95"] for r in rows], label_dy=-2),
        dict(name="mass, mean", xs=xs, ys=[r["mass_mean_err"] for r in rows], label_dy=4),
        dict(name="mass, 95th pct", xs=xs, ys=[r["mass_p95"] for r in rows], label_dy=0),
    ]
    return line_chart(series, "Speed noise σ (%); power noise rises with it (Table 6)", "Calibration error (%)", (0, 2.2), (0, 2.5), w=640, h=300)


def shift_chart():
    tr = D["shift"]["trace"]
    t = [p[0] for p in tr]
    series = [dict(name="Cadence × gear (target)", xs=t, ys=[p[3] for p in tr], color=MUTED, dash="2 3", width=1.4),
              dict(name="Speed from cadence and gear", xs=t, ys=[p[2] for p in tr], color=C[1], dash=""),
              dict(name="Speed from power", xs=t, ys=[p[1] for p in tr], color=C[0], dash="6 3")]
    return line_chart(series, "Time (s); shift at 2 s, cadence held at 90 rpm", "Virtual speed (km/h)", (0, 20), (24, 40), w=700, h=300, legend=True)


def accel_chart():
    a = D["accel"]
    series = [dict(name=f"With wheel inertia: 45 km/h in {a['with']['t']:.1f} s", xs=[p[0] for p in a["with"]["trace"]], ys=[p[1] for p in a["with"]["trace"]]),
              dict(name=f"Without: {a['without']['t']:.1f} s", xs=[p[0] for p in a["without"]["trace"]], ys=[p[1] for p in a["without"]["trace"]])]
    return line_chart(series, "Time (s) at 600 W from 20 km/h", "Speed (km/h)", (0, 17), (20, 46), w=700, h=260, legend=True)


# ----------------------------------------------------------------------------- text

modes = {m["name"]: m for m in D["modes"]}
mc = D["calibration"]
gears = D["gears"]
cons = D["consistency"]
lim_svg, r_cw = limit_chart()
mm = D["mapping_check"]

S = []
S.append(f"""
<header>
<h1>Simulating the Road on a Smart Trainer</h1>
<p class="subtitle">Cycling physics, exact virtual shifting, trainer calibration and the simulation modes of velo^orbit</p>
<p class="meta">velo^orbit project · technical paper · December 2026 · the model of velo^orbit 0.10.5</p>
</header>
<section class="abstract"><h2>Abstract</h2>
<p>velo^orbit is an open-source indoor cycling application. It moves a virtual rider along real roads at the speed their power would give
outdoors, and it asks a smart trainer to resist as that road would. This paper sets out the model behind both. We derive the
equation of motion used for the virtual rider (gravity, rolling resistance, aerodynamic drag, bearing friction and wheel inertia, after
Martin et&nbsp;al.), describe how an FTMS trainer brakes its flywheel, and show that virtual shifting can be made <em>exact</em>. The trainer,
turning one real gear, can be given grade, rolling-resistance, wind-coefficient and wind values such that, at every flywheel speed, it brakes
precisely the road's force in any virtual gear. Across {mm['points']:,} test points the mapping agrees to a relative error below
3&nbsp;×&nbsp;10⁻¹⁴. Because no trainer reports the two quantities this mapping needs, its rollout and the mass it brakes
for, we present a one-minute ride-to-calibrate procedure. In a Monte Carlo study it recovers the rollout to about 0.1&nbsp;%.
Without it, velo^orbit learns the rollout while the rider pedals, from the trainer's own speed and cadence. A trainer's power is taken
as measured at its hub, so the chain's loss is counted once. Since velo^orbit 0.10.3 the speed comes from the rider's cadence and gear by
default, and a brake trim holds the trainer to it: it compares the power the trainer measures with the road's at the gear's speed and
scales the resistance until they agree, so the legs cannot turn a gear faster than the rider's power would on the road.
We then compare velo^orbit's simulation modes: the original default rider, a chosen riding position, a fully specified bike
with chainrings and cassette driven by left and right shifters, and an option that takes speed from cadence and gear. We ride each up Mont Ventoux from Bédoin, in a closed loop through velo^orbit's own code, and set out
how realistic each is, how accurate it can be, and what each needs from the rider.</p>
</section>
""")

S.append(f"""<h2>1. Introduction</h2>
<p>A smart trainer replaces the road: it measures the rider's power and cadence and resists through an electromagnetic brake on a flywheel.
An application closes the loop. From the measured power it computes how fast the rider would travel on the virtual road. From the road
under the virtual rider it tells the trainer how hard to brake. Two questions decide whether a ride feels like the road:</p>
<ol><li><b>Speed:</b> is the virtual speed what this power would give this rider on this bike on this road?</li>
<li><b>Resistance:</b> does the trainer brake as this road would, in this gear, at this cadence?</li></ol>
<p>Virtual shifting adds a third. The Zwift Ride frame and similar setups have no derailleurs: the chain stays on one cog (the
Elite Zwift Cog, 42 × 18 in effect), and the shift buttons only send messages. The application must make one real gear feel like
twenty-four. Section&nbsp;2 gives the physics, Section&nbsp;3 the trainer, Section&nbsp;4 the exact shifting map, Section&nbsp;5 the
shifter design, Section&nbsp;6 calibration, Section&nbsp;7 the modes, Section&nbsp;8 a ride up Mont Ventoux in each and Section&nbsp;9 their comparison. Section&nbsp;10 lists the tests that
hold the model to these claims, and Section&nbsp;11 its limits.</p>
""")

S.append(f"""<h2>2. Cycling physics</h2>
<h3>2.1 Forces on the rider</h3>
<p>Along the road, at speed {mi('<mi>v</mi>')} on a slope of angle {mi('<mi>θ</mi>')} (grade {mi('<mi>G</mi><mo>=</mo><mn>100</mn><mo>⁢</mo><mi>tan</mi><mi>θ</mi>')} %), the rider and bike of mass {mi('<mi>m</mi>')} feel
gravity, rolling resistance, aerodynamic drag and the bearings' friction, and are pushed by the drive force at the wheel (Figure&nbsp;1).
Following Martin et&nbsp;al.&nbsp;[1], whose model explained 97&nbsp;% of the variance of measured road power (standard error 2.7&nbsp;W), the power balance is</p>
{mb('<mfrac><mrow><mi>η</mi><mi>P</mi></mrow><mi>v</mi></mfrac><mo>=</mo><mi>m</mi><mi>g</mi><mi>sin</mi><mi>θ</mi><mo>+</mo><msub><mi>C</mi><mi>rr</mi></msub><mi>m</mi><mi>g</mi><mi>cos</mi><mi>θ</mi><mo>+</mo><mfrac><mn>1</mn><mn>2</mn></mfrac><mi>ρ</mi><msub><mi>C</mi><mi>d</mi></msub><mi>A</mi><msup><msub><mi>v</mi><mi>air</mi></msub><mn>2</mn></msup><mo>+</mo><msub><mi>F</mi><mi>b</mi></msub><mo>(</mo><mi>v</mi><mo>)</mo><mo>+</mo><mrow><mo>(</mo><mi>m</mi><mo>+</mo><mfrac><mi>I</mi><msup><mi>r</mi><mn>2</mn></msup></mfrac><mo>)</mo></mrow><mfrac><mrow><mi>d</mi><mi>v</mi></mrow><mrow><mi>d</mi><mi>t</mi></mrow></mfrac>')}
<p>with drivetrain efficiency {mi('<mi>η</mi><mo>=</mo><mn>0.975</mn>')}, air density {mi('<mi>ρ</mi><mo>=</mo><mn>1.225</mn>')} kg/m³ (held fixed: the rider chose that altitude should not change
the air), bearing friction {mi('<msub><mi>F</mi><mi>b</mi></msub><mo>=</mo><mo>(</mo><mn>91</mn><mo>+</mo><mn>8.7</mn><mi>v</mi><mo>)</mo><mo>×</mo><msup><mn>10</mn><mrow><mo>−</mo><mn>3</mn></mrow></msup></mrow>')} N [1], and the two wheels' moment of
inertia {mi('<mi>I</mi><mo>=</mo><mn>0.14</mn>')} kg·m² at rolling radius {mi('<mi>r</mi><mo>=</mo><mi>C</mi><mo>/</mo><mn>2</mn><mi>π</mi>')}. On a 2.105&nbsp;m wheel the inertia acts as
{D['accel']['inertial_extra']:.2f}&nbsp;kg of extra mass when accelerating, and costs nothing at steady speed.</p>
<p><b>Where the power is measured.</b> {mi('<mi>P</mi>')} is the rider's power at the pedals. A power meter at the cranks or pedals measures it
there. A trainer measures the power it brakes at its own hub, after the chain has taken its share: {mi('<msub><mi>P</mi><mi>t</mi></msub><mo>=</mo><mi>η</mi><mi>P</mi>')}.
velo^orbit therefore takes a trainer's power as {mi('<mi>P</mi><mo>=</mo><msub><mi>P</mi><mi>t</mi></msub><mo>/</mo><mi>η</mi>')}, so the drive is {mi('<msub><mi>P</mi><mi>t</mi></msub><mo>/</mo><mi>v</mi>')} and the chain's share
is lost once (R400). Until 0.10.2 a trainer's power entered the equation as {mi('<mi>P</mi>')} and lost {mi('<mn>1</mn><mo>−</mo><mi>η</mi>')} a second time,
which made the Bédoin climb of Section&nbsp;8.3 take {twice:.1f}&nbsp;% longer. The power shown, recorded and uploaded stays what the device measured.</p>
{figure(force_diagram(), "Forces along the road on a climb of angle θ. The drive force is the wheel power ηP over the speed; gravity's component along the slope, rolling resistance and air drag oppose it.")}
<h3>2.2 Integration</h3>
<p>The virtual rider is advanced by explicit Euler steps of at most 50&nbsp;ms (longer frames are split). Below 0.1&nbsp;m/s the drive force is computed
as at 0.1&nbsp;m/s so that {mi('<mi>P</mi><mo>/</mo><mi>v</mi>')} stays finite from standstill, and rolling resistance and bearings never push a stopped rider backwards.
The steady speed at a given power is where the right-hand side, without the acceleration term, equals the drive. velo^orbit solves
it by bisection on {mi('<mi>P</mi><mo>(</mo><mi>v</mi><mo>)</mo>')} (<code>RiderSetup::power_to_hold</code>).</p>
<h3>2.3 Where the power goes</h3>
{figure(breakdown_chart(), "Power to hold a speed for the default rider (75 kg rider, 8 kg road bike, hoods: C<sub>d</sub>A 0.32 m², C<sub>rr</sub> 0.004), by component. On the flat, air takes 83 %; on a 10 % climb gravity takes 92 %. The bearings cost under 2 W.")}
{table(["Parameter", "Symbol", "Value", "Source"], [
    ["Gravity", "g", "9.81 m/s²", ""],
    ["Air density", "ρ", "1.225 kg/m³ (15 °C, sea level, fixed)", "ISA"],
    ["Drivetrain efficiency", "η", "0.975 (measured 0.976)", "[1]"],
    ["Wheel inertia (pair)", "I", "0.14 kg·m²", "[1]"],
    ["Bearing friction", "F<sub>b</sub>", "(91 + 8.7 v)·10⁻³ N", "[1]"],
    ["Drag area, tops / hoods / drops / aero bars", "C<sub>d</sub>A", "0.37 / 0.32 / 0.30 / 0.26 m²", "[4,5,6]"],
    ["Rolling resistance, road / gravel, hybrid / cyclocross / mountain", "C<sub>rr</sub>", "0.004 / 0.006 / 0.007 / 0.009", "[3]"],
    ["Wheel circumference, 700×25c", "C", "2.105 m", "tyre tables"],
], "Model parameters. Drag areas keep the hoods at the 0.32 m² velo^orbit always used and follow the ratios published between positions; individual riders vary more than the steps between positions.")}
""")

S.append(f"""<h2>3. The smart trainer</h2>
<p>A direct-drive trainer carries the bike's chain on its own cassette or, on the Zwift Ride, on a single cog. The flywheel turns at a speed
proportional to cadence: one crank turn rolls the <em>rollout</em> {mi('<mi>R</mi>')}, the real gear's ratio times the wheel
circumference the trainer assumes. For a 42-tooth chainring over the 18-tooth cog, {mi('<mi>R</mi><mo>=</mo><mn>42</mn><mo>/</mo><mn>18</mn><mo>×</mo><mn>2.105</mn><mo>=</mo><mn>4.91</mn>')} m,
and the trainer's reported speed is {mi('<msub><mi>v</mi><mi>f</mi></msub><mo>=</mo><mi>R</mi><mi>c</mi><mo>/</mo><mn>60</mn>')} for cadence {mi('<mi>c</mi>')} rpm.</p>
<p>In FTMS slope simulation [2] the application sends a grade {mi('<msup><mi>G</mi><mo>′</mo></msup>')}, a rolling-resistance coefficient, a wind-resistance
coefficient {mi('<msub><mi>C</mi><mi>w</mi></msub><mo>=</mo><mfrac><mn>1</mn><mn>2</mn></mfrac><mi>ρ</mi><msub><mi>C</mi><mi>d</mi></msub><mi>A</mi>')} and a wind speed {mi('<mi>w</mi>')}, but <em>no rider mass</em>. The trainer brakes</p>
{mb('<msub><mi>F</mi><mi>t</mi></msub><mo>(</mo><msub><mi>v</mi><mi>f</mi></msub><mo>)</mo><mo>=</mo><msub><mi>m</mi><mi>t</mi></msub><mi>g</mi><mrow><mo>(</mo><mfrac><msup><mi>G</mi><mo>′</mo></msup><mn>100</mn></mfrac><mo>+</mo><msubsup><mi>C</mi><mi>rr</mi><mo>′</mo></msubsup><mo>)</mo></mrow><mo>+</mo><msubsup><mi>C</mi><mi>w</mi><mo>′</mo></msubsup><msup><mrow><mo>(</mo><msub><mi>v</mi><mi>f</mi></msub><mo>+</mo><msup><mi>w</mi><mo>′</mo></msup><mo>)</mo></mrow><mn>2</mn></msup>')}
<p>where {mi('<msub><mi>m</mi><mi>t</mi></msub>')} is a mass of the trainer's own (often 75&nbsp;kg, or as set in its app). FTMS limits {mi('<msubsup><mi>C</mi><mi>rr</mi><mo>′</mo></msubsup><mo>≤</mo><mn>0.0255</mn>')}
and {mi('<msubsup><mi>C</mi><mi>w</mi><mo>′</mo></msubsup><mo>≤</mo><mn>2.55</mn>')} kg/m by their encoding, which carries them in steps of 0.0001 and 0.01&nbsp;kg/m
(the grade in steps of 0.01&nbsp;%). The trainer reports its power {mi('<msub><mi>P</mi><mi>t</mi></msub>')}, measured at its hub, with its flywheel speed and the cadence.
Figure&nbsp;3 shows the loop.</p>
{figure(trainer_diagram(), "The loop. The rider turns one real gear; the flywheel's speed is the cadence times the rollout R. velo^orbit turns the virtual gear D and the road into FTMS parameters, and the trainer brakes by the FTMS law.")}
""")

S.append(f"""<h2>4. Exact virtual shifting</h2>
<h3>4.1 Derivation</h3>
<p>A virtual gear with chainring {mi('<msub><mi>N</mi><mi>c</mi></msub>')} over cog {mi('<msub><mi>N</mi><mi>s</mi></msub>')} on a wheel of circumference {mi('<mi>C</mi>')} rolls the
development {mi('<mi>D</mi><mo>=</mo><msub><mi>N</mi><mi>c</mi></msub><mo>/</mo><msub><mi>N</mi><mi>s</mi></msub><mo>×</mo><mi>C</mi>')} per crank turn. At the same cadence the virtual bike moves
{mi('<mi>r</mi><mo>=</mo><mi>D</mi><mo>/</mo><mi>R</mi>')} times as fast as the flywheel: {mi('<mi>u</mi><mo>=</mo><mi>r</mi><msub><mi>v</mi><mi>f</mi></msub>')}. For the rider's legs to feel the road, the
power they deliver must be the road's at {mi('<mi>u</mi>')}:</p>
{mb('<msub><mi>F</mi><mi>t</mi></msub><mo>(</mo><msub><mi>v</mi><mi>f</mi></msub><mo>)</mo><mspace width="0.2em"/><msub><mi>v</mi><mi>f</mi></msub><mo>=</mo><msub><mi>F</mi><mi>road</mi></msub><mo>(</mo><mi>u</mi><mo>)</mo><mspace width="0.2em"/><mi>u</mi><mspace width="1em"/><mo>⇔</mo><mspace width="1em"/><msub><mi>F</mi><mi>t</mi></msub><mo>(</mo><msub><mi>v</mi><mi>f</mi></msub><mo>)</mo><mo>=</mo><mi>r</mi><mspace width="0.2em"/><msub><mi>F</mi><mi>road</mi></msub><mo>(</mo><mi>r</mi><msub><mi>v</mi><mi>f</mi></msub><mo>)</mo>')}
<p>The same holds for crank torque, since the crank turns at the same cadence in both. Expanding the road force and the trainer law and
matching them term by term, with {mi('<mi>s</mi><mo>=</mo><mi>m</mi><mo>/</mo><msub><mi>m</mi><mi>t</mi></msub>')}:</p>
{mb('<msup><mi>G</mi><mo>′</mo></msup><mo>=</mo><mn>100</mn><mspace width="0.1em"/><mi>r</mi><mi>s</mi><mspace width="0.1em"/><mi>sin</mi><mi>θ</mi><mo>,</mo><mspace width="1em"/><msubsup><mi>C</mi><mi>rr</mi><mo>′</mo></msubsup><mo>=</mo><mi>r</mi><mi>s</mi><mspace width="0.1em"/><msub><mi>C</mi><mi>rr</mi></msub><mi>cos</mi><mi>θ</mi><mo>,</mo><mspace width="1em"/><msubsup><mi>C</mi><mi>w</mi><mo>′</mo></msubsup><mo>=</mo><msup><mi>r</mi><mn>3</mn></msup><msub><mi>C</mi><mi>w</mi></msub><mo>,</mo><mspace width="1em"/><msup><mi>w</mi><mo>′</mo></msup><mo>=</mo><mi>w</mi><mo>/</mo><mi>r</mi>')}
<p>since {mi('<msup><mi>r</mi><mn>3</mn></msup><msub><mi>C</mi><mi>w</mi></msub><msup><mrow><mo>(</mo><msub><mi>v</mi><mi>f</mi></msub><mo>+</mo><mi>w</mi><mo>/</mo><mi>r</mi><mo>)</mo></mrow><mn>2</mn></msup><mo>=</mo><mi>r</mi><msub><mi>C</mi><mi>w</mi></msub><msup><mrow><mo>(</mo><mi>r</mi><msub><mi>v</mi><mi>f</mi></msub><mo>+</mo><mi>w</mi><mo>)</mo></mrow><mn>2</mn></msup>')}.
The two forces are then <em>identical functions of flywheel speed</em>: the trainer does not merely match the road at one operating point,
it matches it as the rider speeds up or slows down. A naive mapping that only scales the grade by {mi('<mi>r</mi>')} (dashed lines in
Figure&nbsp;4) is right at one speed at most, and gets air drag wrong by {mi('<msup><mi>r</mi><mn>2</mn></msup>')}.</p>
{figure(force_chart(), "Force at the flywheel against its speed on a 4 % climb, 75 kg rider, Zwift Cog. Solid lines: the road's force in the virtual gear, r·F<sub>road</sub>(r·v<sub>f</sub>). Dots: what the trainer brakes with velo^orbit's parameters (they lie on the lines). Dashed: a grade-only mapping.")}
<h3>4.2 The bike's gears</h3>
<p>velo^orbit's virtual gears are the rider's own bike: every chainring with every cog, sorted by ratio from the easiest (inner ring, largest cog)
to the hardest (outer ring, smallest cog), ties going to the smaller ring. A 50/34 compact over an 11–34 twelve-speed cassette gives
24 gears (Figure&nbsp;5, Table&nbsp;2). The two chainrings' ranges overlap, so gear numbers interleave rings: gear&nbsp;5 is 50 × 34 and gear&nbsp;6
is 34 × 21. A rider shifting with the left lever moves between rings and jumps several gear numbers, as on the bike.</p>
<p><b>The start gear.</b> A ride starts on the outer chainring, in the cog whose development lies nearest the trainer's rollout, so the first
strokes feel as the trainer does on its own. On the Zwift Cog (42 × 18) the default bike starts in {SH["start_compact"][0]} × {SH["start_compact"][1]}.
The nearest gear over both rings could be cross-chained: a 46/33 over an 11–36 would start in {SH["nearest_rival"][0]} × {SH["nearest_rival"][1]}, the inner ring on
a small cog, and starts in {SH["start_rival"][0]} × {SH["start_rival"][1]} instead.</p>
{figure(gear_chart(), "Development of the default bike's 24 gears on a 2.105 m wheel, and the Zwift Cog trainer's rollout. Gears above the dashed line are harder than the trainer's real gear (r &gt; 1).")}
{table(["Gear", "Teeth", "Ratio", "Dev. (m)", "km/h at 90 rpm", "r on 42×18"],
       [[g["n"], f'{g["ring"]} × {g["cog"]}', f'{g["ratio"]:.3f}', f'{g["dev"]:.2f}', f'{g["kmh90"]:.1f}', f'{g["r"]:.3f}'] for g in gears],
       "The default bike's gears, as velo^orbit numbers them.", "compact")}
<h3>4.3 What FTMS cannot carry</h3>
<p>The caps bound the gear factor. The wind term needs {mi('<msup><mi>r</mi><mn>3</mn></msup><msub><mi>C</mi><mi>w</mi></msub><mo>≤</mo><mn>2.55</mn>')}, so for
{mi('<msub><mi>C</mi><mi>w</mi></msub><mo>=</mo>')}{D['cw']:.3f}&nbsp;kg/m (hoods) {mi('<mi>r</mi><mo>≤</mo>')}{r_cw:.2f}. The rolling term needs
{mi('<mi>r</mi><mi>s</mi><msub><mi>C</mi><mi>rr</mi></msub><mo>≤</mo><mn>0.0255</mn>')}, so {mi('<mi>r</mi><mi>s</mi><mo>≤</mo><mn>6.4</mn>')} on tarmac. On the Zwift Cog the default bike spans
{mi('<mi>r</mi><mo>∈</mo><mo>[</mo><mn>0.43</mn><mo>,</mo><mn>1.95</mn><mo>]</mo>')}, inside both caps on any grade. A trainer set up in a small real gear (34 × 28) would push the
hardest virtual gears past the wind cap (Figure&nbsp;6); velo^orbit then marks the gear <b>LIMIT</b> on the HUD, because the trainer brakes less
than the road would.</p>
{figure(lim_svg, "FTMS limits on the plane of gear factor r and mass factor s. Hatched: the wind cap. Bars: the range of r the default bike spans on three real trainer gears.")}
""")

def sync_rows():
    rows = []
    up = SH["up"]
    for i, (ring, cog, ratio, number) in enumerate(up):
        if i == 0:
            step, note = "—", "easiest"
        else:
            step = f"{(ratio / up[i-1][2] - 1) * 100:+.1f} %"
            note = "front up, rear two cogs larger" if ring != up[i-1][0] else ""
        rows.append([str(i + 1), f"{ring} × {cog}", f"{ratio:.3f}", str(number), step, note])
    return rows


def mode_rows():
    names = {"manual": "By hand", "compensating": "Compensating", "synchronized": "Synchronized (default)"}
    out = []
    for m in SH["modes"]:
        f, r = m["front_inward_from_50x17"], m["rear_easier_from_50x24"]
        out.append([names[m["mode"]], f"{f[0]} × {f[1]}", f"{r[0]} × {r[1]}"])
    return out


S.append(f"""<h2>5. Shifter design</h2>
<p>The Zwift Ride's two paddles map to a bike's two derailleurs (Figure&nbsp;7). A press or a hold shifts once. A chainring shift keeps the cog and a cog
shift keeps the chainring: the new gear is the one with that ring-and-cog combination, found in the sorted list. A shift with nowhere to go
changes nothing and counts as pressing against the end; the HUD flashes the end the rider was heading for. Every action can be assigned to
any button of any supported shifter, and the keyboard offers ↑/↓ for a gear and Page&nbsp;Up/Down for the chainring. Shifts apply on the next control
tick (≤&nbsp;1&nbsp;s), and a shift sends the trainer its new parameters at once. On a bike with one chainring (1×) the left paddles have
no ring to move, so they shift the cassette as the right ones do, and either hand changes gear.</p>
<p><b>Front shifting.</b> A bike shifts its front as electronic groupsets do, in one of three modes the rider chooses (Table&nbsp;{tab_no[0]+1}).
<em>Synchronized</em>, the default, follows Shimano Di2's synchronized shift and SRAM AXS's sequential mode: the rear shifter alone runs through every
gear. It moves one cog on the ring ridden; shifting harder from the small ring's shift point, or easier from the big ring's, the front changes ring
and the rear moves two cogs the other way, Shimano's default compensation. The shift points lie a quarter of the cassette from its ends (the 14 and
the 24 on an 11–34), so no gear is cross-chained, and since the two points differ, a rider shifting to and fro does not change ring each time.
Where the rings are too close for two cogs, the rear moves fewer, so every shift goes the way asked. <em>Compensating</em> follows Di2's
semi-synchronized shift and SRAM's compensating mode: the rider shifts the front and the rear moves two cogs with it. <em>By hand</em>, each
lever moves only its derailleur. One gear harder or easier (↑/↓, a Zwift Click) always shifts synchronized: such shifters have no front lever.
Table&nbsp;{tab_no[0]+2} lists the synchronized sequence on the default bike: {len(SH["up"])} steps, each harder than the last, with one ring change.</p>
<p><b>Shifting with one hand.</b> Zwift locks the left controller of a Zwift Ride (from firmware 1.3.0) and the left pod of a Click v2 to its own apps. On the
Ride we tested it reported its buttons for about 25&nbsp;s after it was switched on and then fell silent, while the connection stayed up. Since
0.10.4 velo^orbit follows what the left side sends and, while that side does not work and the right one does, shifts with the right alone (R407). The right paddles then
shift synchronized whatever mode the bike is set to, so they still reach all {len(SH["up"])} gears of the sequence in Table&nbsp;{tab_no[0]+2}; on a Click&nbsp;v2 <b>+</b> shifts
harder and <b>B</b>, unless the rider gave it another action, easier. The bike's own mode is back as soon as the left side works. The physics does not change:
a gear reached this way asks the trainer for the same resistance as one reached with both hands.</p>
{table(["Mode", "Left lever, inner ring, from 50 × 17", "Right lever, easier, from 50 × 24"], mode_rows(),
       "What each front-shifting mode does on the default 50/34 × 11–34 bike.", "compact")}
{table(["Step", "Teeth", "Ratio", "Gear no.", "Change", ""], sync_rows(),
       f"Synchronized shifting from the easiest gear to the hardest on the default bike. Shifting back down, the front stays on the big ring to {SH['down'][8][0]} × {SH['down'][8][1]} and drops to {SH['down'][9][0]} × {SH['down'][9][1]}: the two shift points differ. Gear numbers are the ratio order of Section 4.2: a shift may skip numbers that belong to the other ring.", "compact")}
{figure(shifter_diagram(), "Default assignment of the Zwift Ride's shift paddles. Up on the right is a larger cog, easier, as on Shimano and SRAM road levers.")}
{figure(img(f"{REPO}/docs/images/review/gear-hud.png"), "The HUD's gear. The bike's two chainrings and twelve cogs are drawn to their teeth, with the ring and cog ridden lit, and the gear named by its teeth. Columns: mid-range, a press past the hardest gear (flashing), a gear the trainer cannot brake fully (LIMIT), and an ERG workout (dimmed). Top row dark theme, bottom row light.")}
{figure(img(f"{REPO}/docs/images/review/bikes.png"), "Riders keep several bikes, each drawn as a skeleton in its colour with its type's frame, bars and gearing. The bike ridden sets mass, rolling resistance, position, wheel and gears.")}
""")

learn_names = {"wander": "wanders", "still": "held still", "own_physics": "wanders; speed from the trainer's physics"}
learn_runs = LN["runs"][0]["runs"]
learn_fine = [r["readings_median"] for r in LN["runs"] if r["case"] == "wander" and r["speed_noise"] <= 0.01 and r["learned"] == r["runs"]]
assert all(r["learned"] == r["runs"] for r in LN["runs"] if r["case"] == "wander" and r["speed_noise"] <= 0.01)
learn_2pct = next(r for r in LN["runs"] if r["case"] == "wander" and r["speed_noise"] == 0.02)
mc_2pct = next(r for r in D["calibration"] if r["speed_noise"] == 0.02)
learn_1pct = next(r for r in LN["runs"] if r["case"] == "wander" and r["speed_noise"] == 0.01)
learn_rows = []
for r in LN["runs"]:
    ok = r["learned"] > 0
    learn_rows.append([learn_names[r["case"]], f'{r["speed_noise"]*100:.1f} %', f'{r["learned"]} / {r["runs"]}',
                       f'{r["readings_median"]:.0f} ({r["readings_p95"]:.0f})' if ok else "—",
                       f'{r["err_mean"]:.2f} %' if ok else "—", f'{r["err_p95"]:.2f} %' if ok else "—"])
rows_mc = []
for r in mc:
    ok = r["done"] >= 100
    rows_mc.append([f'{r["speed_noise"]*100:.1f} %', f'{r["power_noise"]*100:.0f} %', f'{r["done"]} / {r["done"]+r["failed"]}',
                    f'{r["rollout_mean_err"]:.2f} %' if ok else "—", f'{r["rollout_p95"]:.2f} %' if ok else "—",
                    f'{r["mass_mean_err"]:.2f} %' if ok else "—", f'{r["mass_p95"]:.2f} %' if ok else "—"])
S.append(f"""<h2>6. Calibration</h2>
<p>The mapping of Section&nbsp;4 needs {mi('<mi>R</mi>')} and {mi('<msub><mi>m</mi><mi>t</mi></msub>')}, and no trainer reports either. Guessing costs a lot. If velo^orbit
assumes the rider's trainer gear is 50 × 14 when it is 42 × 18, every grade feels {D['mismatch'][0]['climb']*100:.0f}&nbsp;% as steep and every headwind
{D['mismatch'][0]['wind']*100:.0f}&nbsp;% as strong (Table&nbsp;5). A minute of riding measures both (Figure&nbsp;10):</p>
{mb('<mi>R</mi><mo>=</mo><mi>median</mi><mo>(</mo><mfrac><mi>v</mi><mrow><mi>c</mi><mo>/</mo><mn>60</mn></mrow></mfrac><mo>)</mo><mspace width="1em"/><mtext>on the flat,</mtext><mspace width="2em"/><msub><mi>m</mi><mi>t</mi></msub><mo>=</mo><mi>median</mi><mo>(</mo><mfrac><mrow><msub><mi>P</mi><mi>t</mi></msub><mo>/</mo><mi>v</mi><mo>−</mo><msub><mi>C</mi><mi>w</mi></msub><msup><mi>v</mi><mn>2</mn></msup></mrow><mrow><mi>g</mi><mo>(</mo><mi>G</mi><mo>/</mo><mn>100</mn><mo>+</mo><msub><mi>C</mi><mi>rr</mi></msub><mo>)</mo></mrow></mfrac><mo>)</mo><mspace width="1em"/><mtext>on 2 %.</mtext>')}
<p>Here {mi('<mi>v</mi>')} and {mi('<mi>c</mi>')} are the trainer's speed and cadence, {mi('<msub><mi>P</mi><mi>t</mi></msub>')} its power, and {mi('<mi>G</mi>')}, {mi('<msub><mi>C</mi><mi>rr</mi></msub>')} and {mi('<msub><mi>C</mi><mi>w</mi></msub>')}
the parameters sent for the climb as FTMS carries them, rounded to its steps (R400), since the trainer brakes by those. Worked out before rounding, as
until 0.10.2, the default rider's {mi('<msub><mi>C</mi><mi>w</mi></msub>')} of {D['mass_rounding']['cw']:.3f}&nbsp;kg/m, sent as {D['mass_rounding']['cw_carried']:.2f}, made a trainer braking for 75&nbsp;kg
read as {D['mass_rounding']['unrounded']:.1f}&nbsp;kg at 85&nbsp;rpm ({(D['mass_rounding']['unrounded']/75-1)*100:+.1f}&nbsp;%).</p>
{figure(calibration_diagram(), "The calibration as the rider rides it under Devices.")}
{table(["Trainer gear assumed", "Rollout (m)", "Climb force felt", "Wind force felt"],
       [[m["assumed"], f'{m["rollout"]:.2f}', f'{m["climb"]*100:.0f} %', f'{m["wind"]*100:.0f} %'] for m in D["mismatch"]],
       "What a wrong rollout does when the truth is 42 × 18 (4.91 m): grade and rolling forces scale by R<sub>true</sub>/R<sub>assumed</sub>, wind by its cube.")}
<p><b>Monte Carlo study.</b> We drove the real calibration code (<code>orqwa_session::calibration</code>) with a simulated FTMS trainer whose true
rollout was 4.912&nbsp;m and true mass 75&nbsp;kg, braking by the parameters as FTMS carried them. The rider's cadence wandered around 85&nbsp;rpm (random walk, σ&nbsp;0.5&nbsp;rpm per 250&nbsp;ms, integer readings),
speed was reported at 0.01&nbsp;km/h with Gaussian noise, and power with its own Gaussian noise. There were 200 runs per noise level (Table&nbsp;6,
Figure&nbsp;11). At the noise levels of current trainers (speed ≤&nbsp;1&nbsp;%, power ≤&nbsp;3&nbsp;%) the rollout comes out within 0.3&nbsp;% and the mass within 1.5&nbsp;%
for 95&nbsp;% of runs. At 3&nbsp;% speed noise the spread check rejects almost every run, so the procedure answers "unsteady" rather than wrongly.</p>
{table(["Speed σ", "Power σ", "Results", "Rollout mean err.", "Rollout 95th", "Mass mean err.", "Mass 95th"], rows_mc,
       "Calibration accuracy over 200 simulated runs per row.")}
{figure(calibration_chart(), "Calibration error against measurement noise (rows of Table 6 with results).")}
<p><b>Learning the rollout while riding.</b> A rider who has not calibrated still rides a trainer that tells its rollout: it reports its flywheel
speed and the cadence, and {mi('<mi>v</mi><mo>/</mo><mo>(</mo><mi>c</mi><mo>/</mo><mn>60</mn><mo>)</mo>')} is the rollout, as on the flat step of the calibration. With virtual gears and no calibration,
velo^orbit keeps that ratio and the cadence for each reading with a speed while the cadence lies between 50 and 130&nbsp;rpm (R402). Over the last 40 such
readings it takes the median ratio as the rollout once three tests pass: the ratios' middle 80&nbsp;% spreads no more than 6&nbsp;%, as in calibrating;
the cadences' spreads at least 4&nbsp;%; and the cadences' spreads at least twice the ratios'. The last two tell a speed that follows the flywheel from one
the trainer works out from its own physics. As the cadence wanders, a flywheel's rollout holds, while a road speed held by the power makes the ratio
wander with the cadence. Until the tests pass, the oldest reading goes for the next. The rollout is learned once a ride. From then on the virtual gears
are felt against it, the gear ridden staying the one nearest in feel; a calibration, when there is one, always wins. Since 0.10.3 the
calibration, the learned rollout and the trainer's drivetrain are kept with the trainer, by its Bluetooth address, for every rider who rides it (R403):
they describe the trainer, not the rider.</p>
<p>The case behind it: a rider's profile named a {LN['named']['gear']} trainer gear ({LN['named']['rollout']:.2f}&nbsp;m a turn), while the trainer rolled {LN['truth']:.1f}&nbsp;m a turn
by its own speed and cadence, so every virtual gear braked at {LN['named']['climb']:.2f} of the road's force on a climb and {LN['named']['wind']:.2f} into the wind.
Table&nbsp;7 drives the application's <code>RolloutLearner</code> with the simulated rider of the study above at a true rollout of {LN['truth']:.1f}&nbsp;m, {learn_runs} runs per row of
at most {LN['max_readings']} readings. With speed noise up to 1&nbsp;% it learns in every run, after a median of {min(learn_fine):.0f} to {max(learn_fine):.0f} readings, and comes within
{learn_1pct['err_p95']:.1f}&nbsp;% in 95&nbsp;% of runs. Noisier speeds hold it back, as the cadence must wander twice as much as the ratio: at {learn_2pct['speed_noise']*100:.0f}&nbsp;% it learns
in {learn_2pct['learned']} of {learn_2pct['runs']} runs, where a calibration still succeeds in {mc_2pct['done']}. A rider holding the cadence still teaches nothing, nor does a trainer whose speed does
not follow the cadence: the gear the trainer's setup names then stays. A ride on a real, uncalibrated Elite Suito, logged before 0.10.2, shows why it matters:
the trainer braked what it was asked, 179&nbsp;W asked and 179&nbsp;W measured at 89&nbsp;rpm and 26.1&nbsp;km/h, yet it rolled
{26.1 / 3.6 / (89 / 60):.2f}&nbsp;m a turn where the rider's profile named 50&nbsp;×&nbsp;14, 7.52&nbsp;m: every virtual gear braked about two thirds as hard as it should.</p>
{table(["Rider's cadence", "Speed σ", "Learned", "Readings, median (95th)", "Rollout mean err.", "Rollout 95th"], learn_rows,
       f"The rollout learned while riding, {learn_runs} simulated runs per row, true rollout {LN['truth']:.1f} m. Cadence as in the calibration study (random walk, σ 0.5 rpm a reading); held still: σ 0.1 rpm.", "compact")}
""")

def m(n):
    return modes[n]


def trim_chart():
    names = {0.75: "Brakes 75 %", 0.85: "Brakes 85 %", 1.15: "Brakes 115 %", 1.3: "Brakes 130 %"}
    series = []
    for i, tr in enumerate(TR["traces"]):
        pts = tr["points"]
        series.append(dict(name=names[tr["k"]], xs=[q[0] / 60 for q in pts], ys=[q[1] for q in pts], color=C[i], dash=DASH[i]))
        series.append(dict(name="", xs=[0, 20], ys=[1 / tr["k"]] * 2, color=C[i], dash="1 3", width=1, label=False))
    return line_chart(series, "Time on the Bédoin climb (min), 200 W", "Trim factor", (0, 20), (0.6, 1.6), h=290)


TRIDE = {(r["k"], r["mode"], r["trim_on"]): r for r in TR["rides"]}
TREF = TRIDE[(1.0, "power", True)]
TCASE = TR["case"]
trim_rows = []
for k in [0.5, 0.75, 0.85, 1.0, 1.15, 1.3]:
    off, on = TRIDE[(k, "gear", False)], TRIDE[(k, "gear", True)]
    trim_rows.append([f"{k*100:.0f} %", hms(off["time_s"]), f'{(off["time_s"]/TREF["time_s"]-1)*100:+.1f} %',
                      hms(on["time_s"]), f'{(on["time_s"]/TREF["time_s"]-1)*100:+.1f} %',
                      f'{on["trim"]:.2f}' + (" (bound)" if on["short_s"] > 0 else ""),
                      f'{on["short_s"]/on["time_s"]*100:.0f} %' if on["short_s"] else "—"])


cmp_rows = [
    ["Default", "83 kg, 0.32 m², 0.004", f'{m("default")["flat200"]:.1f}', f'{m("default")["flat250"]:.1f}', f'{m("default")["climb250"]:.1f}', f'{m("default")["desc"]:.1f}'],
    ["Position: drops", "83 kg, 0.30 m², 0.004", f'{m("drops")["flat200"]:.1f}', f'{m("drops")["flat250"]:.1f}', f'{m("drops")["climb250"]:.1f}', f'{m("drops")["desc"]:.1f}'],
    ["Bike: TT, aero bars", "84 kg, 0.26 m², 0.004", f'{m("tt_aero")["flat200"]:.1f}', f'{m("tt_aero")["flat250"]:.1f}', f'{m("tt_aero")["climb250"]:.1f}', f'{m("tt_aero")["desc"]:.1f}'],
    ["Bike: gravel, hoods", "84.5 kg, 0.32 m², 0.006", f'{m("gravel")["flat200"]:.1f}', f'{m("gravel")["flat250"]:.1f}', f'{m("gravel")["climb250"]:.1f}', f'{m("gravel")["desc"]:.1f}'],
    ["Bike: mountain, upright", "87.5 kg, 0.37 m², 0.009", f'{m("mtb")["flat200"]:.1f}', f'{m("mtb")["flat250"]:.1f}', f'{m("mtb")["climb250"]:.1f}', f'{m("mtb")["desc"]:.1f}'],
]
S.append(f"""<h2>7. Simulation modes</h2>
<p>velo^orbit's ride simulation evolved in layers. Each later layer contains the earlier one: with the rider's choices left at their
defaults it reproduces the earlier speeds to the bit, and a test (<code>the_default_bike_rides_as_before_bikes_existed</code>) holds it to that.</p>
<h3>7.1 Default</h3>
<p>One rider-plus-bike mass (75&nbsp;kg + the profile's bike weight), drag area 0.32&nbsp;m² (hoods), {mi('<msub><mi>C</mi><mi>rr</mi></msub><mo>=</mo><mn>0.004</mn>')}, 2.105&nbsp;m wheels.
Virtual gears were a fixed table scaled from a trainer gear the rider typed in (50 × 14 by default).</p>
<h3>7.2 Riding position</h3>
<p>The rider chooses tops, hoods, drops or aero bars while riding, and the bike keeps the last one chosen. Only the drag area changes, and the trainer's wind coefficient changes with it,
so the flat both resists and rewards the same. Figure&nbsp;12 shows the effect: at 250&nbsp;W the drops gain
{m("drops")["flat250"]-m("default")["flat250"]:.1f}&nbsp;km/h on the flat over the hoods; on an 8&nbsp;% climb the difference is
only {m("drops")["climb250"]-m("default")["climb250"]:.2f}&nbsp;km/h, as on the road.</p>
{figure(speed_power_chart(), "Steady flat-road speed against power for the four positions (75 kg rider, 8 kg road bike).")}
<h3>7.3 Real bike setup</h3>
<p>The rider describes their bike: type (which sets {mi('<msub><mi>C</mi><mi>rr</mi></msub>')} and which positions exist), weight, tyre circumference,
chainrings and cassette, picked from common parts or written tooth by tooth, and its crank length. The bike's mass joins the rider's, its tyres set the rolling resistance, its wheel radius the inertia
term, and its gears become the virtual gears, mapped exactly (Section&nbsp;4) against the calibrated rollout, or the one learned while riding (Section&nbsp;6). velo^orbit asks for the
bike when a trainer and a shifter first connect, and draws it. The crank length is kept and drawn but leaves the speed alone: the trainer measures
power, and the speed follows from power, gear and wheel. A longer crank lowers the pedal force for the same torque, not the power.</p>
{figure(speed_grade_chart(), "Steady speed at 250 W against grade for the default rider and four bikes (rider 75 kg).")}
{table(["Setup", "Mass, C<sub>d</sub>A, C<sub>rr</sub>", "Flat 200 W", "Flat 250 W", "8 % at 250 W", "−6 % at 100 W"], cmp_rows,
       "Steady speeds (km/h) of the modes for the same 75 kg rider.")}
<h3>7.4 Speed from cadence and gear</h3>
<p>The last option leaves the power out of the speed: while the rider pedals, the bike goes at {mi('<mi>u</mi><mo>=</mo><mi>D</mi><mi>c</mi><mo>/</mo><mn>60</mn>')}, through a freewheel:</p>
{mb('<msub><mi>v</mi><mrow><mi>n</mi><mo>+</mo><mn>1</mn></mrow></msub><mo>=</mo><mi>max</mi><mo>(</mo><msub><mi>v</mi><mi>coast</mi></msub><mo>,</mo><mspace width="0.2em"/><mi>min</mi><mo>(</mo><mi>u</mi><mo>,</mo><mspace width="0.2em"/><msub><mi>v</mi><mi>n</mi></msub><mo>+</mo><msub><mi>a</mi><mi>max</mi></msub><mi>Δ</mi><mi>t</mi><mo>)</mo><mo>)</mo><mo>,</mo><mspace width="1em"/><msub><mi>a</mi><mi>max</mi></msub><mo>=</mo><mn>2</mn><mspace width="0.2em"/><mtext>m/s²</mtext>')}
<p>where {mi('<msub><mi>v</mi><mi>coast</mi></msub>')} is one step of Section&nbsp;2 with no power. The legs can only push, so the bike rolls on when faster than the pedals.
On virtual gears {mi('<mi>D</mi>')} is the gear ridden; on a cassette the trainer's own speed gives it, scaled from the wheel the trainer assumes to the bike's.
Since 0.10.3 this is the default for every trainer that brakes (R404); the simulated trainer, which cannot, keeps the power's speed.
Workouts holding power (ERG) keep the power's speed. While the legs drive the bike, the trainer brakes the whole road (R382, Section&nbsp;8.3);
the trainer difficulty applies only when the power decides the speed, and workouts ride at 100&nbsp;%.</p>
<p><b>A rider's report.</b> At 180&nbsp;W and {TCASE["cadence"]}&nbsp;rpm in 52&nbsp;×&nbsp;32 on a {TCASE["grade"]}&nbsp;% climb, a rider's screen showed {TCASE["power_kmh"]:.1f}&nbsp;km/h
({TCASE["power_kmh"]/1.609344:.1f}&nbsp;mph), the power's speed, where the gear rolls {TCASE["gear_kmh"]:.1f}&nbsp;km/h ({TCASE["gear_kmh"]/1.609344:.1f}&nbsp;mph). Both were right for their inputs.
At {TCASE["gear_kmh"]:.1f}&nbsp;km/h the climb takes {TCASE["needed_w"]}&nbsp;W at the pedals for the default rider; the trainer braked 180&nbsp;W at that cadence,
a third of the road, so the legs turned a gear the road would not have let them turn. It had been asked for half the grade (a 50&nbsp;% difficulty), on a
rollout half again too long that made it brake two thirds as hard (Section&nbsp;6). Speed from cadence and gear is only as true as the trainer's brake: Section&nbsp;7.5 makes it hold.</p>
<p><b>Agreement with the power mode.</b> With the exact mapping, the power the trainer absorbs is the road's power at {mi('<mi>u</mi>')} <em>at the wheel</em>,
and the trainer reports that power, measured at its hub. Taking it as hub power (Section&nbsp;2.1, R400), the power mode's steady speed equals {mi('<mi>u</mi>')} exactly.
Until 0.10.2 velo^orbit took it as the pedals' power, took η off a second time and ran slow (Table&nbsp;9). FTMS does not say where a trainer's power is
measured, and the Suito-T does not document it; a trainer that reported crank power (hub power / η) would now run fast by the same share.</p>
{table(["Gear", "Teeth", "Grade", "Cadence × gear", "Power mode", "Before 0.10.2", "Difference"],
       [[c["gear"], c["teeth"], f'{c["grade"]:.0f} %', f'{c["gear_kmh"]:.2f}', f'{c["power_kmh_crank"]:.2f}', f'{c["power_kmh_hub"]:.2f}', f'{(c["power_kmh_hub"]/c["gear_kmh"]-1)*100:+.1f} %'] for c in cons],
       "Steady speeds (km/h) at 90 rpm on the Zwift Cog, 75 kg rider, default bike. The trainer reports the hub power it brakes. Power mode: velo^orbit since 0.10.2 divides it by η. Before 0.10.2 it was taken as the pedals' power; the difference is that column's against cadence × gear.", "compact")}
{figure(shift_chart(), "A shift from 34 × 15 to 50 × 15 at 2 s on the flat, cadence held. The trainer brakes at once as the new gear would at 37.9 km/h, so the power at the pedals rises from 98 to 270 W. The power mode then accelerates the bike for its full mass; the gear mode reaches the gear's speed in 1.7 s.")}
<p>The transient in Figure&nbsp;14 exposes a subtle point. The exact mapping makes the trainer brake as the road would at {mi('<mi>u</mi><mo>=</mo><mi>r</mi><msub><mi>v</mi><mi>f</mi></msub>')}, the
gear mode's speed. In the power mode the virtual bike is slower than {mi('<mi>u</mi>')} for the seconds after a harder shift. The legs then feel the resistance
of a speed the screen has not reached yet, and the trainer's flywheel inertia, not the bike's, sets how the cadence responds. Neither mode
reproduces a real shift exactly, where cadence drops and the bike's speed is continuous. The gear mode is consistent with the trainer; the power
mode is consistent with the energy.</p>
{figure(accel_chart(), "Accelerating at 600 W from 20 to 45 km/h on the flat with and without the wheels' rotational inertia (Section 2.1).")}
<h3>7.5 Keeping the brake honest</h3>
<p>With the exact mapping, whatever the gear, the trainer should take at its hub the road's power at the bike's speed {mi('<mi>u</mi>')}: {mi('<msub><mi>P</mi><mi>exp</mi></msub><mo>=</mo><mi>η</mi><mspace width="0.1em"/><msub><mi>P</mi><mi>road</mi></msub><mo>(</mo><mi>u</mi><mo>,</mo><mi>G</mi><mo>)</mo>')}.
It measures what it takes, {mi('<msub><mi>P</mi><mi>t</mi></msub>')}. A trainer that brakes {mi('<mi>k</mi>')} times what it is asked lets the legs settle where it absorbs their power, so
{mi('<msub><mi>P</mi><mi>t</mi></msub>')} stays the rider's while {mi('<mi>u</mi>')} grows as {mi('<mi>k</mi>')} shrinks: the two disagree. The brake trim (R405) multiplies every force asked of the trainer
by a factor {mi('<mi>f</mi>')} that follows their ratio:</p>
{mb('<msub><mi>f</mi><mrow><mi>n</mi><mo>+</mo><mn>1</mn></mrow></msub><mo>=</mo><mi>clamp</mi><mo>(</mo><msub><mi>f</mi><mi>n</mi></msub><mspace width="0.2em"/><msup><mrow><mo>(</mo><mfrac><msub><mi>P</mi><mi>exp</mi></msub><msub><mi>P</mi><mi>t</mi></msub></mfrac><mo>)</mo></mrow><mrow><mi>Δ</mi><mi>t</mi><mo>/</mo><mn>30</mn><mspace width="0.1em"/><mtext>s</mtext></mrow></msup><mo>,</mo><mspace width="0.3em"/><mn>0.67</mn><mo>,</mo><mspace width="0.3em"/><mn>1.5</mn><mo>)</mo>')}
<p>It learns only from steady riding: 5&nbsp;s at a cadence of 50&nbsp;rpm or more that holds within 5&nbsp;rpm, a grade asked that holds within 0.5 percentage points and
a gear that holds, with at least 30&nbsp;W expected. A shift, a climb starting or a surge starts it again, as the trainer's brake and power reading lag them.
It runs in either mode, is kept with the trainer between rides, and starts again at 1 when the rider calibrates or changes the drivetrain. A trim held at its bound
for 30&nbsp;s while it wants more than 5&nbsp;% beyond means a trainer that cannot brake the road. Then the speed is the power's until it can again, the gear's LIMIT mark
lights, and the rider is asked to calibrate. Such a ride's speed records count only if the trainer fell short for at most 5&nbsp;% of the pedalling.</p>
<p>Table&nbsp;{tab_no[0]+1} rides Bédoin at 200&nbsp;W in the closed loop of Section&nbsp;8.3 on simulated trainers that brake from half to 130&nbsp;% of what they are asked.
Without the trim, speed from cadence and gear is as wrong as the brake: a trainer braking 85&nbsp;% rides the climb {(1-TRIDE[(0.85, "gear", False)]["time_s"]/TREF["time_s"])*100:.0f}&nbsp;% fast,
one braking 130&nbsp;% {(TRIDE[(1.3, "gear", False)]["time_s"]/TREF["time_s"]-1)*100:.0f}&nbsp;% slow. With it, every trainer the range covers rides within
{max(abs(TRIDE[(k, "gear", True)]["time_s"]/TREF["time_s"]-1) for k in [0.75, 0.85, 1.0, 1.15, 1.3])*100:.1f}&nbsp;% of the power's {hms(TREF["time_s"])}, the trim settling within a few minutes
(Figure&nbsp;{fig_no[0]+1}) at {mi('<mn>1</mn><mo>/</mo><mi>k</mi>')}, and the cadence the rider's 75&nbsp;rpm. The trainer braking half is beyond the range: after the trim
has reached its bound the speed is the power's, and the climb ends {(1-TRIDE[(0.5, "gear", True)]["time_s"]/TREF["time_s"])*100:.1f}&nbsp;% fast, from the first minutes ridden before the trim found it out.</p>
{table(["Trainer brakes", "No trim", "vs power", "Trim", "vs power", "Trim reached", "Speed from power"], trim_rows,
       f"Bédoin at 200 W, speed from cadence and gear, on a trainer braking a share of what it is asked; the default bike on the Zwift Cog. vs power: against the power mode's {hms(TREF['time_s'])} on a trainer braking right. Speed from power: the share of the climb ridden at the power's speed with the trainer short.", "compact")}
{figure(trim_chart(), "The trim over the first 20 minutes of the climb for four trainers; dotted, 1/k, where it puts each right. It moves only while the riding is steady.")}
<h3>7.6 Pausing when the rider stops</h3>
<p>A rider who stops on the trainer, to drink or to get off, would otherwise leave the clock and the averages running. Riding alone, velo^orbit
pauses the ride once the rider has not pedalled for 4&nbsp;s and goes on once they have pedalled for 1&nbsp;s (R398, Table&nbsp;{tab_no[0]+1}). Pedalling is a
cadence of 15&nbsp;rpm or a power of 25&nbsp;W, the highest any device told in the last 3&nbsp;s. A trainer's flywheel running down tells less than that, and
a power meter fallen silent with its last watts tells nothing, since its readings age out. Coasting down a slope steeper than 2&nbsp;% is riding. The slope
is the road as the bike rolls on it ({mi('<mi>G</mi>')} after the descent setting), so a descent the rider has chosen to ride flat counts as flat. Only the rule's own pause ends
with pedalling: the rider's pause, and one for a dialog or a world still loading, stay until they end.</p>
{table(["", "Rule"], [
    ["Pause", "4 s without pedalling"],
    ["Go on", "after 1 s of pedalling, only from a pause of its own"],
    ["Pedalling", "cadence ≥ 15 rpm or power ≥ 25 W"],
    ["Readings", "the highest of every device's, none older than 3 s"],
    ["Descents", "coasting with G &lt; −2 %, after the descent setting, is riding"],
    ["Not in", "group rides, replayed and simulated rides"],
    ["Setting", "Pause: <i>When you stop pedalling</i> (default, also for profiles from before) or <i>Only when you pause</i>"],
], "Pausing by pedalling (R398), as <code>orqwa-app</code>'s <code>auto_pause</code> holds it.", "compact")}
""")

def km_speeds(splits):
    out, prev = [], 0.0
    for s_ in splits:
        out.append(3.6 * 1000 / (s_ - prev))
        prev = s_
    return out


def profile_chart():
    xs = [p[0] / 1000 for p in B["profile"]]
    ys = [p[1] for p in B["profile"]]
    return line_chart([dict(name="", xs=xs, ys=ys, color=C[0], label=False)],
                      "Distance (km)", "Elevation (m)", (0, 21.5), (200, 2000), h=230)


def split_chart():
    rides = {(r["key"], r["power"]): r for r in B["rides"]}
    ref = rides[("default", 200.0)]["splits"]
    series = []
    for i, (k, n) in enumerate([("tops", "Default, tops"), ("drops", "Default, drops"), ("real", "36/52 × 10–36 bike")]):
        r = rides[(k, 200.0)]["splits"]
        series.append(dict(name=n, xs=[0] + [j + 1 for j in range(len(r))], ys=[0] + [a - b for a, b in zip(r, ref)], color=C[i], dash=DASH[i]))
    return line_chart(series, "Distance (km)", "Time behind the default (s)", (0, 21.5), (-50, 50), h=260)


rides = {(r["key"], r["power"]): r for r in B["rides"]}
base200 = rides[("default", 200.0)]["time_s"]
base250 = rides[("default", 250.0)]["time_s"]
setup_rows = []
for k in ["default", "tops", "drops", "real", "real_tops"]:
    a, b = rides[(k, 200.0)], rides[(k, 250.0)]
    setup_rows.append([a["name"], f'{a["mass"]:.1f} kg, {a["cda"]:.2f} m², {a["crr"]}', f'{a["flat_kmh"]:.1f}',
                       hms(a["time_s"]), f'{(a["time_s"]/base200-1)*100:+.1f} %', hms(b["time_s"]), f'{(b["time_s"]/base250-1)*100:+.1f} %'])

mode_name = {"power_hub": "Power: the trainer's, at its hub", "power_meter": "Power: a power meter's",
             "power_crank": "Power: a trainer telling crank power", "gear_hub": "Cadence & gear"}
loop_rows = []
for diff, shown in [(100.0, ["power_hub", "power_meter", "power_crank", "gear_hub"]), (50.0, ["power_hub", "gear_hub"])]:
    ref = {r["bike"]: r for r in L if r["difficulty"] == diff and r["power"] == 200.0 and r["mode"] == "power_hub"}
    for r in L:
        if r["difficulty"] != diff or r["power"] != 200.0 or r["mode"] not in shown:
            continue
        loop_rows.append([f'{diff:.0f} %', "Default" if r["bike"] == "default" else "36/52 × 10–36", mode_name[r["mode"]],
                          hms(r["time_s"]), f'{r["avg_kmh"]:.2f}', f'{(r["time_s"]/ref[r["bike"]]["time_s"]-1)*100:+.1f} %',
                          f'{r["cadence_mean"]:.0f} ({r["cadence_min"]:.0f})', r["shifts"]])

gd, gr = B["gear_default"], B["gear_real"]
gear_rows = [
    ["Gears", gd["gears"], gr["gears"]],
    ["Easiest: teeth, development", f'34 × 34, {gd["dev_min"]:.2f} m', f'36 × 36, {gr["dev_min"]:.2f} m'],
    ["Hardest: teeth, development", f'50 × 11, {gd["dev_max"]:.2f} m', f'52 × 10, {gr["dev_max"]:.2f} m'],
    ["Speed at 90 rpm, easiest – hardest", f'{gd["kmh90_min"]:.1f} – {gd["kmh90_max"]:.1f} km/h', f'{gr["kmh90_min"]:.1f} – {gr["kmh90_max"]:.1f} km/h'],
    ["Gear factor r on the Zwift Cog", f'{gd["r_min"]:.3f} – {gd["r_max"]:.3f}', f'{gr["r_min"]:.3f} – {gr["r_max"]:.3f}'],
    ["Step between gears, median (largest)", f'{gd["step_median"]:.1f} % ({gd["step_max"]:.1f} %)', f'{gr["step_median"]:.1f} % ({gr["step_max"]:.1f} %)'],
]
cad_rows = [[f'{c["grade"]:g} %', f'{c["kmh_default"]:.1f}', f'{c["rpm_default"]:.0f}', f'{c["kmh_real"]:.1f}', f'{c["rpm_real"]:.0f}'] for c in B["cadence"]]
sens_rows = [[x["name"], f'{x["flat_pct"]:+.2f} %', f'{x["climb_s"]:+.0f} s', f'{x["climb_pct"]:+.2f} %'] for x in B["sensitivity"]]
lr = {(r["difficulty"], r["bike"], r["mode"], r["power"]): r for r in L}
g50 = L0[(50.0, "default", "gear_crank", 200.0)]
p50 = L0[(50.0, "default", "power_crank", 200.0)]
g50now = lr[(50.0, "default", "gear_hub", 200.0)]
ghub = lr[(100.0, "default", "gear_hub", 200.0)]
gcrank = lr[(100.0, "default", "gear_crank", 200.0)]
hub = lr[(100.0, "default", "power_hub", 200.0)]
meter = lr[(100.0, "default", "power_meter", 200.0)]
crank = lr[(100.0, "default", "power_crank", 200.0)]
hub0 = L0[(100.0, "default", "power_hub", 200.0)]
crank0 = L0[(100.0, "default", "power_crank", 200.0)]
real_gain = (rides[("real", 200.0)]["time_s"] / base200 - 1) * 100
pos_tops = (rides[("tops", 200.0)]["time_s"] / base200 - 1) * 100
pos_drops = (rides[("drops", 200.0)]["time_s"] / base200 - 1) * 100

S.append(f"""<h2>8. A real climb: Bédoin to Mont Ventoux</h2>
<p>To see what each choice changes on a real road, we rode velo^orbit's own <code>Ride</code>, the code the application runs, up the Bédoin side
of Mont Ventoux at a constant power at the pedals, as a power meter reports it. The course is the rider's prepared course <i>Bédoin Road Cycling</i>: {B["length_m"]/1000:.2f}&nbsp;km from
{B["profile"][0][1]:.0f}&nbsp;m to {B["profile"][-1][1]:.0f}&nbsp;m, an average of {(B["profile"][-1][1]-B["profile"][0][1])/B["length_m"]*100:.1f}&nbsp;% and 11.7&nbsp;% at the steepest (Figure&nbsp;{fig_no[0]+1}).
Its grade is read from the route as in a ride. The rider weighs 75&nbsp;kg throughout. On a stationary trainer the rider's input is only power and cadence; the
mass enters the model, both to turn power into speed on a grade and to scale the grade sent to the trainer ({mi('<mi>s</mi>')}, Section&nbsp;4).</p>
{figure(profile_chart(), "The Bédoin course's elevation as the ride reads it, every 100 m.")}
<h3>8.1 Same power, different setups</h3>
<p>Table&nbsp;{tab_no[0]+1} rides the climb at 200 and 250&nbsp;W. The default is the 8&nbsp;kg road bike on the hoods with 25c tyres. The real bike is a 7.5&nbsp;kg
road bike with 52/36 chainrings, a 10–36 twelve-speed cassette (10-11-12-13-15-17-19-21-24-28-32-36) and 28c tyres (2.136&nbsp;m). In the power mode
its gears do not change the speed at all: the power alone sets it, as outdoors. What the bike changes is its mass (0.5&nbsp;kg less, {real_gain:+.1f}&nbsp;%
in time). The riding position changes the climb by only {pos_drops:+.1f} to {pos_tops:+.1f}&nbsp;%, because at 10&nbsp;km/h air takes a few percent of the power;
on the flat the same positions differ by 2.2&nbsp;km/h.</p>
{table(["Setup", "Mass, C<sub>d</sub>A, C<sub>rr</sub>", "Flat 200 W (km/h)", "Climb 200 W", "vs default", "Climb 250 W", "vs default"], setup_rows,
       "Bédoin climb ridden by velo^orbit at constant power at the pedals, 75 kg rider. Flat: the steady speed at 200 W for comparison.", "compact")}
{figure(split_chart(), "Time each setup is behind the default (negative: ahead) at each kilometre of the climb at 200 W. The positions' gaps open fastest on the gentler first 5 km, where speed is higher and air matters more; the lighter bike gains most on the steep forest section.")}
<p><b>Cross-check.</b> Integrating the steady speed of Section&nbsp;2 over the same profile, written independently in Python, gives 1:56:53 for the
default at 200&nbsp;W against velo^orbit's {hms(base200)}. The 0.1&nbsp;% difference is the accelerations the steady-state sum leaves out.</p>
<h3>8.2 What matters most</h3>
<p>Table&nbsp;{tab_no[0]+1} changes one input at a time on the real bike at 200&nbsp;W ({hms(B["base_time_s"])}). On the climb, the power's accuracy and the mass
dominate: a power reading 2&nbsp;% low costs more than two minutes, and every kilogram over a minute. Drag area and rolling resistance matter on the
flat. A rider who wants comparable climbing times gains most from a calibrated power meter and an honest weight, then from the bike.</p>
{table(["Change", "Flat speed", "Climb time", "Climb time (%)"], sens_rows,
       "Sensitivity of the Bédoin time (real bike, 200 W) and of the flat speed to one input at a time.", "compact")}
<h3>8.3 The closed loop: grade, power, cadence and gears</h3>
<p>Given the power, the cadence, the gear and the grade, the speed is determined twice. The cadence and the gear give it by kinematics,
{mi('<mi>u</mi><mo>=</mo><mi>D</mi><mi>c</mi><mo>/</mo><mn>60</mn>')}. The power and the grade give it by the power balance of Section&nbsp;2, with the rider's mass, drag area and rolling
resistance. The distance is then the integral of speed over time, {mi('<mi>d</mi><mo>=</mo><mo>∫</mo><mi>v</mi><mspace width="0.1em"/><mi>d</mi><mi>t</mi>')}, which velo^orbit sums in steps of at most 50&nbsp;ms. With the exact mapping
the trainer makes the two speeds agree in steady riding: they are two measurements of one quantity, and their agreement is a test of the
whole chain.</p>
<p>The rides above take the power as given. In the application the inputs are separate: the grade comes from the route, power and cadence from the
trainer, and gears from the shifter. To check that they agree, we closed the loop. A simulated FTMS trainer (Zwift Cog, braking for 75&nbsp;kg) brakes by the parameters <code>Ride</code> sends it; at a constant
rider power its flywheel settles where the brake absorbs that power past the chain, which sets the cadence it reports, and it reports the power it absorbs,
at its hub. In one variant a power meter also reports the rider's power at the pedals; in another the trainer reports crank power instead (hub power / η).
A simulated rider shifts through <code>Ride</code> to keep 75–95&nbsp;rpm, the inner ring on climbs. The brake trim of Section&nbsp;7.5 runs, as for any real trainer. Table&nbsp;{tab_no[0]+1} gives the results at 200&nbsp;W.</p>
{table(["Difficulty", "Bike", "Speed from", "Time", "km/h", "vs power", "Cadence mean (min)", "Shifts"], loop_rows,
       "Bédoin at 200 W in the closed loop: route grade, trainer power and cadence, gears from the shifter. 200 W at the pedals is 195 W at the trainer's hub. The cadence minimum includes the start from rest.", "compact")}
<p>Four results stand out:</p>
<ul>
<li><b>At 100&nbsp;% difficulty the modes agree.</b> Speed from cadence and gear rides within {abs(ghub["time_s"]/hub["time_s"]-1)*100:.1f}&nbsp;% of the power mode, as Section&nbsp;7.4 derived. This confirms
the exact mapping end to end, on a real road and through every shift.</li>
<li><b>The trainer's power and a power meter's ride alike.</b> Taken at the hub (R400), the trainer's power rides the climb in {hms(hub["time_s"])}, as a power meter's
does ({hms(meter["time_s"])}). Until 0.10.2 the power mode removed η twice from the trainer's power, and the climb took {(hub0["time_s"]/crank0["time_s"]-1)*100:.1f}&nbsp;% longer
({hms(hub0["time_s"])} against {hms(crank0["time_s"])}). A trainer that reported crank power would now ride {(1-crank["time_s"]/hub["time_s"])*100:.1f}&nbsp;% fast ({hms(crank["time_s"])}).</li>
<li><b>The trainer difficulty must not touch the gear mode.</b> At a difficulty below 100&nbsp;% the trainer brakes part of the grade, the legs turn
faster, and speed from cadence and gear follows them. Before R382 this rode the climb in {hms(g50["time_s"])} against the power's {hms(p50["time_s"])} at 50&nbsp;%,
{g50["avg_kmh"]/p50["avg_kmh"]*100-100:.0f}&nbsp;% too fast. velo^orbit now has the trainer brake the whole road while the legs drive the bike, whatever the difficulty,
and the gear mode rides {hms(g50now["time_s"])} at 50&nbsp;% (Table&nbsp;{tab_no[0]}). The difficulty applies again as soon as the power decides the speed.</li>
<li><b>Both modes rest on the trainer's power reading.</b> Before the trim the gear mode did not: the trainer set the cadence, and the cadence the speed.
The trim now holds the brake to the power the trainer measures, so a trainer telling crank power is trimmed to brake η less, and the gear mode rides
{hms(gcrank["time_s"])}, as fast as the power mode with it ({hms(crank["time_s"])}). On the other side, the gear mode no longer depends on the brake (Section&nbsp;7.5).</li>
</ul>
<h3>8.4 The gears on the climb</h3>
<p>Gears decide the cadence, not the speed. Table&nbsp;{tab_no[0]+1} compares the two cassettes. The 52/36 × 10–36 bike reaches 60&nbsp;km/h at 90&nbsp;rpm
against 52&nbsp;km/h, with slightly larger steps between gears. Its easiest gear is almost the same as the compact's 34 × 34. On the Zwift Cog its hardest gear has
{mi('<mi>r</mi><mo>=</mo>')}{gr["r_max"]:.2f}, inside the wind cap on the hoods (2.35) but just past it on the tops (2.24), where velo^orbit marks it LIMIT.
Table&nbsp;{tab_no[0]+2} shows what the climb asks of the legs at 200&nbsp;W in the easiest gear: on the 9–10&nbsp;% forest ramps both bikes fall to 62–72&nbsp;rpm.
A 75&nbsp;kg rider at 200&nbsp;W would want a lower gear there, for example a 34 × 36.</p>
{table(["", "34/50 × 11–34 (default)", "36/52 × 10–36"], gear_rows, "The two bikes' gears on the 42 × 18 Zwift Cog.", "compact")}
{table(["Grade", "Default km/h", "Default rpm, 34 × 34", "36/52 bike km/h", "36/52 rpm, 36 × 36"], cad_rows,
       "Steady speed at 200 W and the cadence it needs in the easiest gear.", "compact")}
""")


def stars(n):
    return "●" * n + "○" * (5 - n)


S.append(f"""<h2>9. Comparison</h2>
{table(["", "Default", "Riding position", "Real bike setup", "Speed from cadence & gear"], [
    ["Speed realism", stars(3), stars(4), stars(5), stars(4)],
    ["Resistance realism", stars(2), stars(3), stars(5) + " with calibration", "as the bike setup"],
    ["Shifting realism", "fixed 24-step table", "fixed table", "the bike's own rings and cogs; synchronized, compensating or by hand, as Di2 and AXS", "as the bike setup"],
    ["Main error source", "C<sub>d</sub>A and C<sub>rr</sub> fixed at typical values", "C<sub>d</sub>A by position is typical, not the rider's", "the rider's own C<sub>d</sub>A; trainer power offset; η", "trainer power offset, through the trim; the trim's lag after a change"],
    ["Rider input", "weight", "+ position", "+ bike form, one-minute calibration", "none: the default since 0.10.3"],
    ["Speed records", "yes", "yes", "yes", "yes, unless the trainer fell short over 5&nbsp;% of the pedalling"],
    ["Fails gracefully", "—", "—", "uncalibrated: rollout learned while riding, else the trainer setup's gear; caps: LIMIT mark", "no cadence, or a trainer that cannot brake the road: the power's speed, LIMIT mark"],
], "The modes compared. Ratings summarise Sections 2–8: realism is how closely the ride follows the same rider outdoors, given the parameters' published spread.")}
<p><b>Realism.</b> The default mode already rides the physics that Martin et&nbsp;al. validated. Its error is the parameters: a rider who rides in the drops on
a gravel bike is mis-modelled by {abs(m("gravel")["flat250"]-m("drops")["flat250"]):.1f}&nbsp;km/h at 250&nbsp;W (Table&nbsp;8). Positions fix the larger part of that on
the flat, and the bike fixes the rest. The greatest gain in <em>feel</em> comes from the bike setup with calibration. Shifting becomes the bike's own, and
the trainer's resistance is exact in every gear (Section&nbsp;4), where an uncalibrated trainer felt as much as 35&nbsp;% too light on climbs and
72&nbsp;% too light into the wind (Table&nbsp;5). Uncalibrated, velo^orbit now learns the rollout while the rider pedals, which closes that gap to within the learning's error (Table&nbsp;7).</p>
<p><b>Accuracy.</b> The mapping is exact to floating-point precision, before FTMS rounds the parameters to its steps. Calibration adds a fraction of a percent. What remains is the rider's true
drag area (published ranges span ±15&nbsp;% around each position's value [4,5]) and the trainer's power accuracy (±1–2&nbsp;% for direct-drive units).
Both apply to every mode alike.</p>
<p><b>Choosing.</b> With the trim, speed from cadence and gear rides as fast as the power mode (Section&nbsp;8.3) while the screen follows the legs and the gear chart,
as a bike does: velo^orbit makes it the default. The power mode stays for trainers that cannot brake the road, for riders who want the difficulty to
soften the climbs, and for comparing with platforms that take the speed from power. Either way, comparable times need the bike set up and the trainer
calibrated.</p>
""")

test_rows = [
    ["orqwa-physics", "33", "speed at power; climbing and descent; wind; inertia and bearings; positions; tyres; gear ordering; derailleur shifts; the start gear on the outer ring; synchronized shift points and compensation, and each front-shifting mode; exact trainer mapping at many speeds, grades and winds; FTMS caps; mass scaling"],
    ["orqwa-session", "141", "ride integration; the chain takes its share of a power meter's power but not of the trainer's; synchronized shifting by default, and by hand; trainer updates and throttling; virtual gears and limit presses; derailleur shifts; bike changes mid-ride; calibration (8 tests: steady minute, dropouts, no speed, no cadence, unsteady, stops; the trainer brakes by the parameters as FTMS carries them); the rollout learned once from steady pedalling, and nothing from coasting or a speed that does not follow the flywheel; speed from cadence and gear (drive, freewheel, power fallback; a trainer in the loop rides the power's speed at 0, 50 and 100&nbsp;% difficulty; on a cassette, the trainer's speed on the bike's wheel); the brake trim (a trainer braking too little trimmed until cadence, gear and power agree; one far off falls back to the power's speed; unsteady pedalling, descents and a climb starting teach nothing; a near-flat road does)"],
    ["orqwa-devices", "91", "the FTMS and shifter protocols; a left side locked by Zwift recognised by its model, firmware and challenge, and taken to work again once it reports its buttons; the right side alone shifting through every gear while the left is locked, not yet known to work or off; a Click v2's B standing in for its −, and a button the rider gave an action keeping it"],
    ["orqwa-storage", "168", "bikes file (unreadable bikes kept aside, legacy profiles, set-up flag; crank length and front shifting read from files kept before them); each trainer's setup (calibration, learned rollout, trim, drivetrain, speed source, difficulty) by Bluetooth id, a trainer known only by name taking the setup without what was measured; riders' settings carried over once, old defaults corrected, the rider who used a trainer last deciding, a damaged file never overwritten; profile fields; pausing by pedalling on for profiles from before, and off when turned off"],
    ["orqwa-app", "459", "a bike saved mid-ride shifts its own gears at once; positions set the drag; another drivetrain starts the learned rollout and the trim afresh, keeping the calibration; workouts ride the whole road; speed records only from rides whose trainer fell short at most 5&nbsp;% of the pedalling; HUD layouts; pausing by pedalling (stop and go on, stale readings, coasting downhill and a flywheel running down, a refused resume asked again, only its own pause ended, a resume by hand)"],
    ["Godot smoke tests", "12 suites", "ride (gears, chainring shifts and their limits, HUD flash), bike form (custom teeth, crank length, front shifting) and drawing, devices (calibration dialog, bike prompt, the trainer's setup, the shifter's mapping), the state of each side of the shifter, profile (the pause setting), ride summary and history (a trainer that fell short), settings, UI"],
]
S.append(f"""<h2>10. Testing</h2>
<p>The claims of this paper are held by automated tests that run on every change (Table&nbsp;{tab_no[0]+1}). They test intended behaviour against the requirement,
not incidental output. The exact-mapping test, for example, compares the trainer's braking to the road's at several gears, speeds, a 12&nbsp;% grade and a
headwind to 10⁻⁹. The numbers in this paper were produced by the same Rust code the application runs (<code>orqwa-physics</code>,
<code>orqwa-session</code>), and velo^orbit's own calibration and rollout-learning code took part in the Monte Carlo studies. The programs that produced
them are kept with the paper's source in <code>docs/velorbit/paper</code>.</p>
{table(["Suite", "Tests", "What they hold"], test_rows, "Test inventory relevant to this paper.")}
""")

S.append(f"""<h2>11. Limitations and future work</h2>
<ul>
<li><b>Hub or crank power.</b> velo^orbit takes a trainer's power as measured at its hub (R400). A trainer that reported crank power would ride
{(1-crank["time_s"]/hub["time_s"])*100:.1f}&nbsp;% fast up Bédoin in either mode, the trim passing the error on to the gear mode (Section&nbsp;8.3). The trainer's setup is now kept per trainer (R403),
so a setting there, or one derived from a power meter ridden alongside, would settle it.</li>
<li><b>The trim trusts the trainer's power.</b> It holds the brake to what the trainer measures, so a trainer reading 3&nbsp;% high is trimmed to brake 3&nbsp;% less.
Beyond its range (0.67–1.5) it gives the speed back to the power and asks for a calibration; it does not tell a mis-set trainer from one whose brake cannot reach the road.</li>
<li><b>Learning the rollout</b> needs the cadence to wander a little over 40 readings, and a trainer whose speed follows its flywheel. Otherwise the
gear the trainer's setup names stays until the rider calibrates (Section&nbsp;6, Table&nbsp;7).</li>
<li><b>The trainer's brake law.</b> FTMS describes the parameters, not how a trainer turns them into force. A trainer whose brake departs from the law of
Section&nbsp;3 is still sent the best four parameters, and the calibrated mass absorbs part of the difference.</li>
<li><b>Drag area.</b> Positions use typical values. A field estimate from a ride (regressing power on speed on the flat) would fit the rider's own.</li>
<li><b>Air density</b> is fixed by choice. Altitude would lower drag by about 10&nbsp;% at 1000&nbsp;m.</li>
<li><b>Shifts in time.</b> Neither mode makes the cadence drop on a harder shift as the bike's inertia would. That needs the trainer to emulate the bike's
mass on the flywheel (FTMS has no such parameter), or a feed-forward resistance ramp.</li>
<li><b>Lateral dynamics</b> (lean, steering) affect only the picture, not the speed.</li>
<li><b>Shift maps.</b> Synchronized shifting uses Shimano's default compensation of two cogs and fixed shift points. Di2 and AXS let riders move both;
offering that is straightforward.</li>
<li><b>A locked left side</b> leaves no front lever, so compensating and by-hand shifting (Section&nbsp;5) need both sides. Only Zwift's servers can unlock it, and
velo^orbit does not ask them. A Click&nbsp;v2 under the lock has not been tried on hardware.</li>
</ul>
<h2>References</h2>
<ol class="refs">
<li>J. C. Martin, D. L. Milliken, J. E. Cobb, K. L. McFadden, A. R. Coggan. Validation of a mathematical model for road cycling power. <i>Journal of Applied Biomechanics</i> 14(3):276–291, 1998.</li>
<li>Bluetooth SIG. <i>Fitness Machine Service</i>, specification 1.0, 2017.</li>
<li>D. G. Wilson, T. Schmidt. <i>Bicycling Science</i>, 4th ed. MIT Press, 2020.</li>
<li>P. Debraux, F. Grappe, A. V. Manolova, W. Bertucci. Aerodynamic drag in cycling: methods of assessment. <i>Sports Biomechanics</i> 10(3):197–218, 2011.</li>
<li>T. N. Crouch, D. Burton, Z. A. LaBry, K. B. Blair. Riding against the wind: a review of competition cycling aerodynamics. <i>Sports Engineering</i> 20:81–110, 2017.</li>
<li>F. Grappe, R. Candau, A. Belli, J. D. Rouillon. Aerodynamic drag in field cycling with special reference to the Obree's position. <i>Ergonomics</i> 40(12):1299–1311, 1997.</li>
</ol>
<p class="meta">velo^orbit is free software (GPL-3.0), a fork of ORQWA. The model is in <code>core/orqwa-physics</code> and <code>core/orqwa-session</code>; design
records ADR&nbsp;0003, 0105, 0106, 0107 (amended) and 0109; requirements R373–R382, R384–R386, R398, R400, R402 and R403–R407.</p>
""")

CSS = """
@page { size: A4; margin: 18mm 17mm 18mm 17mm; }
body { font-family: "Charter", "Georgia", "Times New Roman", serif; font-size: 10.4pt; line-height: 1.45; color: #191919; }
header { text-align: center; margin-bottom: 10pt; }
h1 { font-family: Inter, Helvetica, Arial, sans-serif; font-size: 21pt; margin: 0 0 4pt; letter-spacing: -0.01em; }
.subtitle { font-size: 12.5pt; margin: 0 0 6pt; color: #333; }
.meta { font-size: 9pt; color: #666; }
h2 { font-family: Inter, Helvetica, Arial, sans-serif; font-size: 13pt; margin: 16pt 0 5pt; break-after: avoid; }
h3 { font-family: Inter, Helvetica, Arial, sans-serif; font-size: 11pt; margin: 11pt 0 4pt; break-after: avoid; }
.abstract { border-top: 1px solid #ccc; border-bottom: 1px solid #ccc; padding: 2pt 0 6pt; margin: 4pt 0 10pt; }
.abstract h2 { margin-top: 6pt; font-size: 11pt; }
p { margin: 0 0 6pt; text-align: justify; hyphens: auto; }
figure { margin: 8pt 0 10pt; break-inside: avoid; }
figcaption { font-size: 9pt; color: #333; margin-top: 3pt; font-family: Inter, Helvetica, Arial, sans-serif; }
table { border-collapse: collapse; width: 100%; margin: 8pt 0 10pt; font-size: 9pt; font-family: Inter, Helvetica, Arial, sans-serif; break-inside: avoid; }
table caption { caption-side: top; text-align: left; font-size: 9pt; margin-bottom: 3pt; color: #333; }
th { text-align: left; border-bottom: 1.2px solid #191919; padding: 3pt 5pt; font-weight: 600; }
td { border-bottom: 1px solid #e4e4e4; padding: 2.5pt 5pt; vertical-align: top; }
table.compact td, table.compact th { padding: 1.4pt 5pt; }
math[display=block] { margin: 6pt 0; font-size: 11.5pt; }
code { font-family: "JetBrains Mono", Menlo, monospace; font-size: 8.6pt; }
ol.refs li { font-size: 9pt; margin-bottom: 3pt; }
"""

doc = f"""<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>Simulating the Road on a Smart Trainer — velo^orbit</title>
<style>{CSS}</style></head><body>{''.join(S)}</body></html>"""
open(f"{OUT}/velorbit-physics.html", "w").write(doc)
print("figures", fig_no[0], "tables", tab_no[0])
