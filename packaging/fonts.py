#!/usr/bin/env python3
"""Holt die mitgelieferten Schriften (OFL/Apache) und schreibt sie nach assets/fonts.

Quelle der Dateien ist die Google-Fonts-Schnittstelle, die Lizenztexte kommen aus den
Fontsource-Paketen (npm). Schriften ohne geschützten Namen werden auf Latein reduziert.
Nennt die Lizenz einen „Reserved Font Name“, bleibt die Datei unverändert: die OFL erlaubt
geänderte Fassungen dann nur unter anderem Namen.

Aufruf: python3 packaging/fonts.py [Name …]   (ohne Namen: alle; braucht fonttools)
Ausgabe: Zeilen für crates/core/src/fonts.rs und ATTRIBUTION.md.
"""
import io, json, pathlib, re, sys, tarfile, urllib.parse, urllib.request
from concurrent.futures import ThreadPoolExecutor
from fontTools import subset
from fontTools.ttLib import TTFont

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "assets/fonts"
UNICODES = [*range(0x20, 0x250), 0x1E9E, *range(0x2000, 0x2070), *range(0x2070, 0x20C0), *range(0x2100, 0x2150),
            *range(0x2190, 0x2200), *range(0x2200, 0x2300), 0x25CF, 0xFB01, 0xFB02]
GROUPS = {
    "Passend zu Office-Schriften": ["Carlito", "Caladea", "Arimo", "Tinos", "Cousine", "Gelasio"],
    "Serifenlos": ["Lato", "Quicksand", "IBM Plex Sans", "Comfortaa", "Inter", "Roboto", "Open Sans", "Noto Sans", "Source Sans 3", "PT Sans", "Raleway", "Rubik", "Karla", "Mulish", "Manrope", "Outfit",
                   "Plus Jakarta Sans", "Figtree", "Lexend", "Urbanist", "Jost", "Barlow", "Cabin", "Titillium Web", "Exo 2", "Hind",
                   "Asap", "Overpass", "Public Sans", "Red Hat Display", "Space Grotesk", "Signika", "Dosis", "Sora", "Archivo",
                   "Archivo Narrow", "Roboto Condensed", "Barlow Condensed"],
    "Serif": ["Merriweather", "Playfair Display", "IBM Plex Serif", "Libre Baskerville", "Noto Serif", "PT Serif", "Lora", "EB Garamond", "Crimson Pro", "Cormorant Garamond", "Bitter", "Spectral", "Alegreya", "Vollkorn",
              "Newsreader", "Literata", "Domine", "Arvo", "Zilla Slab", "Roboto Slab"],
    "Festbreite": ["Source Code Pro", "Fira Code", "IBM Plex Mono", "Roboto Mono", "Space Mono", "Inconsolata"],
    "Handschrift": ["Comic Neue", "Dancing Script", "Shantell Sans", "Indie Flower", "Architects Daughter", "Pacifico",
                    "Great Vibes", "Sacramento", "Permanent Marker"],
    "Überschriften": ["Oswald", "Josefin Sans", "Josefin Slab", "Cinzel", "Orbitron", "Amatic SC", "Bebas Neue", "Anton", "Abril Fatface"],
}


def get(url):
    return urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "curl"}), timeout=60).read()


def shrink(data):
    font = TTFont(io.BytesIO(data))
    opt = subset.Options(hinting=False, layout_features=["kern", "mark", "mkmk", "ccmp", "locl"], name_IDs=["*"], notdef_outline=True)
    s = subset.Subsetter(opt)
    s.populate(unicodes=UNICODES)
    s.subset(font)
    out = io.BytesIO()
    font.save(out)
    return out.getvalue()


def fetch(name):
    slug = name.lower().replace(" ", "-")
    meta = json.loads(get(f"https://registry.npmjs.org/@fontsource%2f{slug}/latest"))
    with tarfile.open(fileobj=io.BytesIO(get(meta["dist"]["tarball"]))) as tar:
        text = tar.extractfile("package/LICENSE").read().decode("utf-8", "replace")
    kind = "OFL" if "Open Font License" in text or "OPEN FONT LICENSE" in text else "Apache" if "Apache License" in text else None
    if kind is None:
        raise SystemExit(f"{name}: unklare Lizenz")
    css = get("https://fonts.googleapis.com/css?family=" + urllib.parse.quote_plus(name) + ":400,700").decode()
    urls = dict(re.findall(r"font-weight: (\d+);[^}]*?src: url\((\S+?\.ttf)\)", css))
    raw = {w: get(u) for w, u in urls.items()}
    if "400" not in raw:
        raise SystemExit(f"{name}: keine Datei gefunden")
    # geschützter Name steht im Kopf der Lizenz oder im Copyright der Schrift selbst
    head = text[: text.find("PREAMBLE")] if "PREAMBLE" in text else text[:400]
    head = head.replace('"Reserved Font Name" refers', "")
    notes = " ".join(str(TTFont(io.BytesIO(d))["name"].getDebugName(i)) for d in raw.values() for i in (0, 13))
    reserved = kind == "OFL" and bool(re.search("reserved font name", head + notes, re.I))
    stem = name.replace(" ", "")
    for weight, part in (("400", "Regular"), ("700", "Bold")):
        if weight in raw:
            (OUT / f"{stem}-{part}.ttf").write_bytes(raw[weight] if reserved else shrink(raw[weight]))
    (OUT / "licenses" / f"{stem}-{'OFL' if kind == 'OFL' else 'Apache-2.0'}.txt").write_text(text, encoding="utf-8")
    owner = next((l.strip() for l in text.splitlines() if l.lower().startswith("copyright")), "")
    return name, stem, kind, reserved, "700" in raw, owner


if __name__ == "__main__":
    want = sys.argv[1:] or [n for g in GROUPS.values() for n in g]
    with ThreadPoolExecutor(8) as pool:
        for name, stem, kind, reserved, bold, owner in pool.map(fetch, want):
            size = sum(p.stat().st_size for p in OUT.glob(f"{stem}-*.ttf")) // 1024
            print(f"{name}\t{stem}\t{kind}\t{'unverändert' if reserved else 'reduziert'}\t{'fett' if bold else 'nur normal'}\t{size} KB\t{owner}")
