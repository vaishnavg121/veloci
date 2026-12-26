"""Draws the interface icons and writes them to src/ui/icons.rs.

Run it from the project folder:  python assets/tools/icons.py
It needs Pillow. Letters in the result: x main, o soft, a accent. On shell
tiles: b tile, h its lit upper edge, d its shaded lower edge, w the drawing.
"""

from PIL import Image, ImageDraw

N = 15
MAIN, SOFT, ACCENT = 1, 2, 3
icons = {}


def icon(name, size=(N, N)):
    def wrap(draw):
        image = Image.new("L", size)
        draw(ImageDraw.Draw(image), image)
        icons[name] = image
        return draw

    return wrap


@icon("PLUS")
def _(d, _i):
    d.line([(7, 2), (7, 12)], MAIN)
    d.line([(2, 7), (12, 7)], MAIN)


@icon("DOWN")
def _(d, _i):
    d.line([(3, 5), (7, 9)], MAIN)
    d.line([(7, 9), (11, 5)], MAIN)


@icon("UP")
def _(d, _i):
    d.line([(3, 9), (7, 5)], MAIN)
    d.line([(7, 5), (11, 9)], MAIN)


@icon("LEFT")
def _(d, _i):
    d.line([(9, 3), (5, 7)], MAIN)
    d.line([(5, 7), (9, 11)], MAIN)


@icon("RIGHT")
def _(d, _i):
    d.line([(5, 3), (9, 7)], MAIN)
    d.line([(9, 7), (5, 11)], MAIN)


@icon("CLOSE")
def _(d, _i):
    d.line([(3, 3), (11, 11)], MAIN)
    d.line([(11, 3), (3, 11)], MAIN)


@icon("MINIMIZE")
def _(d, _i):
    d.line([(3, 8), (11, 8)], MAIN)


@icon("MAXIMIZE")
def _(d, _i):
    d.rectangle([3, 3, 11, 11], outline=MAIN)
    d.line([(4, 4), (10, 4)], SOFT)


@icon("RESTORE")
def _(d, _i):
    d.rectangle([5, 2, 12, 9], outline=SOFT)
    d.rectangle([2, 5, 9, 12], fill=0, outline=MAIN)


@icon("SEARCH")
def _(d, _i):
    d.ellipse([1, 1, 9, 9], outline=MAIN)
    d.line([(9, 9), (13, 13)], MAIN)
    d.line([(10, 9), (13, 12)], MAIN)
    d.arc([3, 3, 7, 7], 180, 270, ACCENT)


@icon("SETTINGS")
def _(d, _i):
    for y, x in ((3, 9), (7, 4), (11, 8)):
        d.line([(1, y), (13, y)], SOFT)
        d.rectangle([x, y - 1, x + 2, y + 1], fill=ACCENT if y == 7 else MAIN)


@icon("LAUNCHER")
def _(d, _i):
    d.rectangle([1, 2, 13, 12], outline=MAIN)
    for x, y in ((1, 2), (13, 2), (1, 12), (13, 12)):
        d.point((x, y), 0)
    d.line([(4, 5), (6, 7)], ACCENT)
    d.line([(6, 7), (4, 9)], ACCENT)
    d.line([(8, 9), (10, 9)], ACCENT)


@icon("SPLIT_RIGHT")
def _(d, _i):
    d.rectangle([1, 2, 13, 12], outline=MAIN)
    d.rectangle([8, 4, 11, 10], fill=ACCENT)
    d.rectangle([3, 4, 6, 10], fill=SOFT)


@icon("SPLIT_DOWN")
def _(d, _i):
    d.rectangle([1, 2, 13, 12], outline=MAIN)
    d.rectangle([3, 4, 11, 6], fill=SOFT)
    d.rectangle([3, 8, 11, 10], fill=ACCENT)


@icon("SCENERY")
def _(d, _i):
    d.rectangle([1, 2, 13, 12], outline=MAIN)
    d.rectangle([9, 4, 10, 5], fill=ACCENT)
    d.polygon([(2, 11), (6, 6), (10, 11)], fill=SOFT)
    d.line([(2, 10), (6, 6)], MAIN)
    d.line([(6, 6), (10, 10)], MAIN)
    d.line([(9, 9), (10, 8)], MAIN)
    d.line([(10, 8), (12, 10)], MAIN)


@icon("SCENERY_OFF")
def _(d, _i):
    d.rectangle([1, 2, 13, 12], outline=SOFT)
    d.line([(2, 10), (6, 6)], SOFT)
    d.line([(6, 6), (10, 10)], SOFT)
    d.line([(1, 13), (13, 1)], MAIN)


@icon("SHIELD")
def _(d, _i):
    d.polygon([(7, 1), (12, 3), (12, 8), (7, 13), (2, 8), (2, 3)], outline=MAIN)
    d.polygon([(7, 3), (7, 11), (4, 7), (4, 4)], fill=ACCENT)


