# Neurogram icon: a big "N" made of four neurons joined by strong fibres.
from PIL import Image, ImageDraw, ImageFilter
import sys
S = 4096
def schicht(form, farbe, blur=0, alpha=255):
    """Solid colour with a (blurred) mask: no dark fringes."""
    m = Image.new("L", (S, S), 0)
    form(ImageDraw.Draw(m))
    if blur: m = m.filter(ImageFilter.GaussianBlur(blur))
    m = m.point(lambda v: v * alpha // 255)
    lay = Image.new("RGBA", (S, S), farbe + (0,)); lay.putalpha(m); return lay
tile_m = Image.new("L", (S, S), 0)
ImageDraw.Draw(tile_m).rounded_rectangle([24, 24, S - 24, S - 24], radius=S * .2, fill=255)
img = Image.new("RGBA", (S, S), (8, 12, 19, 255))
img = Image.alpha_composite(img, schicht(lambda d: d.ellipse([S*.05, 0, S*.95, S*.9]), (30, 70, 130), S*.14, 110))
m = S * .2
P = [(m, S - m), (m, m), (S - m, S - m), (S - m, m)]
L = [(0, 1), (1, 2), (2, 3)]
A, C = (90, 169, 255), (98, 212, 227)
def fasern(b):
    def f(d):
        for a, c in L: d.line([P[a], P[c]], fill=255, width=int(b))
        for p in P: d.ellipse([p[0]-b/2, p[1]-b/2, p[0]+b/2, p[1]+b/2], fill=255)
    return f
def kreise(r):
    return lambda d: [d.ellipse([p[0]-r, p[1]-r, p[0]+r, p[1]+r], fill=255) for p in P]
img = Image.alpha_composite(img, schicht(fasern(S*.14), A, S*.05, 70))   # fibre glow
img = Image.alpha_composite(img, schicht(fasern(S*.075), A, S*.003))      # fibre
img = Image.alpha_composite(img, schicht(fasern(S*.03), (190, 228, 255), S*.006, 220))  # hot core
img = Image.alpha_composite(img, schicht(kreise(S*.15), C, S*.05, 80))     # neuron halo
img = Image.alpha_composite(img, schicht(kreise(S*.088), C, S*.004))       # neuron
img = Image.alpha_composite(img, schicht(kreise(S*.05), (236, 252, 255), S*.012))  # bright centre
out = Image.new("RGBA", (S, S), (0, 0, 0, 0)); out.paste(img, (0, 0), tile_m)
out.resize((1024, 1024), Image.LANCZOS).save(sys.argv[1])
