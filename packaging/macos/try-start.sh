#!/usr/bin/env bash
# Startet die App auf einem Mac ohne eigene Grafikkarte (die Rechner von GitHub sind virtuelle
# Maschinen) und sieht nach, ob das Fenster offen bleibt und womit OpenGL gezeichnet wird.
#   packaging/macos/try-start.sh Mindfrei.app
set -euo pipefail
APP=$1
HOME=$(mktemp -d) "$APP/Contents/MacOS/Mindfrei" &
pid=$!
sleep 15
if ! kill -0 $pid 2> /dev/null; then
  code=0; wait $pid || code=$?
  echo "Mindfrei endete mit $code"
  exit 1
fi
echo "ok  Mindfrei läuft"
vmmap $pid 2> /dev/null | grep -oE '[A-Za-z]*(GLRenderer|GLDriver|GLEngine|MetalOpenGL)[A-Za-z]*' | sort -u || true
kill $pid
