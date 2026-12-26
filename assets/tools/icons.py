"""Makes assets/Icons.ttf and src/ui/icons.rs out of Material Symbols Rounded.

Get the font with `npm pack @material-symbols/font-400`, unpack it, and run
    python assets/tools/icons.py material-symbols-rounded.woff2
from the project folder. It needs `pip install fonttools brotli`.

To add an icon, find its name on fonts.google.com/icons and add a line here.
"""

import sys

from fontTools import subset
from fontTools.ttLib import TTFont

ICONS = {
    "PLUS": "add",
    "DOWN": "keyboard_arrow_down",
    "UP": "keyboard_arrow_up",
    "LEFT": "arrow_back",
    "RIGHT": "arrow_forward",
    "CLOSE": "close",
    "MINIMIZE": "remove",
    "MAXIMIZE": "crop_square",
    "RESTORE": "filter_none",
    "SEARCH": "search",
    "SETTINGS": "tune",
    "LAUNCHER": "apps",
    "SPLIT_RIGHT": "splitscreen_right",
    "SPLIT_DOWN": "splitscreen_bottom",
    "SCENERY": "bedtime",
    "SCENERY_OFF": "bedtime_off",
    "SHIELD": "shield",
    "FOLDER": "folder",
    "PIN": "keep",
    "COPY": "content_copy",
    "PENCIL": "edit",
    "TRASH": "delete",
    "EYE": "visibility",
    "EYE_OFF": "visibility_off",
    "CAST": "cell_tower",
    "HEART": "favorite",
    "REFRESH": "refresh",
    "WINDOW": "select_window",
    "BRANCH": "graph_1",
    "CHECK": "check",
    "CROSS": "close",
    "PALETTE": "palette",
    "FULLSCREEN": "open_in_full",
    "TEXT": "text_fields",
    "TERMINAL": "terminal",
    "CODE": "code",
    "GIT": "commit",
    "REMOTE": "dns",
}


def main(source):
    font = TTFont(source)
    # The names are ligatures: a row of letters that turns into one glyph.
    letters = {glyph: chr(code) for code, glyph in font.getBestCmap().items() if code < 128}
    codes = {glyph: code for code, glyph in font.getBestCmap().items() if code > 0xE000}
    names = {}
    for lookup in font["GSUB"].table.LookupList.Lookup:
        for table in lookup.SubTable:
            table = getattr(table, "ExtSubTable", table)
            for first, ligatures in getattr(table, "ligatures", {}).items():
                for one in ligatures:
                    word = "".join(letters.get(glyph, "?") for glyph in [first, *one.Component])
                    names[word] = one.LigGlyph
    lines = ["//! Icons, as letters of `assets/Icons.ttf`. Made by `assets/tools/icons.py`.", "", "pub type Icon = &'static str;", ""]
    wanted = set()
    for name, word in ICONS.items():
        if word not in names or names[word] not in codes:
            sys.exit(f"There is no icon called {word}.")
        code = codes[names[word]]
        wanted.add(code)
        lines.append(f'pub const {name}: Icon = "\\u{{{code:x}}}";')
    options = subset.Options(layout_features=[], name_IDs=[0, 1, 2, 13, 14])
    small = subset.Subsetter(options)
    small.populate(unicodes=wanted)
    small.subset(font)
    font.flavor = None
    font.save("assets/Icons.ttf")
    with open("src/ui/icons.rs", "w", newline="\n") as file:
        file.write("\n".join(lines) + "\n")


if __name__ == "__main__":
    main(sys.argv[1])
