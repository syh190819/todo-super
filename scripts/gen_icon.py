"""Generate assets/icon.ico (multi-size, PNG-compressed entries) for TodoSuper."""
from PIL import Image, ImageDraw
import sys, os, struct, io

out = sys.argv[1] if len(sys.argv) > 1 else "assets/icon.ico"
os.makedirs(os.path.dirname(out) or ".", exist_ok=True)
sizes = [16, 24, 32, 48, 64, 128, 256]

blobs = []
for s in sizes:
    img = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle([0, 0, s - 1, s - 1], radius=max(2, int(s * 0.22)), fill=(37, 99, 235, 255))
    w = max(1, int(s * 0.12))
    d.line([(s * 0.26, s * 0.52), (s * 0.44, s * 0.70), (s * 0.76, s * 0.32)],
           fill=(255, 255, 255, 255), width=w, joint="curve")
    buf = io.BytesIO()
    img.save(buf, format="PNG")
    blobs.append((s, buf.getvalue()))

# ICO container: header + directory entries + PNG payloads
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
with open(out, "wb") as f:
    f.write(data + entries + payload)
print("wrote", out, os.path.getsize(out))
