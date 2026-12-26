"""Writes the name in symbols, for NAME in src/greeting.rs.

It draws the word with the interface's font, shrinks it to one dot for each
character, and picks a denser symbol the more of the dot is covered.
    python assets/tools/name.py Veloci
"""

import sys

from PIL import Image, ImageDraw, ImageFont

WIDE, TALL = 48, 7
SYMBOLS = " .:+*#@"

word = sys.argv[1] if len(sys.argv) > 1 else "Veloci"
font = ImageFont.truetype("assets/Rubik-Medium.ttf", 400)
# Letter by letter, with some air between them.
_, top, _, bottom = font.getbbox(word)
picture = Image.new("L", (4000, bottom - top))
draw, x = ImageDraw.Draw(picture), 0
for letter in word:
    left, _, right, _ = font.getbbox(letter)
    draw.text((x - left, -top), letter, font=font, fill=255)
    x += right - left + 62
picture = picture.crop((0, 0, x - 62, bottom - top))
dots = picture.resize((WIDE, TALL), Image.BOX)
for y in range(TALL):
    row = (SYMBOLS[round((dots.getpixel((x, y)) / 255) ** 1.15 * (len(SYMBOLS) - 1))] for x in range(WIDE))
    print(f'    "{"".join(row).rstrip()}",')
