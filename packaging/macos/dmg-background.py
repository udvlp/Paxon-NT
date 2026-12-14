"""Draws the background of the macOS disk image's window: dmg-background.png (660 x 380) and
dmg-background@2x.png for Retina displays, next to this script. dmgbuild joins the two into one
TIFF (dmg-settings.py places the icons on it). Needs Pillow; run it again after a change and
commit the images:

    python packaging/macos/dmg-background.py
"""

import os

from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
FONT = os.path.join(HERE, r'..', r'..', r'resources', r'fonts', r'PaxonModern.ttf')

# The window's content in points; dmg-settings.py uses the same numbers.
WIDTH, HEIGHT = 660, 380
# Centres of the two icons (128 points) and the line of text below them.
APP_X, LINK_X, ICON_Y = 170, 490, 160
TEXT_Y = 296

TOP, BOTTOM = (252, 252, 253), (234, 237, 242)
ARROW = (245, 150, 50)
TEXT = (95, 102, 114)

# Drawn this much larger, then scaled down: smooth edges.
SUPERSAMPLE = 4


def draw(scale):
    s = scale * SUPERSAMPLE
    img = Image.new('RGB', (WIDTH * s, HEIGHT * s))
    d = ImageDraw.Draw(img)
    for y in range(HEIGHT * s):
        t = y / (HEIGHT * s - 1)
        c = tuple(round(a + (b - a) * t) for a, b in zip(TOP, BOTTOM))
        d.line([(0, y), (WIDTH * s, y)], fill=c)

    # the arrow from the app to the Applications folder, between the icons
    x0, x1, y = (APP_X + 92) * s, (LINK_X - 92) * s, ICON_Y * s
    w = 7 * s
    head = 18 * s
    d.line([(x0, y), (x1 - head // 2, y)], fill=ARROW, width=w)
    d.ellipse([x0 - w // 2, y - w // 2, x0 + w // 2, y + w // 2], fill=ARROW)
    d.polygon([(x1, y), (x1 - head, y - head * 0.8), (x1 - head, y + head * 0.8)], fill=ARROW)

    font = ImageFont.truetype(FONT, 15 * s)
    d.text((WIDTH * s // 2, TEXT_Y * s), 'Drag Paxon to Applications to install it.',
           font=font, fill=TEXT, anchor='mm')

    return img.resize((WIDTH * scale, HEIGHT * scale), Image.LANCZOS)


for scale, name in ((1, r'dmg-background.png'), (2, r'dmg-background@2x.png')):
    path = os.path.join(HERE, name)
    draw(scale).save(path, optimize=True)
    print(path)
