; Neurogram-Server-Setup.exe: the server for Windows 10, 11 and Windows Server, by double click.
; Build:  makensis -DVERSION=0.6.6 -DDATEIEN=<folder with ngr.exe and the runtime DLLs> -DAUS=<target .exe> setup.nsi
; Running it again updates the server. Everything about tasks, keys and firewall is in server.ps1.
Unicode true
!include MUI2.nsh
!include LogicLib.nsh
!include x64.nsh
!include WinVer.nsh

!define REG "Software\Microsoft\Windows\CurrentVersion\Uninstall\Neurogram-Server"
Name "Neurogram-Server"
OutFile "${AUS}"
InstallDir "$PROGRAMFILES64\Neurogram-Server"
RequestExecutionLevel admin
SetCompressor /SOLID lzma
; straight on to the page with the key once everything runs (after an error the list stays open)
AutoCloseWindow true
BrandingText "Neurogram ${VERSION}"
VIProductVersion "${VERSION}.0"
VIAddVersionKey ProductName "Neurogram-Server"
VIAddVersionKey FileDescription "Neurogram-Server Setup"
VIAddVersionKey FileVersion "${VERSION}"
VIAddVersionKey ProductVersion "${VERSION}"
VIAddVersionKey LegalCopyright "MIT"

Var Adresse
Var Schluessel
Var Fehler

!define MUI_ICON "..\..\app\icons\icon.ico"
!define MUI_UNICON "..\..\app\icons\icon.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP seite.bmp
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TEXT "$(WillkommenText)"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
Page custom SeiteZugang
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "German"

LangString WillkommenText ${LANG_GERMAN} "Dieser Rechner wird zum gemeinsamen Gedächtnis für deine Geräte oder dein Team.$\r$\n$\r$\nDer Server startet danach mit Windows von selbst. Am Ende stehen hier die Adresse und der Schlüssel, die du in Neurogram einträgst.$\r$\n$\r$\nLäuft hier schon ein Neurogram-Server, wird er aktualisiert. Wissen und Zugänge bleiben."
LangString WillkommenText ${LANG_ENGLISH} "This machine becomes the shared memory for your devices or your team.$\r$\n$\r$\nThe server then starts with Windows by itself. At the end you get the address and the key to enter in Neurogram.$\r$\n$\r$\nIf a Neurogram server already runs here, it is updated. Knowledge and access keys stay."
LangString Laeuft ${LANG_GERMAN} "Server wird gestartet. Beim ersten Mal wird das Suchmodell geladen, das dauert ein paar Minuten ..."
LangString Laeuft ${LANG_ENGLISH} "Starting the server. The first time it downloads the search model, which takes a few minutes ..."
LangString ZuAlt ${LANG_GERMAN} "Der Neurogram-Server braucht Windows 10, Windows Server 2016 oder neuer (64 Bit)."
LangString ZuAlt ${LANG_ENGLISH} "The Neurogram server needs Windows 10, Windows Server 2016 or newer (64-bit)."
LangString FertigTitel ${LANG_GERMAN} "Der Server läuft"
LangString FertigTitel ${LANG_ENGLISH} "The server is running"
LangString FertigUnter ${LANG_GERMAN} "In Neurogram unter Einstellungen → Erweitert → Server eintragen."
LangString FertigUnter ${LANG_ENGLISH} "Enter this in Neurogram under Settings → Advanced → Server."
LangString AdresseText ${LANG_GERMAN} "Adresse"
LangString AdresseText ${LANG_ENGLISH} "Address"
LangString SchluesselText ${LANG_GERMAN} "Schlüssel (wird nur jetzt gezeigt, bitte gleich kopieren)"
LangString SchluesselText ${LANG_ENGLISH} "Key (shown only now, please copy it right away)"
LangString WeitereText ${LANG_GERMAN} "Dieser Schlüssel ist für dich. Für jedes weitere Gerät und jeden Kollegen legst du im Startmenü unter „Neurogram-Server verwalten“ einen eigenen an.$\r$\n$\r$\nErreichbar ist der Server nur im eigenen Netz. Für Zugriff von unterwegs siehe die Anleitung auf GitHub."
LangString WeitereText ${LANG_ENGLISH} "This key is for you. Create a separate one for every further device and every colleague in the start menu under $\"Neurogram-Server verwalten$\".$\r$\n$\r$\nThe server can only be reached inside your own network. For access from elsewhere see the guide on GitHub."
LangString BleibtText ${LANG_GERMAN} "Der Server ist auf dem neuesten Stand. Deine bisherigen Schlüssel gelten weiter."
LangString BleibtText ${LANG_ENGLISH} "The server is up to date. Your existing keys stay valid."

