#!/usr/bin/env bash
# Screenshots of two apps made from the runtime on a Mac runner, for the
# manual Mac check NEXT_STEPS.md lists (mac-screenshots.yml). Each step
# carries on when the runner refuses something (screen recording or
# accessibility permission), so the run shows as much as it can.
set -u
out=screenshots
mkdir -p "$out"
shot() { sleep "${2:-2}"; screencapture -x "$out/$1.png" && echo "shot $1" || echo "::warning::screencapture failed: $1"; }
escape() { osascript -e 'tell application "System Events" to key code 53' >/dev/null 2>&1 || true; }
# Where macOS put an app's front window, against the screen's free area:
# NEXT_STEPS.md asks why a 640-high window gave the page 602.
frame() {
  osascript -e "tell application \"System Events\" to tell process \"$1\" to get {position, size} of window 1" 2>/dev/null |
    sed "s/^/$1 window (x, y, width, height incl. title bar): /" || echo "::warning::no window frame for $1"
}
osascript -l JavaScript -e 'ObjC.import("AppKit"); const s = $.NSScreen.mainScreen; const f = s.frame, v = s.visibleFrame;
  `screen ${f.size.width} x ${f.size.height}, free area ${v.size.width} x ${v.size.height} from y ${f.size.height - v.origin.y - v.size.height}`' || true

sw_vers
system_profiler SPDisplaysDataType | grep -E "Resolution|Display Type|Main Display" || true

osascript -e 'tell application "Finder" to close every window' >/dev/null 2>&1 || true
shot 00-desktop 1

open ~/Applications/Tasks.app
shot 01-tasks 8
frame Tasks
# Tasks has the menu bar icon: the right end of the menu bar, then its menu.
sleep 1
screencapture -x -R 624,0,400,40 "$out/01b-menu-bar-icon.png" && echo "shot 01b-menu-bar-icon"
osascript -e 'tell application "System Events" to tell process "Tasks" to get description of every menu bar item of menu bar 2' 2>&1 | sed 's/^/menu bar items: /'
if osascript -e 'tell application "System Events" to tell process "Tasks" to click menu bar item 1 of menu bar 2' >/dev/null 2>&1; then
  # A left click shows or hides the window.
  shot 01c-menu-bar-icon-clicked 1
else
  echo "::warning::could not click the menu bar icon"
fi
# The icon's menu (a right click).
if osascript -e 'tell application "System Events" to tell process "Tasks" to perform action "AXShowMenu" of menu bar item 1 of menu bar 2' >/dev/null 2>&1; then
  shot 01d-menu-bar-icon-menu 1
  escape
else
  echo "::warning::could not open the menu bar icon's menu"
fi
open ~/Applications/Whiteboard.app
shot 02-whiteboard 8
frame Whiteboard

# Whiteboard's own menus: View holds Developer tools; the app menu its name.
if osascript -e 'tell application "System Events" to tell process "Whiteboard" to click menu bar item "View" of menu bar 1' >/dev/null 2>&1; then
  shot 03-whiteboard-view-menu 1
  escape
else
  echo "::warning::no accessibility permission: menus not opened"
fi

# Follow the link, so Back in the title bar has somewhere to go.
osascript -e 'tell application "System Events" to tell process "Whiteboard" to keystroke tab' >/dev/null 2>&1 || true
osascript -e 'tell application "System Events" to tell process "Whiteboard" to key code 36' >/dev/null 2>&1 || true
shot 04-whiteboard-second-page 3

# Where the apps are listed: ~/Applications in Finder, and Launchpad where
# this macOS has it.
open ~/Applications
shot 05-finder-applications 3
if open -a Launchpad >/dev/null 2>&1; then
  shot 06-launchpad 3
  escape
else
  echo "Launchpad is not on this macOS"
fi

ls -la "$out"
