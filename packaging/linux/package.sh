#!/usr/bin/env bash
# Baut mindfrei-linux-x86_64.{deb,rpm,AppImage} aus fertig übersetzten Programmen.
#   packaging/linux/package.sh <Ordner der Programme> <Version> <Zielordner>
set -euo pipefail

BIN=$(realpath "$1")
export VERSION=$2
mkdir -p "$3"
OUT=$(realpath "$3")
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

# Werkzeuge in fester Fassung, jedes mit Prüfsumme
fetch() {
  curl -fsSL --retry 3 -o "$WORK/$1" "$2"
  echo "$3  $WORK/$1" | sha256sum -c --quiet
}
fetch nfpm.tgz https://github.com/goreleaser/nfpm/releases/download/v2.47.0/nfpm_2.47.0_Linux_x86_64.tar.gz \
  0660ca602b2d2d2ae4781a06c692b3eeb9d437ffea05b831d76e41f4a3188783
fetch appimagetool https://github.com/AppImage/appimagetool/releases/download/1.9.0/appimagetool-x86_64.AppImage \
  46fdd785094c7f6e545b61afcfb0f3d98d8eab243f644b4b17698c01d06083d1
fetch runtime https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64 \
  2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
tar -xzf "$WORK/nfpm.tgz" -C "$WORK" nfpm
chmod +x "$WORK/appimagetool"

STAGE=$WORK/stage
install -Dm755 -t "$STAGE/usr/bin" "$BIN/mindfrei" "$BIN/mindfrei-cli"
install -Dm644 "$ROOT/packaging/mindfrei.desktop" "$STAGE/usr/share/applications/mindfrei.desktop"
install -Dm644 "$ROOT/packaging/linux/mindfrei.mime.xml" "$STAGE/usr/share/mime/packages/mindfrei.xml"
install -Dm644 -t "$STAGE/usr/share/doc/mindfrei" "$ROOT"/{README.md,LICENSE-MIT,LICENSE-APACHE,ATTRIBUTION.md}
for f in "$ROOT"/assets/app-icon/hicolor/*/apps/dev.pjlabs.mindfrei{.*,-symbolic.svg}; do
  [ -e "$f" ] || continue # nicht jeder Ordner hat beide
  install -Dm644 "$f" "$STAGE/usr/share/icons/hicolor/${f#"$ROOT"/assets/app-icon/hicolor/}"
done
chmod -R u=rwX,go=rX "$STAGE"

# Älteste glibc, mit der beide Programme laufen: aus den Programmen selbst gelesen
GLIBC=$(objdump -T "$STAGE"/usr/bin/* | grep -o 'GLIBC_2\.[0-9]*' | sort -uV | tail -1 | cut -d_ -f2)
export GLIBC
echo "glibc ab $GLIBC"

cp "$ROOT"/packaging/linux/{nfpm.yaml,refresh.sh} "$STAGE/"
# nfpm ersetzt Variablen nicht überall
sed -i "s/\${GLIBC}/$GLIBC/" "$STAGE/nfpm.yaml"
for p in deb rpm; do
  (cd "$STAGE" && "$WORK/nfpm" package -f nfpm.yaml -p $p -t "$OUT/mindfrei-linux-x86_64.$p")
done
rm "$STAGE"/{nfpm.yaml,refresh.sh}

install -m755 "$ROOT/packaging/linux/AppRun" "$STAGE/AppRun"
cp "$STAGE/usr/share/applications/mindfrei.desktop" "$STAGE/"
cp "$STAGE/usr/share/icons/hicolor/256x256/apps/dev.pjlabs.mindfrei.png" "$STAGE/"
ln -s dev.pjlabs.mindfrei.png "$STAGE/.DirIcon"
# --appimage-extract-and-run: läuft auch ohne FUSE
ARCH=x86_64 "$WORK/appimagetool" --appimage-extract-and-run --no-appstream --runtime-file "$WORK/runtime" \
  "$STAGE" "$OUT/mindfrei-linux-x86_64.AppImage"
