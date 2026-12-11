#!/usr/bin/env python3
"""Build the original monochrome, COLR, and sbix test glyphs."""

from pathlib import Path
from struct import pack
from zlib import compress, crc32

from fontTools.colorLib.builder import buildCOLR, buildCPAL
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import newTable
from fontTools.ttLib.tables.sbixGlyph import Glyph
from fontTools.ttLib.tables.sbixStrike import Strike


def rectangle(left, right):
    pen = TTGlyphPen(None)
    if left != right:
        pen.moveTo((left, 0))
        pen.lineTo((left, 600))
        pen.lineTo((right, 600))
        pen.lineTo((right, 0))
        pen.closePath()
    return pen.glyph()


glyphs = {
    ".notdef": rectangle(0, 0),
    "mono": rectangle(50, 550),
    "palette": rectangle(0, 0),
    "bitmap": rectangle(0, 0),
    "left": rectangle(50, 350),
    "right": rectangle(350, 650),
}
builder = FontBuilder(1000, isTTF=True)
builder.setupGlyphOrder(list(glyphs))
builder.setupCharacterMap({ord("A"): "mono", ord("B"): "palette", ord("C"): "bitmap"})
builder.setupGlyf(glyphs)
builder.setupHorizontalMetrics(
    {name: (750, glyph.xMin if glyph.numberOfContours else 0)
     for name, glyph in glyphs.items()}
)
builder.setupHorizontalHeader(ascent=800, descent=-200)
builder.setupNameTable({"familyName": "Necrosis Color Fixture", "styleName": "Regular", "psName": "NecrosisColorFixture-Regular"})
builder.setupOS2(sTypoAscender=800, sTypoDescender=-200,
                 usWinAscent=800, usWinDescent=200)
builder.setupPost()
builder.setupHead(created=2082844800, modified=2082844800)
builder.font.recalcTimestamp = False
builder.font["COLR"] = buildCOLR({"palette": [("left", 0), ("right", 1)]}, version=0)
builder.font["CPAL"] = buildCPAL([[(1.0, 0.0, 0.0, 0.5), (0.0, 1.0, 0.0, 1.0)]])


def chunk(tag, data):
    return pack(">I", len(data)) + tag + data + pack(">I", crc32(tag + data))


# A 12 x 12 straight-alpha magenta square at the test's exact size.
png = (
    bytes.fromhex("89504e470d0a1a0a")
    + chunk(b"IHDR", pack(">IIBBBBB", 12, 12, 8, 6, 0, 0, 0))
    + chunk(b"IDAT", compress((bytes([0]) + bytes([255, 0, 255, 128]) * 12) * 12))
    + chunk(b"IEND", b"")
)
sbix = newTable("sbix")
strike = Strike(ppem=40, resolution=72)
strike.glyphs["bitmap"] = Glyph(
    glyphName="bitmap", graphicType="png ", imageData=png, originOffsetX=2
)
sbix.strikes[40] = strike
builder.font["sbix"] = sbix
builder.save(Path(__file__).with_name("necrosis-color-fixture.ttf"))
