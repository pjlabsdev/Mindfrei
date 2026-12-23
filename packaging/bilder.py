"""Bildschirmfotos der App auf einem echten System (macOS oder Windows), für die Prüfung der Oberfläche.

Startet das Programm mit frischen Einstellungen, klickt ein paar Stellen an und speichert je ein Bild.
Aufruf: python bilder.py <Programm> <Ausgabeordner>
Unter macOS wird pyobjc-framework-Quartz gebraucht, unter Windows nichts weiter.
"""
import os
import pathlib
import plistlib
import shutil
import subprocess
import sys
import time

MAC = sys.platform == "darwin"
PROGRAMM, ZIEL = sys.argv[1], pathlib.Path(sys.argv[2])
BREITE, HOEHE = 1360, 800

if MAC:
    import AppKit
    import Quartz

    EINSTELLUNGEN = pathlib.Path.home() / "Library/Application Support/mindfrei/app.ron"

    def klick(x, y):
        for art in (Quartz.kCGEventMouseMoved, Quartz.kCGEventLeftMouseDown, Quartz.kCGEventLeftMouseUp):
            ereignis = Quartz.CGEventCreateMouseEvent(None, art, (x, y), Quartz.kCGMouseButtonLeft)
            Quartz.CGEventPost(Quartz.kCGHIDEventTap, ereignis)
            time.sleep(0.15)

    def bild(datei):
        subprocess.run(["screencapture", "-x", str(datei)], check=True)

    def fenster(pid):
        for w in Quartz.CGWindowListCopyWindowInfo(Quartz.kCGWindowListOptionOnScreenOnly, Quartz.kCGNullWindowID):
            if w["kCGWindowOwnerPID"] == pid and w["kCGWindowBounds"]["Height"] > 200:
                b = w["kCGWindowBounds"]
                return b["X"], b["Y"], b["Width"], b["Height"]
        return None

    def system(dunkel):
        pass  # das Icon wird unten für sich geprüft

    def app_paket():
        """Ein App-Paket wie im Release, damit macOS das Icon aus der .icns nimmt."""
        paket = pathlib.Path("/tmp/icon-probe/Mindfrei.app")
        for ordner in ("MacOS", "Resources"):
            (paket / "Contents" / ordner).mkdir(parents=True, exist_ok=True)
        shutil.copy(PROGRAMM, paket / "Contents/MacOS/Mindfrei")
        shutil.copy("assets/app-icon/mindfrei.icns", paket / "Contents/Resources/mindfrei.icns")
        angaben = {"CFBundleIdentifier": "dev.pjlabs.mindfrei.probe", "CFBundleIconFile": "mindfrei",
                   "CFBundleExecutable": "Mindfrei", "CFBundlePackageType": "APPL"}
        (paket / "Contents/Info.plist").write_bytes(plistlib.dumps(angaben))
        return paket

    def finder_bild(datei):
        """Das Icon im Finder: macOS 26 rahmt Icons grau ein, deren Form ihm nicht passt."""
        subprocess.run(["open", str(app_paket().parent)], check=True)
        time.sleep(15)
        bild(datei)

    def app_icon(datei):
        """Das Icon groß neben zwei Icons von Apple, gezeichnet von macOS selbst."""
        apps = [str(app_paket()), "/System/Applications/Calendar.app", "/System/Applications/Notes.app"]
        flaeche = AppKit.NSImage.alloc().initWithSize_((256 * len(apps), 256))
        flaeche.lockFocus()
        for i, app in enumerate(apps):
            symbol = AppKit.NSWorkspace.sharedWorkspace().iconForFile_(app)
            symbol.drawInRect_(((256 * i, 0), (256, 256)))
        flaeche.unlockFocus()
        rep = AppKit.NSBitmapImageRep.imageRepWithData_(flaeche.TIFFRepresentation())
        rep.representationUsingType_properties_(AppKit.NSBitmapImageFileTypePNG, None).writeToFile_atomically_(str(datei), True)

