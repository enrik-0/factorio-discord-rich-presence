"""Draws the images shown on the Discord card (assets/discord/*.png).

Our own simple artwork, not the game's: the planets' look is only evoked
(Nauvis blue-green, Vulcanus lava, Gleba organic, Fulgora storms, Aquilo
ice). The app links to these files on GitHub, so changing them only needs
this script and a commit:

    python scripts/make_discord_icons.py

Requires Pillow. Output is deterministic (fixed random seeds).
"""

import math
import random
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter

SIZE = 512
SCALE = 4  # supersampling, for smooth edges
S = SIZE * SCALE
OUT = Path(__file__).resolve().parent.parent / "assets" / "discord"

CENTER = S / 2
RADIUS = S * 0.40


def canvas():
    return Image.new("RGBA", (S, S), (0, 0, 0, 0))


def disc_mask(radius=RADIUS, cx=CENTER, cy=CENTER):
    mask = Image.new("L", (S, S), 0)
    ImageDraw.Draw(mask).ellipse((cx - radius, cy - radius, cx + radius, cy + radius), fill=255)
    return mask


def finish(img, name):
    img = img.resize((SIZE, SIZE), Image.LANCZOS)
    OUT.mkdir(parents=True, exist_ok=True)
    img.save(OUT / f"{name}.png", optimize=True)
    print("wrote", OUT / f"{name}.png")


def planet(name, base, features, glow, seed):
    """A disc in `base`, with `features` drawn on top (clipped to the disc),
    a night-side shadow and a thin atmosphere glow."""
    rng = random.Random(seed)
    surface = Image.new("RGBA", (S, S), base)
    features(ImageDraw.Draw(surface), rng)

    mask = disc_mask()
    body = canvas()
    body.paste(surface, (0, 0), mask)

    # Night side: a crescent on the lower right. The lit part is the planet
    # seen through a slightly bigger disc shifted to the upper left.
    lit = disc_mask(RADIUS * 1.12, CENTER - RADIUS * 0.22, CENTER - RADIUS * 0.22)
    night = ImageChops.subtract(mask, lit).filter(ImageFilter.GaussianBlur(S * 0.025))
    night = ImageChops.multiply(night, mask)  # keep the blur inside the planet
    dark = Image.new("RGBA", (S, S), (5, 8, 20, 0))
    dark.putalpha(night.point(lambda v: int(v * 0.55)))
    body = Image.alpha_composite(body, dark)

    # Atmosphere glow behind the disc.
    halo = Image.new("RGBA", (S, S), glow + (0,))
    ring = disc_mask(RADIUS * 1.07).filter(ImageFilter.GaussianBlur(S * 0.02))
    halo.putalpha(ring.point(lambda v: int(v * 0.55)))
    img = Image.alpha_composite(halo, body)
    finish(img, name)


def blobs(colors, count, rmin, rmax):
    def draw(d, rng):
        for _ in range(count):
            color = rng.choice(colors)
            x = rng.uniform(CENTER - RADIUS, CENTER + RADIUS)
            y = rng.uniform(CENTER - RADIUS, CENTER + RADIUS)
            rx = rng.uniform(rmin, rmax) * S
            ry = rx * rng.uniform(0.5, 1.0)
            d.ellipse((x - rx, y - ry, x + rx, y + ry), fill=color)
    return draw


def cracks(color, count, width):
    def draw(d, rng):
        for _ in range(count):
            x = rng.uniform(CENTER - RADIUS, CENTER + RADIUS)
            y = rng.uniform(CENTER - RADIUS, CENTER + RADIUS)
            angle = rng.uniform(0, math.tau)
            points = [(x, y)]
            for _ in range(rng.randint(4, 8)):
                angle += rng.uniform(-0.7, 0.7)
                step = rng.uniform(0.03, 0.07) * S
                x += math.cos(angle) * step
                y += math.sin(angle) * step
                points.append((x, y))
            d.line(points, fill=color, width=int(width * S), joint="curve")
    return draw


def combine(*drawers):
    def draw(d, rng):
        for drawer in drawers:
            drawer(d, rng)
    return draw


def bolt(color):
    def draw(d, rng):
        cx, cy = CENTER - RADIUS * 0.1, CENTER - RADIUS * 0.05
        u = RADIUS / 5
        pts = [(cx + 0.4 * u, cy - 3 * u), (cx - 1.4 * u, cy + 0.4 * u), (cx - 0.1 * u, cy + 0.4 * u),
               (cx - 0.9 * u, cy + 3.2 * u), (cx + 1.6 * u, cy - 0.6 * u), (cx + 0.2 * u, cy - 0.6 * u),
               (cx + 1.2 * u, cy - 3 * u)]
        d.polygon(pts, fill=color)
    return draw


def bands(colors):
    def draw(d, rng):
        top = CENTER - RADIUS
        for i in range(14):
            y = top + i * RADIUS * 2 / 14
            d.rectangle((0, y, S, y + RADIUS * 2 / 14 * rng.uniform(0.3, 0.8)), fill=rng.choice(colors))
    return draw


