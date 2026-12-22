# Neurogram server on Windows: sets up the background task, manages access keys, removes it.
# Neurogram-Server-Setup.exe installs this file next to ngr.exe and calls it; the entry
# "Neurogram-Server verwalten" in the start menu opens it as a small menu.
# Windows PowerShell 5.1; saved as UTF-8 with BOM, otherwise 5.1 garbles the umlauts.
param(
    [ValidateSet('menue', 'einrichten', 'anhalten', 'neu', 'stand', 'entfernen')][string]$Wahl = 'menue',
    [string]$Name = '',
    [ValidateSet('lesen', 'schreiben', 'verwalten')][string]$Rolle = 'schreiben',
    [string]$Ergebnis = ''   # einrichten: address and first key go into this file (for the setup's last page)
)
$ErrorActionPreference = 'Stop'
# the setup reads this script's output in the system's own code page
if ($Wahl -ne 'einrichten' -and $Wahl -ne 'anhalten') { [Console]::OutputEncoding = [Text.Encoding]::UTF8 }

$Aufgabe = 'Neurogram-Server'
$Ngr = Join-Path $PSScriptRoot 'ngr.exe'
$Daten = Join-Path $env:ProgramData 'Neurogram-Server'
$Port = 47800
$Seite = 'https://github.com/2ndSky95/neurogram'
$Deutsch = (Get-UICulture).TwoLetterISOLanguageName -eq 'de'
function T([string]$de, [string]$en) { if ($Deutsch) { $de } else { $en } }

function Ngr {
    $env:NEUROGRAM_DATEN = $Daten
    # what a program writes to its error output must not stop this script by itself
    $ErrorActionPreference = 'Continue'
    & $Ngr @args 2>&1 | ForEach-Object { "$_" }
}

function Test-Gesund {
    try {
        $a = [Net.HttpWebRequest]::Create("http://127.0.0.1:$Port/gesund")
        $a.Proxy = $null; $a.Timeout = 3000
        $a.GetResponse().Close(); $true
    } catch { $false }
}

function Get-Adresse {
    $ip = Get-NetRoute -DestinationPrefix '0.0.0.0/0' -ErrorAction SilentlyContinue | Sort-Object { $_.RouteMetric + $_.InterfaceMetric } |
        ForEach-Object { Get-NetIPAddress -InterfaceIndex $_.InterfaceIndex -AddressFamily IPv4 -ErrorAction SilentlyContinue } | Select-Object -First 1
    if ($ip) { "http://$($ip.IPAddress):$Port" } else { "http://$($env:COMPUTERNAME):$Port" }
}

function New-Schluessel([string]$n, [string]$r) {
    $aus = (Ngr zugang neu $n $r) -join "`n"
    if ($aus -match 'ng_[0-9a-f]{64}') { $Matches[0] } else { throw $aus }
}

function Stop-Server {
    if (Get-ScheduledTask -TaskName $Aufgabe -ErrorAction SilentlyContinue) { Stop-ScheduledTask -TaskName $Aufgabe }
    # only the server's own ngr.exe, never the one of the Neurogram app
    Get-Process ngr -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $Ngr } | ForEach-Object { $_ | Stop-Process -Force; $_.WaitForExit(10000) | Out-Null }
}

