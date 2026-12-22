"""Makes the small fonts that the tests of `blood/pdf` use. Run it only to change them:

    uv run --with fonttools blood/oracle/fonts/make_fonts.py

`sans.ttf`, `mono.ttf` and `music.otf` are a few glyphs of the app's fonts, all under the Open Font
Licence. `shared.otf` and `keyed.otf` are drawn here: outlines that call shared pieces, and the
same with the glyphs in two groups, as large Asian fonts have them. `two.ttc` holds two of these.
"""

from pathlib import Path

from fontTools import subset
from fontTools.fontBuilder import FontBuilder
from fontTools.misc.psCharStrings import T2CharString
from fontTools.ttLib import TTCollection, TTFont
from fontTools.ttLib.tables._k_e_r_n import KernTable_format_0, table__k_e_r_n

HERE = Path(__file__).parent
APP = HERE / "../../../crates/tabslinger-ui/fonts"


def small(source, target, text, features):
    options = subset.Options()
    options.layout_features = features
    options.hinting = False
    options.notdef_outline = False
    options.name_IDs = [6]
    options.drop_tables += ["meta", "DSIG", "gasp"]
    options.recalc_timestamp = False
    options.desubroutinize = False
    font = subset.load_font(APP / source, options)
    subsetter = subset.Subsetter(options)
    subsetter.populate(text=text)
    subsetter.subset(font)
    font.save(HERE / target)


def drawn(target, keyed):
    """Glyphs a to d: a calls a piece of its own, b one of all glyphs, c both, d none."""
    names = [".notdef", "space", "a", "b", "c", "d"]
    square = "100 100 rmoveto 300 hlineto 300 vlineto -300 hlineto endchar"
    programs = {
        ".notdef": "500 endchar",
        "space": "250 endchar",
        "a": "100 100 rmoveto -107 callsubr endchar",
        "b": "10 20 hstem 30 40 vstem hintmask 11000000 100 100 rmoveto -106 callgsubr endchar",
        "c": "100 0 rmoveto -107 callsubr 0 -400 rmoveto -106 callgsubr endchar",
        "d": square,
    }
    build = FontBuilder(1000, isTTF=False)
    build.setupGlyphOrder(names)
    build.setupCharacterMap({32: "space", 97: "a", 98: "b", 99: "c", 100: "d"})
    glyphs = {}
    for name, program in programs.items():
        glyphs[name] = T2CharString(program=[number(word) for word in program.split()])
    build.setupCFF(target.split(".")[0].capitalize(), {}, glyphs, {})
    top = build.font["CFF "].cff.topDictIndex[0]
    from fontTools.cffLib import FDArrayIndex, FDSelect, FontDict, SubrsIndex

    def piece(program):
        code = T2CharString(program=[number(word) for word in program.split()])
        code.private, code.globalSubrs = top.Private, build.font["CFF "].cff.GlobalSubrs
        return code

    shared = build.font["CFF "].cff.GlobalSubrs
    shared.append(piece("return"))
    shared.append(piece("200 200 200 -200 rlineto -400 hlineto return"))
    own = SubrsIndex()
    own.append(piece("200 hlineto 400 vlineto -200 hlineto return"))
    own.append(piece("return"))
    top.Private.Subrs = own
    for code in top.CharStrings.values():
        code.private = top.Private
    if keyed:
        top.ROS = ("Adobe", "Identity", 0)
        top.FDSelect = FDSelect()
        top.FDArray = FDArrayIndex()
        for i in range(2):
            part = FontDict()
            part.setCFF2(False)
            part.Private = top.Private
            part.FontName = f"Part{i}"
            top.FDArray.append(part)
        for i in range(len(names)):
            top.FDSelect.append(i % 2)
        top.CIDCount = len(names)
        top.charset = [".notdef"] + [f"cid{i:05}" for i in range(1, len(names))]
        renamed = dict(zip(names, top.charset))
        strings = top.CharStrings
        strings.charStrings = {renamed[name]: at for name, at in strings.charStrings.items()}
        strings.fdArray, strings.fdSelect = top.FDArray, top.FDSelect
        del top.Private
        top.rawDict.pop("Private", None)
        build.font.setGlyphOrder(top.charset)
        for table in build.font["cmap"].tables:
            table.cmap = {code: renamed[name] for code, name in table.cmap.items()}
        names = top.charset
    build.setupHorizontalMetrics({name: (500, 100) for name in names})
    build.setupHorizontalHeader(ascent=800, descent=-200)
    build.setupNameTable({"familyName": "Drawn", "psName": target.split(".")[0].capitalize()})
    build.setupOS2()
    build.setupPost()
    # Pairs in the old table only.
    pairs = KernTable_format_0()
    pairs.version, pairs.coverage, pairs.tupleIndex, pairs.apple = 0, 1, None, False
    pairs.kernTable = {(names[2], names[3]): -51, (names[3], names[4]): 30}
    kern = build.font["kern"] = table__k_e_r_n()
    kern.version, kern.kernTables = 0, [pairs]
    build.font["head"].created = build.font["head"].modified = 0
    build.save(HERE / target)


def number(word):
    # The mask of a hint stays as it is.
    try:
        return int(word) if len(word) < 8 else bytes([int(word, 2)])
    except ValueError:
        return word


SANS = "Night Signal and the Very Long Road HomeRiffLT…AVWTo.,:->()01234/⁄éẹñ" + "\u0301\u0323"
small("Inter-Regular.ttf", "sans.ttf", SANS, ["kern", "mark", "mkmk", "ccmp", "calt", "frac", "numr", "dnom"])
small("IBMPlexMono-Regular.ttf", "mono.ttf", " 0123456789i\u0307", ["mark", "ccmp"])
small("Bravura.otf", "music.otf", "\ue050\ue0a4\ue262\ue1d5", [])
drawn("shared.otf", keyed=False)
drawn("keyed.otf", keyed=True)
pair = TTCollection()
pair.fonts = [TTFont(HERE / "mono.ttf"), TTFont(HERE / "shared.otf")]
pair.save(HERE / "two.ttc")
