#!/usr/bin/env bash
# Probiert das Menü beim Rechtsklick auf das Symbol im echten Dock aus: zuletzt geöffnete Mindmaps samt
# „Weitere …“, neue Mindmap, Öffnen und die offenen Fenster. Braucht das Recht auf Bedienungshilfen, das die Rechner von GitHub haben.
#   packaging/macos/try-dock.sh Mindfrei.app [Bild.png]
set -euo pipefail
APP=$1
HOME=$(mktemp -d)
export HOME
"$APP/Contents/MacOS/mindfrei-cli" new "$HOME/Eins.mm" Eins > /dev/null
"$APP/Contents/MacOS/Mindfrei" "$HOME/Eins.mm" &
pid=$!
trap 'kill $pid 2> /dev/null || true' EXIT
sleep 15
osascript -l JavaScript - "$pid" "${2:-}" << 'JXA'
function run([pid, image]) {
  const system = Application('System Events')
  const windows = () => system.processes.whose({ unixId: Number(pid) })[0].windows.length
  const check = (ok, what) => {
    if (!ok) throw new Error(what)
    console.log('ok  ' + what)
  }
  // Trennlinien haben keinen Namen
  const names = (menu) => menu.menuItems.name().filter((n) => n)

  const icons = system.processes.byName('Dock').lists[0].uiElements
  console.log('Symbole: ' + icons.name().filter((n) => n).join(' | '))
  const icon = icons.byName('Mindfrei')
  const open = () => {
    icon.actions.byName('AXShowMenu').perform()
    delay(2)
    const top = names(icon.menus[0])
    console.log('Menü: ' + top.join(' | '))
    return top
  }
  const before = windows()
  const top = open()
  const menu = icon.menus[0]
  const recent = names(menu.menuItems.byName('Recent mind maps').menus[0])
  console.log('Zuletzt geöffnet: ' + recent.join(' | '))
  check(top.includes('Eins.mm'), 'das offene Fenster steht im Menü')
  check(top.includes('New mind map') && top.includes('Open …'), 'neue Mindmap und Öffnen stehen im Menü')
  check(recent.includes('Eins.mm') && recent.includes('More …'), 'die zuletzt geöffnete Mindmap steht im Menü')
  menu.menuItems.byName('New mind map').click()
  delay(4)
  const after = windows()
  check(after === before + 1, 'neue Mindmap in eigenem Fenster (vorher ' + before + ', nachher ' + after + ')')
  const both = open()
  if (image) {
    const app = Application.currentApplication()
    app.includeStandardAdditions = true
    app.doShellScript('screencapture -x "' + image + '"')
  }
  check(both.indexOf('Recent mind maps') === top.indexOf('Recent mind maps') + 1, 'auch das neue Fenster steht im Menü')
}
JXA
