; Offers MarkDuck for Markdown files without ever becoming the default.
;
; Tauri's own fileAssociations step writes the extension's default value, which
; takes the file type over, so it stays unused and everything is written here.
; All of it lives under HKCU, because the installer runs without admin rights.

!define MD_CLASSES "Software\Classes"
!define MD_PROGID "MarkDuck.md"
!define MD_APPKEY "${MD_CLASSES}\Applications\markduck.exe"

; "Player" offers a verb for up to 100 selected files, where the default stops at
; 15. Explorer starts one process per file; the running app collects them as tabs.
!macro MD_OPEN_VERB KEY
  WriteRegStr HKCU "${KEY}" "" "Open with MarkDuck"
  WriteRegStr HKCU "${KEY}" "Icon" "$\"$INSTDIR\markduck.exe$\",0"
  WriteRegStr HKCU "${KEY}" "MultiSelectModel" "Player"
  WriteRegStr HKCU "${KEY}\command" "" "$\"$INSTDIR\markduck.exe$\" $\"%1$\""
!macroend

!macro MD_REGISTER_EXT EXT
  WriteRegNone HKCU "${MD_CLASSES}\${EXT}\OpenWithProgids" "${MD_PROGID}"
  WriteRegStr HKCU "${MD_APPKEY}\SupportedTypes" "${EXT}" ""
  !insertmacro MD_OPEN_VERB "${MD_CLASSES}\SystemFileAssociations\${EXT}\shell\MarkDuck"
  ; Without this, a system where nothing handles the extension would run the verb
  ; on double-click, which amounts to being the default.
  WriteRegStr HKCU "${MD_CLASSES}\SystemFileAssociations\${EXT}\shell\MarkDuck" "NeverDefault" ""
!macroend

!macro MD_UNREGISTER_EXT EXT
  ; /ifempty: other programs keep their own entries under the same keys.
  DeleteRegValue HKCU "${MD_CLASSES}\${EXT}\OpenWithProgids" "${MD_PROGID}"
  DeleteRegKey /ifempty HKCU "${MD_CLASSES}\${EXT}\OpenWithProgids"
  DeleteRegKey /ifempty HKCU "${MD_CLASSES}\${EXT}"
  DeleteRegKey HKCU "${MD_CLASSES}\SystemFileAssociations\${EXT}\shell\MarkDuck"
  DeleteRegKey /ifempty HKCU "${MD_CLASSES}\SystemFileAssociations\${EXT}\shell"
  DeleteRegKey /ifempty HKCU "${MD_CLASSES}\SystemFileAssociations\${EXT}"
!macroend

!macro NSIS_HOOK_POSTINSTALL
  WriteRegStr HKCU "${MD_CLASSES}\${MD_PROGID}" "" "Markdown document"
  WriteRegStr HKCU "${MD_CLASSES}\${MD_PROGID}\DefaultIcon" "" "$\"$INSTDIR\markduck.exe$\",0"
  !insertmacro MD_OPEN_VERB "${MD_CLASSES}\${MD_PROGID}\shell\open"

  WriteRegStr HKCU "${MD_APPKEY}" "FriendlyAppName" "MarkDuck"
  !insertmacro MD_OPEN_VERB "${MD_APPKEY}\shell\open"

  !insertmacro MD_REGISTER_EXT ".md"
  !insertmacro MD_REGISTER_EXT ".markdown"
  !insertmacro MD_REGISTER_EXT ".mdown"
  !insertmacro MD_REGISTER_EXT ".mkd"

  ; SHChangeNotify, so Explorer shows the entries without a new login.
  !insertmacro UPDATEFILEASSOC
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  !insertmacro MD_UNREGISTER_EXT ".md"
  !insertmacro MD_UNREGISTER_EXT ".markdown"
  !insertmacro MD_UNREGISTER_EXT ".mdown"
  !insertmacro MD_UNREGISTER_EXT ".mkd"

  DeleteRegKey HKCU "${MD_CLASSES}\${MD_PROGID}"
  DeleteRegKey HKCU "${MD_APPKEY}"

  ; Tauri keeps this key to remember the install folder unless the user also asks
  ; to delete app data. An uninstall should not leave registry entries behind.
  ${If} $UpdateMode <> 1
    DeleteRegKey HKCU "${MANUPRODUCTKEY}"
    DeleteRegKey /ifempty HKCU "${MANUKEY}"
  ${EndIf}

  !insertmacro UPDATEFILEASSOC
!macroend