def platform():
    """A space platform: hexagonal deck seen from above, with thrusters."""
    r = RADIUS * 0.95
    hexagon = [(CENTER + r * math.cos(math.pi / 6 + k * math.pi / 3),
                CENTER + r * math.sin(math.pi / 6 + k * math.pi / 3)) for k in range(6)]

    # Thruster flames at the bottom, on their own layer behind the deck.
    img = canvas()
    d = ImageDraw.Draw(img)
    for dx in (-0.35, 0.35):
        x = CENTER + dx * r
        y = CENTER + r * 0.80
        d.polygon([(x - r * 0.12, y), (x + r * 0.12, y), (x, y + r * 0.45)], fill=(255, 150, 40, 255))
        d.polygon([(x - r * 0.06, y), (x + r * 0.06, y), (x, y + r * 0.28)], fill=(255, 230, 140, 255))

    # Deck with its plates, clipped to the hexagon.
    deck = Image.new("RGBA", (S, S), (92, 99, 110, 255))
    dd = ImageDraw.Draw(deck)
    step = r * 0.32
    for i in range(-3, 4):
        dd.line([(CENTER + i * step, 0), (CENTER + i * step, S)], fill=(70, 76, 86, 255), width=int(S * 0.006))
        dd.line([(0, CENTER + i * step), (S, CENTER + i * step)], fill=(70, 76, 86, 255), width=int(S * 0.006))
    mask = Image.new("L", (S, S), 0)
    ImageDraw.Draw(mask).polygon(hexagon, fill=255)
    img.paste(deck, (0, 0), mask)
    d = ImageDraw.Draw(img)
    d.polygon(hexagon, outline=(40, 44, 52, 255), width=int(S * 0.014))
    # Hub in the middle: orange, Factorio-ish.
    hub = r * 0.30
    d.rectangle((CENTER - hub, CENTER - hub, CENTER + hub, CENTER + hub), fill=(232, 138, 30, 255), outline=(60, 40, 15, 255), width=int(S * 0.01))
    d.ellipse((CENTER - hub * 0.45, CENTER - hub * 0.45, CENTER + hub * 0.45, CENTER + hub * 0.45), fill=(60, 40, 15, 255))
    finish(img, "platform")


def badge(name, draw_symbol):
    """Small status icons: a dark round badge with a symbol."""
    img = canvas()
    d = ImageDraw.Draw(img)
    r = S * 0.47
    d.ellipse((CENTER - r, CENTER - r, CENTER + r, CENTER + r), fill=(32, 34, 40, 255), outline=(232, 138, 30, 255), width=int(S * 0.04))
    draw_symbol(img, d)
    finish(img, name)


def moon(img, d):
    r = S * 0.24
    cx, cy = CENTER - S * 0.04, CENTER + S * 0.02
    moon_mask = disc_mask(r, cx, cy)
    bite = disc_mask(r * 0.85, cx + r * 0.55, cy - r * 0.35)
    moon_mask = ImageChops.subtract(moon_mask, bite)
    yellow = Image.new("RGBA", (S, S), (245, 210, 90, 255))
    img.paste(yellow, (0, 0), moon_mask)
    # "z z"
    for (x, y, k) in ((CENTER + S * 0.16, CENTER - S * 0.20, 1.0), (CENTER + S * 0.25, CENTER - S * 0.30, 0.7)):
        w = S * 0.06 * k
        d.line([(x - w, y - w), (x + w, y - w), (x - w, y + w), (x + w, y + w)], fill=(230, 230, 235, 255), width=int(S * 0.02 * k))


def people(img, d):
    def person(cx, cy, k, color):
        head = S * 0.075 * k
        d.ellipse((cx - head, cy - head * 2.6, cx + head, cy - head * 0.6), fill=color)
        d.pieslice((cx - head * 2.1, cy - head * 0.2, cx + head * 2.1, cy + head * 3.8), 180, 360, fill=color)
    person(CENTER + S * 0.11, CENTER - S * 0.02, 0.85, (150, 155, 165, 255))
    person(CENTER - S * 0.07, CENTER + S * 0.04, 1.0, (235, 235, 240, 255))


def main():
    planet("nauvis", (38, 96, 150, 255),
           blobs([(72, 140, 62, 255), (96, 156, 70, 255), (60, 120, 58, 255)], 26, 0.03, 0.09),
           (140, 200, 255), seed=1)
    planet("vulcanus", (58, 40, 36, 255),
           combine(blobs([(78, 52, 44, 255), (44, 30, 28, 255)], 18, 0.04, 0.10),
                   cracks((255, 120, 30, 255), 16, 0.012), cracks((255, 210, 90, 255), 8, 0.005)),
           (255, 120, 50), seed=2)
    planet("gleba", (84, 110, 60, 255),
           blobs([(196, 92, 140, 255), (170, 70, 120, 255), (210, 190, 90, 255), (60, 90, 50, 255)], 40, 0.015, 0.06),
           (170, 230, 140), seed=3)
    planet("fulgora", (84, 70, 112, 255),
           combine(bands([(96, 80, 128, 255), (70, 58, 96, 255), (110, 92, 140, 255)]),
                   bolt((130, 230, 255, 255))),
           (170, 140, 255), seed=4)
    planet("aquilo", (196, 226, 238, 255),
           combine(blobs([(225, 242, 250, 255), (170, 205, 222, 255)], 20, 0.03, 0.08),
                   cracks((100, 160, 200, 255), 14, 0.006)),
           (200, 240, 255), seed=5)
    platform()
    badge("afk", moon)
    badge("multiplayer", people)


if __name__ == "__main__":
    main()
