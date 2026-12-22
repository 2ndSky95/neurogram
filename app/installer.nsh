; Before copying: a running service, or a tool an assistant has open, keeps ngr.exe and DirectML.dll
; busy. Windows would then leave the old files in place without a word. So the service is stopped,
; and a file still in use is moved aside: the running program keeps it, the new one takes its name.
!macro NG_PLATZ DATEI
  Delete "$INSTDIR\alt-1-${DATEI}"
  Delete "$INSTDIR\alt-2-${DATEI}"
  Delete "$INSTDIR\${DATEI}"
  ${If} ${FileExists} "$INSTDIR\${DATEI}"
    Rename "$INSTDIR\${DATEI}" "$INSTDIR\alt-1-${DATEI}"
  ${EndIf}
  ${If} ${FileExists} "$INSTDIR\${DATEI}"
    Rename "$INSTDIR\${DATEI}" "$INSTDIR\alt-2-${DATEI}"
  ${EndIf}
  ClearErrors
!macroend
!macro NSIS_HOOK_PREINSTALL
  ${If} ${FileExists} "$INSTDIR\ngr.exe"
    nsExec::Exec '"$INSTDIR\ngr.exe" beenden'
    Pop $0
    Sleep 1500
    !insertmacro NG_PLATZ "ngr.exe"
    !insertmacro NG_PLATZ "DirectML.dll"
  ${EndIf}
!macroend

; Start menu: three entries instead of one, so each window can be opened on its own.
!macro NSIS_HOOK_POSTINSTALL
  Delete "$SMPROGRAMS\Neurogram Einstellungen.lnk"
  Rename "$SMPROGRAMS\Neurogram.lnk" "$SMPROGRAMS\Neurogram Einstellungen.lnk"
  CreateShortcut "$SMPROGRAMS\Neurogram Reader.lnk" "$INSTDIR\neurogram.exe" "--reader" "$INSTDIR\reader.ico" 0
  CreateShortcut "$SMPROGRAMS\Neurogram Grafik.lnk" "$INSTDIR\neurogram.exe" "--grafik" "$INSTDIR\neurogram.exe" 0
!macroend

; Before removing the files: stop this user's service and undo the Claude Code wiring and autostart.
; The knowledge database in %LOCALAPPDATA%\Neurogram stays (it is the user's data).
!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec '"$INSTDIR\ngr.exe" aufraeumen'
  Delete /REBOOTOK "$INSTDIR\alt-1-ngr.exe"
  Delete /REBOOTOK "$INSTDIR\alt-2-ngr.exe"
  Delete /REBOOTOK "$INSTDIR\alt-1-DirectML.dll"
  Delete /REBOOTOK "$INSTDIR\alt-2-DirectML.dll"
  Delete "$SMPROGRAMS\Neurogram Einstellungen.lnk"
  Delete "$SMPROGRAMS\Neurogram Reader.lnk"
  Delete "$SMPROGRAMS\Neurogram Grafik.lnk"
!macroend
