#!/usr/bin/env python3
"""Generate arm-gui's icons from the logo artwork.

The source logo is a rounded square on an opaque black background. This crops
it to the rounded square, makes the corners transparent (anti-aliased), and
writes every size/format the app and packages need:

  resources/arm-gui.png           256 px   window icon + in-app logo (Qt resource)
  packaging/icons/arm-gui.png     512 px   Linux (.desktop / AppImage)
  packaging/icons/arm-gui.ico     16-256   Windows executable icon
  packaging/icons/arm-gui.icns    16-1024  macOS app bundle icon

Usage: python3 scripts/make-icons.py [path/to/logo.png]   (needs Pillow)
"""

import sys
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
SOURCE = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT.parent / "arm_assets" / "arm_logo2.png"

# Where the rounded square sits in the source image (measured), and its
# corner radius, in source pixels.
BOX = (44, 36, 1212, 1204)
RADIUS = 250
# Transparent margin around the square, as a fraction of the output size.
MARGIN = 0.03
SUPERSAMPLE = 4


def master(size: int) -> Image.Image:
    src = Image.open(SOURCE).convert("RGB").crop(BOX)
    w, h = src.size
    mask = Image.new("L", (w * SUPERSAMPLE, h * SUPERSAMPLE), 0)
    ImageDraw.Draw(mask).rounded_rectangle(
        (0, 0, w * SUPERSAMPLE - 1, h * SUPERSAMPLE - 1),
        radius=RADIUS * SUPERSAMPLE,
        fill=255,
    )
    mask = mask.resize((w, h), Image.LANCZOS)
    square = src.convert("RGBA")
    square.putalpha(mask)

    inner = round(size * (1 - 2 * MARGIN))
    square = square.resize((inner, inner), Image.LANCZOS)
    out = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    off = (size - inner) // 2
    out.paste(square, (off, off), square)
    return out


def main() -> None:
    big = master(1024)
    (ROOT / "resources").mkdir(exist_ok=True)
    icons = ROOT / "packaging" / "icons"
    icons.mkdir(parents=True, exist_ok=True)

    big.resize((256, 256), Image.LANCZOS).save(ROOT / "resources" / "arm-gui.png", optimize=True)
    big.resize((512, 512), Image.LANCZOS).save(icons / "arm-gui.png", optimize=True)
    big.save(
        icons / "arm-gui.ico",
        sizes=[(s, s) for s in (16, 20, 24, 32, 40, 48, 64, 128, 256)],
    )
    big.save(icons / "arm-gui.icns")
    for f in ["resources/arm-gui.png", "packaging/icons/arm-gui.png",
              "packaging/icons/arm-gui.ico", "packaging/icons/arm-gui.icns"]:
        print(f"{f}: {(ROOT / f).stat().st_size // 1024} KB")


if __name__ == "__main__":
    main()
