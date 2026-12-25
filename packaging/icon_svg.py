#!/usr/bin/env python3
"""Zeichnet das Mindfrei-Icon als SVG: hell und dunkel, je System und je Größe.

    python3 packaging/icon_svg.py     schreibt assets/app-icon/mindfrei.svg und mindfrei-dark.svg
    python3 packaging/icons.py        erzeugt danach alle PNG, ICO und ICNS

Ein verkleinertes großes Icon wird bei 16 bis 48 Pixeln unscharf. Deshalb gibt es drei Zeichnungen:
groß (ab 72 px), mittel (28 bis 71 px, ohne Ringe) und klein (bis 27 px, nur Mittelpunkt, Äste und
Gedanken). Mittel und klein liegen auf ganzen Pixeln der Zielgröße.
"""
from pathlib import Path

PAPER = "#fdf8ee"
LEAVES = [  # Farbe oben, Farbe unten (hell nach satt)
    ("#ff8e70", "#f9633f"),  # Koralle, links oben
    ("#ffd05c", "#f9b21f"),  # Gelb, links unten
    ("#83d2ff", "#4db2f7"),  # Himmel, rechts oben
    ("#93eb9c", "#5fd070"),  # Grün, rechts Mitte
    ("#c4a3ff", "#a178f8"),  # Lila, rechts unten
]
LIGHT = dict(bg=("#27c4b7", "#118d86", "#085e5b"), ink="#0b3a38", shadow="#00302d", rim=(.38, .04), glow=.30)
DARK = dict(bg=("#35393b", "#1d2021", "#0e1011"), ink="#17201f", shadow="#000000", rim=(.30, .07), glow=.16)

# Kachel je System: Rand und Eckenradius als Anteil der Fläche bzw. der Kachel.
# Windows füllt die Fläche, Linux lässt wie die GNOME-Vorlage etwas Luft,
# macOS hat Apples Raster (Körper 824/1024, wie fast alle Programme im Dock) mit Schatten.
SYSTEMS = {
    "windows": dict(body=1.0, radius=.185, shadow=False),
    "linux": dict(body=.9375, radius=.205, shadow=False),
    "macos": dict(body=824 / 1024, radius=.225, shadow=True),
}


def squircle(x, y, side, ratio):
    """Kachel mit stetiger Krümmung: Die Ecke läuft weich in die Kante, ohne sichtbaren Ansatz."""
    r = side * ratio
    # Kontrollpunkte der Ecke rechts oben als Vielfache von r, gemessen von der Ecke aus nach innen
    corner = [(1.5287, 0), (1.0885, 0), (.8684, 0), (.6315, .0749), (.3728, .1691), (.1691, .3728),
              (.0749, .6315), (0, .8684), (0, 1.0885), (0, 1.5287)]
    turns = [lambda a, b: (x + side - a, y + b), lambda a, b: (x + side - b, y + side - a),
             lambda a, b: (x + a, y + side - b), lambda a, b: (x + b, y + a)]
    d = ""
    for i, turn in enumerate(turns):
        p = [turn(a * r, b * r) for a, b in corner]
        d += ("M" if i == 0 else "L") + "%.2f %.2f" % p[0]
        for k in (1, 4, 7):
            d += "C" + " ".join("%.2f %.2f" % q for q in p[k:k + 3])
    return d + "Z"


def branch(cx, cy, x, y, w0, w1):
    """Spitz zulaufender Ast vom Mittelpunkt (Breite w0) zum Gedanken (Breite w1)."""
    m1, m2 = cx + (x - cx) * .56, cx + (x - cx) * .46
    a, b = w0 / 2, w1 / 2
    k = (a + b) / 2 * (1 if (x - cx) * (y - cy) > 0 else -1) * .5 if y != cy else 0
    top = f"M{cx:.2f} {cy - a:.2f}C{m1 + k:.2f} {cy - a:.2f} {m2 + k:.2f} {y - b:.2f} {x:.2f} {y - b:.2f}"
    return top + f"L{x:.2f} {y + b:.2f}C{m2 - k:.2f} {y + b:.2f} {m1 - k:.2f} {cy + a:.2f} {cx:.2f} {cy + a:.2f}Z"