function Install-Server {
    $da = Get-ScheduledTask -TaskName $Aufgabe -ErrorAction SilentlyContinue
    if (-not $da -and (Get-NetTCPConnection -LocalPort $Port -State Listen -ErrorAction SilentlyContinue)) {
        throw (T "Auf Port $Port läuft schon ein anderes Programm, vielleicht ein früher gestarteter Neurogram-Server. Bitte zuerst beenden." "Another program already uses port $Port, maybe a Neurogram server started earlier. Please stop it first.")
    }
    Stop-Server
    New-Item -ItemType Directory -Force $Daten | Out-Null
    # The knowledge is for administrators and the service only: everybody else on this machine
    # needs a key like any other member. (S-1-5-19 LocalService, -18 System, -32-544 Administrators)
    # Any user may create folders here, so take over one that was already there.
    & icacls $Daten /setowner '*S-1-5-32-544' | Out-Null
    & icacls $Daten /reset | Out-Null
    & icacls $Daten /inheritance:r /grant '*S-1-5-19:(OI)(CI)M' '*S-1-5-18:(OI)(CI)F' '*S-1-5-32-544:(OI)(CI)F' | Out-Null
    if ($LASTEXITCODE) { throw "icacls: $LASTEXITCODE" }

    $schluessel = ''
    if (-not (Test-Path (Join-Path $Daten 'zugang.json'))) { $schluessel = New-Schluessel 'verwaltung' 'verwalten' }
    try {
        $was = New-ScheduledTaskAction -Execute $Ngr -Argument "server --port $Port --name `"$env:COMPUTERNAME`" --daten `"$Daten`"" -WorkingDirectory $Daten
        $wer = New-ScheduledTaskPrincipal -UserId 'S-1-5-19' -LogonType ServiceAccount
        $wie = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -StartWhenAvailable -ExecutionTimeLimit ([TimeSpan]::Zero) -RestartCount 999 -RestartInterval (New-TimeSpan -Minutes 1)
        Register-ScheduledTask -TaskName $Aufgabe -Action $was -Trigger (New-ScheduledTaskTrigger -AtStartup) -Principal $wer -Settings $wie -Force | Out-Null

        # private networks only: the server speaks http
        Remove-NetFirewallRule -Name $Aufgabe -ErrorAction SilentlyContinue
        New-NetFirewallRule -Name $Aufgabe -DisplayName 'Neurogram-Server' -Direction Inbound -Action Allow -Protocol TCP -LocalPort $Port -Program $Ngr `
            -RemoteAddress LocalSubnet, '10.0.0.0/8', '172.16.0.0/12', '192.168.0.0/16', '100.64.0.0/10' | Out-Null

        Start-ScheduledTask -TaskName $Aufgabe
        T 'Beim ersten Start wird das Suchmodell geladen. Das dauert ein paar Minuten.' 'The first start downloads the search model. This takes a few minutes.'
        $ende = (Get-Date).AddMinutes(15)
        while (-not (Test-Gesund)) {
            if ((Get-Date) -gt $ende) { throw (T "Der Server antwortet nicht. Meldungen stehen in $Daten\protokoll.log" "The server does not answer. See $Daten\protokoll.log") }
            Start-Sleep 2
        }
    } catch {
        # a key nobody has seen is of no use: the next try makes a new one
        if ($schluessel) { Stop-Server; Remove-Item (Join-Path $Daten 'zugang.json') -ErrorAction SilentlyContinue }
        throw
    }
    if ($Ergebnis) { [IO.File]::WriteAllText($Ergebnis, "[server]`r`nadresse=$(Get-Adresse)`r`nschluessel=$schluessel`r`n", [Text.Encoding]::Unicode) }
    T 'Der Server läuft.' 'The server is running.'
}

function Show-Neu([string]$n, [string]$r) {
    $k = New-Schluessel $n $r
    ''
    T "Zugang für '$n' angelegt. Diese Angaben weitergeben:" "Access for '$n' created. Pass this on:"
    ''
    "    $(T 'Adresse:  ' 'Address:')  $(Get-Adresse)"
    "    $(T 'Schlüssel:' 'Key:    ')  $k"
    ''
    T 'In Neurogram unter Einstellungen → Erweitert → Server beides eintragen. Der Schlüssel wird nur jetzt gezeigt.' 'Enter both in Neurogram under Settings → Advanced → Server. The key is shown only now.'
}

function Show-Stand {
    if (Test-Gesund) { T "Der Server läuft: $(Get-Adresse)" "The server is running: $(Get-Adresse)" }
    else { T "Der Server antwortet nicht. Meldungen stehen in $Daten\protokoll.log" "The server does not answer. See $Daten\protokoll.log" }
}

function Show-Menue {
    while ($true) {
        ''
        "Neurogram-Server  $(Get-Adresse)"
        ''
        T '  1  Gerät oder Kollegen hinzufügen' '  1  Add a device or a colleague'
        T '  2  Zugänge anzeigen' '  2  Show who has access'
        T '  3  Zugang entfernen' '  3  Remove an access'
        T '  4  Läuft der Server?' '  4  Is the server running?'
        T '  5  Neu starten' '  5  Restart'
        T '  6  Neue Version herunterladen' '  6  Download a new version'
        T '  0  Beenden' '  0  Quit'
        ''
        try {
            switch (Read-Host (T 'Nummer' 'Number')) {
                '1' {
                    $n = Read-Host (T 'Name (zum Beispiel laptop oder anna)' 'Name (for example laptop or anna)')
                    if ($n) {
                        $j = Read-Host (T "Darf '$n' auch Wissen hinzufügen und ändern? [j/n]" "May '$n' also add and change knowledge? [y/n]")
                        Show-Neu $n $(if ($j -match '^[jy]') { 'schreiben' } else { 'lesen' })
                    }
                }
                '2' { Ngr zugang liste }
                '3' { Ngr zugang liste; $n = Read-Host (T 'Welchen Namen entfernen?' 'Which name should be removed?'); if ($n) { Ngr zugang weg $n } }
                '4' { Show-Stand }
                '5' { Stop-Server; Start-ScheduledTask -TaskName $Aufgabe; T 'Neu gestartet.' 'Restarted.' }
                '6' { Start-Process "$Seite/releases/latest"; T 'Neurogram-Server-Setup.exe laden und ausführen. Wissen und Zugänge bleiben.' 'Download and run Neurogram-Server-Setup.exe. Knowledge and access keys stay.' }
                '0' { return }
                '' { return }
            }
        } catch { Write-Host $_.Exception.Message -ForegroundColor Yellow }
    }
}

$admin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $admin) {
    if ($Wahl -ne 'menue') { [Console]::Error.WriteLine((T 'Bitte als Administrator ausführen.' 'Please run as administrator.')); exit 1 }
    # the start menu entry opens without rights; Windows asks here
    try { Start-Process powershell.exe -Verb RunAs -ArgumentList "-NoProfile -ExecutionPolicy Bypass -File `"$PSCommandPath`"" } catch { }
    exit
}
try {
    switch ($Wahl) {
        'menue' { $Host.UI.RawUI.WindowTitle = 'Neurogram-Server'; Show-Menue }
        'einrichten' { Install-Server }
        'anhalten' { Stop-Server }
        'neu' { Show-Neu $Name $Rolle }
        'stand' { Show-Stand; if (-not (Test-Gesund)) { exit 1 } }
        'entfernen' {
            Stop-Server
            Unregister-ScheduledTask -TaskName $Aufgabe -Confirm:$false -ErrorAction SilentlyContinue
            Remove-NetFirewallRule -Name $Aufgabe -ErrorAction SilentlyContinue
        }
    }
} catch {
    [Console]::Error.WriteLine($_.Exception.Message)
    exit 1
}
