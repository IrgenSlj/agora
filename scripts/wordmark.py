#!/usr/bin/env python3
"""wordmark.py CONFUFONT_DIR: draw Agora's wordmark from the Confu sources.

Reads the Bold and Bold Italic masters (UFO glyph files) and writes
crates/agora-draw/src/wordmark.svg: AGORA as solid Confu Bold, the Confu Italic line on top
(the Bold Italic shape stroked inside its own edge, as Confu's build draws Regular and
Italic, inset and leaning left like the italic A), and SOFTWARE FACTORY below as the line
alone. Colours are CSS classes; the page fills them from theme.json. Standard library only;
run it again when Confu changes.
"""
import re
import subprocess
import sys
from pathlib import Path

CAP = 720  # Confu's cap height, units per em 1000
LINE = 36  # Confu's line weight for Regular and Italic, drawn inside the edge
WORD = "AGORA"
SUB = "SOFTWARE FACTORY"
SUB_SCALE = 0.2  # subtitle cap height as a share of the wordmark's
GAP = 150  # space between the wordmark and the subtitle, in font units
PAD = 40  # room for the glow around the letters
INSET = 0.88  # the neon line's size against the solid letter, scaled about its centre
SHIFT = 20  # how much further left than the italic A's own lean every line sits, in font units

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


def main():
    src = Path(sys.argv[1]).expanduser()
    bold = src / "sources" / "Confu-Bold.ufo"
    italic = src / "sources" / "Confu-BoldItalic.ufo"
    commit = subprocess.run(
        ["git", "-C", str(src), "rev-parse", "--short=12", "HEAD"],
        capture_output=True, text=True, check=True,
    ).stdout.strip()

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

    letters, defs, x = [], [], PAD
    for i, ch in enumerate(WORD):
        w, solid = glyph(bold, ch)
        soft, dx, off = tube(ch)
        clip = f"wm{ch}"
        line = path(soft, dx + lean - off)
        if not any(d.startswith(f'<clipPath id="{clip}"') for d in defs):
            defs.append(f'<clipPath id="{clip}"><path d="{line}"/></clipPath>')
        letters.append(
            f'<g transform="translate({num(x)} {PAD})">'
            f'<path class="s s{i}" d="{path(solid, 0)}"/>'
            f'<path class="n n{i}" clip-path="url(#{clip})" d="{line}"/></g>'
        )
        x += w
    width = x + PAD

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
        f"<!-- Drawn from the Confu typeface (Confufont {commit}) by scripts/wordmark.py. "
        "Confu: Copyright 2026 Irgen Salianji, with Reserved Font Name \"Confu\", "
        "licensed under the SIL Open Font License 1.1. -->\n"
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


if __name__ == "__main__":
    main()
