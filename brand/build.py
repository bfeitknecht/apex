# /// script
# requires-python = ">=3.12"
# dependencies = ["fonttools[woff]>=4", "pillow>=11"]
# ///
"""Render the brand assets and copy the public icons to static/assets."""

import json
import math
import shutil
import subprocess
from pathlib import Path

from fontTools.misc.transform import Identity
from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.t2CharStringPen import T2CharStringPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont
from PIL import Image

BRAND = Path(__file__).resolve().parent
FONTS = BRAND.parent / "assets"
SITE = BRAND.parent / "static" / "assets"
SIZES = [16, 32, 48, 64, 128, 180, 192, 256, 512, 1024]
ICO_SIZES = [16, 32, 48, 64]


SHAPES = {"circle": "", "square": "-square", "rounded": "-rounded"}


def typst(
    fmt: str,
    out: Path,
    inputs: dict[str, str],
    ppi: float | None = None,
    source: str = "mark.typ",
) -> None:
    cmd = [
        "typst",
        "compile",
        "--format",
        fmt,
        "--font-path",
        str(FONTS),
    ]
    for key, value in inputs.items():
        cmd += ["--input", f"{key}={value}"]
    if ppi:
        cmd += ["--ppi", f"{ppi:g}"]
    subprocess.run([*cmd, str(BRAND / source), str(out)], check=True)


def add_north_east_arrow(font: TTFont) -> None:
    """Add U+2197, which Commit Mono does not have: its right arrow, turned by 45 degrees."""
    name, source = "arrowupright", "arrowright"
    glyphs = font.getGlyphSet()
    width = glyphs[source].width
    turn = Identity.rotate(math.radians(45))
    bounds = BoundsPen(glyphs)
    glyphs[source].draw(TransformPen(bounds, turn))
    left, bottom, right, top = bounds.bounds
    original = BoundsPen(glyphs)
    glyphs[source].draw(original)
    # In the middle of the cell, at the height of the right arrow.
    x = (width - left - right) / 2
    y = (original.bounds[1] + original.bounds[3] - bottom - top) / 2
    pen = T2CharStringPen(width, glyphs)
    glyphs[source].draw(TransformPen(pen, Identity.translate(x, y).transform(turn)))

    top_dict = font["CFF "].cff[0]
    outlines = top_dict.CharStrings
    order = font.getGlyphOrder()
    outlines.charStringsIndex.append(
        pen.getCharString(top_dict.Private, top_dict.GlobalSubrs)
    )
    outlines.charStrings[name] = len(outlines.charStringsIndex) - 1
    if name not in top_dict.charset:
        top_dict.charset.append(name)
    font.setGlyphOrder([*(glyph for glyph in order if glyph != name), name])
    font["hmtx"][name] = (width, round(left + x))
    for table in font["cmap"].tables:
        if table.isUnicode():
            table.cmap[0x2197] = name


def main() -> None:
    # Typst needs the OTF. The site serves the WOFF2.
    font = TTFont(FONTS / "CommitMono-400-Regular.otf", recalcTimestamp=False)
    add_north_east_arrow(font)
    font.flavor = "woff2"
    font.save(FONTS / "CommitMono-400-Regular.woff2")

    (BRAND / "png").mkdir(exist_ok=True)
    for shape, name in SHAPES.items():
        inputs = {"shape": shape}
        typst("svg", BRAND / f"mark{name}.svg", inputs)
        for size in SIZES:
            # The page is 32 pt; 72 pt per inch.
            typst(
                "png",
                BRAND / "png" / f"mark{name}-{size}.png",
                inputs,
                ppi=size * 72 / 32,
            )

    # 144 ppi: 1 pt = 2 px, the page is the display size in pixels.
    for variant in ("dark", "light"):
        typst(
            "png",
            BRAND / "png" / f"wallpaper-{variant}.png",
            {"variant": variant},
            ppi=144,
            source="wallpaper.typ",
        )

    big = Image.open(BRAND / "png" / "mark-rounded-256.png")
    big.save(BRAND / "favicon.ico", sizes=[(s, s) for s in ICO_SIZES])

    palette = json.loads((BRAND / "palette.json").read_text())
    lines = [
        "/* The 0xbf palette. Generated from palette.json by `just brand`; edit the JSON. */",
        ":root {",
        "  color-scheme: light dark;",
    ]
    for role in palette["light"]:
        light, dark = palette["light"][role]["oklch"], palette["dark"][role]["oklch"]
        lines.append(f"  --{role}: light-dark({light}, {dark});")
    lines.append("}")
    (BRAND / "palette.css").write_text("\n".join(lines) + "\n")

    shutil.copyfile(BRAND / "mark-rounded.svg", SITE / "favicon.svg")
    shutil.copyfile(BRAND / "favicon.ico", SITE / "favicon.ico")
    shutil.copyfile(
        BRAND / "png" / "mark-rounded-180.png", SITE / "apple-touch-icon.png"
    )
    shutil.copyfile(BRAND / "mark.svg", SITE / "mark.svg")


if __name__ == "__main__":
    main()
