"""Echte Tastendrücke und Mausklicks auf einem echten System (macOS, Windows oder Linux): Verhält sich die App wie Word?

Die Tests im Repo geben der Oberfläche fertige Ereignisse. Hier geht jede Taste durch das System, also
auch durch Tastaturbelegung, Menüleiste und Zwischenablage. Geprüft wird an der gespeicherten Datei.
Aufruf: python tasten.py <Programm> <Ausgabeordner> [Teil …]
Überall wird Pillow gebraucht, unter macOS pyobjc-framework-Quartz, unter Linux xdotool und ein X-Server.
"""
import os
import pathlib
import subprocess
import sys
import tempfile
import time
import xml.etree.ElementTree as ET

# Sekunden zwischen den Teilen eines Tastendrucks und danach; `schnell` setzt beides auf fast nichts
TAKT = [0.03, 0.35]
MAUS = [0, 0]
MAC, WINDOWS = sys.platform == "darwin", sys.platform == "win32"
PROGRAMM, ZIEL = pathlib.Path(sys.argv[1]).resolve(), pathlib.Path(sys.argv[2])

if MAC:
    import Quartz

    # Tastencodes der amerikanischen Belegung
    CODES = {"a": 0, "s": 1, "d": 2, "h": 4, "z": 6, "x": 7, "c": 8, "v": 9, "b": 11, "q": 12, "r": 15, "y": 16, "t": 17, "w": 13, "e": 14, "u": 32,
             "0": 29, "i": 34, "n": 45, "k": 40, "enter": 36, "tab": 48, "space": 49, "backspace": 51, "esc": 53, "delete": 117,
             "home": 115, "end": 119, "pageup": 116, "pagedown": 121, "left": 123, "right": 124, "down": 125, "up": 126,
             "f2": 120, "f4": 118, "f6": 97}
    ZUSATZ = {"cmd": (55, Quartz.kCGEventFlagMaskCommand), "shift": (56, Quartz.kCGEventFlagMaskShift),
              "alt": (58, Quartz.kCGEventFlagMaskAlternate), "ctrl": (59, Quartz.kCGEventFlagMaskControl)}

    def senden(code, unten, flaggen):
        e = Quartz.CGEventCreateKeyboardEvent(None, code, unten)
        Quartz.CGEventSetFlags(e, flaggen)
        Quartz.CGEventPost(Quartz.kCGHIDEventTap, e)
        time.sleep(TAKT[0])

    def taste(folge):
        *mit, k = folge.split("+")
        flaggen = 0
        for m in mit:
            flaggen |= ZUSATZ[m][1]
            senden(ZUSATZ[m][0], True, flaggen)
        senden(CODES[k], True, flaggen)
        senden(CODES[k], False, flaggen)
        for m in reversed(mit):
            flaggen &= ~ZUSATZ[m][1]
            senden(ZUSATZ[m][0], False, flaggen)
        time.sleep(TAKT[1])

    def schreiben(text):
        for z in text:
            for unten in (True, False):
                e = Quartz.CGEventCreateKeyboardEvent(None, 0, unten)
                Quartz.CGEventSetFlags(e, 0)
                Quartz.CGEventKeyboardSetUnicodeString(e, 1, z)
                Quartz.CGEventPost(Quartz.kCGHIDEventTap, e)
                time.sleep(TAKT[0])
        time.sleep(0.3)

    def zeiger(x, y):
        MAUS[:] = [x, y]
        Quartz.CGEventPost(Quartz.kCGHIDEventTap, Quartz.CGEventCreateMouseEvent(None, Quartz.kCGEventMouseMoved, (x, y), 0))

    def knopf(unten, mit=None):
        art = Quartz.kCGEventLeftMouseDown if unten else Quartz.kCGEventLeftMouseUp
        e = Quartz.CGEventCreateMouseEvent(None, art, tuple(MAUS), 0)
        Quartz.CGEventSetFlags(e, ZUSATZ[mit][1] if mit else 0)
        Quartz.CGEventPost(Quartz.kCGHIDEventTap, e)

    def halten(k, unten):
        senden(ZUSATZ[k][0], unten, ZUSATZ[k][1] if unten else 0)

    def nach_vorn(pid):
        import AppKit

        AppKit.NSRunningApplication.runningApplicationWithProcessIdentifier_(pid).activateWithOptions_(2)

    def ablage(text):
        subprocess.run(["pbcopy"], input=text.encode(), check=True)

    def bild(datei):
        subprocess.run(["screencapture", "-x", str(datei)], check=False)

