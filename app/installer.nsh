; Before removing the files: stop this user's service and undo the Claude Code wiring and autostart.
; The knowledge database in %LOCALAPPDATA%\Neurogram stays (it is the user's data).
!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec '"$INSTDIR\ngr.exe" aufraeumen'
!macroend