else:
    import ctypes
    from ctypes import wintypes

    EINSTELLUNGEN = pathlib.Path(os.environ["APPDATA"]) / "mindfrei/data/app.ron"
    user32 = ctypes.windll.user32
    user32.SetProcessDPIAware()

    def klick(x, y):
        user32.SetCursorPos(int(x), int(y))
        time.sleep(0.2)
        for taste in (2, 4):
            user32.mouse_event(taste, 0, 0, 0, 0)
            time.sleep(0.1)

    def bild(datei):
        befehl = (
            "Add-Type -AssemblyName System.Windows.Forms,System.Drawing;"
            "$b=[System.Windows.Forms.Screen]::PrimaryScreen.Bounds;"
            "$i=New-Object System.Drawing.Bitmap $b.Width,$b.Height;"
            "[System.Drawing.Graphics]::FromImage($i).CopyFromScreen(0,0,0,0,$i.Size);"
            f"$i.Save('{datei}')"
        )
        subprocess.run(["powershell", "-NoProfile", "-Command", befehl], check=True)

    def fenster(pid):
        gefunden = []

        @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
        def pruefen(h, _):
            besitzer, r = wintypes.DWORD(), wintypes.RECT()
            user32.GetWindowThreadProcessId(h, ctypes.byref(besitzer))
            user32.GetWindowRect(h, ctypes.byref(r))
            if besitzer.value == pid and user32.IsWindowVisible(h) and r.bottom - r.top > 200:
                gefunden.append((r.left, r.top, r.right - r.left, r.bottom - r.top))
            return True

        user32.EnumWindows(pruefen, 0)
        return gefunden[0] if gefunden else None

    def system(dunkel):
        """Windows hell oder dunkel schalten, das Programm-Icon folgt dem System."""
        import winreg

        ort = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"
        with winreg.CreateKey(winreg.HKEY_CURRENT_USER, ort) as k:
            for name in ("AppsUseLightTheme", "SystemUsesLightTheme"):
                winreg.SetValueEx(k, name, 0, winreg.REG_DWORD, 0 if dunkel else 1)


# Name, Klicks relativ zum Fenster; negative Werte zählen vom rechten bzw. unteren Rand
ABLAUF = [
    ("1-start", []),
    ("2-formatvorlagen", [(955, 120)]),
    ("3-einfuegen", [(-700, -300), (166, 58)]),
    ("4-gantt", [(-308, -13)]),
    ("5-kanban", [(-240, -13)]),
    ("6-datei", [(36, 58)]),
    ("7-drucken", [(75, 376)]),
    ("8-einstellungen", [(75, -69)]),
    ("9-zoom", [(75, 69), (-22, -13)]),
]


def einstellungen(dunkel):
    modus = "Dark" if dunkel else "Light"
    app = f'(theme:0,layout:None,recent:[],last_file:None,ui_mode:{modus},auto_update:false,ui_language:Some(\\"de\\"))'
    lage = "inner_position_pixels:Some((x:20.0,y:60.0)),outer_position_pixels:Some((x:20.0,y:60.0))"
    window = f"({lage},fullscreen:false,maximized:false,inner_size_points:Some((x:{BREITE}.0,y:{HOEHE}.0)))"
    EINSTELLUNGEN.parent.mkdir(parents=True, exist_ok=True)
    EINSTELLUNGEN.write_text(f'{{"app":"{app}","window":"{window}"}}', encoding="utf-8")


ZIEL.mkdir(parents=True, exist_ok=True)
if sys.argv[3:] == ["icon"]:
    app_icon((ZIEL / "0-app-icon.png").resolve())
    sys.exit()
if MAC:
    finder_bild((ZIEL / "0-finder.png").resolve())
    try:  # eigener Prozess: Auf macOS 26 ohne Anmeldung kann das Zeichnen hängen bleiben
        subprocess.run([sys.executable, __file__, PROGRAMM, str(ZIEL), "icon"], timeout=120, check=True)
    except subprocess.SubprocessError as fehler:
        print("App-Icon nicht gezeichnet:", fehler, flush=True)
for dunkel in (False, True):
    system(dunkel)
    einstellungen(dunkel)
    lauf = subprocess.Popen([PROGRAMM])
    time.sleep(12)
    print("Fenster:", fenster(lauf.pid), "läuft:", lauf.poll() is None, flush=True)
    for name, klicks in ABLAUF:
        ort = fenster(lauf.pid)
        if ort:
            x0, y0, b, h = ort
            for x, y in klicks:
                klick(x0 + (x if x >= 0 else b + x), y0 + (y if y >= 0 else h + y))
                time.sleep(1)
        bild((ZIEL / f"{name}-{'dunkel' if dunkel else 'hell'}.png").resolve())
    lauf.kill()
    lauf.wait()
