"""Builds the images shown on the Discord card (assets/discord/*.png).

- Planets and the space platform: Factorio's official artwork, copied from
  a local installation of the game (the starmap planets, and the "Space
  platform" technology icon). © Wube Software; see assets/discord/NOTICE.md.
- AFK and multiplayer badges: our own drawings (the game has no equivalent).

The app links to these files on GitHub, so changing them only needs this
script and a commit:

    python scripts/make_discord_icons.py [path/to/Factorio/data]

The data folder defaults to the usual Steam location. Requires Pillow.
"""

import sys
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw

SIZE = 512
SCALE = 4  # supersampling, for smooth edges of the drawn badges
S = SIZE * SCALE
CENTER = S / 2
OUT = Path(__file__).resolve().parent.parent / "assets" / "discord"

DEFAULT_DATA = Path(r"C:\Program Files (x86)\Steam\steamapps\common\Factorio\data")

# Output name -> path inside Factorio's data folder.
STARMAP_PLANETS = {
    "nauvis": "base/graphics/icons/starmap-planet-nauvis.png",
    "vulcanus": "space-age/graphics/icons/starmap-planet-vulcanus.png",
    "gleba": "space-age/graphics/icons/starmap-planet-gleba.png",
    "fulgora": "space-age/graphics/icons/starmap-planet-fulgora.png",
    "aquilo": "space-age/graphics/icons/starmap-planet-aquilo.png",
}
# Technology icons hold their mipmaps side by side: the first 256x256 square
# is the full-size one.
PLATFORM_TECHNOLOGY = "space-age/graphics/technology/space-platform.png"
TECHNOLOGY_ICON_SIZE = 256


def save(img, name):
    OUT.mkdir(parents=True, exist_ok=True)
    img.save(OUT / f"{name}.png", optimize=True)
    print("wrote", OUT / f"{name}.png")


def official(data):
    for name, relative in STARMAP_PLANETS.items():
        img = Image.open(data / relative).convert("RGBA")
        if img.size != (SIZE, SIZE):
            img = img.resize((SIZE, SIZE), Image.LANCZOS)
        save(img, name)

    tech = Image.open(data / PLATFORM_TECHNOLOGY).convert("RGBA")
    icon = tech.crop((0, 0, TECHNOLOGY_ICON_SIZE, TECHNOLOGY_ICON_SIZE))
    save(icon.resize((SIZE, SIZE), Image.LANCZOS), "platform")


#------------------------------------------------------------------------------
# Badges (our own drawings)
#------------------------------------------------------------------------------

def canvas():
    return Image.new("RGBA", (S, S), (0, 0, 0, 0))


def disc_mask(radius, cx=CENTER, cy=CENTER):
    mask = Image.new("L", (S, S), 0)
    ImageDraw.Draw(mask).ellipse((cx - radius, cy - radius, cx + radius, cy + radius), fill=255)
    return mask


def badge(name, draw_symbol):
    """A dark round badge with an orange rim and a symbol."""
    img = canvas()
    d = ImageDraw.Draw(img)
    r = S * 0.47
    d.ellipse((CENTER - r, CENTER - r, CENTER + r, CENTER + r), fill=(32, 34, 40, 255),
              outline=(232, 138, 30, 255), width=int(S * 0.04))
    draw_symbol(img, d)
    save(img.resize((SIZE, SIZE), Image.LANCZOS), name)


def moon(img, d):
    r = S * 0.24
    cx, cy = CENTER - S * 0.04, CENTER + S * 0.02
    moon_mask = ImageChops.subtract(disc_mask(r, cx, cy), disc_mask(r * 0.85, cx + r * 0.55, cy - r * 0.35))
    img.paste(Image.new("RGBA", (S, S), (245, 210, 90, 255)), (0, 0), moon_mask)
    for (x, y, k) in ((CENTER + S * 0.16, CENTER - S * 0.20, 1.0), (CENTER + S * 0.25, CENTER - S * 0.30, 0.7)):
        w = S * 0.06 * k
        d.line([(x - w, y - w), (x + w, y - w), (x - w, y + w), (x + w, y + w)],
               fill=(230, 230, 235, 255), width=int(S * 0.02 * k))


def people(img, d):
    def person(cx, cy, k, color):
        head = S * 0.075 * k
        d.ellipse((cx - head, cy - head * 2.6, cx + head, cy - head * 0.6), fill=color)
        d.pieslice((cx - head * 2.1, cy - head * 0.2, cx + head * 2.1, cy + head * 3.8), 180, 360, fill=color)
    person(CENTER + S * 0.11, CENTER - S * 0.02, 0.85, (150, 155, 165, 255))
    person(CENTER - S * 0.07, CENTER + S * 0.04, 1.0, (235, 235, 240, 255))


def main():
    data = Path(sys.argv[1]) if len(sys.argv) > 1 else DEFAULT_DATA
    if not data.is_dir():
        sys.exit(f"Factorio data folder not found: {data}\nPass it as the first argument.")
    official(data)
    badge("afk", moon)
    badge("multiplayer", people)


if __name__ == "__main__":
    main()
