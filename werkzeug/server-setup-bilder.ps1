# Clicks through Neurogram-Server-Setup.exe like a person and saves a picture of every page.
# Changes the machine: only for throwaway machines. Needs a desktop and administrator rights.
param([string]$Setup, [string]$Ordner)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
New-Item -ItemType Directory -Force $Ordner | Out-Null
function Bild([string]$name) {
    $f = [Windows.Forms.Screen]::PrimaryScreen.Bounds
    $b = New-Object Drawing.Bitmap $f.Width, $f.Height
    [Drawing.Graphics]::FromImage($b).CopyFromScreen(0, 0, 0, 0, $b.Size)
    $b.Save((Join-Path (Resolve-Path $Ordner) "$name.png"))
}
$tasten = New-Object -ComObject WScript.Shell
$p = Start-Process (Resolve-Path $Setup).Path -PassThru
Start-Sleep 5; Bild '1-willkommen'
$tasten.AppActivate($p.Id) | Out-Null; $tasten.SendKeys('{ENTER}')
Start-Sleep 4; Bild '2-einrichten'
# the page after the installation opens by itself or after "Next"
$ende = (Get-Date).AddMinutes(10)
do { Start-Sleep 3; try { $da = (Invoke-WebRequest -UseBasicParsing http://127.0.0.1:47800/gesund -TimeoutSec 3).StatusCode -eq 200 } catch { $da = $false } } until ($da -or (Get-Date) -gt $ende)
if (-not $da) { Bild 'fehler'; throw 'Der Server läuft nicht.' }
Start-Sleep 6; Bild '3-zugang'
if ($p.HasExited) { throw 'Das Setup hat sich vor der letzten Seite beendet.' }
$tasten.AppActivate($p.Id) | Out-Null; $tasten.SendKeys('{ENTER}')
if (-not $p.WaitForExit(20000)) { Bild 'fehler'; throw 'Das Setup lässt sich nicht beenden.' }
if ($p.ExitCode) { throw "Das Setup endet mit $($p.ExitCode)." }
'Bestanden.'