def defs(c, x, y, side, clip):
    leaf = "".join(f'<linearGradient id="l{i}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{a}"/>'
                   f'<stop offset="1" stop-color="{b}"/></linearGradient>' for i, (a, b) in enumerate(LEAVES))
    return f'''  <defs>
    <clipPath id="tile"><path d="{clip}"/></clipPath>
    <linearGradient id="bg" x1=".15" y1="0" x2=".85" y2="1"><stop offset="0" stop-color="{c['bg'][0]}"/><stop offset=".52" stop-color="{c['bg'][1]}"/><stop offset="1" stop-color="{c['bg'][2]}"/></linearGradient>
    <linearGradient id="rim" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity="{c['rim'][0]}"/><stop offset=".45" stop-color="#fff" stop-opacity="{c['rim'][1]}"/><stop offset="1" stop-color="#fff" stop-opacity="{c['rim'][1]}"/></linearGradient>
    <linearGradient id="core" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#f3ecdd"/></linearGradient>
    <radialGradient id="glow" cx="{x + side * .47:.2f}" cy="{y + side * .46:.2f}" r="{side * .5:.2f}" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="#5fe3d6" stop-opacity="{c['glow']}"/><stop offset=".5" stop-color="#5fe3d6" stop-opacity="{c['glow'] * .32:.3f}"/><stop offset="1" stop-color="#5fe3d6" stop-opacity="0"/></radialGradient>
    {leaf}
'''


def large(c, x, y, side):
    """Zeichnung ab 72 px, gedacht auf einer 512er-Kachel."""
    cx, cy = 245, 256
    spots = [(114, 154, 41), (114, 358, 41), (394, 122, 39), (411, 256, 39), (394, 390, 39)]
    o = [f'<g transform="translate({x:.2f} {y:.2f}) scale({side / 512:.5f})">', '<g filter="url(#soft)">']
    o += [f'<path d="{branch(cx, cy, px, py, 34, 13)}" fill="{PAPER}"/>' for px, py, _ in spots]
    o += [f'<circle cx="{px}" cy="{py}" r="{r + 5}" fill="{PAPER}"/>' for px, py, r in spots]
    o.append(f'<rect x="{cx - 94}" y="{cy - 53}" width="188" height="106" rx="53" fill="url(#core)"/></g>')
    o += [f'<circle cx="{px}" cy="{py}" r="{r - 6}" fill="url(#l{i})"/>' for i, (px, py, r) in enumerate(spots)]
    o.append(f'<path d="M{cx - 47} {cy - 16}H{cx + 47}M{cx - 47} {cy + 16}H{cx + 19}" stroke="{c["ink"]}" '
             'stroke-width="14" stroke-linecap="round"/></g>')
    return "\n    ".join(o)


def pixel(c, x, y, side, px, lines):
    """Mittlere und kleine Zeichnung: alle Kanten auf ganzen Pixeln (`px` = ein Pixel im Bild)."""
    n = round(side / px)  # Kachel in Pixeln
    d = max(4, round(n * (.22 if lines else .25)))  # Durchmesser eines Gedankens
    m = max(1, round(n * (.10 if lines else .07)))  # Abstand zum Rand
    mid = (n - d) / 2 if (n - d) % 2 == 0 else (n - d) // 2
    left, right = m, n - m - d
    dy = 1 if lines else 0
    tops = [(left, m + dy), (left, n - m - d - dy), (right, m), (right, mid), (right, n - m - d)]
    ph = max(4, round(n * (.25 if lines else .27)))
    ph += (n - ph) % 2
    pw = round(n * (.38 if lines else .36))
    pl = round((n - pw) / 2 - n * (.045 if lines else .02))
    cx, cy, w = pl + pw / 2, n / 2, max(1.25, n * .066)
    o = [f'<g transform="translate({x:.3f} {y:.3f}) scale({px:.5f})">']
    o += [f'<path d="{branch(cx, cy, a + d / 2, b + d / 2, w * 1.25, w * .9)}" fill="{PAPER}"/>' for a, b in tops]
    o += [f'<circle cx="{a + d / 2}" cy="{b + d / 2}" r="{d / 2}" fill="url(#l{i})"/>' for i, (a, b) in enumerate(tops)]
    o.append(f'<rect x="{pl}" y="{(n - ph) / 2}" width="{pw}" height="{ph}" rx="{ph / 2}" fill="#fffdf8"/>')
    if lines:
        t = max(1, round(n * .035))
        i = max(3, round(n * .1))
        top = (n - ph) / 2 + (ph - 2 * t - max(1, t)) // 2
        for k, w in enumerate((pw - 2 * i, round((pw - 2 * i) * .65))):
            o.append(f'<rect x="{pl + i}" y="{top + k * 2 * t}" width="{w}" height="{t}" fill="{c["ink"]}"/>')
    return "\n    ".join(o + ["</g>"])


