#!/usr/bin/env bash
# Druckt mit Mindfrei an einen Drucker, den es nicht gibt: Statt Papier kommt eine PostScript-Datei
# heraus, in der zwei Seiten stehen müssen. Für macOS und Linux mit laufendem CUPS.
set -euo pipefail

NAME=Mindfrei-Probe
PORT=9123
OUT=$(mktemp)
as_root() { if [ "$(id -u)" = 0 ]; then "$@"; else sudo "$@"; fi; }
as_root lpadmin -p $NAME -E -v socket://127.0.0.1:$PORT -m drv:///sample.drv/generic.ppd
trap 'as_root lpadmin -x $NAME; rm -f "$OUT"; kill $(jobs -p) 2>/dev/null || true' EXIT

# spielt den Drucker: nimmt eine Verbindung an und schreibt mit
python3 -I - $PORT "$OUT" <<'PY' &
import socket, sys
s = socket.create_server(("127.0.0.1", int(sys.argv[1])))
s.settimeout(120)
c, _ = s.accept()
c.settimeout(60)
with open(sys.argv[2], "wb") as f:
    while data := c.recv(65536):
        f.write(data)
PY
printer=$!
sleep 1

MINDFREI_TEST_PRINTER=$NAME cargo test ${CARGO_PROFILE---release} -p mindfrei-ui-egui --lib real_printer -- --ignored --nocapture
wait $printer
pages=$(grep -ac '^%%Page:' "$OUT")
echo "$pages Seiten, $(wc -c < "$OUT") Bytes"
test "$pages" = 2
