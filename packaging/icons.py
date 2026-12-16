#!/usr/bin/env python3
"""Erzeugt alle App-Icons aus assets/app-icon/mindfrei.svg (hell) und mindfrei-dark.svg (dunkel).

Wie bei den Crafting Apps: Windows und Linux nutzen die vollflächige Kachel, macOS die Kachel auf
Apples Raster (784/1024 Körper mit transparentem Rand und Schatten). Jede Größe wird einzeln gerendert, nichts
wird hochskaliert. .ico und .icns werden hier geschrieben, macOS ist dafür nicht nötig.

    python3 packaging/icons.py
"""
import os, re, struct, subprocess, tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DIR = ROOT / "assets/app-icon"
ID = "dev.pjlabs.mindfrei"

def render(svg: Path, size: int, out: Path):
    out.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(["cargo", "run", "-q", "--release", "-p", "mindfrei", "--example", "render_icon", "--", str(svg), str(out), str(size)],
                   cwd=ROOT, check=True)

# macOS: Körper 784/1024 statt der vollen 824 – im Dock (macOS 26) wirkte die Kachel neben den
# System-Apps sonst zu groß – plus der weiche Schatten unter der Kachel wie bei Apples Icons.
MAC_BODY = 784 / 1024

def mac_svg(svg: Path, tmp: Path) -> Path:
    t = svg.read_text()
    side = 512 / MAC_BODY
    off = (side - 512) / 2
    t2 = t.replace('viewBox="0 0 512 512"', f'viewBox="{-off:.3f} {-off:.3f} {side:.3f} {side:.3f}"')
    assert t2 != t, "viewBox 0 0 512 512 erwartet"
    shadow = ('<filter id="macshadow" filterUnits="userSpaceOnUse" x="-80" y="-80" width="672" height="700">'
              '<feDropShadow dx="0" dy="10" stdDeviation="12" flood-color="#000" flood-opacity=".28"/></filter>')
    t2 = t2.replace("</defs>", shadow + "</defs>", 1)
    i = t2.index("</defs>") + len("</defs>")
    j = t2.rindex("</svg>")
    t2 = t2[:i] + '<g filter="url(#macshadow)">' + t2[i:j] + "</g>" + t2[j:]
    p = tmp / ("mac-" + svg.name)
    p.write_text(t2)
    return p

def write_ico(pngs, out: Path):
    data = [(s, Path(p).read_bytes()) for s, p in pngs]
    hdr = struct.pack("<HHH", 0, 1, len(data))
    off = 6 + 16 * len(data)
    entries, blobs = b"", b""
    for s, b in data:
        entries += struct.pack("<BBBBHHII", s % 256, s % 256, 0, 0, 1, 32, len(b), off + len(blobs))
        blobs += b
    out.write_bytes(hdr + entries + blobs)

def write_icns(slots, out: Path):
    body = b""
    for typ, p in slots:
        b = Path(p).read_bytes()
        body += typ.encode() + struct.pack(">I", len(b) + 8) + b
    out.write_bytes(b"icns" + struct.pack(">I", len(body) + 8) + body)

def build(stem: str):
    svg = DIR / f"{stem}.svg"
    with tempfile.TemporaryDirectory() as t:
        tmp = Path(t)
        mac = mac_svg(svg, tmp)
        render(svg, 1024, DIR / f"{stem}-1024.png")
        render(mac, 512, DIR / f"{stem}-macos-512.png")
        for s in (16, 24, 32, 48, 64, 128, 256, 512):
            name = ID if stem == "mindfrei" else ID + "-dark"
            render(svg, s, DIR / f"hicolor/{s}x{s}/apps/{name}.png")
        sc = DIR / "hicolor/scalable/apps"
        sc.mkdir(parents=True, exist_ok=True)
        (sc / (f"{ID}.svg" if stem == "mindfrei" else f"{ID}-dark.svg")).write_text(svg.read_text())
        ico = []
        for s in (16, 20, 24, 32, 40, 48, 64, 128, 256):
            p = tmp / f"ico-{s}.png"; render(svg, s, p); ico.append((s, p))
        write_ico(ico, DIR / f"{stem}.ico")
        slots = []
        for typ, s in (("icp4", 16), ("icp5", 32), ("icp6", 64), ("ic07", 128), ("ic08", 256), ("ic09", 512), ("ic10", 1024),
                       ("ic11", 32), ("ic12", 64), ("ic13", 256), ("ic14", 512)):
            p = tmp / f"mac-{typ}-{s}.png"; render(mac, s, p); slots.append((typ, p))
        write_icns(slots, DIR / f"{stem}.icns")

if __name__ == "__main__":
    for stem in ("mindfrei", "mindfrei-dark"):
        build(stem)
        print("fertig:", stem)
