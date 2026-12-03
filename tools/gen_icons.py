"""Sinh bo icon cho app tu logo.png (badge vuong co san trong file).

Chay:  python tools/gen_icons.py
- Cat dung phan badge (bo vien trong), chuan hoa ve hinh vuong
- Xuat: src-tauri/icons/{16,24,32,48,64,128,256,512}.png + icon.ico + dist/logo.png
"""

import os
import struct
import zlib

from PIL import Image, ImageDraw

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.path.join(ROOT, "logo.png")
ICONS = os.path.join(ROOT, "src-tauri", "icons")
DIST = os.path.join(ROOT, "dist")

# Badge trong logo.png (do bang phan tich alpha): x 364..1169, y 112..912
CROP = (364, 112, 1170, 913)
# Vung 2 panel (bo dong chu "diffazy") tinh theo toa do cua badge
GLYPH = (129, 125, 678, 526)

SIZES = [16, 24, 32, 48, 64, 128, 256, 512]
# Duoi 48px chu bi nhoe -> dung bien the chi co 2 panel tren nen badge ve lai
SMALL_GLYPH_ONLY = (16, 24, 32)


def load_master() -> Image.Image:
    im = Image.open(SRC).convert("RGBA")
    badge = im.crop(CROP)
    # chuan hoa ve hinh vuong, can giua
    side = max(badge.size)
    canvas = Image.new("RGBA", (side, side), (0, 0, 0, 0))
    canvas.paste(badge, ((side - badge.width) // 2, (side - badge.height) // 2))
    return canvas


def sample_bg(master: Image.Image):
    """Lay mau nen tren/dưới cua badge de ve lai gradient cho icon nho."""
    px = master.load()
    w, h = master.size

    def avg(pts):
        cols = [px[x, y] for x, y in pts if px[x, y][3] > 200]
        if not cols:
            return (13, 20, 48)
        n = len(cols)
        return (
            sum(c[0] for c in cols) // n,
            sum(c[1] for c in cols) // n,
            sum(c[2] for c in cols) // n,
        )

    top = avg([(x, 18) for x in range(120, w - 120, 40)])
    bot = avg([(x, h - 18) for x in range(120, w - 120, 40)])
    return top, bot


def glyph_variant(master: Image.Image, size: int, bg) -> Image.Image:
    """Icon nho: badge ve lai (net) + 2 panel o giua."""
    top, bot = bg
    ss = 4  # supersampling cho vien bo tron muot
    big = size * ss
    mask = Image.new("L", (big, big), 0)
    ImageDraw.Draw(mask).rounded_rectangle(
        [0, 0, big - 1, big - 1], radius=int(big * 0.23), fill=255
    )
    mask = mask.resize((size, size), Image.LANCZOS)

    grad = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    gp = grad.load()
    for y in range(size):
        t = y / max(1, size - 1)
        c = (
            int(top[0] + (bot[0] - top[0]) * t),
            int(top[1] + (bot[1] - top[1]) * t),
            int(top[2] + (bot[2] - top[2]) * t),
            255,
        )
        for x in range(size):
            gp[x, y] = c

    out = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    out.paste(grad, (0, 0), mask)

    glyph = master.crop(GLYPH)
    target_w = max(6, int(round(size * 0.76)))
    target_h = max(4, int(round(glyph.height * target_w / glyph.width)))
    glyph = glyph.resize((target_w, target_h), Image.LANCZOS)
    out.alpha_composite(glyph, ((size - target_w) // 2, (size - target_h) // 2))
    return out


def ico_bytes(images):
    n = len(images)
    header = struct.pack("<HHH", 0, 1, n)
    offset = 6 + 16 * n
    entries = b""
    data = b""
    for size, png in images:
        w = 0 if size >= 256 else size
        h = 0 if size >= 256 else size
        entries += struct.pack("<BBBBHHII", w, h, 0, 0, 1, 32, len(png), offset)
        offset += len(png)
        data += png
    return header + entries + data


def main():
    os.makedirs(ICONS, exist_ok=True)
    os.makedirs(DIST, exist_ok=True)
    master = load_master()
    bg = sample_bg(master)
    print(f"master: {master.size[0]}x{master.size[1]}  bg top #{bg[0][0]:02x}{bg[0][1]:02x}{bg[0][2]:02x} -> #{bg[1][0]:02x}{bg[1][1]:02x}{bg[1][2]:02x}")

    rendered = {}
    for s in SIZES:
        if s in SMALL_GLYPH_ONLY:
            img = glyph_variant(master, s, bg)
        else:
            img = master.resize((s, s), Image.LANCZOS)
        path = os.path.join(ICONS, f"{s}x{s}.png")
        img.save(path, optimize=True)
        rendered[s] = img
        print(f"  {os.path.basename(path):>12}  {os.path.getsize(path) / 1024:6.1f} KB")

    # ten file tauri can
    rendered[32].save(os.path.join(ICONS, "32x32.png"), optimize=True)
    rendered[128].save(os.path.join(ICONS, "128x128.png"), optimize=True)
    rendered[256].save(os.path.join(ICONS, "128x128@2x.png"), optimize=True)
    master.resize((512, 512), Image.LANCZOS).save(os.path.join(ICONS, "icon.png"), optimize=True)

    # .ico: nhung PNG cho tung kich thuoc (Windows Vista+ ho tro)
    ico_entries = []
    for s in (16, 24, 32, 48, 64, 128, 256):
        tmp = os.path.join(ICONS, f"_tmp_{s}.png")
        rendered[s].save(tmp, optimize=True)
        with open(tmp, "rb") as f:
            ico_entries.append((s, f.read()))
        os.remove(tmp)
    with open(os.path.join(ICONS, "icon.ico"), "wb") as f:
        f.write(ico_bytes(ico_entries))
    print(f"  {'icon.ico':>12}  {os.path.getsize(os.path.join(ICONS, 'icon.ico')) / 1024:6.1f} KB")

    # logo nho cho header trong UI: ban chi co 2 panel (chu "diffazy" da nam canh logo)
    glyph_variant(master, 128, bg).save(os.path.join(DIST, "logo.png"), optimize=True)
    print(f"  {'dist/logo.png':>12}  {os.path.getsize(os.path.join(DIST, 'logo.png')) / 1024:6.1f} KB")


if __name__ == "__main__":
    main()
