#!/usr/bin/env python3
"""The pictures of the Windows installer, from the app's icon (needs Pillow). Run by make-icons.sh."""
from pathlib import Path
from PIL import Image

icons = Path(__file__).resolve().parent.parent / "src-tauri/icons"
icon = Image.open(icons / "icon.png").convert("RGBA")
out = icons / "installer"
out.mkdir(exist_ok=True)


def picture(name, size, top, bottom, at, side):
    w, h = size
    img = Image.new("RGB", size)
    for y in range(h):
        k = y / (h - 1)
        img.paste(tuple(round(a + (b - a) * k) for a, b in zip(top, bottom)), (0, y, w, y + 1))
    small = icon.resize((side, side), Image.LANCZOS)
    img.paste(small, at, small)
    img.save(out / name)  # 24 bits, as the installer wants


# The welcome and last pages; the strip at the top of the others is white, like the installer's own.
picture("sidebar.bmp", (164, 314), (34, 32, 84), (10, 11, 20), (26, 92), 112)
picture("header.bmp", (150, 57), (255, 255, 255), (255, 255, 255), (97, 5), 47)
