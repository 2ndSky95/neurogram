# Runs Neurogram below another app's package, as the Claude desktop app does on Windows, and checks
# that the service still starts where everyone finds it. Registers a small package of its own.
# Changes the machine and uses the real data folder: only for throwaway machines. Administrator.
param([string]$Ngr)
$ErrorActionPreference = 'Stop'
$Ngr = (Resolve-Path $Ngr).Path
$daten = "$env:LOCALAPPDATA\Neurogram"
if (Test-Path $daten) { throw 'Hier gibt es Neurogram schon.' }
$t = Join-Path $env:RUNNER_TEMP 'paket'
New-Item -ItemType Directory $t -Force | Out-Null

'== Paket anmelden'
$k = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock'
New-Item $k -Force | Out-Null
Set-ItemProperty $k AllowDevelopmentWithoutDevLicense 1 -Type DWord
Copy-Item "$env:SystemRoot\System32\cmd.exe" "$t\app.exe"
Add-Type -AssemblyName System.Drawing
$b = New-Object Drawing.Bitmap 150, 150; $b.Save("$t\logo.png"); $b.Dispose()
@'
<?xml version="1.0" encoding="utf-8"?>
<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10" xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10"
  xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities" IgnorableNamespaces="uap rescap">
  <Identity Name="Neurogram.Pakettest" Publisher="CN=Neurogram" Version="1.0.0.0" ProcessorArchitecture="x64" />
  <Properties><DisplayName>Pakettest</DisplayName><PublisherDisplayName>Neurogram</PublisherDisplayName><Logo>logo.png</Logo></Properties>
  <Dependencies><TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.18362.0" MaxVersionTested="10.0.26100.0" /></Dependencies>
  <Resources><Resource Language="en-us" /></Resources>
  <Applications><Application Id="App" Executable="app.exe" EntryPoint="Windows.FullTrustApplication">
    <uap:VisualElements DisplayName="Pakettest" Description="Pakettest" BackgroundColor="transparent" Square150x150Logo="logo.png" Square44x44Logo="logo.png" />
  </Application></Applications>
  <Capabilities><rescap:Capability Name="runFullTrust" /></Capabilities>
</Package>
'@ | Set-Content "$t\AppxManifest.xml" -Encoding utf8
Add-AppxPackage -Register "$t\AppxManifest.xml"
$familie = (Get-AppxPackage Neurogram.Pakettest).PackageFamilyName
$privat = "$env:LOCALAPPDATA\Packages\$familie\LocalCache\Local\Neurogram"

$nr = 0
# runs a batch file inside the package and returns what it printed
function Drinnen([string]$zeilen) {
    $script:nr++
    $lauf = "$t\lauf$script:nr"
    "@echo off`r`n(`r`n$zeilen`r`n) > `"$lauf.txt`" 2>&1`r`necho fertig > `"$lauf.ok`"" | Set-Content "$lauf.cmd" -Encoding ascii
    Invoke-CommandInDesktopPackage -PackageFamilyName $familie -AppId App -Command "$env:SystemRoot\System32\cmd.exe" -Args "/c `"$lauf.cmd`"" -PreventBreakaway
    foreach ($i in 1..120) { if (Test-Path "$lauf.ok") { return (Get-Content "$lauf.txt" -Raw) }; Start-Sleep -Milliseconds 500 }
    throw "Kein Ergebnis: $zeilen"
}
function Warten([scriptblock]$auf, [string]$sonst) {
    foreach ($i in 1..80) { if (& $auf) { return }; Start-Sleep -Milliseconds 500 }
    Get-Content "$daten\protokoll.log" -ErrorAction SilentlyContinue
    throw $sonst
}
function Alte([int]$port) {
    New-Item -ItemType Directory $privat -Force | Out-Null
    "{`"port`":$port,`"schluessel`":`"alt`",`"pid`":1}" | Set-Content "$privat\dienst.json" -Encoding ascii
}

