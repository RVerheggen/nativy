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

sw_vers
system_profiler SPDisplaysDataType | grep -E "Resolution|Display Type|Main Display" || true

osascript -e 'tell application "Finder" to close every window' >/dev/null 2>&1 || true
shot 00-desktop 1

open ~/Applications/Tasks.app
shot 01-tasks 8
open ~/Applications/Whiteboard.app
shot 02-whiteboard 8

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
