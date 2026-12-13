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
# A real mouse click: System Events' own click doesn't reach the icon.
click() {
  osascript -l JavaScript - "$@" <<'JS'
ObjC.import("CoreGraphics");
function run([x, y, button]) {
  const right = button === "right", at = { x: Number(x), y: Number(y) };
  for (const type of right ? [3, 4] : [1, 2]) {
    $.CGEventPost(0, $.CGEventCreateMouseEvent(null, type, at, right ? 1 : 0));
    delay(0.1);
  }
}
JS
}
item='menu bar item 1 of menu bar 2 of process "Tasks"'
pos=$(osascript -e "tell application \"System Events\" to get position of $item" 2>&1 | tr -d ' ')
size=$(osascript -e "tell application \"System Events\" to get size of $item" 2>&1 | tr -d ' ')
echo "menu bar icon: position $pos, size $size"
if [[ "$pos" =~ ^[0-9]+,[0-9]+$ && "$size" =~ ^[0-9]+,[0-9]+$ ]]; then
  x=$(( ${pos%,*} + ${size%,*} / 2 )); y=$(( ${pos#*,} + ${size#*,} / 2 ))
  # A left click hides the window, a second one shows it again.
  click "$x" "$y" left; shot 01c-menu-bar-icon-left-click 2
  click "$x" "$y" left; shot 01d-menu-bar-icon-second-left-click 2
  # A right click opens the icon's menu.
  click "$x" "$y" right; shot 01e-menu-bar-icon-right-click 1
  escape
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

# Notes is 500 high, which the screen never shrinks.
open ~/Applications/Notes.app
shot 04b-notes 8
frame Notes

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

# A .nativy file opened as Finder's double-click does (`open` asks Launch
# Services, the same path), with Nativy built by the workflow.
if [ -d "$NATIVY_APP" ]; then
  rm -rf ~/Applications/Nativy.app && cp -R "$NATIVY_APP" ~/Applications/
  /System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f ~/Applications/Nativy.app
  plist=~/Applications/Nativy.app/Contents/Info.plist
  echo "== The file type in Info.plist"
  /usr/libexec/PlistBuddy -c "Print :CFBundleDocumentTypes" "$plist" || echo "::warning::no CFBundleDocumentTypes"
  /usr/libexec/PlistBuddy -c "Print :UTExportedTypeDeclarations" "$plist" || echo "::warning::no UTExportedTypeDeclarations"
  settings() { printf '{"nativy":1,"exportedBy":"0.3.3","app":{"name":"%s","url":"%s","options":{},"customCss":"","customJs":""}}' "$1" "$2"; }
  mkdir -p ~/Downloads
  settings Twitch https://www.twitch.tv/ > ~/Downloads/Twitch.nativy
  settings YouTube https://www.youtube.com/ > ~/Downloads/YouTube.nativy
  echo "== How macOS sees a .nativy file"
  mdls -name kMDItemContentType -name kMDItemKind ~/Downloads/Twitch.nativy || true
  osascript -l JavaScript -e 'ObjC.import("AppKit"); const app = $.NSWorkspace.sharedWorkspace.URLForApplicationToOpenURL($.NSURL.fileURLWithPath(Application("System Events").homeFolder.posixPath() + "/Downloads/Twitch.nativy")); app.isNil() ? "no app opens it" : "opened by " + app.path.js' || true
  # Finder shows the file with an icon made from Nativy's; the icon macOS
  # gives the file is also saved on its own, large.
  open -R ~/Downloads/Twitch.nativy
  osascript -e 'tell application "Finder" to set current view of front Finder window to icon view' >/dev/null 2>&1 || true
  shot 07-nativy-file-in-finder 3
  osascript -l JavaScript -e 'ObjC.import("AppKit"); const home = Application("System Events").homeFolder.posixPath();
    const icon = $.NSWorkspace.sharedWorkspace.iconForFile(home + "/Downloads/Twitch.nativy"); icon.size = $.NSMakeSize(256, 256);
    const rep = $.NSBitmapImageRep.imageRepWithData(icon.TIFFRepresentation);
    rep.representationUsingTypeProperties($.NSBitmapImageFileTypePNG, $()).writeToFileAtomically(home + "/nativy-file-icon.png", true)' >/dev/null 2>&1 &&
    cp ~/nativy-file-icon.png "$out/07b-nativy-file-icon.png" && echo "saved 07b-nativy-file-icon" || echo "::warning::could not save the file icon"
  # Nativy not running: it starts with the import editor.
  open ~/Downloads/Twitch.nativy
  shot 08-nativy-file-opens-nativy 10
  frame Nativy
  # Nativy running, the editor unchanged: the second file replaces it.
  open ~/Downloads/YouTube.nativy
  shot 09-second-file-while-running 4
  echo "Nativy processes: $(pgrep -x nativy | wc -l | tr -d ' ')"
else
  echo "::warning::Nativy.app not built: no .nativy check"
fi

ls -la "$out"
