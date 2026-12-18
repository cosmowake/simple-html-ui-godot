#!/usr/bin/env python3
"""Makes crates/gdext/fonts/password.ttf, where every character is a dot. Needs fonttools."""
import os
from math import cos, pi, sin

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib.tables._c_m_a_p import CmapSubtable

os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))

ADVANCE, X, Y, R = 600, 300, 360, 190


def circle():
    """Eight arcs: good enough for a dot a few pixels wide."""
    pen = TTGlyphPen(None)
    at = lambda a, r=R: (round(X + r * sin(a)), round(Y + r * cos(a)))
    pen.moveTo(at(0))
    for i in range(8):
        middle = (i + 0.5) * pi / 4
        pen.qCurveTo(at(middle, R / cos(pi / 8)), at((i + 1) * pi / 4))
    pen.closePath()
    return pen.glyph()


font = FontBuilder(1000, isTTF=True)
font.setupGlyphOrder([".notdef", "dot"])
font.setupCharacterMap({0x20: "dot"})
everything = CmapSubtable.newSubtable(13)
everything.platformID, everything.platEncID, everything.language = 3, 10, 0
everything.cmap = {c: "dot" for c in range(0x20, 0x110000)}
font.font["cmap"].tables = [everything]
font.setupGlyf({".notdef": circle(), "dot": circle()})
font.setupHorizontalMetrics({".notdef": (ADVANCE, X - R), "dot": (ADVANCE, X - R)})
font.setupHorizontalHeader(ascent=1069, descent=-293)  # as in Noto Sans, so that fields are as high
font.setupNameTable({"familyName": "hudml-password", "styleName": "Regular"})
font.setupOS2(sTypoAscender=1069, sTypoDescender=-293, usWinAscent=1069, usWinDescent=293)
font.setupPost()
font.save("crates/gdext/fonts/password.ttf")
