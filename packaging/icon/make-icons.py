"""Makes the app's icon files from the Pelican Down artwork in pelican-suite/pelican-down.png.
The artwork's corners are cut round (the source has square black corners), then it is written at
every size the app, the add-on and the packages use.  Needs pillow.
Run from the repository root:  python packaging/icon/make-icons.py
Writes browser-addon/icon{16,32,48,128,256,1024}.png (the add-on, the window, the Windows .ico and
the Linux icons come from those) and packaging/macos/AppIcon-1024.png (the .icns).

Sizes, so the icon sits like its neighbours on each system:
- macOS: Apple's icon grid. On a 1024 canvas the rounded tile is 824 wide, centred (100 around
  it), with corners of 185 and a soft shadow below, as every Mac app icon has.
- The add-on's 128: Chrome's rule, artwork 96 wide inside a 16 px transparent border.
- Windows and Linux (256 and 128): a slight transparent border so the tile doesn't touch the edge
  in the taskbar, Start menu and app menus. The small sizes (48, 32, 16) fill the square, so
  they stay readable."""
import os
from PIL import Image, ImageDraw, ImageFilter

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.join(HERE, "pelican-suite", "pelican-down.png")
OUT = os.path.join(HERE, "..", "..", "browser-addon")
INSET = 6            # px of the 1024 source trimmed on each side, to drop the dark corner fringe
RADIUS = 0.215       # corner radius as a share of the tile, as in the suite's tiles
MAC = os.path.join(HERE, "..", "macos", "AppIcon-1024.png")
MAC_TILE, MAC_RADIUS = 824, 185   # Apple's macOS icon grid on a 1024 canvas


def tile(art, inner, radius):
    """The artwork as a rounded tile `inner` px wide, its corners cut smooth."""
    t = art.resize((inner, inner), Image.LANCZOS)
    big = inner * 4                                       # draw the mask large so its edge is smooth
    m = Image.new("L", (big, big))
    ImageDraw.Draw(m).rounded_rectangle([0, 0, big - 1, big - 1], radius=int(big * radius), fill=255)
    t.putalpha(m.resize((inner, inner), Image.LANCZOS))
    return t


def main():
    art = Image.open(SRC).convert("RGB")
    w = art.width
    art = art.crop((INSET, INSET, w - INSET, w - INSET))
    for size, margin in ((1024, 32), (256, 12), (128, 16), (48, 0), (32, 0), (16, 0)):
        inner = size - 2 * margin
        out = Image.new("RGBA", (size, size), (0, 0, 0, 0))
        out.paste(tile(art, inner, RADIUS), (margin, margin))
        out.save(os.path.join(OUT, f"icon{size}.png"), optimize=True)

    # macOS: the tile on Apple's grid, with the soft shadow Mac icons have
    size, off = 1024, (1024 - MAC_TILE) // 2
    t = tile(art, MAC_TILE, MAC_RADIUS / MAC_TILE)
    shadow = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    s = Image.new("RGBA", t.size, (0, 0, 0, 255))
    s.putalpha(t.getchannel("A").point(lambda a: a * 0.3))
    shadow.paste(s, (off, off + 10), s)
    shadow = shadow.filter(ImageFilter.GaussianBlur(14))
    out = Image.alpha_composite(Image.new("RGBA", (size, size), (0, 0, 0, 0)), shadow)
    out.alpha_composite(t, (off, off))
    out.save(MAC, optimize=True)


if __name__ == "__main__":
    main()