!macro PS wahl
  nsExec::ExecToLog /OEM '"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$INSTDIR\server.ps1" ${wahl}'
  Pop $Fehler
!macroend

Function .onInit
  ${IfNot} ${RunningX64}
  ${OrIfNot} ${AtLeastWin10}
    MessageBox MB_ICONSTOP "$(ZuAlt)" /SD IDOK
    Abort
  ${EndIf}
  ; 64-bit PowerShell and registry, not the 32-bit ones a 32-bit setup would get
  ${DisableX64FSRedirection}
  SetRegView 64
FunctionEnd

Function un.onInit
  ${DisableX64FSRedirection}
  SetRegView 64
FunctionEnd

Section
  SetShellVarContext all
  SetOutPath "$INSTDIR"
  ; a running server holds its ngr.exe: stop it first
  File server.ps1
  !insertmacro PS "anhalten"
  File "${DATEIEN}\*.*"
  File ..\..\app\icons\icon.ico
  WriteUninstaller "$INSTDIR\entfernen.exe"
  CreateShortcut "$SMPROGRAMS\Neurogram-Server verwalten.lnk" "$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" '-NoProfile -ExecutionPolicy Bypass -File "$INSTDIR\server.ps1"' "$INSTDIR\icon.ico"
  WriteRegStr HKLM "${REG}" DisplayName "Neurogram-Server"
  WriteRegStr HKLM "${REG}" DisplayVersion "${VERSION}"
  WriteRegStr HKLM "${REG}" Publisher "2ndSky95"
  WriteRegStr HKLM "${REG}" DisplayIcon "$INSTDIR\icon.ico"
  WriteRegStr HKLM "${REG}" UninstallString '"$INSTDIR\entfernen.exe"'
  WriteRegStr HKLM "${REG}" QuietUninstallString '"$INSTDIR\entfernen.exe" /S'
  WriteRegDWORD HKLM "${REG}" NoModify 1
  WriteRegDWORD HKLM "${REG}" NoRepair 1

  DetailPrint "$(Laeuft)"
  InitPluginsDir
  !insertmacro PS 'einrichten -Ergebnis "$PLUGINSDIR\server.ini"'
  ${If} $Fehler != 0
    ; the reason is in the list above, written by server.ps1
    SetDetailsView show
    SetErrorLevel 1
    Abort
  ${EndIf}
  ReadINIStr $Adresse "$PLUGINSDIR\server.ini" server adresse
  ReadINIStr $Schluessel "$PLUGINSDIR\server.ini" server schluessel
  Delete "$PLUGINSDIR\server.ini"
SectionEnd

Function SeiteZugang
  !insertmacro MUI_HEADER_TEXT "$(FertigTitel)" "$(FertigUnter)"
  nsDialogs::Create 1018
  Pop $0
  ${NSD_CreateLabel} 0 0 100% 10u "$(AdresseText)"
  Pop $0
  ${NSD_CreateText} 0 11u 100% 13u "$Adresse"
  Pop $0
  SendMessage $0 ${EM_SETREADONLY} 1 0
  ${If} $Schluessel != ""
    ${NSD_CreateLabel} 0 32u 100% 10u "$(SchluesselText)"
    Pop $0
    ${NSD_CreateText} 0 43u 100% 13u "$Schluessel"
    Pop $0
    SendMessage $0 ${EM_SETREADONLY} 1 0
    ${NSD_CreateLabel} 0 64u 100% 74u "$(WeitereText)"
    Pop $0
  ${Else}
    ${NSD_CreateLabel} 0 32u 100% 40u "$(BleibtText)"
    Pop $0
  ${EndIf}
  nsDialogs::Show
FunctionEnd

Section Uninstall
  SetShellVarContext all
  !insertmacro PS "entfernen"
  Delete "$SMPROGRAMS\Neurogram-Server verwalten.lnk"
  Delete "$INSTDIR\ngr.exe"
  Delete "$INSTDIR\*.dll"
  Delete "$INSTDIR\server.ps1"
  Delete "$INSTDIR\icon.ico"
  Delete "$INSTDIR\entfernen.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKLM "${REG}"
  ; the knowledge in %PROGRAMDATA%\Neurogram-Server stays: it is the user's data
SectionEnd
