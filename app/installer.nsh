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
    nsExec::Exec '"$0" beenden --update'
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

; Runs before the pages: a double click on a newer installer suggests to install over the old
; version. Tauri's own suggestion, to uninstall first, would undo everything the user had set up.
; (Here and not in a hook of its own, because the variables only exist from this point on.)
!macro NSIS_HOOK_PREFINISHPAGE
  !define MUI_CUSTOMFUNCTION_GUIINIT ngVorDenSeiten
  Function ngVorDenSeiten
    ReadRegStr $ExistingVersion SHCTX "${UNINSTKEY}" "DisplayVersion"
    ${If} $ExistingVersion != ""
    ${AndIf} $ExistingVersion != "${VERSION}"
      StrCpy $ReinstallPageCheck 2
    ${EndIf}
  FunctionEnd
!macroend

; Before removing the files. An update only stops the service. Otherwise the computer is put back
; to how it was before Neurogram (ngr aufraeumen): entries in the AI tools, autostart, models.
; The user's notes are never touched. The knowledge file goes only if the user ticked that on the
; page before and said yes once more; without anybody to ask it stays.
!macro NSIS_HOOK_PREUNINSTALL
  ; Started by an installer, the uninstaller works in the program folder; on its own Windows runs
  ; a copy of it from the temporary folder. The user may only have wanted a fresh installation.
  ${If} $UpdateMode <> 1
  ${AndIf} $EXEDIR == $INSTDIR
    ${If} $PassiveMode = 1
      StrCpy $UpdateMode 1
    ${Else}
      MessageBox MB_YESNO|MB_ICONQUESTION "Wird ${PRODUCTNAME} gleich danach neu installiert?$\n$\nJa: Wissen, Einstellungen und die Verbindung zu deinen KI-Programmen bleiben.$\nNein: ${PRODUCTNAME} wird ganz von diesem Computer entfernt." /SD IDYES IDNO +2
      StrCpy $UpdateMode 1
    ${EndIf}
  ${EndIf}

  ${If} $UpdateMode = 1
    nsExec::Exec '"$INSTDIR\ngr.exe" beenden --update'
    Pop $0
  ${Else}
    StrCpy $1 ""
    ${If} $DeleteAppDataCheckboxState = 1
      nsExec::Exec '"$INSTDIR\ngr.exe" aufraeumen --check'
      Pop $0
      ${If} $0 == 0
        MessageBox MB_YESNO|MB_ICONEXCLAMATION|MB_DEFBUTTON2 "Das gelernte Wissen wirklich löschen?$\n$\nAlles, was sich deine KI gemerkt hat, ist dann für immer weg. Deine eigenen Notizen bleiben in jedem Fall." /SD IDNO IDNO +2
        StrCpy $1 " --wissen"
      ${EndIf}
    ${EndIf}
    DetailPrint "Einträge in den KI-Programmen, Autostart und Modelle entfernen"
    nsExec::ExecToLog '"$INSTDIR\ngr.exe" aufraeumen --alle-konten$1'
    Pop $0
    ; Tauri then also removes its own entries in the registry
    StrCpy $DeleteAppDataCheckboxState 1
  ${EndIf}
  Delete /REBOOTOK "$INSTDIR\alt-1-ngr.exe"
  Delete /REBOOTOK "$INSTDIR\alt-2-ngr.exe"
  Delete /REBOOTOK "$INSTDIR\alt-1-DirectML.dll"
  Delete /REBOOTOK "$INSTDIR\alt-2-DirectML.dll"
  ${If} $UpdateMode <> 1
    Delete "$SMPROGRAMS\Neurogram Einstellungen.lnk"
    Delete "$SMPROGRAMS\Neurogram Reader.lnk"
    Delete "$SMPROGRAMS\Neurogram Grafik.lnk"
  ${EndIf}
!macroend

; What an AI tool still holds goes with the next start of Windows. Under another name: Neurogram may
; be installed again before that, and its new files must not be the ones that go.
!macro NG_REST DATEI
  ${If} ${FileExists} "$INSTDIR\${DATEI}"
    Rename "$INSTDIR\${DATEI}" "$INSTDIR\alt-1-${DATEI}"
    Delete /REBOOTOK "$INSTDIR\alt-1-${DATEI}"
  ${EndIf}
!macroend
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    !insertmacro NG_REST "ngr.exe"
    !insertmacro NG_REST "DirectML.dll"
    RMDir /REBOOTOK "$INSTDIR"
  ${EndIf}
!macroend
