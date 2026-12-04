"""Makes the app's icon files from the Pelican Down artwork in pelican-suite/pelican-down.png.
The artwork's corners are cut round (the source has square black corners), then it is written at
every size the app, the add-on and the packages use.  Needs pillow.
Run from the repository root:  python packaging/icon/make-icons.py
Writes browser-addon/icon{16,32,48,128,256,1024}.png; the .ico, .icns and Linux icon come from those."""
import os
from PIL import Image, ImageDraw

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.join(HERE, "pelican-suite", "pelican-down.png")
OUT = os.path.join(HERE, "..", "..", "browser-addon")
INSET = 6            # px of the 1024 source trimmed on each side, to drop the dark corner fringe
RADIUS = 0.215       # corner radius as a share of the tile, as in the suite's tiles


def main():
    art = Image.open(SRC).convert("RGB")
    w = art.width
    art = art.crop((INSET, INSET, w - INSET, w - INSET))
    for size, margin in ((1024, 32), (256, 8), (128, 0), (48, 0), (32, 0), (16, 0)):
        inner = size - 2 * margin
        t = art.resize((inner, inner), Image.LANCZOS)
        big = inner * 4                                   # draw the mask large so its edge is smooth
        m = Image.new("L", (big, big))
        ImageDraw.Draw(m).rounded_rectangle([0, 0, big - 1, big - 1], radius=int(big * RADIUS), fill=255)
        t.putalpha(m.resize((inner, inner), Image.LANCZOS))
        out = Image.new("RGBA", (size, size), (0, 0, 0, 0))
        out.paste(t, (margin, margin))
        out.save(os.path.join(OUT, f"icon{size}.png"), optimize=True)


if __name__ == "__main__":
    main()
