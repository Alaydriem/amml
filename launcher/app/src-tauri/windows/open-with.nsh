; Registers AMML Launcher as an "Open with" program for .mcpack, .mcaddon and .mcworld. Only the extension's
; OpenWithProgids list gets a value: the extension's default handler is never written, so a double-click still
; opens what it opened before, until the player picks AMML Launcher in Windows.

!define AMML_PROGID "AMML.Launcher.Import"

!macro AMML_OPEN_WITH EXT
  WriteRegStr SHCTX "Software\Classes\.${EXT}\OpenWithProgids" "${AMML_PROGID}" ""
!macroend

!macro AMML_OPEN_WITH_REMOVE EXT
  DeleteRegValue SHCTX "Software\Classes\.${EXT}\OpenWithProgids" "${AMML_PROGID}"
!macroend

!macro NSIS_HOOK_POSTINSTALL
  WriteRegStr SHCTX "Software\Classes\${AMML_PROGID}" "" "Minecraft pack, add-on or world"
  WriteRegStr SHCTX "Software\Classes\${AMML_PROGID}\DefaultIcon" "" "$INSTDIR\${MAINBINARYNAME}.exe,0"
  WriteRegStr SHCTX "Software\Classes\${AMML_PROGID}\shell\open\command" "" '"$INSTDIR\${MAINBINARYNAME}.exe" "%1"'
  !insertmacro AMML_OPEN_WITH "mcpack"
  !insertmacro AMML_OPEN_WITH "mcaddon"
  !insertmacro AMML_OPEN_WITH "mcworld"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro AMML_OPEN_WITH_REMOVE "mcpack"
  !insertmacro AMML_OPEN_WITH_REMOVE "mcaddon"
  !insertmacro AMML_OPEN_WITH_REMOVE "mcworld"
  DeleteRegKey SHCTX "Software\Classes\${AMML_PROGID}"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend
