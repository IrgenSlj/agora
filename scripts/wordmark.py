#!/usr/bin/env python3
"""wordmark.py CONFUFONT_DIR: draw Agora's wordmark from the Confu sources.

Reads the Bold and Bold Italic masters (UFO glyph files) and writes
crates/agora-draw/src/wordmark.svg: AGORA as solid Confu Bold, the Confu Italic line on top
(the Bold Italic shape stroked inside its own edge, as Confu's build draws Regular and
Italic, inset and leaning left like the italic A), and SOFTWARE FACTORY below as the line
alone. Colours are CSS classes; the page fills them from theme.json.

It also writes crates/agora-term/src/wordmark.txt: the same AGORA as pixels for a truecolor
terminal, two pixels a row. Each pixel is three hex digits: the letter it belongs to, how
much of it the solid covers, and how much neon light it gets (the line and its glow). The
home screen colours them from theme.json. Standard library only; run it again when Confu
changes.
"""
import math
import re
import subprocess
import sys
from pathlib import Path

CAP = 720  # Confu's cap height, units per em 1000
LINE = 36  # Confu's line weight for Regular and Italic, drawn inside the edge
WORD = "AGORA"
SUB = "SOFTWARE FACTORY"
SUB_SCALE = 0.25  # subtitle cap height as a share of the wordmark's
GAP = 150  # space between the wordmark and the subtitle, in font units
PAD = 40  # room for the glow around the letters
INSET = 0.88  # the neon line's size against the solid letter, scaled about its centre
SHIFT = 20  # how much further left than the italic A's own lean every line sits, in font units
TERM_CAP = 14  # the terminal wordmark's cap height in pixels; a row holds two
TERM_LINE = 1.0  # its neon line's width in pixels
TERM_SIGMA = 0.9  # its glow's spread in pixels
TERM_GLOW = 0.99  # its glow's strength against the line
TERM_MARGIN = 2  # pixels around the letters for the glow
SAMPLES = 4  # samples a pixel side, for smooth edges

POINT = re.compile(r"<point\s+([^>]*?)/>")
ATTR = re.compile(r'(\w+)="([^"]*)"')


def glyph(ufo, ch):
    name = "space" if ch == " " else ch + "_"
    if ch == " ":
        return 280, []
    text = (ufo / "glyphs" / f"{name}.glif").read_text()
    width = float(re.search(r'<advance width="([\d.]+)"', text).group(1))
    contours = []
    for body in re.findall(r"<contour>(.*?)</contour>", text, re.S):
        pts = []
        for m in POINT.finditer(body):
            a = dict(ATTR.findall(m.group(1)))
            pts.append((float(a["x"]), float(a["y"]), a.get("type", "off")))
        contours.append(pts)
    return width, contours


def middle(contours):
    xs = [p[0] for pts in contours for p in pts]
    return (min(xs) + max(xs)) / 2


def centre(contours):
    """The x of the area's centre, from the outline's points (holes count against it)."""
    area = moment = 0.0
    for pts in contours:
        for (x0, y0, _), (x1, y1, _) in zip(pts, pts[1:] + pts[:1]):
            k = x0 * y1 - x1 * y0
            area += k
            moment += (x0 + x1) * k
    return moment / (3 * area)


def num(v):
    return f"{v:.1f}".rstrip("0").rstrip(".")


def shrink(contours, k, cx, cy=CAP / 2):
    """The contours scaled by k about (cx, cy)."""
    return [[(cx + (x - cx) * k, cy + (y - cy) * k, t) for x, y, t in pts] for pts in contours]


def path(contours, dx, scale=1.0, dy=0.0):
    """SVG path data, y flipped so the cap line is at dy and the baseline at dy + CAP * scale."""

    def xy(p):
        return f"{num(dx + p[0] * scale)} {num(dy + (CAP - p[1]) * scale)}"

    out = []
    for pts in contours:
        # Start on a point that lies on the curve.
        k = next(i for i, p in enumerate(pts) if p[2] != "off")
        pts = pts[k:] + pts[:k]
        out.append("M" + xy(pts[0]))
        pending = []
        for p in pts[1:] + pts[:1]:
            if p[2] == "off":
                pending.append(p)
            elif p[2] == "curve":
                out.append("C" + " ".join(xy(q) for q in pending + [p]))
                pending = []
            elif p[2] == "qcurve":
                out.append("Q" + " ".join(xy(q) for q in pending + [p]))
                pending = []
            else:
                out.append("L" + xy(p))
        out.append("Z")
    return "".join(out)


