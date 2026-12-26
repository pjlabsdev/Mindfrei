#!/usr/bin/env bash
# Probiert das Menü beim Rechtsklick auf das Symbol im echten Dock aus: zuletzt geöffnete Mindmaps samt
# „Weitere …“, neue Mindmap, Öffnen. Braucht das Recht auf Bedienungshilfen, das die Rechner von GitHub haben.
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
osascript - "$pid" "${2:-}" << 'OSA'
on entryNames(aMenu)
  set found to {}
  tell application "System Events" to set allNames to name of every menu item of aMenu
  repeat with aName in allNames
    if contents of aName is missing value then
      set end of found to "-"
    else
      set end of found to contents of aName
    end if
  end repeat
  return found
end entryNames

on asLine(aList)
  set AppleScript's text item delimiters to " | "
  return aList as text
end asLine

on run argv
  set appPid to (item 1 of argv) as integer
  set picture to item 2 of argv
  tell application "System Events"
    set windowsBefore to count windows of (first process whose unix id is appPid)
    tell process "Dock" to set dockIcon to first UI element of list 1 whose name is "Mindfrei"
    perform action "AXShowMenu" of dockIcon
    delay 2
    set dockMenu to menu 1 of dockIcon
    set recentItem to menu item "Recent mind maps" of dockMenu
    set recentMenu to menu 1 of recentItem
  end tell
  set dockNames to entryNames(dockMenu)
  log "Dock: " & asLine(dockNames)
  set recentNames to entryNames(recentMenu)
  log "Zuletzt geöffnet: " & asLine(recentNames)
  if picture is not "" then do shell script "screencapture -x " & quoted form of picture
  if dockNames does not contain "New mind map" or dockNames does not contain "Open …" then error "Im Dock fehlen Einträge"
  if recentNames does not contain "Eins.mm" or recentNames does not contain "More …" then error "Die Liste ist unvollständig"
  tell application "System Events"
    click menu item "New mind map" of dockMenu
    delay 4
    set windowsAfter to count windows of (first process whose unix id is appPid)
  end tell
  if windowsAfter is not windowsBefore + 1 then error "Neue Mindmap: vorher " & windowsBefore & ", nachher " & windowsAfter & " Fenster"
  log "Neue Mindmap: ein Fenster mehr"
end run
OSA