@icon("FOLDER")
def _(d, _i):
    d.line([(1, 3), (5, 3)], MAIN)
    d.line([(5, 3), (7, 5)], MAIN)
    d.rectangle([1, 5, 13, 12], outline=MAIN)
    d.line([(1, 3), (1, 5)], MAIN)
    d.rectangle([3, 7, 11, 10], fill=SOFT)


@icon("PIN")
def _(d, _i):
    d.rectangle([4, 1, 10, 2], fill=MAIN)
    d.rectangle([5, 3, 9, 6], fill=ACCENT)
    d.rectangle([3, 7, 11, 8], fill=MAIN)
    d.line([(7, 9), (7, 13)], MAIN)


@icon("COPY")
def _(d, _i):
    d.rectangle([1, 1, 9, 9], outline=SOFT)
    d.rectangle([5, 5, 13, 13], fill=0, outline=MAIN)
    d.line([(8, 8), (10, 8)], ACCENT)
    d.line([(8, 10), (10, 10)], ACCENT)


@icon("PENCIL")
def _(d, _i):
    d.line([(3, 9), (9, 3)], MAIN)
    d.line([(5, 11), (11, 5)], MAIN)
    d.line([(4, 10), (10, 4)], SOFT)
    d.line([(10, 2), (12, 4)], ACCENT)
    d.line([(9, 3), (11, 5)], ACCENT)
    d.line([(3, 9), (2, 12)], MAIN)
    d.line([(2, 12), (5, 11)], MAIN)


@icon("TRASH")
def _(d, _i):
    d.line([(2, 3), (12, 3)], MAIN)
    d.line([(5, 1), (9, 1)], MAIN)
    d.line([(5, 1), (5, 3)], MAIN)
    d.line([(9, 1), (9, 3)], MAIN)
    d.rectangle([3, 3, 11, 13], outline=MAIN)
    for x in (5, 7, 9):
        d.line([(x, 6), (x, 10)], SOFT)


@icon("EYE")
def _(d, _i):
    d.arc([1, 2, 13, 12], 200, 340, MAIN)
    d.arc([1, 2, 13, 12], 20, 160, MAIN)
    d.point([(1, 7), (13, 7)], MAIN)
    d.rectangle([6, 6, 8, 8], fill=ACCENT)


@icon("EYE_OFF")
def _(d, _i):
    d.arc([1, 2, 13, 12], 200, 340, SOFT)
    d.arc([1, 2, 13, 12], 20, 160, SOFT)
    d.line([(2, 12), (12, 2)], MAIN)


@icon("CAST")
def _(d, _i):
    d.arc([0, 0, 14, 14], 210, 330, SOFT)
    d.arc([3, 3, 11, 11], 210, 330, MAIN)
    d.rectangle([6, 6, 8, 8], fill=ACCENT)
    d.line([(7, 9), (7, 13)], MAIN)


@icon("HEART")
def _(d, _i):
    for x, y, w in ((2, 3, 4), (8, 3, 4), (1, 4, 12), (1, 5, 12), (1, 6, 12), (2, 7, 10), (3, 8, 8), (4, 9, 6), (5, 10, 4), (6, 11, 2)):
        d.line([(x, y), (x + w, y)], MAIN)
    d.rectangle([3, 5, 4, 6], fill=ACCENT)


@icon("REFRESH")
def _(d, _i):
    d.arc([2, 2, 12, 12], 330, 250, MAIN)
    d.polygon([(9, 1), (13, 1), (13, 5)], fill=ACCENT)


@icon("WINDOW")
def _(d, _i):
    d.rectangle([1, 2, 13, 12], outline=MAIN)
    d.rectangle([2, 3, 12, 4], fill=SOFT)
    d.point([(3, 3), (5, 3)], ACCENT)


@icon("BRANCH")
def _(d, _i):
    d.line([(4, 4), (4, 10)], MAIN)
    d.line([(10, 5), (10, 7)], MAIN)
    d.line([(10, 7), (4, 9)], MAIN)
    d.rectangle([3, 1, 5, 3], outline=MAIN)
    d.rectangle([3, 11, 5, 13], outline=MAIN)
    d.rectangle([9, 2, 11, 4], outline=ACCENT)


@icon("CHECK")
def _(d, _i):
    d.line([(2, 7), (6, 11)], MAIN)
    d.line([(6, 11), (12, 4)], MAIN)
    d.line([(2, 8), (6, 12)], MAIN)
    d.line([(6, 12), (12, 5)], MAIN)


@icon("CROSS")
def _(d, _i):
    for i in (0, 1):
        d.line([(3 + i, 3), (11 + i, 11)], MAIN)
        d.line([(11 + i, 3), (3 + i, 11)], MAIN)


