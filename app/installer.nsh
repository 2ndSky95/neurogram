; Before copying: a running service, or a tool an assistant has open, keeps ngr.exe and DirectML.dll
; busy. Windows would then leave the old files in place without a word. So a file still in use is
; moved aside: the running program keeps it, the new one takes its name. Only then is the service
; stopped, because an open tool brings it back at once, and that has to be the new one.
!macro NG_PLATZ DATEI
  Delete "$INSTDIR\alt-1-${DATEI}"
  Delete "$INSTDIR\alt-2-${DATEI}"
  Delete "$INSTDIR\${DATEI}"
  ${If} ${FileExists} "$INSTDIR\${DATEI}"
    StrCpy $0 "$INSTDIR\alt-1-${DATEI}"
    ${If} ${FileExists} $0
      StrCpy $0 "$INSTDIR\alt-2-${DATEI}"
    ${EndIf}
    Rename "$INSTDIR\${DATEI}" $0
  ${Else}
    StrCpy $0 ""
  ${EndIf}
  ClearErrors
!macroend
!macro NSIS_HOOK_PREINSTALL
  !insertmacro NG_PLATZ "DirectML.dll"
  !insertmacro NG_PLATZ "ngr.exe"
  ${If} $0 != ""
    nsExec::Exec '"$0" beenden'
    Pop $0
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
