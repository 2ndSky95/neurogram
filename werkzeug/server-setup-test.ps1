# Installs the server with Neurogram-Server-Setup.exe on this machine, uses it, updates and removes it.
# Changes the machine: only for throwaway machines. Needs administrator rights.
param([string]$Setup)
$ErrorActionPreference = 'Stop'
$Setup = (Resolve-Path $Setup).Path
$ordner = "$env:ProgramFiles\Neurogram-Server"
$daten = "$env:ProgramData\Neurogram-Server"
$url = 'http://127.0.0.1:47800'
function Lauf([string]$datei, [string[]]$arg) {
    $p = Start-Process $datei -ArgumentList $arg -PassThru; if (-not $p.WaitForExit(1200000)) { throw "$datei hängt" }
    if ($p.ExitCode) { Get-Content "$daten\protokoll.log" -Tail 20 -ErrorAction SilentlyContinue; throw "$datei endet mit $($p.ExitCode)" }
}
function Server { $ErrorActionPreference = 'Continue'; (powershell -NoProfile -ExecutionPolicy Bypass -File "$ordner\server.ps1" @args 2>&1 | Out-String) }
function Ruf([string]$weg, [string]$schluessel, [string]$json) {
    $b = [Text.Encoding]::UTF8.GetBytes($json)
    (Invoke-WebRequest -UseBasicParsing -Method Post "$url$weg" -Headers @{ Authorization = "Bearer $schluessel" } -Body $b).Content
}
function Schluessel([string]$t) { if ($t -match 'ng_[0-9a-f]{64}') { $Matches[0] } else { throw "Kein Schlüssel in: $t" } }

'== Einrichten'
Lauf $Setup '/S'
if ((Get-ScheduledTask 'Neurogram-Server').State -ne 'Running') { throw 'Die Aufgabe läuft nicht.' }
$wer = (Get-CimInstance Win32_Process -Filter "Name='ngr.exe'" | Invoke-CimMethod -MethodName GetOwner).User
if ($wer -ne 'LOCAL SERVICE') { throw "Der Server läuft als $wer." }
if ((icacls $daten | Out-String) -match 'BUILTIN\\Users|Everyone') { throw 'Jeder auf dem Rechner kann die Daten lesen.' }
if (-not (Get-NetFirewallRule -Name 'Neurogram-Server').Enabled) { throw 'Die Firewall-Regel fehlt.' }
if (-not (Test-Path "$env:ProgramData\Microsoft\Windows\Start Menu\Programs\Neurogram-Server verwalten.lnk")) { throw 'Der Eintrag im Startmenü fehlt.' }

'== Verwalten'
$bea = Schluessel (Server neu -Name bea -Rolle schreiben)
Ruf /merken $bea '{"titel":"Sicherung","text":"Das Backup startet jede Nacht um drei Uhr auf dem Server."}' | Out-Null
# no word in common: only a loaded search model finds it
if ((Ruf /suche $bea '{"frage":"Wann läuft die Datensicherung?","n":1}') -notmatch 'Sicherung') { throw 'Die Suche findet die Notiz nicht.' }
Server stand
if ((Server neu -Name bea) -match 'ng_[0-9a-f]{64}') { throw 'Derselbe Name bekam zwei Zugänge.' }

'== Aktualisieren'
$vorher = Get-Content "$daten\zugang.json" -Raw
Lauf $Setup '/S'
if ((Get-Content "$daten\zugang.json" -Raw) -ne $vorher) { throw 'Beim Aktualisieren haben sich die Zugänge geändert.' }
if ((Ruf /suche $bea '{"frage":"Backup","n":1}') -notmatch 'Sicherung') { throw 'Nach dem Aktualisieren fehlt das Wissen.' }

'== Entfernen'
# _?= keeps the uninstaller from copying itself away, so waiting for it works
Lauf "$ordner\entfernen.exe" @('/S', "_?=$ordner")
if (Get-Process ngr -ErrorAction SilentlyContinue) { throw 'Der Server läuft nach dem Entfernen noch.' }
if (Get-ScheduledTask 'Neurogram-Server' -ErrorAction SilentlyContinue) { throw 'Die Aufgabe ist noch da.' }
if (Test-Path "$ordner\ngr.exe") { throw 'Das Programm ist noch da.' }
if (-not (Test-Path "$daten\neurogram.ng")) { throw 'Das Wissen wurde gelöscht.' }

'== Einrichten mit gezeigtem Schlüssel'
# the last page of the setup shows what server.ps1 writes into this file
Remove-Item $daten -Recurse -Force
New-Item -ItemType Directory -Force $ordner | Out-Null
Lauf $Setup '/S'
powershell -NoProfile -ExecutionPolicy Bypass -File "$ordner\server.ps1" anhalten
Remove-Item "$daten\zugang.json"
$ini = "$env:TEMP\server.ini"
powershell -NoProfile -ExecutionPolicy Bypass -File "$ordner\server.ps1" einrichten -Ergebnis $ini
$t = Get-Content $ini -Raw
if ($t -notmatch 'adresse=http://[0-9.]+:47800') { throw 'Keine Adresse für die letzte Seite.' }
$s = Ruf /status (Schluessel $t) '{}'
if ($s -notmatch 'verwalten') { throw "Der gezeigte Schlüssel geht nicht: $s" }
'Bestanden.'