@icon("SPARK")
def _(d, _i):
    d.line([(6, 1), (6, 11)], ACCENT)
    d.line([(1, 6), (11, 6)], ACCENT)
    d.rectangle([5, 5, 7, 7], fill=MAIN)
    d.line([(12, 10), (12, 14)], SOFT)
    d.line([(10, 12), (14, 12)], SOFT)


# ---- Shells: a glass tile with a drawing on it ----

T, LIT, SHADE, INK = 4, 5, 6, 7
W, H = 19, 17


def tile(name):
    def wrap(draw):
        image = Image.new("L", (W, H))
        d = ImageDraw.Draw(image)
        d.rounded_rectangle([0, 0, W - 1, H - 1], 3, fill=T)
        # Light on the upper edge and shade on the lower one.
        for x in range(3, W - 3):
            image.putpixel((x, 0), LIT)
            image.putpixel((x, H - 1), SHADE)
        for x, y in ((1, 1), (2, 1), (1, 2), (W - 2, 1), (W - 3, 1), (W - 2, 2)):
            image.putpixel((x, y), LIT)
        for y in range(H - 3, H - 1):
            for x in range(W):
                if image.getpixel((x, y)) == T:
                    image.putpixel((x, y), SHADE)
        draw(d)
        icons[name] = image
        return draw

    return wrap


def prompt(d, x=4):
    for i in (0, 1):
        d.line([(x + i, 4), (x + 4 + i, 8)], INK)
        d.line([(x + 4 + i, 8), (x + i, 12)], INK)


@tile("POWERSHELL")
def _(d):
    prompt(d)
    d.rectangle([10, 11, 14, 12], fill=INK)


@tile("POWERSHELL_7")
def _(d):
    prompt(d, 3)
    d.line([(10, 5), (15, 5)], INK)
    d.line([(10, 4), (15, 4)], INK)
    for i in (0, 1):
        d.line([(14 + i, 6), (11 + i, 12)], INK)


@tile("PROMPT")
def _(d):
    d.line([(4, 5), (6, 5)], INK)
    d.line([(3, 6), (3, 10)], INK)
    d.line([(4, 11), (6, 11)], INK)
    d.rectangle([8, 7, 9, 8], fill=INK)
    d.rectangle([8, 10, 9, 11], fill=INK)
    d.line([(11, 4), (15, 12)], INK)
    d.line([(12, 4), (16, 12)], INK)


@tile("LINUX")
def _(d):
    d.line([(3, 8), (5, 6)], INK)
    d.line([(5, 6), (8, 9)], INK)
    d.line([(8, 9), (10, 7)], INK)
    d.line([(3, 9), (5, 7)], INK)
    d.line([(5, 7), (8, 10)], INK)
    d.line([(8, 10), (10, 8)], INK)
    d.rectangle([11, 11, 15, 12], fill=INK)


@tile("GIT")
def _(d):
    d.rectangle([5, 3, 7, 5], fill=INK)
    d.rectangle([5, 11, 7, 13], fill=INK)
    d.rectangle([11, 5, 13, 7], fill=INK)
    d.line([(6, 5), (6, 11)], INK)
    d.line([(12, 7), (7, 10)], INK)


@tile("TOOLS")
def _(d):
    d.line([(6, 4), (2, 8)], INK)
    d.line([(2, 8), (6, 12)], INK)
    d.line([(12, 4), (16, 8)], INK)
    d.line([(16, 8), (12, 12)], INK)
    d.line([(10, 4), (8, 12)], INK)


@tile("REMOTE")
def _(d):
    d.ellipse([3, 2, 15, 14], outline=INK)
    d.line([(3, 8), (15, 8)], INK)
    d.ellipse([7, 2, 11, 14], outline=INK)


@tile("OTHER")
def _(d):
    d.rectangle([4, 4, 14, 12], outline=INK)
    d.line([(6, 7), (8, 9)], INK)
    d.line([(9, 10), (12, 10)], INK)


LETTERS = {0: ".", MAIN: "x", SOFT: "o", ACCENT: "a", T: "b", LIT: "h", SHADE: "d", INK: "w"}


def rows(image):
    return ["".join(LETTERS[image.getpixel((x, y))] for x in range(image.width)) for y in range(image.height)]


def main():
    lines = [
        "//! Icons, one letter for each art pixel. Made by `assets/tools/icons.py`.",
        "//!",
        "//! x main, o soft, a accent. On shell tiles: b tile, h its lit edge, d its",
        "//! shaded edge, w the drawing.",
        "",
        "pub type Art = &'static [&'static str];",
        "",
    ]
    for name, image in icons.items():
        lines.append("#[rustfmt::skip]")
        lines.append(f"pub const {name}: Art = &[")
        lines += [f'    "{row}",' for row in rows(image)]
        lines += ["];", ""]
    with open("src/ui/icons.rs", "w", newline="\n") as file:
        file.write("\n".join(lines).rstrip() + "\n")


if __name__ == "__main__":
    main()