'== Wird hier überhaupt umgeleitet?'
# As on a real computer: the folder was first made from inside the app, the program came later.
# (With only the real folder there, Windows would put new files into that one.)
Drinnen "mkdir `"$daten`"" | Out-Null
if (-not (Test-Path $privat) -or (Test-Path $daten)) { throw 'Das Paket leitet nicht um: Der Test prüft so nichts.' }
New-Item -ItemType Directory $daten | Out-Null
'{"suchmodell":"","nachsortieren":false,"verlaeufe":false}' | Set-Content "$daten\einstellungen.json" -Encoding ascii
Drinnen "echo x > `"$daten\umleitung.txt`"" | Out-Null
if (-not (Test-Path "$privat\umleitung.txt") -or (Test-Path "$daten\umleitung.txt")) { throw 'Neue Dateien landen nicht in der privaten Kopie.' }

'== Start aus dem Paket landet draußen'
Drinnen "`"$Ngr`" dienst" | Out-Null
Warten { Test-Path "$daten\dienst.json" } 'Der Dienst hat keine dienst.json am echten Ort geschrieben.'
if (Test-Path "$privat\dienst.json") { throw 'Es gibt eine private dienst.json.' }
if (Get-ChildItem $privat -Filter 'neurogram*') { throw 'Der Dienst hat in den privaten Ordner geschrieben.' }
if ((& $Ngr status | Out-String) -notmatch '"version"') { throw 'Der Dienst antwortet draußen nicht.' }
if ((Drinnen "`"$Ngr`" status") -notmatch '"version"') { throw 'Der Dienst antwortet im Paket nicht.' }

'== Alte private Datei: falscher Schlüssel'
$port = (Get-Content "$daten\dienst.json" -Raw | ConvertFrom-Json).port
Alte $port
$a = Drinnen "`"$Ngr`" status"
if ($a -notmatch '"version"') { throw "Nicht geheilt: $a" }
if (Test-Path "$privat\dienst.json") { throw 'Die alte Datei ist noch da.' }

'== Alte private Datei: niemand hört auf dem Port'
Alte 1
$a = Drinnen "`"$Ngr`" status"
if ($a -notmatch '"version"') { throw "Nicht geheilt: $a" }
if (-not (Test-Path "$daten\dienst.json")) { throw 'Die echte Datei wurde gelöscht.' }

'== Werkzeug aus dem Paket startet den beendeten Dienst'
& $Ngr stop --update
Warten { -not (Test-Path "$daten\dienst.json") } 'Der Dienst hört nicht auf.'
Alte $port
'{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"recall","arguments":{"query":"Haus"}}}' | Set-Content "$t\frage.txt" -Encoding ascii
$a = Drinnen "`"$Ngr`" mcp < `"$t\frage.txt`""
if ($a -notmatch 'Nothing found') { throw "Das Werkzeug meldet: $a" }
if (-not (Test-Path "$daten\dienst.json")) { throw 'Der Dienst läuft nicht draußen.' }

'== Beenden aus dem Paket gilt überall'
Drinnen "`"$Ngr`" stop" | Out-Null
Warten { -not (Test-Path "$daten\dienst.json") } 'Aus dem Paket lässt sich der Dienst nicht beenden.'
if (-not (Test-Path "$daten\.beendet")) { throw 'Draußen weiß niemand, dass Neurogram beendet ist.' }
$a = Drinnen "`"$Ngr`" mcp < `"$t\frage.txt`""
if ($a -match '"isError":true' -or $a -notmatch 'Neurogram') { throw "Das Werkzeug meldet: $a" }
Start-Sleep 3
if (Test-Path "$daten\dienst.json") { throw 'Das Werkzeug hat den beendeten Dienst gestartet.' }

Get-AppxPackage Neurogram.Pakettest | Remove-AppxPackage
'Alles in Ordnung.'
