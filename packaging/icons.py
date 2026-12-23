#!/usr/bin/env python3
"""Erzeugt alle App-Icons. Die Zeichnung (hell und dunkel, je System und Größe) steht in icon_svg.py.

Windows bekommt die vollflächige Kachel, Linux eine mit etwas Rand, macOS die Kachel auf Apples
Raster mit Schatten. Jede Größe wird einzeln gezeichnet, nichts wird skaliert. .ico und .icns werden
hier geschrieben, Windows und macOS sind dafür nicht nötig.

    python3 packaging/icon_svg.py && python3 packaging/icons.py
"""
import os, struct, subprocess, tempfile
from pathlib import Path

from icon_svg import svg, symbolic

ROOT = Path(__file__).resolve().parents[1]
DIR = ROOT / "assets/app-icon"
ID = "dev.pjlabs.mindfrei"
RENDER = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")) / "release/examples/render_icon"

def render(dark: bool, system: str, size: int, out: Path) -> Path:
    out.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as t:
        src = Path(t) / "icon.svg"
        src.write_text(svg(dark, system, size))
        subprocess.run([RENDER, src, out, str(size)], check=True)
    return out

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

# Windows: 16 bis 64 für Titelleiste und Kontextmenü, 24 bis 96 für die Taskleiste, 32 bis 256 für Start,
# jeweils bei 100 bis 400 % Skalierung
ICO = (16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 128, 256)
HICOLOR = (16, 22, 24, 32, 48, 64, 96, 128, 256, 512)
ICNS = (("icp4", 16), ("icp5", 32), ("icp6", 64), ("ic07", 128), ("ic08", 256), ("ic09", 512), ("ic10", 1024),
        ("ic11", 32), ("ic12", 64), ("ic13", 256), ("ic14", 512))

def build(stem: str, name: str, dark: bool):
    render(dark, "windows", 1024, DIR / f"{stem}-1024.png")
    render(dark, "macos", 512, DIR / f"{stem}-macos-512.png")
    for s in HICOLOR:
        render(dark, "linux", s, DIR / f"hicolor/{s}x{s}/apps/{name}.png")
    scalable = DIR / f"hicolor/scalable/apps/{name}.svg"
    scalable.parent.mkdir(parents=True, exist_ok=True)
    scalable.write_text(svg(dark, "linux"))
    with tempfile.TemporaryDirectory() as t:
        tmp = Path(t)
        write_ico([(s, render(dark, "windows", s, tmp / f"ico-{s}.png")) for s in ICO], DIR / f"{stem}.ico")
        mac = {s: render(dark, "macos", s, tmp / f"mac-{s}.png") for s in sorted({s for _, s in ICNS})}
        write_icns([(typ, mac[s]) for typ, s in ICNS], DIR / f"{stem}.icns")

if __name__ == "__main__":
    cargo = ["cargo", "build", "-q", "--release", "-p", "mindfrei", "--example", "render_icon"]
    subprocess.run(cargo, cwd=ROOT, check=True)
    build("mindfrei", ID, False)
    build("mindfrei-dark", ID + "-dark", True)
    one = DIR / f"hicolor/symbolic/apps/{ID}-symbolic.svg"
    one.parent.mkdir(parents=True, exist_ok=True)
    one.write_text(symbolic())
