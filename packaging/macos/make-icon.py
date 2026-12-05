"""Draw the macOS app icon and build Readfence.icns.

macOS icons are a 1024px canvas holding an 824px rounded tile with a soft
shadow, so they sit at the same size as other apps in the Dock. This redraws
the Readfence mark (brackets around text lines) from `assets/icon.png`'s
geometry at full resolution instead of upscaling the 512px PNG.

Run from the repository root (needs Pillow and macOS's iconutil):

    python3 packaging/macos/make-icon.py
"""

import pathlib
import shutil
import subprocess
import tempfile

from PIL import Image, ImageDraw, ImageFilter

HERE = pathlib.Path(__file__).resolve().parent
CANVAS = 1024
TILE = 824
OFFSET = (CANVAS - TILE) // 2
RADIUS = 185  # Apple's template corner for an 824px tile
SS = 4  # supersampling factor for smooth edges

BG_CENTER = (17, 22, 74)
BG_EDGE = (7, 10, 40)
WHITE = (255, 255, 255, 255)
ACCENT = (81, 112, 255, 255)


def tile_image() -> Image.Image:
    size = TILE * SS
    # Radial gradient background.
    gradient = Image.radial_gradient("L").resize((size, size))
    background = Image.composite(
        Image.new("RGB", (size, size), BG_EDGE),
        Image.new("RGB", (size, size), BG_CENTER),
        gradient,
    ).convert("RGBA")

    draw = ImageDraw.Draw(background)
    # The original artwork is laid out on a 512px tile.
    k = size / 512

    def box(x0, y0, x1, y1):
        return [x0 * k, y0 * k, x1 * k, y1 * k]

    # Brackets: 19px strokes, arms 56px long.
    for left in (True, False):
        x_outer = 70 if left else 442
        x_inner = 89 if left else 423
        arm_end = 126 if left else 386
        xs = sorted((x_outer, x_inner))
        draw.rectangle(box(xs[0], 111, xs[1], 401), fill=WHITE)
        arm = sorted((x_outer, arm_end))
        draw.rectangle(box(arm[0], 111, arm[1], 129), fill=WHITE)
        draw.rectangle(box(arm[0], 383, arm[1], 401), fill=WHITE)

    # Four text lines and the accent line, 24px tall with round caps.
    for i in range(4):
        top = 167 + i * 43
        draw.rounded_rectangle(box(140, top, 372, top + 24), radius=12 * k, fill=WHITE)
    draw.rounded_rectangle(box(140, 338, 284, 361), radius=11.5 * k, fill=ACCENT)

    mask = Image.new("L", (size, size), 0)
    ImageDraw.Draw(mask).rounded_rectangle(
        [0, 0, size - 1, size - 1], radius=RADIUS * SS, fill=255
    )
    background.putalpha(mask)
    return background.resize((TILE, TILE), Image.LANCZOS)


def icon_image() -> Image.Image:
    canvas = Image.new("RGBA", (CANVAS, CANVAS), (0, 0, 0, 0))
    shadow = Image.new("RGBA", (CANVAS, CANVAS), (0, 0, 0, 0))
    ImageDraw.Draw(shadow).rounded_rectangle(
        [OFFSET, OFFSET + 10, OFFSET + TILE, OFFSET + TILE + 10],
        radius=RADIUS,
        fill=(0, 0, 0, 110),
    )
    canvas.alpha_composite(shadow.filter(ImageFilter.GaussianBlur(14)))
    canvas.alpha_composite(tile_image(), (OFFSET, OFFSET))
    return canvas


def main() -> None:
    icon = icon_image()
    icon.save(HERE / "icon-1024.png")

    with tempfile.TemporaryDirectory() as tmp:
        iconset = pathlib.Path(tmp) / "Readfence.iconset"
        iconset.mkdir()
        for points in (16, 32, 128, 256, 512):
            for scale in (1, 2):
                pixels = points * scale
                suffix = "" if scale == 1 else "@2x"
                icon.resize((pixels, pixels), Image.LANCZOS).save(
                    iconset / f"icon_{points}x{points}{suffix}.png"
                )
        output = HERE / "Readfence.icns"
        if shutil.which("iconutil") is None:
            raise SystemExit("iconutil not found: run this on macOS")
        subprocess.run(
            ["iconutil", "--convert", "icns", "--output", str(output), str(iconset)],
            check=True,
        )
    print(f"wrote {HERE / 'icon-1024.png'} and {HERE / 'Readfence.icns'}")


if __name__ == "__main__":
    main()
