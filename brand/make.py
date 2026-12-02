"""Fresnel marks: drawn geometry, no fonts. Run: python3 brand/make.py"""
import os
HERE = os.path.dirname(os.path.abspath(__file__))
INK, BONE, TUNGSTEN = "#0b0a08", "#f3f0ea", "#f5d4a1"

def rrect(x0, y0, x1, y1, r):
    return (f"M{x0+r},{y0} H{x1-r} A{r},{r} 0 0 1 {x1},{y0+r} V{y1-r} A{r},{r} 0 0 1 {x1-r},{y1} "
            f"H{x0+r} A{r},{r} 0 0 1 {x0},{y1-r} V{y0+r} A{r},{r} 0 0 1 {x0+r},{y0} Z")

def rim(t=1.0):
    """The lit edge of a screen: a rounded rect minus itself nudged down-left. t thickens it for small sizes."""
    outer = rrect(0, 0, 64, 100, 21)
    inner = rrect(-4 * t, 7 * t, 64 - 9 * t, 100 + 4 * t, 21 - 2 * t)
    return outer, inner

def symbol(color, t=1.0, size=None, bg=None):
    o, i = rim(t)
    rect = f'<rect x="-18" y="0" width="100" height="100" fill="{bg}"/>' if bg else ""
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="-18 0 100 100" role="img" aria-label="Fresnel">{rect}'
            f'<defs><clipPath id="c"><path d="{o}"/></clipPath></defs>'
            f'<path d="{o} {i}" fill="{color}" fill-rule="evenodd" clip-path="url(#c)"/></svg>\n')

S = 11  # stroke
H = S / 2
GLYPHS = {
    "F": (92, [f"M{H},0 V100", f"M0,{H} H92", "M0,50 H80"]),
    "R": (104, [f"M{H},0 V100", f"M0,{H} H76.5 A22,22 0 0 1 98.5,27.5 V33 A22,22 0 0 1 76.5,55 H0", "M62,55 L101,100"]),
    "E": (92, [f"M{H},0 V100", f"M0,{H} H92", "M0,50 H84", f"M0,{100-H} H92"]),
    "S": (104, [f"M104,{H} H27.5 A22,22 0 0 0 {H},27.5 V28 A22,22 0 0 0 27.5,50 H76.5 A22,22 0 0 1 98.5,72 V72.5 A22,22 0 0 1 76.5,{100-H} H0"]),
    "N": (104, [f"M{H},0 V100", f"M{104-H},0 V100", "M7,0 L97,100"]),
    "L": (86, [f"M{H},0 V100", f"M0,{100-H} H86"]),
}
TRACK = 38

def wordmark(color, word="FRESNEL"):
    x, parts = 0, []
    for ch in word:
        w, paths = GLYPHS[ch]
        parts += [f'<path transform="translate({x},0)" d="{p}"/>' for p in paths]
        x += w + TRACK
    width = x - TRACK
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="-6 -6 {width + 12} 112" role="img" aria-label="Fresnel">'
            f'<g fill="none" stroke="{color}" stroke-width="{S}" stroke-linecap="butt" stroke-linejoin="miter">{"".join(parts)}</g></svg>\n'), width

def lockup(color, mark_color):
    wm, width = wordmark(color)
    o, i = rim(1.0)
    inner = wm.split(">", 1)[1].rsplit("</svg>", 1)[0]
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="-6 -6 {width + 150} 112" role="img" aria-label="Fresnel">'
            f'<defs><clipPath id="c"><path d="{o}"/></clipPath></defs>'
            f'<path d="{o} {i}" fill="{mark_color}" fill-rule="evenodd" clip-path="url(#c)"/>'
            f'<g transform="translate(134,0)">{inner}</g></svg>\n')

def concepts():
    """Three marks in black, for the study."""
    o, i = rim(1.0)
    rings = "".join(f'<circle cx="50" cy="50" r="{r}" fill="none" stroke="#111" stroke-width="{w}"/>' for r, w in [(46, 3), (36, 5), (25, 7), (12, 10)])
    profile = "".join(f'<path d="M{10+k*20},{90} A{60-k*6},{60-k*6} 0 0 1 {28+k*20},{30+k*8} V90 Z" fill="#111"/>' for k in range(4))
    cell = lambda body, x: f'<g transform="translate({x},40)">{body}</g>'
    a = f'<g transform="translate(18,0)"><defs><clipPath id="k"><path d="{o}"/></clipPath></defs><path d="{o} {i}" fill="#111" fill-rule="evenodd" clip-path="url(#k)"/></g>'
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 520 200"><rect width="520" height="200" fill="#fff"/>'
            f'{cell(a, 40)}{cell(rings, 210)}{cell(profile, 380)}'
            f'<g font-family="-apple-system, sans-serif" font-size="11" fill="#666"><text x="62" y="170">1 · the lit edge</text><text x="222" y="170">2 · lens rings</text><text x="392" y="170">3 · lens profile</text></g></svg>\n')

files = {
    "logo/symbol.svg": symbol(TUNGSTEN),
    "logo/symbol-bone.svg": symbol(BONE),
    "logo/symbol-ink.svg": symbol(INK),
    "logo/symbol-mono.svg": symbol("currentColor"),
    "logo/symbol-small.svg": symbol(TUNGSTEN, t=1.6),
    "logo/wordmark.svg": wordmark(BONE)[0],
    "logo/wordmark-ink.svg": wordmark(INK)[0],
    "logo/wordmark-mono.svg": wordmark("currentColor")[0],
    "logo/lockup.svg": lockup(BONE, TUNGSTEN),
    "logo/lockup-ink.svg": lockup(INK, INK),
    "explore/concepts.svg": concepts(),
}
for path, svg in files.items():
    with open(os.path.join(HERE, path), "w") as f:
        f.write(svg)
print("\n".join(files))
