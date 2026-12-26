#!/usr/bin/env bash
# Probiert das Menü beim Rechtsklick auf das Symbol im echten Dock aus: zuletzt geöffnete Mindmaps samt
# „Weitere …“, neue Mindmap, Öffnen. Braucht das Recht auf Bedienungshilfen, das die Rechner von GitHub haben.
#   packaging/macos/try-dock.sh Mindfrei.app
set -euo pipefail
APP=$1
HOME=$(mktemp -d)
export HOME
"$APP/Contents/MacOS/mindfrei-cli" new "$HOME/Eins.mm" Eins > /dev/null
"$APP/Contents/MacOS/Mindfrei" "$HOME/Eins.mm" &
pid=$!
trap 'kill $pid 2> /dev/null || true' EXIT
sleep 15
osascript - "$pid" << 'OSA'
on icon()
  tell application "System Events" to tell process "Dock"
    return first UI element of list 1 whose name is "Mindfrei"
  end tell
end icon

on entries(theMenu)
  tell application "System Events"
    set out to {}
    repeat with n in (get name of every menu item of theMenu)
      if contents of n is missing value then
        set end of out to "-"
      else
        set end of out to contents of n
      end if
    end repeat
  end tell
  return out
end entries

on joined(theList)
  set AppleScript's text item delimiters to " | "
  return theList as text
end joined

on run argv
  set pid to (item 1 of argv) as integer
  set theIcon to icon()
  tell application "System Events"
    set before to count windows of (first process whose unix id is pid)
    perform action "AXShowMenu" of theIcon
    delay 2
    set top to menu 1 of theIcon
    set names to my entries(top)
    log "Dock: " & my joined(names)
    if names does not contain "Recent mind maps" or names does not contain "New mind map" or names does not contain "Open …" then error "Im Dock fehlen Einträge"
    set recent to my entries(menu 1 of menu item "Recent mind maps" of top)
    log "Zuletzt geöffnet: " & my joined(recent)
    if recent does not contain "Eins.mm" or recent does not contain "More …" then error "Die Liste ist unvollständig"
    click menu item "New mind map" of top
    delay 4
    set after to count windows of (first process whose unix id is pid)
    if after is not before + 1 then error "Neue Mindmap: " & before & " Fenster vorher, " & after & " nachher"
    log "Neue Mindmap: ein Fenster mehr"
  end tell
end run
OSA
