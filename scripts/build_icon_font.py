#!/usr/bin/env python3
"""Build the Saturn bar icon font.

The bar icon is a glyph, not a raster: the shell draws icon-font text and tints
it with the bar's own foreground/active colours, so the mark follows every
Omarchy theme (including a transparent bar) without a second colour path.

This script turns the simplified mark into filled outlines and writes a
one-glyph TrueType font plus an SVG preview of the same outlines. The dashboard
keeps the full-colour, animated `SaturnMark`; this is only the 12 px bar mark.

The geometry: planet 340, ring 460x110, 100-unit band, 60-unit gap, 20 degrees
of tilt. The gap is what keeps the dome, band and lower cap readable at bar
size.

Build dependencies (development only, not needed at runtime):

    python3 -m pip install --user fonttools skia-pathops

Run from the repository root:

    python3 scripts/build_icon_font.py
"""

import math
from pathlib import Path

import pathops
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.cu2quPen import Cu2QuPen
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen


ROOT = Path(__file__).resolve().parents[1]
FONT_PATH = ROOT / "assets" / "SaturnIcons.ttf"
SVG_PATH = ROOT / "assets" / "saturn-glyph.svg"

EM = 1000
CX, CY = 500.0, 470.0
PLANET_R = 340.0
RING_RX, RING_RY = 460.0, 110.0
BAND = 100.0
GAP = 60.0
TILT = -20.0
CODEPOINT = 0xE900
GLYPH_NAME = "saturn"
FAMILY = "Saturn Icons"

KAPPA = 0.5522847498307936


def ring_point(x, y, rotation, cx, cy):
    """Rotate a local point around the ring centre, in SVG coordinates."""
    angle = math.radians(rotation)
    cos, sin = math.cos(angle), math.sin(angle)
    return (cx + x * cos - y * sin, cy + x * sin + y * cos)


def ellipse(rx, ry, rotation=0.0, cx=CX, cy=CY):
    """A closed four-segment cubic ellipse, rotated around (cx, cy)."""
    local = [
        ((rx, 0.0), (rx, ry * KAPPA), (rx * KAPPA, ry), (0.0, ry)),
        ((0.0, ry), (-rx * KAPPA, ry), (-rx, ry * KAPPA), (-rx, 0.0)),
        ((-rx, 0.0), (-rx, -ry * KAPPA), (-rx * KAPPA, -ry), (0.0, -ry)),
        ((0.0, -ry), (rx * KAPPA, -ry), (rx, -ry * KAPPA), (rx, 0.0)),
    ]
    path = pathops.Path()
    start = ring_point(*local[0][0], rotation, cx, cy)
    path.moveTo(*start)
    for segment in local:
        points = [ring_point(*point, rotation, cx, cy) for point in segment[1:]]
        path.cubicTo(*points[0], *points[1], *points[2])
    path.close()
    return path


def rectangle(x0, y0, x1, y1, rotation=0.0, cx=CX, cy=CY):
    path = pathops.Path()
    corners = [ring_point(x, y, rotation, cx, cy)
               for x, y in ((x0, y0), (x1, y0), (x1, y1), (x0, y1))]
    path.moveTo(*corners[0])
    for corner in corners[1:]:
        path.lineTo(*corner)
    path.close()
    return path


def ring_band(width, rotation=TILT):
    outer = ellipse(RING_RX + width / 2, RING_RY + width / 2, rotation)
    if RING_RX - width / 2 <= 0 or RING_RY - width / 2 <= 0:
        # A stroke wider than the minor radius closes the hole and fills the
        # ellipse; the gap band is that case.
        return outer
    inner = ellipse(RING_RX - width / 2, RING_RY - width / 2, rotation)
    return pathops.op(outer, inner, pathops.PathOp.DIFFERENCE)


def saturn_path():
    """Planet, the front band crossing it, and the band emerging behind it.

    The front band crosses the disc with a gap cut around it. The back band is
    the other half of the same ring; the planet covers its middle, so it reads
    as passing behind the planet and emerging on both sides. Without it the
    ring ends at the planet's right edge and the ink sits off-centre.
    """
    front = rectangle(-2000, 0, 2000, 2000, TILT)
    back = rectangle(-2000, -2000, 2000, 0, TILT)
    band = ring_band(BAND)
    gap_band = ring_band(BAND + GAP * 2)
    front_band = pathops.op(band, front, pathops.PathOp.INTERSECTION)
    back_band = pathops.op(band, back, pathops.PathOp.INTERSECTION)
    front_gap = pathops.op(gap_band, front, pathops.PathOp.INTERSECTION)
    planet = pathops.op(ellipse(PLANET_R, PLANET_R), front_gap, pathops.PathOp.DIFFERENCE)
    return pathops.op(pathops.op(planet, front_band, pathops.PathOp.UNION),
                      back_band, pathops.PathOp.UNION)


def build_font(glyph):
    builder = FontBuilder(EM, isTTF=True)
    builder.setupGlyphOrder([".notdef", GLYPH_NAME])
    builder.setupCharacterMap({CODEPOINT: GLYPH_NAME})
    builder.setupGlyf({".notdef": TTGlyphPen(None).glyph(), GLYPH_NAME: glyph})
    builder.setupHorizontalMetrics({".notdef": (EM, 0), GLYPH_NAME: (EM, 0)})
    builder.setupHorizontalHeader(ascent=EM, descent=0)
    builder.setupNameTable({
        "familyName": FAMILY,
        "styleName": "Regular",
        "uniqueFontIdentifier": f"{FAMILY} Regular 1.000",
        "fullName": f"{FAMILY} Regular",
        "psName": "SaturnIcons-Regular",
        "version": "Version 1.000",
    })
    builder.setupOS2(
        sTypoAscender=EM,
        sTypoDescender=0,
        usWinAscent=EM,
        usWinDescent=0,
        achVendID="NONE",
        fsType=0,
    )
    builder.setupPost()
    builder.save(FONT_PATH)


def build_svg(path):
    pen = SVGPathPen(None)
    path.draw(pen)
    commands = pen.getCommands()
    SVG_PATH.write_text(
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1000 1000">\n'
        "<!-- Generated by scripts/build_icon_font.py. Bar mark only. -->\n"
        f'<path fill="#fff" fill-rule="nonzero" d="{commands}"/>\n'
        "</svg>\n"
    )


def main():
    path = saturn_path()
    if not path.area:
        raise SystemExit("the glyph is empty")
    pen = TTGlyphPen(None)
    path.draw(TransformPen(Cu2QuPen(pen, 0.5), (1, 0, 0, -1, 0, EM)))
    build_font(pen.glyph())
    build_svg(path)
    print(f"wrote {FONT_PATH.relative_to(ROOT)} ({FONT_PATH.stat().st_size} bytes)")
    print(f"wrote {SVG_PATH.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
