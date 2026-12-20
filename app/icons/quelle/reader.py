# Reader icon: the same N, in violet, so the reader stands apart in the taskbar and Start menu.
# Run from this folder: python reader.py
from pathlib import Path
from PIL import Image

HIER = Path(__file__).parent
bild = Image.open(HIER / "icon-1024.png").convert("RGBA")
alpha = bild.getchannel("A")
h, s, v = bild.convert("RGB").convert("HSV").split()
# blue (about 150 of 255) → violet (about 195 of 255)
h = h.point(lambda x: (x + 42) % 256)
neu = Image.merge("HSV", (h, s, v)).convert("RGB")
neu.putalpha(alpha)
neu.save(HIER.parent / "reader.ico", sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
klein = neu.resize((128, 128), Image.LANCZOS)
(HIER.parent / "reader-128.rgba").write_bytes(klein.tobytes())
klein.save(HIER / "reader-vorschau.png")
print("ok", len(klein.tobytes()))
