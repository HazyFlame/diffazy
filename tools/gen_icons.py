"""Sinh bo icon cho app tu logo.png (badge vuong nam tren nen den + glow).

Chay:  python tools/gen_icons.py
- Tu dong do bbox badge (khong hardcode toa do) -> thay logo chi can chay lai
- Cat badge, bo nen den/glow, goc bo tron -> trong suot
- Xuat: src-tauri/icons/{16,24,32,48,64,128,256,512}.png + icon.ico + dist/logo.png
"""

import os
import struct

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.path.join(ROOT, "logo.png")
ICONS = os.path.join(ROOT, "src-tauri", "icons")
DIST = os.path.join(ROOT, "dist")

# Nguong tach badge (mau sang) khoi nen den + glow (glow <= ~120)
BRIGHT = 180
# Nguong nhan dien phan noi dung trang (2 trang tai lieu) ben trong badge
WHITE = 195

SIZES = [16, 24, 32, 48, 64, 128, 256, 512]
# Duoi 48px chi tiet bi nhoe -> dung bien the: badge ve lai + glyph phong to
SMALL_GLYPH_ONLY = (16, 24, 32)


def load_master() -> Image.Image:
    """Cat dung badge trong logo.png, tra ve anh vuong RGBA goc bo tron trong suot."""
    im = Image.open(SRC).convert("RGB")
    arr = np.asarray(im)
    bright = arr.max(axis=2) >= BRIGHT
    ys, xs = np.where(bright)
    if len(xs) == 0:
        raise SystemExit(f"khong tim thay badge trong {SRC} (nguong {BRIGHT})")

    x0, x1 = int(xs.min()), int(xs.max()) + 1
    y0, y1 = int(ys.min()), int(ys.max()) + 1
    badge = im.crop((x0, y0, x1, y1))
    sub = bright[y0:y1, x0:x1]

    # Lap day theo hang/cot: vien badge la hinh loi nen cach nay bao dung ca goc squircle
    mask = np.zeros_like(sub)
    for y in np.where(sub.any(axis=1))[0]:
        idx = np.where(sub[y])[0]
        mask[y, idx.min() : idx.max() + 1] = True
    for x in np.where(sub.any(axis=0))[0]:
        idx = np.where(sub[:, x])[0]
        mask[idx.min() : idx.max() + 1, x] = True

    alpha = Image.fromarray((mask * 255).astype("uint8"), "L")
    alpha = alpha.filter(ImageFilter.MinFilter(3))  # an 1px vien bi pha voi glow
    alpha = alpha.filter(ImageFilter.GaussianBlur(1.2))  # lam muot canh

    master = badge.convert("RGBA")
    master.putalpha(alpha)

    # chuan hoa ve hinh vuong, can giua
    side = max(master.size)
    canvas = Image.new("RGBA", (side, side), (0, 0, 0, 0))
    canvas.paste(master, ((side - master.width) // 2, (side - master.height) // 2))
    return canvas


def sample_bg(master: Image.Image):
    """Lay mau nen tren/duoi cua badge de ve lai gradient cho icon nho."""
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

    top = avg([(x, int(h * 0.02)) for x in range(int(w * 0.2), int(w * 0.8), 8)])
    bot = avg([(x, int(h * 0.97)) for x in range(int(w * 0.2), int(w * 0.8), 8)])
    return top, bot


def content_box(master: Image.Image) -> tuple:
    """Bbox vuong bao quanh phan noi dung trang (2 trang tai lieu + mui ten)."""
    arr = np.asarray(master.convert("RGB")).astype(np.int16)
    a = np.asarray(master.getchannel("A"))
    white = (arr.min(axis=2) >= WHITE) & (a > 200)
    ys, xs = np.where(white)
    if len(xs) == 0:
        side = master.size[0]
        pad = side // 10
        return (pad, pad, side - pad, side - pad)

    bx0, bx1 = int(xs.min()), int(xs.max()) + 1
    by0, by1 = int(ys.min()), int(ys.max()) + 1
    side = int(max(bx1 - bx0, by1 - by0) * 1.10)  # chua them le
    cx, cy = (bx0 + bx1) // 2, (by0 + by1) // 2
    w, h = master.size
    x0 = max(0, min(w - side, cx - side // 2))
    y0 = max(0, min(h - side, cy - side // 2))
    return (x0, y0, x0 + side, y0 + side)


def glyph_variant(master: Image.Image, box: tuple, size: int, bg) -> Image.Image:
    """Icon nho: badge ve lai (net) + glyph o giua."""
    top, bot = bg
    ss = 4  # supersampling cho vien bo tron muot
    big = size * ss
    mask = Image.new("L", (big, big), 0)
    ImageDraw.Draw(mask).rounded_rectangle(
        [0, 0, big - 1, big - 1], radius=int(big * 0.24), fill=255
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

    glyph = master.crop(box)
    target_w = max(6, int(round(size * 0.82)))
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
    box = content_box(master)
    print(f"master: {master.size[0]}x{master.size[1]}  glyph: {box}")
    print(
        f"bg: #{bg[0][0]:02x}{bg[0][1]:02x}{bg[0][2]:02x}"
        f" -> #{bg[1][0]:02x}{bg[1][1]:02x}{bg[1][2]:02x}"
    )

    rendered = {}
    for s in SIZES:
        if s in SMALL_GLYPH_ONLY:
            img = glyph_variant(master, box, s, bg)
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
    master.resize((512, 512), Image.LANCZOS).save(
        os.path.join(ICONS, "icon.png"), optimize=True
    )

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

    # logo nho cho header trong UI (giu nguyen badge, goc bo tron trong suot)
    master.resize((128, 128), Image.LANCZOS).save(
        os.path.join(DIST, "logo.png"), optimize=True
    )
    print(f"  {'dist/logo.png':>12}  {os.path.getsize(os.path.join(DIST, 'logo.png')) / 1024:6.1f} KB")


if __name__ == "__main__":
    main()
