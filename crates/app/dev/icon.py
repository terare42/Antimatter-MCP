# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Draws the Antimatter mark: one track curling out of a point, and the same track turned half around.
Run in crates/app: writes icons/ and prints the two SVG paths used in ui/index.html."""
import math, sys
from PIL import Image, ImageDraw

def track(turn):
    x = y = 0.0; a = turn; pts = [(0, 0)]; n = 240
    for i in range(n):
        s = i / n
        a -= (0.55 + 3.6 * s ** 1.6) * 2.5 / n
        x += math.cos(a) * 2.5 / n; y += math.sin(a) * 2.5 / n
        pts.append((x, y))
    return pts

A, B = track(math.radians(75)), track(math.radians(255))
R = max(math.hypot(x, y) for x, y in A)
place = lambda pts, size, r: [(size / 2 + x / R * r, size / 2 - y / R * r) for x, y in pts]

def icon(size):
    q = 8 if size < 200 else 4; S = size * q
    im = Image.new('RGBA', (S, S), (0, 0, 0, 0)); d = ImageDraw.Draw(im)
    d.rounded_rectangle((0, 0, S - 1, S - 1), radius=S * .22, fill='#101314')
    w = S * (.125 if size <= 24 else .1)
    for pts, colour in ((A, '#F6F7F7'), (B, '#7FB0FF')):
        for x, y in place(pts, S, S * .33):
            d.ellipse((x - w / 2, y - w / 2, x + w / 2, y + w / 2), fill=colour)
    return im.resize((size, size), Image.LANCZOS)

sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
ims = [icon(s) for s in sizes]
ims[-1].save('icons/icon.ico', sizes=[(s, s) for s in sizes], append_images=ims[:-1])
icon(512).save('icons/icon.png')
for pts in (A, B):
    print('M' + ' '.join(f'{x:.2f} {y:.2f}' for x, y in place(pts, 24, 9.5)[::12]))
if len(sys.argv) > 1:
    sheet = Image.new('RGB', (620, 280), '#dfe3e4'); sx = 10
    for i in reversed(ims):
        sheet.paste(i, (sx, 12), i); sx += i.width + 8
    sheet.save(sys.argv[1])