def word(bold, italic):
    """Each letter of AGORA: its x, its solid contours, its line's contours and the x shift
    that places the line on the solid."""

    def tube(ch):
        """The letter's line scaled about its middle, so it sits inside the solid like a
        neon tube on a sign, and how far its area's centre falls from the solid's."""
        _, solid = glyph(bold, ch)
        _, soft = glyph(italic, ch)
        soft = shrink(soft, INSET, middle(soft))
        dx = middle(solid) - middle(soft)
        return soft, dx, centre(soft) + dx - centre(solid)

    # The italic A, centred, leans left of its solid letter; every line leans that way, and more.
    lean = tube("A")[2] - SHIFT
    out, x = [], 0.0
    for ch in WORD:
        w, solid = glyph(bold, ch)
        soft, dx, off = tube(ch)
        out.append((x, solid, soft, dx + lean - off))
        x += w
    return out, x


def main():
    src = Path(sys.argv[1]).expanduser()
    bold = src / "sources" / "Confu-Bold.ufo"
    italic = src / "sources" / "Confu-BoldItalic.ufo"
    commit = subprocess.run(
        ["git", "-C", str(src), "rev-parse", "--short=12", "HEAD"],
        capture_output=True, text=True, check=True,
    ).stdout.strip()
    notice = (
        f"Drawn from the Confu typeface (Confufont {commit}) by scripts/wordmark.py. "
        "Confu: Copyright 2026 Irgen Salianji, with Reserved Font Name \"Confu\", "
        "licensed under the SIL Open Font License 1.1."
    )
    letters_at, advance = word(bold, italic)

    letters, defs = [], []
    for i, (ch, (x, solid, soft, shift)) in enumerate(zip(WORD, letters_at)):
        clip = f"wm{ch}"
        line = path(soft, shift)
        if not any(d.startswith(f'<clipPath id="{clip}"') for d in defs):
            defs.append(f'<clipPath id="{clip}"><path d="{line}"/></clipPath>')
        letters.append(
            f'<g transform="translate({num(PAD + x)} {PAD})">'
            f'<path class="s s{i}" d="{path(solid, 0)}"/>'
            f'<path class="n n{i}" clip-path="url(#{clip})" d="{line}"/></g>'
        )
    width = PAD + advance + PAD

    # The subtitle: the neon line alone, no solid, tracked out to the wordmark's width. Each
    # letter takes the next neon colour; the class scales the line with the letter.
    sub = [(ch, *glyph(italic, ch)) for ch in SUB]
    ink = sum(w for _, w, _ in sub) * SUB_SCALE
    track = (width - 2 * PAD - ink) / (len(SUB) - 1)
    top = PAD + CAP + GAP
    parts, sx, k = [], PAD, 0
    for ch, w, contours in sub:
        if contours:
            d = path(contours, 0)
            clip = f"ws{ch}"
            if not any(c.startswith(f'<clipPath id="{clip}"') for c in defs):
                defs.append(f'<clipPath id="{clip}"><path d="{d}"/></clipPath>')
            parts.append(
                f'<g transform="translate({num(sx)} {num(top)}) scale({SUB_SCALE})">'
                f'<path class="n n{k % len(WORD)}" clip-path="url(#{clip})" d="{d}"/></g>'
            )
            k += 1
        sx += w * SUB_SCALE + track
    height = top + CAP * SUB_SCALE + PAD

    svg = (
        f"<!-- {notice} -->\n"
        f'<svg class="wordmark" viewBox="0 0 {num(width)} {num(height)}" role="img" '
        'aria-labelledby="wm-title"><title id="wm-title">Agora, software factory</title>'
        '<defs><filter id="wm-glow" x="-20%" y="-20%" width="140%" height="140%">'
        '<feGaussianBlur stdDeviation="14" result="b"/><feMerge><feMergeNode in="b"/>'
        '<feMergeNode in="SourceGraphic"/></feMerge></filter>'
        + "".join(defs)
        + '</defs><g class="letters">'
        + "".join(letters)
        + '</g><g class="sub">'
        + "".join(parts)
        + "</g></svg>\n"
    )
    out = Path(__file__).resolve().parent.parent / "crates/agora-draw/src/wordmark.svg"
    out.write_text(svg)
    print(f"{out.name}: {len(svg)} bytes, {num(width)} x {num(height)} units")

    text = f"# {notice}\n" + pixels(letters_at)
    out = Path(__file__).resolve().parent.parent / "crates/agora-term/src/wordmark.txt"
    out.write_text(text)
    print(f"{out.name}: {len(text)} bytes, {text.splitlines()[1]} pixels")