elif WINDOWS:
    import ctypes
    from ctypes import wintypes

    user32 = ctypes.windll.user32
    user32.SetProcessDPIAware()
    CODES = {"enter": 0x0D, "tab": 0x09, "space": 0x20, "backspace": 0x08, "esc": 0x1B, "delete": 0x2E, "insert": 0x2D,
             "home": 0x24, "end": 0x23, "pageup": 0x21, "pagedown": 0x22, "left": 0x25, "up": 0x26, "right": 0x27, "down": 0x28,
             "f2": 0x71, "f4": 0x73, "f6": 0x75, "cmd": 0x11, "ctrl": 0x11, "shift": 0x10, "alt": 0x12}
    ERWEITERT = {"delete", "insert", "home", "end", "pageup", "pagedown", "left", "up", "right", "down"}

    def senden(k, unten):
        code = CODES.get(k) or ord(k.upper())
        flaggen = (1 if k in ERWEITERT else 0) | (0 if unten else 2)
        user32.keybd_event(code, user32.MapVirtualKeyW(code, 0), flaggen, 0)
        time.sleep(TAKT[0])

    def taste(folge):
        tasten = folge.split("+")
        for k in tasten:
            senden(k, True)
        for k in reversed(tasten):
            senden(k, False)
        time.sleep(TAKT[1])

    def schreiben(text):
        for z in text:
            if z.isupper():
                senden("shift", True)
            senden("space" if z == " " else z, True)
            senden("space" if z == " " else z, False)
            if z.isupper():
                senden("shift", False)
        time.sleep(0.3)

    def zeiger(x, y):
        user32.SetCursorPos(int(x), int(y))

    def knopf(unten, mit=None):
        user32.mouse_event(2 if unten else 4, 0, 0, 0, 0)

    def halten(k, unten):
        senden(k, unten)

    def nach_vorn(pid):
        @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
        def pruefen(h, _):
            besitzer = wintypes.DWORD()
            user32.GetWindowThreadProcessId(h, ctypes.byref(besitzer))
            r = wintypes.RECT()
            user32.GetWindowRect(h, ctypes.byref(r))
            # zum Programm gehören auch winzige Hilfsfenster
            if besitzer.value != pid or not user32.IsWindowVisible(h) or r.right - r.left < 400:
                return True
            # ein Klick auf die Titelleiste, denn von sich aus darf kein Programm ein Fenster nach vorn holen
            user32.SetCursorPos(r.left + (r.right - r.left) * 35 // 100, r.top + 22)
            for art in (2, 4):
                user32.mouse_event(art, 0, 0, 0, 0)
                time.sleep(0.05)
            return False

        user32.EnumWindows(pruefen, 0)
        time.sleep(0.5)
        titel = ctypes.create_unicode_buffer(200)
        user32.GetWindowTextW(user32.GetForegroundWindow(), titel, 200)
        print("vorn:", titel.value, flush=True)

    def ablage(text):
        subprocess.run(["powershell", "-NoProfile", "-Command", f"Set-Clipboard -Value '{text}'"], check=True)

    def bild(datei):
        befehl = (
            "Add-Type -AssemblyName System.Windows.Forms,System.Drawing;"
            "$b=[System.Windows.Forms.Screen]::PrimaryScreen.Bounds;"
            "$i=New-Object System.Drawing.Bitmap $b.Width,$b.Height;"
            "[System.Drawing.Graphics]::FromImage($i).CopyFromScreen(0,0,0,0,$i.Size);"
            f"$i.Save('{datei}')"
        )
        subprocess.run(["powershell", "-NoProfile", "-Command", befehl], check=False)

else:
    # F-Tasten als Tastencode: mit den Belegungen ab xkeyboard-config 2.42 schickt xdotool sonst Alt+F2
    NAMEN = {"cmd": "ctrl", "esc": "Escape", "enter": "Return", "tab": "Tab", "space": "space", "backspace": "BackSpace",
             "delete": "Delete", "insert": "Insert", "home": "Home", "end": "End", "pageup": "Prior", "pagedown": "Next",
             "left": "Left", "right": "Right", "up": "Up", "down": "Down", "f2": "68", "f4": "70", "f6": "72"}

    def taste(folge):
        subprocess.run(["xdotool", "key", "--delay", str(int(TAKT[0] * 1000)), "+".join(NAMEN.get(k, k) for k in folge.split("+"))], check=True)
        time.sleep(TAKT[1])

    def schreiben(text):
        subprocess.run(["xdotool", "type", "--delay", "40", text], check=True)
        time.sleep(0.3)

    def zeiger(x, y):
        subprocess.run(["xdotool", "mousemove", str(int(x)), str(int(y))], check=True)

    def knopf(unten, mit=None):
        subprocess.run(["xdotool", "mousedown" if unten else "mouseup", "1"], check=True)

    def halten(k, unten):
        subprocess.run(["xdotool", "keydown" if unten else "keyup", NAMEN.get(k, k)], check=True)

    def nach_vorn(pid):
        subprocess.run(["xdotool", "search", "--sync", "--onlyvisible", "--pid", str(pid), "windowactivate"], check=False)

    def ablage(text):
        subprocess.run(["xclip", "-selection", "clipboard"], input=text.encode(), check=True, stdout=subprocess.DEVNULL)

    def bild(datei):
        subprocess.run(["import", "-window", "root", str(datei)], check=False)


VORLAGE = """<map version="1.0.1"><node TEXT="Mitte"><node TEXT="eins" POSITION="right"/><node TEXT="alpha beta gamma" POSITION="right"/></node></map>"""


def schnell(*folgen):
    """Tasten ohne Pause, wie auf einem ausgelasteten Rechner: Mehrere kommen in einem Bild an."""
    alt = TAKT[:]
    TAKT[:] = [0.001, 0]
    for f in folgen:
        taste(f)
    TAKT[:] = alt
    time.sleep(1.5)


def klick(ort, mal=1, mit=None):
    zeiger(*ort)
    time.sleep(0.3)
    if mit:
        halten(mit, True)
    for _ in range(mal):
        for unten in (True, False):
            knopf(unten, mit)
            time.sleep(0.05)
    if mit:
        halten(mit, False)
    time.sleep(0.5)


def felder():
    """Mitte der Punkte „eins“ (rot) und „alpha beta gamma“ (blau) auf dem Bildschirm, gesucht nach der Farbe."""
    from PIL import Image

    datei = ZIEL / "suche.png"
    zeiger(5, 5)
    time.sleep(0.5)
    bild(datei.resolve())
    b = Image.open(datei).convert("RGB")
    datei.unlink()
    px = b.load()

    def flaeche(farbe, x0, y0, x1, y1):
        treffer = []
        for y in range(y0, y1, 2):
            lauf = 0
            for x in range(x0, x1, 2):
                if sum(abs(p - q) for p, q in zip(px[x, y], farbe)) < 30:
                    lauf += 2
                    continue
                if lauf >= 50:
                    treffer.append((x - lauf, x, y))
                lauf = 0
        # die Zeilen über und unter der Schrift sind ganz gefüllt
        return min(t[0] for t in treffer), max(t[1] for t in treffer), min(t[2] for t in treffer), max(t[2] for t in treffer)

    links, rechts, oben, unten = flaeche((200, 70, 61), 0, 0, b.width, b.height)
    eins = ((links + rechts) / 2, (oben + unten) / 2)
    # der andere liegt gleich darunter; nur dort suchen, denn Blau hat auch der Schreibtisch von Windows
    links, rechts, oben, unten = flaeche((47, 109, 181), int(links) - 20, int(unten) + 10, int(links) + 300, int(unten) + 120)
    return [eins, ((links + rechts) / 2, (oben + unten) / 2)]


class App:
    """Ein Lauf mit einer frischen Datei; ausgewählt ist zuerst der letzte Punkt."""

    def __init__(self, name):
        self.name = name
        self.datei = pathlib.Path(tempfile.mkdtemp()) / "probe.mm"
        self.datei.write_text(VORLAGE, encoding="utf-8")
        self.lauf = subprocess.Popen([str(PROGRAMM), str(self.datei)])
        time.sleep(8)
        nach_vorn(self.lauf.pid)
        time.sleep(1)
        taste("cmd+end")
        # beim ersten ⌘-Kürzel sucht macOS die Dienste zusammen, auf den Testrechnern drei Sekunden lang
        time.sleep(4 if MAC else 0)

    def punkte(self):
        """Speichern und die Punkte lesen: Text, fett, Ebene."""
        vorher, start = self.datei.stat().st_mtime_ns, time.time()
        taste("cmd+s")
        time.sleep(1)
        # ein ausgelasteter Rechner braucht länger; der alte Stand der Datei sagt nichts über die Tasten
        while self.datei.stat().st_mtime_ns == vorher and time.time() - start < 8:
            time.sleep(0.1)
        if time.time() - start > 2.5:
            print(f"       (gespeichert nach {time.time() - start:.1f} s)", flush=True)
            time.sleep(0.3)
        out = []

        def weiter(n, ebene):
            fett = any(f.get("BOLD") == "true" for f in n.findall("font"))
            out.append(((n.get("TEXT") or "").replace("\xa0", "_"), fett, ebene))
            for k in n.findall("node"):
                weiter(k, ebene + 1)

        weiter(ET.parse(self.datei).getroot().find("node"), 0)
        return out

    def texte(self):
        return [p[0] for p in self.punkte()][1:]

    def ende(self):
        bild((ZIEL / f"tasten-{self.name}.png").resolve())
        if self.lauf.poll() is None:
            self.lauf.kill()
        self.lauf.wait()


FEHLER = []


def pruefen(was, ist, soll):
    gut = ist == soll
    print("OK    " if gut else "ANDERS", was, "" if gut else f"\n         ist  {ist}\n         soll {soll}", flush=True)
    if not gut:
        FEHLER.append(was)


def schreib_tasten():
    a = App("schreiben")
    schreiben("Neu")
    taste("esc")
    pruefen("Lostippen ersetzt, Esc behält den Text", a.texte(), ["eins", "Neu"])
    taste("cmd+z")
    pruefen("Rückgängig", a.texte(), ["eins", "alpha beta gamma"])
    taste("cmd+y")
    pruefen("Wiederholen", a.texte(), ["eins", "Neu"])
    taste("cmd+z")
    taste("f2")
    taste("cmd+up")
    schreiben("x")
    taste("alt+right" if MAC else "cmd+right")
    schreiben("y")
    taste("esc")
    # auf dem Mac halten Sprünge hinter dem Wort, sonst vor dem nächsten
    pruefen("Sprung Wort für Wort", a.texte(), ["eins", "xalphay beta gamma" if MAC else "xalpha ybeta gamma"])
    taste("cmd+z")
    taste("f2")
    taste("alt+backspace" if MAC else "cmd+backspace")
    taste("cmd+up")
    if not MAC:
        taste("cmd+delete")
    taste("esc")
    pruefen("Wort löschen, rückwärts und vorwärts", a.texte(), ["eins", "alpha beta" if MAC else "beta"])
    taste("cmd+z")
    taste("f2")
    taste("alt+r" if MAC else "cmd+alt+r")
    if not MAC:
        taste("cmd+shift+space")
        schreiben("z")
    taste("esc")
    pruefen("Sonderzeichen", a.texte(), ["eins", "alpha beta gamma®" + ("" if MAC else "_z")])
    a.ende()


def ablage_tasten():
    a = App("ablage")
    ablage("draussen")
    taste("f2")
    taste("cmd+a")
    taste("cmd+v")
    taste("esc")
    pruefen("Einfügen beim Schreiben", a.texte(), ["eins", "draussen"])
    taste("cmd+c")
    taste("cmd+home")
    taste("cmd+v")
    pruefen("Punkt kopieren und einfügen", a.texte(), ["eins", "draussen", "draussen"])
    taste("cmd+z")
    taste("cmd+end")
    taste("cmd+x")
    pruefen("Ausschneiden", a.texte(), ["eins"])
    ablage("nur text")
    taste("cmd+home")
    taste("cmd+alt+shift+v" if MAC else "cmd+shift+v")
    pruefen("Nur Text einfügen", a.texte(), ["eins", "nur text"])
    if not MAC:
        taste("cmd+end")
        taste("cmd+insert")
        taste("cmd+home")
        taste("shift+insert")
        pruefen("Strg+Einfg und Umschalt+Einfg", a.texte(), ["eins", "nur text", "nur text"])
        taste("cmd+end")
        taste("shift+delete")
        pruefen("Umschalt+Entf schneidet aus", a.texte(), ["eins", "nur text"])
    a.ende()


def sprach_tasten():
    """Umlaute, Zeichen mit AltGr und Akzente, wie sie auf deutschen Tastaturen liegen."""
    a = App("sprache")
    if WINDOWS:
        deutsch = user32.LoadKeyboardLayoutW("00000407", 1)
        user32.PostMessageW(user32.GetForegroundWindow(), 0x50, 0, deutsch)
        time.sleep(1)

        def druck(ort, altgr=False):
            code = user32.MapVirtualKeyExW(ort, 3, deutsch)
            folge = [(0xA5, 0x38, 1)] * altgr + [(code, ort, 0)]
            for c, o, f in folge:
                user32.keybd_event(c, o, f, 0)
                time.sleep(0.04)
            for c, o, f in reversed(folge):
                user32.keybd_event(c, o, f | 2, 0)
                time.sleep(0.04)
            time.sleep(0.2)

        # ü, AltGr+Q, AltGr+E, Akzent und e: gleich lostippen, ohne vorher F2
        for ort, altgr in ((0x1A, False), (0x10, True), (0x12, True), (0x0D, False), (0x12, False)):
            druck(ort, altgr)
        soll = "ü@€é"
    elif MAC:
        # Wahltaste+U ist der tote Umlaut, Wahltaste+E der tote Akzent
        schreiben("a")
        for t in ("alt+u", "u", "alt+e", "e"):
            taste(t)
        soll = "aüé"
    else:
        # Zeichen, die der Belegung fehlen, legt xdotool nur für einen Augenblick an: daher deutsch
        subprocess.run(["setxkbmap", "de"], check=True)
        schreiben("ü@€")
        taste("dead_acute")
        taste("e")
        soll = "ü@€é"
    taste("esc")
    pruefen("Umlaute, AltGr und Akzente", a.texte(), ["eins", soll])
    a.ende()


def format_tasten():
    a = App("format")
    taste("cmd+i")
    taste("cmd+i")
    taste("cmd+b")
    fett = [p[1] for p in a.punkte()][1:]
    taste("cmd+shift+c" if MAC else "cmd+alt+c")
    taste("up")
    taste("cmd+shift+v" if MAC else "cmd+alt+v")
    neu = [p[1] for p in a.punkte()][1:]
    pruefen("Fett umschalten und Format übertragen", neu, [fett[1], fett[1]])
    a.ende()


def ordnung_tasten():
    a = App("ordnung")
    taste("tab")
    schreiben("kind")
    taste("enter")
    taste("enter")
    schreiben("bruder")
    taste("enter")
    pruefen("Tab legt einen Unterpunkt an, Enter einen daneben", a.punkte()[2:], [("alpha beta gamma", a.punkte()[2][1], 1), ("kind", False, 2), ("bruder", False, 2)])
    taste("shift+up")
    taste("delete")
    pruefen("Umschalt+Pfeil erweitert, Entf löscht alle", a.texte(), ["eins", "alpha beta gamma"])
    a.ende()


def schnell_tasten():
    a = App("schnell")
    schnell(*"neu", "enter", "enter", *"zwei", "tab", *"drei", "enter")
    pruefen("Schnell getippt geht nichts verloren", [(t, e) for t, _, e in a.punkte()[1:]], [("eins", 1), ("neu", 1), ("zwei", 1), ("drei", 2)])
    schnell(*["cmd+z"] * 3)
    pruefen("Dreimal Rückgängig nimmt drei Schritte zurück", a.texte(), ["eins", "alpha beta gamma"])
    schnell("cmd+end", *"kurz", "esc")
    pruefen("Schnell getippt und gleich Esc", a.texte(), ["eins", "kurz"])
    a.ende()


def maus_klicks():
    a = App("maus")
    eins, alpha = felder()
    print("eins", eins, "alpha", alpha, flush=True)
    klick(alpha, 2)
    schreiben("mitte")
    klick((alpha[0], alpha[1] + 150))
    pruefen("Doppelklick wählt das Wort, Klick daneben übernimmt", a.texte(), ["eins", "alpha mitte gamma"])
    taste("cmd+z")
    klick(alpha, 3)
    schreiben("ganz")
    taste("esc")
    pruefen("Dreifachklick wählt alles", a.texte(), ["eins", "ganz"])
    taste("cmd+z")
    klick(eins)
    schreiben("neu")
    taste("esc")
    pruefen("Klick wählt aus, Lostippen ersetzt", a.texte(), ["neu", "alpha beta gamma"])
    taste("cmd+z")
    klick(eins)
    klick(alpha, mit="cmd")
    taste("delete")
    pruefen("Klick mit Strg oder ⌘ nimmt dazu, Entf löscht beide", a.texte(), [])
    a.ende()


def frage_tasten():
    a = App("frage")
    schreiben("weg")
    taste("esc")
    taste("cmd+q" if MAC or not WINDOWS else "alt+f4")
    time.sleep(1)
    bild((ZIEL / "tasten-frage-offen.png").resolve())
    laeuft = a.lauf.poll() is None
    taste("cmd+d" if MAC else "n")
    time.sleep(3)
    pruefen("Beenden fragt, „Nicht speichern“ mit der Taste beendet", (laeuft, a.lauf.poll() is None), (True, False))
    pruefen("und die Datei bleibt, wie sie war", "alpha beta gamma" in a.datei.read_text(encoding="utf-8"), True)
    a.ende()


def system_beendet(lauf):
    """Was das Dock und das Abmelden unter macOS und das Herunterfahren unter Windows von der App verlangen."""
    if MAC:
        from AppKit import NSRunningApplication

        NSRunningApplication.runningApplicationWithProcessIdentifier_(lauf.pid).terminate()
        return
    import ctypes
    from ctypes import wintypes

    user, fenster = ctypes.windll.user32, []

    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def merken(w, _):
        pid = wintypes.DWORD()
        user.GetWindowThreadProcessId(w, ctypes.byref(pid))
        if pid.value == lauf.pid:
            fenster.append(w)
        return True

    user.EnumWindows(merken, 0)
    antworten = []
    for w in fenster:
        darf = ctypes.c_size_t(1)
        # WM_QUERYENDSESSION, höchstens fünf Sekunden warten
        user.SendMessageTimeoutW(wintypes.HWND(w), 0x11, 0, 0, 2, 5000, ctypes.byref(darf))
        antworten.append(darf.value)
    print("       Antworten der Fenster:", antworten, flush=True)
    if all(antworten):
        lauf.kill()


def system_fragen():
    if not (MAC or WINDOWS):
        return
    a = App("system")
    schreiben("weg")
    taste("esc")
    system_beendet(a.lauf)
    time.sleep(3)
    bild((ZIEL / "tasten-system-offen.png").resolve())
    laeuft = a.lauf.poll() is None
    if laeuft:
        taste("cmd+d" if MAC else "n")
        time.sleep(3)
    pruefen("Beendet das System die App, fragt sie erst nach", (laeuft, a.lauf.poll() is None), (True, False))
    a.ende()
    a = App("system-leer")
    system_beendet(a.lauf)
    time.sleep(3)
    pruefen("Ohne Änderungen endet sie sofort", a.lauf.poll() is None, False)
    a.ende()


ZIEL.mkdir(parents=True, exist_ok=True)
for teil in (schreib_tasten, ablage_tasten, sprach_tasten, format_tasten, ordnung_tasten, schnell_tasten, maus_klicks, frage_tasten, system_fragen):
    if sys.argv[3:] and teil.__name__ not in sys.argv[3:]:
        continue
    print("==", teil.__name__, flush=True)
    try:
        teil()
    except Exception as e:  # die übrigen Teile laufen trotzdem
        print("ABBRUCH", teil.__name__, repr(e), flush=True)
        FEHLER.append(teil.__name__)
print("Anders als erwartet:", FEHLER or "nichts", flush=True)
sys.exit(bool(FEHLER))