def svg(dark=False, system="windows", size=512):
    """Icon als SVG mit Fläche 512x512, gezeichnet für `size` Pixel Kantenlänge."""
    c, s = DARK if dark else LIGHT, SYSTEMS[system]
    px = 512 / size
    small = size < 72
    side = 512 * s["body"]
    if small:  # Kachel auf ganze Pixel; klein bekommt das Motiv mehr Platz
        n = round(size * (.86 if s["shadow"] else 1))
        n -= (size - n) % 2
        side = n * px
    x = y = (512 - side) / 2
    clip = squircle(x, y, side, s["radius"])
    rim = max(side / 512 * 3, px if small else 0)
    soft = ('    <filter id="soft" color-interpolation-filters="sRGB" x="-20%" y="-20%" width="140%" height="150%"><feDropShadow dx="0" dy="7" '
            f'stdDeviation="8" flood-color="{c["shadow"]}" flood-opacity=".30"/></filter>\n')
    # Schatten als eigene Fläche darunter: Ein Filter auf der Kachel selbst gäbe Streifen im Verlauf
    blur = f'    <filter id="under" x="-20%" y="-20%" width="140%" height="140%"><feGaussianBlur stdDeviation="{max(7, px / 2):.1f}"/></filter>\n'
    under = (f'  <path d="{clip}" transform="translate(0 {max(6, px / 2):.1f})" fill="#000" fill-opacity=".28" '
             'filter="url(#under)"/>\n')
    body = pixel(c, x, y, side, px, size >= 28) if small else large(c, x, y, side)
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" width="512" height="512">
  <!-- Mindfrei {"dark" if dark else "light"} icon: a central idea branching out into five coloured thoughts.
       Original geometry for Mindfrei (generated by packaging/icon_svg.py). -->
{defs(c, x, y, side, clip)}{"" if small else soft}{blur if s["shadow"] else ""}  </defs>
{under if s["shadow"] else ""}  <path d="{clip}" fill="url(#bg)"/>
  <g clip-path="url(#tile)">
    <rect width="512" height="512" fill="url(#glow)"/>
    <path d="{clip}" fill="none" stroke="url(#rim)" stroke-width="{2 * rim:.2f}" stroke-opacity="{.6 if small else 1}"/>
    {body}
  </g>
</svg>
'''


def symbolic():
    """Einfarbiges Symbol für Linux (GNOME u. a. färben es selbst ein), Raster 16x16."""
    spots = [(2.5, 3.5), (2.5, 12.5), (13.5, 2.5), (13.5, 8), (13.5, 13.5)]
    o = [f'<path d="{branch(8, 8, x, y, 1.6, 1.2)}"/>' for x, y in spots]
    o += [f'<circle cx="{x}" cy="{y}" r="2"/>' for x, y in spots]
    return ('<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="#2e3436">\n  '
            + "\n  ".join(o) + '\n  <rect x="4.5" y="5.5" width="6" height="5" rx="2.5"/>\n</svg>\n')


if __name__ == "__main__":
    d = Path(__file__).resolve().parents[1] / "assets/app-icon"
    (d / "mindfrei.svg").write_text(svg())
    (d / "mindfrei-dark.svg").write_text(svg(dark=True))
