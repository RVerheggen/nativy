; Hooks for Tauri's NSIS installer (bundle.windows.nsis.installerHooks).

; Tauri's installer registers the .nativy file type but never tells
; Explorer, so files keep a blank icon until Explorer happens to reload its
; file types. SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_FLUSH) makes it reload
; at once: the icon after installing, and the plain one after uninstalling.
!macro NATIVY_FILE_TYPES_CHANGED
  System::Call "shell32::SHChangeNotify(i 0x08000000, i 0x1000, p 0, p 0)"
!macroend

!macro NSIS_HOOK_POSTINSTALL
  !insertmacro NATIVY_FILE_TYPES_CHANGED
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  !insertmacro NATIVY_FILE_TYPES_CHANGED
!macroend
