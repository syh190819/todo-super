"""Generate assets/icon.ico for TodoSuper.

Windows compatibility notes:
- 16..128 px frames are 32-bit DIBs (BITMAPINFOHEADER + BGRA XOR + AND mask).
  LoadImageW with an explicit size rejects PNG-compressed frames on Windows 10/11
  (error 1813), so small shell/tray/taskbar frames must stay uncompressed.
- The 256 px frame is PNG compressed, as recommended by the Windows icon format.
"""
from PIL import Image, ImageDraw
import sys, os, struct, io

SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]
PNG_SIZES = {256}


def render(s: int) -> Image.Image:
    """Draw at 4x and downsample so the small frames have smooth edges."""
    scale = 4
    n = s * scale
    big = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    d = ImageDraw.Draw(big)
    d.rounded_rectangle([0, 0, n - 1, n - 1], radius=max(2 * scale, int(n * 0.22)), fill=(37, 99, 235, 255))
    w = max(scale, int(n * 0.12))
    pts = [(n * 0.26, n * 0.52), (n * 0.44, n * 0.70), (n * 0.76, n * 0.32)]
    d.line(pts, fill=(255, 255, 255, 255), width=w, joint="curve")
    # Round caps keep the check mark clean at 16 and 20 px.
    r = w / 2
    for x, y in (pts[0], pts[2]):
        d.ellipse([x - r, y - r, x + r, y + r], fill=(255, 255, 255, 255))
    return big.resize((s, s), Image.Resampling.LANCZOS)


def png_bytes(img: Image.Image) -> bytes:
    buf = io.BytesIO()
    img.save(buf, format="PNG", optimize=True)
    return buf.getvalue()


def dib_bytes(img: Image.Image) -> bytes:
    """Return a 32-bpp bottom-up BI_RGB icon bitmap followed by a 1-bpp AND mask."""
    w, h = img.size
    p = img.load()
    xor_rows = []
    mask = bytearray()
    stride = ((w + 31) // 32) * 4
    for y in range(h - 1, -1, -1):
        row = bytearray()
        mask_row = bytearray(stride)
        for x in range(w):
            r, g, b, a = p[x, y]
            row += bytes((b, g, r, a))
            if a == 0:
                mask_row[x // 8] |= 0x80 >> (x % 8)
        xor_rows.append(bytes(row))
        mask += mask_row
    xor = b"".join(xor_rows)
    header = struct.pack("<IiiHHIIiiII", 40, w, h * 2, 1, 32, 0, len(xor) + len(mask), 0, 0, 0, 0)
    return header + xor + bytes(mask)


def build_ico() -> bytes:
    blobs = []
    for s in SIZES:
        img = render(s)
        blobs.append((s, png_bytes(img) if s in PNG_SIZES else dib_bytes(img)))
    count = len(blobs)
    data = struct.pack("<HHH", 0, 1, count)
    offset = 6 + 16 * count
    entries = b""
    payload = b""
    for s, blob in blobs:
        dim = 0 if s >= 256 else s
        entries += struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(blob), offset)
        offset += len(blob)
        payload += blob
    return data + entries + payload


def main() -> None:
    if len(sys.argv) > 1 and sys.argv[1] == "--stdout":
        sys.stdout.buffer.write(build_ico())
        return
    out = sys.argv[1] if len(sys.argv) > 1 else "assets/icon.ico"
    os.makedirs(os.path.dirname(out) or ".", exist_ok=True)
    data = build_ico()
    with open(out, "wb") as f:
        f.write(data)
    print("wrote", out, len(data), "bytes;", len(SIZES), "frames (DIB:", [s for s in SIZES if s not in PNG_SIZES], "PNG:", sorted(PNG_SIZES), ")")


if __name__ == "__main__":
    main()
