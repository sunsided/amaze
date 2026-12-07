"""Builds the GUI's embedded fonts: Latin subsets of Atkinson Hyperlegible and the
Phosphor glyphs that ``src/icons.rs`` names.

Usage: python3 subset.py <dir with AtkinsonHyperlegible-Regular.ttf,
AtkinsonHyperlegible-Bold.ttf and AtkinsonHyperlegibleMono[wght].ttf> <Phosphor.ttf>

Writes the subsets next to this script. Needs fontTools (``pip install fonttools``).
"""

import pathlib
import re
import sys

from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

HERE = pathlib.Path(__file__).resolve().parent

# Basic Latin, Latin-1, Latin Extended-A, general punctuation, arrows and the maths
# signs the UI uses (× − ≈ ≤ ≥).
TEXT_RANGES = "U+0020-007E,U+00A0-017F,U+2010-2027,U+2030-203A,U+2190-2193,U+2212,U+2248,U+2264-2265"


def subset_font(source, target, unicodes):
    """Writes the glyphs of ``unicodes`` from ``source`` to ``target``."""
    options = subset.Options()
    options.layout_features = ["kern", "liga", "tnum", "lnum"]
    options.name_IDs = ["*"]
    options.notdef_outline = True
    font = source if isinstance(source, TTFont) else TTFont(source)
    subsetter = subset.Subsetter(options)
    subsetter.populate(unicodes=unicodes)
    subsetter.subset(font)
    font.save(target)


def main():
    atkinson, phosphor = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
    text = subset.parse_unicodes(TEXT_RANGES)
    for name in ["AtkinsonHyperlegible-Regular", "AtkinsonHyperlegible-Bold"]:
        subset_font(atkinson / f"{name}.ttf", HERE / f"{name}.subset.ttf", text)

    mono = instancer.instantiateVariableFont(TTFont(atkinson / "AtkinsonHyperlegibleMono[wght].ttf"), {"wght": 400})
    subset_font(mono, HERE / "AtkinsonHyperlegibleMono-Regular.subset.ttf", text)

    icons = (HERE.parent.parent / "src" / "icons.rs").read_text()
    codes = [int(code, 16) for code in re.findall(r'\\u\{([0-9A-F]+)\}', icons)]
    subset_font(phosphor, HERE / "Phosphor.subset.ttf", codes)


if __name__ == "__main__":
    main()
