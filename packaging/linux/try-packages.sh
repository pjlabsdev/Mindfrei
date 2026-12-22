#!/usr/bin/env bash
# Installiert die Pakete in frischen Systemen und startet Mindfrei dort auf einem gedachten
# Bildschirm: Fehlt in den Abhängigkeiten eine Bibliothek, fällt es hier auf.
#   packaging/linux/try-packages.sh <Ordner mit den Paketen>
set -uo pipefail
DIR=$(realpath "$1")
LOGS=$(mktemp -d)

# läuft im Container: Kommandozeile, dann das Fenster für ein paar Sekunden
START='
  mindfrei-cli commands > /dev/null
  Xvfb :7 -screen 0 1280x800x24 > /dev/null 2>&1 &
  sleep 2
  export DISPLAY=:7 LIBGL_ALWAYS_SOFTWARE=1
  code=0; timeout 10 mindfrei || code=$?
  test $code = 124 || { echo "mindfrei endete mit $code"; exit 1; }
'
DEB="apt-get update -q && apt-get install -yq xvfb libgl1-mesa-dri /pakete/mindfrei-linux-x86_64.deb && $START"
declare -A how=(
  [ubuntu:22.04]=$DEB
  [ubuntu:latest]=$DEB
  [debian:12]=$DEB
  [fedora:latest]="dnf install -y xorg-x11-server-Xvfb mesa-dri-drivers /pakete/mindfrei-linux-x86_64.rpm && $START"
  [opensuse/leap:latest]="zypper -n install --allow-unsigned-rpm xorg-x11-server-Xvfb Mesa-dri /pakete/mindfrei-linux-x86_64.rpm && $START"
)
for image in "${!how[@]}"; do
  (
    log=$LOGS/${image//[\/:]/-}
    if docker run --rm -e DEBIAN_FRONTEND=noninteractive -v "$DIR:/pakete:ro" "$image" bash -ec "${how[$image]}" > "$log" 2>&1; then
      echo "ok  $image"
    else
      echo "$image" >> "$LOGS/fehler"
      echo "FEHLER  $image"
      tail -n 40 "$log" | sed "s|^|$image: |"
    fi
  ) &
done
wait

# AppImage auf diesem Rechner, ohne FUSE
chmod +x "$DIR/mindfrei-linux-x86_64.AppImage"
if "$DIR/mindfrei-linux-x86_64.AppImage" --appimage-extract-and-run cli commands > /dev/null; then
  echo "ok  AppImage"
else
  echo AppImage >> "$LOGS/fehler"
fi
test ! -e "$LOGS/fehler"