def flatten(pts, steps=12):
    """One contour as a polygon: each curve cut into short straight steps."""
    k = next(i for i, p in enumerate(pts) if p[2] != "off")
    pts = pts[k:] + pts[:k]
    out = [(pts[0][0], pts[0][1])]
    pending = []
    for p in pts[1:] + pts[:1]:
        if p[2] == "off":
            pending.append(p)
            continue
        a = out[-1]
        for i in range(1, steps + 1) if pending else ():
            t = i / steps
            u = 1 - t
            if len(pending) == 2:
                b, c = pending
                out.append(tuple(u**3 * a[j] + 3 * u * u * t * b[j] + 3 * u * t * t * c[j] + t**3 * p[j] for j in (0, 1)))
            else:
                b = pending[0]
                out.append(tuple(u * u * a[j] + 2 * u * t * b[j] + t * t * p[j] for j in (0, 1)))
        if not pending:
            out.append((p[0], p[1]))
        pending = []
    return out


def inside(polys, x, y):
    """Whether (x, y) is inside the shape, by the nonzero winding rule fonts use."""
    w = 0
    for poly in polys:
        for (x0, y0), (x1, y1) in zip(poly, poly[1:] + poly[:1]):
            if (y0 <= y < y1 or y1 <= y < y0) and x0 + (y - y0) * (x1 - x0) / (y1 - y0) > x:
                w += 1 if y1 > y0 else -1
    return w != 0


def to_edge(polys, x, y):
    """How far (x, y) lies from the shape's nearest edge."""
    best = math.inf
    for poly in polys:
        for (x0, y0), (x1, y1) in zip(poly, poly[1:] + poly[:1]):
            dx, dy = x1 - x0, y1 - y0
            n = dx * dx + dy * dy
            t = 0 if n == 0 else max(0, min(1, ((x - x0) * dx + (y - y0) * dy) / n))
            best = min(best, math.hypot(x0 + t * dx - x, y0 + t * dy - y))
    return best


def pixels(letters_at):
    """The wordmark as terminal pixels: a "W H" line, then H rows of W pixels, each three hex
    digits (letter, solid cover, light). Background pixels take the nearest letter, for its
    glow's colour."""
    s = TERM_CAP / CAP
    shapes = []
    for x, solid, soft, shift in letters_at:
        sp = [[(x + px, py) for px, py in flatten(c)] for c in solid]
        lp = [[(x + shift + px, py) for px, py in flatten(c)] for c in soft]
        xs = [p[0] for poly in sp + lp for p in poly]
        shapes.append((sp, lp, min(xs), max(xs)))
    pts = [p for sp, lp, _, _ in shapes for poly in sp + lp for p in poly]
    left, top = min(p[0] for p in pts), max(p[1] for p in pts)
    m = TERM_MARGIN
    width = math.ceil((max(p[0] for p in pts) - left) * s) + 2 * m
    height = math.ceil((top - min(p[1] for p in pts)) * s) + 2 * m
    height += height % 2
    line = TERM_LINE / s
    solid = [[0.0] * width for _ in range(height)]
    lit = [[0.0] * width for _ in range(height)]
    who = [[-1] * width for _ in range(height)]
    for py in range(height):
        for px in range(width):
            for a in range(SAMPLES):
                for b in range(SAMPLES):
                    ux = left + (px - m + (a + 0.5) / SAMPLES) / s
                    uy = top - (py - m + (b + 0.5) / SAMPLES) / s
                    for i, (sp, lp, x0, x1) in enumerate(shapes):
                        if not x0 - 1 <= ux <= x1 + 1:
                            continue
                        if inside(sp, ux, uy):
                            solid[py][px] += 1 / SAMPLES**2
                            who[py][px] = i
                        if inside(lp, ux, uy) and to_edge(lp, ux, uy) < line:
                            lit[py][px] += 1 / SAMPLES**2
                            who[py][px] = i
    middles = [(x0 + x1) / 2 for _, _, x0, x1 in shapes]
    for py in range(height):
        for px in range(width):
            if who[py][px] < 0:
                ux = left + (px - m + 0.5) / s
                who[py][px] = min(range(len(middles)), key=lambda i: abs(middles[i] - ux))
    # The glow: the line blurred by a Gaussian, across then down.
    r = math.ceil(TERM_SIGMA * 2.5)
    k = [math.exp(-d * d / (2 * TERM_SIGMA**2)) for d in range(-r, r + 1)]
    k = [v / sum(k) for v in k]
    across = [[sum(k[j] * row[min(width - 1, max(0, px + j - r))] for j in range(len(k))) for px in range(width)] for row in lit]
    glow = [[sum(k[j] * across[min(height - 1, max(0, py + j - r))][px] for j in range(len(k))) for px in range(width)] for py in range(height)]
    rows = [f"{width} {height}"]
    for py in range(height):
        cells = []
        for px in range(width):
            light = min(1.0, max(lit[py][px], TERM_GLOW * glow[py][px]))
            cells.append(f"{who[py][px]}{round(solid[py][px] * 15):x}{round(light * 15):x}")
        rows.append("".join(cells))
    return "\n".join(rows) + "\n"


if __name__ == "__main__":
    main()
