"""Builds the studio HDRI and the brand LUT shipped with Fresnel's own scenes.

studio.hdr: a dark studio with a large softbox overhead, two tall strip lights and a warm card,
written as uncompressed Radiance RGBE. fresnel-warm.cube: a gentle tungsten grade (warm highlights,
deeper blacks), 17³.
"""
import math, os, struct

here = os.path.dirname(os.path.abspath(__file__))

def rgbe(r, g, b):
    m = max(r, g, b)
    if m < 1e-32:
        return bytes((0, 0, 0, 0))
    e = math.frexp(m)[1]
    s = 256.0 / (2.0 ** e)
    return bytes((int(r * s), int(g * s), int(b * s), e + 128))

def box(d, center, half_w, half_h, soft=0.02):
    # a rectangular light seen in direction d (unit), centred on direction `center`
    c = sum(a * b for a, b in zip(d, center))
    if c <= 0.05:
        return 0.0
    up = (0.0, 1.0, 0.0) if abs(center[1]) < 0.9 else (0.0, 0.0, 1.0)
    rt = (up[1] * center[2] - up[2] * center[1], up[2] * center[0] - up[0] * center[2], up[0] * center[1] - up[1] * center[0])
    n = math.sqrt(sum(x * x for x in rt))
    rt = tuple(x / n for x in rt)
    u2 = (center[1] * rt[2] - center[2] * rt[1], center[2] * rt[0] - center[0] * rt[2], center[0] * rt[1] - center[1] * rt[0])
    qx = sum(a * b for a, b in zip(d, rt)) / c
    qy = sum(a * b for a, b in zip(d, u2)) / c
    def edge(q, h):
        x = (abs(q) - h) / soft
        return 1.0 - min(1.0, max(0.0, 0.5 + x))
    return edge(qx, half_w) * edge(qy, half_h)

def norm(v):
    l = math.sqrt(sum(x * x for x in v))
    return tuple(x / l for x in v)

def studio(W=512, H=256):
    lights = [
        (norm((0.0, 1.0, 0.25)), 0.9, 0.6, (9.0, 9.0, 9.0)),       # overhead softbox
        (norm((-0.95, 0.15, -0.2)), 0.08, 1.2, (7.0, 7.0, 7.2)),   # left strip
        (norm((0.95, 0.2, -0.25)), 0.08, 1.2, (8.0, 7.6, 7.0)),    # right strip
        (norm((-0.4, 0.4, 0.82)), 0.7, 0.5, (2.2, 1.75, 1.25)),    # warm card in front
    ]
    rows = []
    for y in range(H):
        th = (y + 0.5) / H * math.pi
        row = bytearray()
        for x in range(W):
            ph = ((x + 0.5) / W - 0.5) * 2 * math.pi
            d = (math.sin(th) * math.sin(ph), math.cos(th), -math.sin(th) * math.cos(ph))
            base = 0.012 + 0.02 * max(0.0, d[1])
            r = g = b = base
            for c, hw, hh, col in lights:
                k = box(d, c, hw, hh)
                r, g, b = r + col[0] * k, g + col[1] * k, b + col[2] * k
            row += rgbe(r, g, b)
        rows.append(bytes(row))
    with open(os.path.join(here, 'studio.hdr'), 'wb') as f:
        f.write(b'#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n')
        f.write(f'-Y {H} +X {W}\n'.encode())
        for r in rows:
            f.write(r)

def warm_lut(N=17):
    lines = ['TITLE "Fresnel warm"', f'LUT_3D_SIZE {N}']
    for bi in range(N):
        for gi in range(N):
            for ri in range(N):
                r, g, b = ri / (N - 1), gi / (N - 1), bi / (N - 1)
                l = 0.2126 * r + 0.7152 * g + 0.0722 * b
                # deeper blacks, a touch of warmth in the highlights, cooler shadows
                s = l * l * (3 - 2 * l)
                r2 = r + 0.035 * s - 0.01 * (1 - s)
                g2 = g + 0.01 * s
                b2 = b - 0.035 * s + 0.012 * (1 - s)
                f = lambda v: min(1.0, max(0.0, (v - 0.015) / 0.985))
                lines.append(f'{f(r2):.6f} {f(g2):.6f} {f(b2):.6f}')
    open(os.path.join(here, 'fresnel-warm.cube'), 'w').write('\n'.join(lines) + '\n')

if __name__ == '__main__':
    studio()
    warm_lut()
    print('ok')
