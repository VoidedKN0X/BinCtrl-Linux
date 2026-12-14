#!/usr/bin/env python3
"""Draws BinCtrl's app icon: a leaf-green wheelie bin with white chasing arrows on its front, on the
   dark Ctrl launcher tile.   python3 -I scripts/make-icon.py data/icons/com.vknxworks.BinCtrl.png"""
import math, sys
from PIL import Image, ImageDraw, ImageFilter
S = 1024
out = sys.argv[1]
top, bot = (0x3A, 0x3C, 0x42), (0x23, 0x24, 0x28)
tile = Image.new('RGBA', (S, S))
d = ImageDraw.Draw(tile)
for y in range(S):
    f = y / (S - 1)
    d.line([(0, y), (S, y)], fill=tuple(round(top[i] + (bot[i] - top[i]) * f) for i in range(3)) + (255,))

def vgrad(a, b, y0, y1):
    g = Image.new('RGBA', (S, S))
    gd = ImageDraw.Draw(g)
    for y in range(S):
        f = min(1, max(0, (y - y0) / (y1 - y0)))
        gd.line([(0, y), (S, y)], fill=tuple(round(a[i] + (b[i] - a[i]) * f) for i in range(3)) + (255,))
    return g

def shape(draw_fn):
    m = Image.new('L', (S, S), 0)
    draw_fn(ImageDraw.Draw(m))
    return m

# The bin's body: a trapezoid, wider at the top; the lid; the handle; two wheels.
body = lambda md: md.polygon([(0.27 * S, 0.34 * S), (0.73 * S, 0.34 * S), (0.69 * S, 0.80 * S), (0.31 * S, 0.80 * S)], fill=255)
lid = lambda md: md.rounded_rectangle([0.22 * S, 0.24 * S, 0.78 * S, 0.33 * S], radius=int(0.03 * S), fill=255)
handle = lambda md: md.rounded_rectangle([0.42 * S, 0.19 * S, 0.58 * S, 0.25 * S], radius=int(0.02 * S), fill=255)
wheels = lambda md: [md.ellipse([x - 0.055 * S, 0.80 * S - 0.055 * S, x + 0.055 * S, 0.80 * S + 0.055 * S], fill=255) for x in (0.36 * S, 0.64 * S)]

shadow = Image.new('RGBA', (S, S), (0, 0, 0, 0))
sm = Image.new('L', (S, S), 0)
for fn in (body, lid, handle, wheels):
    sm.paste(255, (0, 0), shape(fn))
shadow.paste((0, 0, 0, 140), (14, 26), sm)
tile.alpha_composite(shadow.filter(ImageFilter.GaussianBlur(28)))

green = vgrad((0x9F, 0xE8, 0x86), (0x4E, 0xA8, 0x3A), 0.34 * S, 0.80 * S)
dark_green = vgrad((0x6F, 0xC2, 0x58), (0x3E, 0x8A, 0x2E), 0.19 * S, 0.33 * S)
wheel = Image.new('RGBA', (S, S), (0x18, 0x19, 0x1C, 255))
for img, fn in ((green, body), (dark_green, handle), (dark_green, lid), (wheel, wheels)):
    layer = Image.new('RGBA', (S, S), (0, 0, 0, 0))
    layer.paste(img, (0, 0), shape(fn))
    tile.alpha_composite(layer)

# Chasing arrows (white) on the front of the bin.
cx, cy, R = 0.50 * S, 0.585 * S, 0.135 * S
arrows = Image.new('RGBA', (S, S), (0, 0, 0, 0))
ad = ImageDraw.Draw(arrows)
V = [(cx + R * math.cos(math.radians(a)), cy + R * math.sin(math.radians(a))) for a in (-90, 30, 150)]
for i in range(3):
    A, B = V[i], V[(i + 1) % 3]
    dx, dy = B[0] - A[0], B[1] - A[1]
    L = math.hypot(dx, dy)
    ux, uy = dx / L, dy / L
    nx, ny = -uy, ux
    if (cx - A[0]) * nx + (cy - A[1]) * ny > 0:
        nx, ny = -nx, -ny
    w, s, e, head, hw = 0.022 * S, 0.11 * L, L - 0.30 * L, 0.17 * L, 0.055 * S
    P = lambda t, o: (A[0] + ux * t + nx * o, A[1] + uy * t + ny * o)
    ad.polygon([P(s, w), P(e, w), P(e, hw), P(e + head, 0), P(e, -hw), P(e, -w), P(s, -w)], fill=(255, 255, 255, 245))
tile.alpha_composite(arrows)

m = Image.new('L', (S, S), 0)
ImageDraw.Draw(m).rounded_rectangle([0, 0, S - 1, S - 1], radius=58 * 4, fill=255)
tile.putalpha(m)
tile.resize((256, 256), Image.LANCZOS).save(out)
