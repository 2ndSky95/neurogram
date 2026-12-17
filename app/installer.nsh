; Start menu: three entries instead of one, so each window can be opened on its own.
!macro NSIS_HOOK_POSTINSTALL
  Delete "$SMPROGRAMS\Neurogram Einstellungen.lnk"
  Rename "$SMPROGRAMS\Neurogram.lnk" "$SMPROGRAMS\Neurogram Einstellungen.lnk"
  CreateShortcut "$SMPROGRAMS\Neurogram Reader.lnk" "$INSTDIR\neurogram.exe" "--reader" "$INSTDIR\neurogram.exe" 0
  CreateShortcut "$SMPROGRAMS\Neurogram Grafik.lnk" "$INSTDIR\neurogram.exe" "--grafik" "$INSTDIR\neurogram.exe" 0
!macroend

; Before removing the files: stop this user's service and undo the Claude Code wiring and autostart.
; The knowledge database in %LOCALAPPDATA%\Neurogram stays (it is the user's data).
!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec '"$INSTDIR\ngr.exe" aufraeumen'
  Delete "$SMPROGRAMS\Neurogram Einstellungen.lnk"
  Delete "$SMPROGRAMS\Neurogram Reader.lnk"
  Delete "$SMPROGRAMS\Neurogram Grafik.lnk"
!macroend
