"""Makes the round PadVoid logo from the project picture. Run from the project folder: python assets/make_icon.py

The picture has a very fine pattern. Shrinking it the usual way turns it into an even grey dot, so the small sizes get
more contrast, color and sharpness. From 128 pixels on, the icon is the picture itself.
"""
import io
import struct

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

S = 1536
photo = Image.open("assets/logo_source.webp").convert("RGB")
side = min(photo.size)
left, top = (photo.width - side) // 2, (photo.height - side) // 2
photo = photo.crop((left, top, left + side, top + side)).resize((S, S), Image.LANCZOS)

# The mask is drawn four times as large, so that its edge is smooth.
mask = Image.new("L", (S * 4, S * 4), 0)
ImageDraw.Draw(mask).ellipse((8, 8, S * 4 - 9, S * 4 - 9), fill=255)
mask = mask.resize((S, S), Image.LANCZOS)

SRGB = np.asarray(photo, dtype=np.float32) / 255
LIGHT = np.where(SRGB <= 0.04045, SRGB / 12.92, ((SRGB + 0.055) / 1.055) ** 2.4)


def shrink(n):
    """Averages light, not numbers, so a fine pattern keeps its brightness."""
    planes = [Image.fromarray(LIGHT[..., i]).resize((n, n), Image.LANCZOS) for i in range(3)]
    a = np.clip(np.stack([np.asarray(p) for p in planes], axis=-1), 0, 1)
    return np.where(a <= 0.0031308, a * 12.92, 1.055 * a ** (1 / 2.4) - 0.055)


def logo(n):
    a = shrink(n)
    # 0 for the picture as it is, 1 for the smallest size.
    k = float(np.clip((128 - n) / 96, 0, 1))
    if k > 0:
        grey = a @ np.array([0.2126, 0.7152, 0.0722])
        inside = np.asarray(mask.resize((n, n), Image.LANCZOS)) > 200
        low, high = np.percentile(grey[inside], (3, 97))
        wide = np.clip((grey - low) / max(high - low, 0.01), 0, 1)
        # The same brightness on average as before.
        for _ in range(8):
            wide = wide ** (np.log(grey[inside].mean()) / np.log(wide[inside].mean()))
        wanted = grey + (wide * 0.94 + 0.02 - grey) * 0.8 * k
        a = wanted[..., None] + (a - grey[..., None]) * (1 + 0.6 * k)
    img = Image.fromarray((np.clip(a, 0, 1) * 255 + 0.5).astype(np.uint8))
    if k > 0:
        img = img.filter(ImageFilter.UnsharpMask(radius=0.8, percent=int(40 * k), threshold=0))
    img = img.convert("RGBA")
    img.putalpha(mask.resize((n, n), Image.LANCZOS))
    return img


def bitmap(img):
    """The classic form of an icon. Every part of Windows reads it at small sizes."""
    n = img.width
    head = struct.pack("<IiiHHIIiiII", 40, n, n * 2, 1, 32, 0, n * n * 4, 0, 0, 0, 0)
    rows = np.asarray(img)[::-1]
    alpha = rows[..., 3]
    off = np.packbits(alpha < 128, axis=1)
    padded = np.zeros((n, (n + 31) // 32 * 4), np.uint8)
    padded[:, : off.shape[1]] = off
    return head + rows[..., [2, 1, 0, 3]].tobytes() + padded.tobytes()


def png(img):
    b = io.BytesIO()
    img.save(b, "PNG", optimize=True)
    return b.getvalue()


sizes = [256, 128, 96, 64, 48, 40, 32, 24, 20, 16]
images = [(n, (png if n == 256 else bitmap)(logo(n))) for n in sizes]
offset = 6 + 16 * len(images)
with open("assets/icon.ico", "wb") as f:
    f.write(struct.pack("<HHH", 0, 1, len(images)))
    for n, data in images:
        f.write(struct.pack("<BBBBHHII", n % 256, n % 256, 0, 0, 1, 32, len(data), offset))
        offset += len(data)
    for _, data in images:
        f.write(data)

logo(512).save("assets/icon.png")
logo(128).save("assets/icon_128.png")
for n in (128, 256):
    with open(f"assets/icon_{n}.rgba", "wb") as f:
        f.write(logo(n).tobytes())
