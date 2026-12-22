# Quitting, updating and removing on Windows with the real installer, clicked through like a person does.
# Pictures of the pages go to the folder given last.
# Changes the machine and uses the real user folder: only for throwaway machines. Administrator.
param([string]$Neu, [string]$Alt, [string]$Bilder)
$ErrorActionPreference = 'Stop'
$Neu = (Resolve-Path $Neu).Path; $Alt = (Resolve-Path $Alt).Path
New-Item -ItemType Directory -Force $Bilder | Out-Null; $Bilder = (Resolve-Path $Bilder).Path
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
public static class F {
  public delegate bool Jedes(IntPtr h, IntPtr p);
  [DllImport("user32")] static extern bool EnumWindows(Jedes f, IntPtr p);
  [DllImport("user32")] static extern bool EnumChildWindows(IntPtr h, Jedes f, IntPtr p);
  [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32")] static extern bool IsWindowEnabled(IntPtr h);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageTimeout(IntPtr h, uint m, IntPtr w, StringBuilder l, uint f, uint t, out IntPtr r);
  [DllImport("user32")] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32")] static extern IntPtr GetDlgItem(IntPtr h, int id);
  public static string Text(IntPtr h) { var s = new StringBuilder(2000); IntPtr r; SendMessageTimeout(h, 0xD, (IntPtr)2000, s, 2, 1000, out r); return s.ToString(); }
  static string Klasse(IntPtr h) { var s = new StringBuilder(300); GetClassName(h, s, 300); return s.ToString(); }
  public static List<IntPtr> Dialoge() { var l = new List<IntPtr>(); EnumWindows((h, p) => { if (IsWindowVisible(h) && Klasse(h) == "#32770" && Text(h).Contains("Neurogram")) l.Add(h); return true; }, IntPtr.Zero); return l; }
  public static List<IntPtr> Kinder(IntPtr d) { var l = new List<IntPtr>(); EnumChildWindows(d, (h, p) => { if (IsWindowVisible(h)) l.Add(h); return true; }, IntPtr.Zero); return l; }
  public static List<string> Sichtbar() { var l = new List<string>(); EnumWindows((h, p) => { if (IsWindowVisible(h) && Text(h).Contains("Neurogram") && Klasse(h) != "#32770") l.Add(Text(h)); return true; }, IntPtr.Zero); return l; }
  public static IntPtr Fenster(string titel) { var f = IntPtr.Zero; EnumWindows((h, p) => { if (IsWindowVisible(h) && Text(h) == titel) f = h; return true; }, IntPtr.Zero); return f; }
  public static IntPtr Knopf(IntPtr d, int id) { var h = GetDlgItem(d, id); return h != IntPtr.Zero && IsWindowVisible(h) && IsWindowEnabled(h) ? h : IntPtr.Zero; }
}
'@
$prog = "$env:ProgramFiles\Neurogram"; $ngr = "$prog\ngr.exe"; $app = "$prog\neurogram.exe"; $daten = "$env:LOCALAPPDATA\Neurogram"
$claude = "$HOME\.claude\settings.json"; $cursor = "$HOME\.cursor\mcp.json"; $notiz = "$HOME\Documents\Notizen\Haus.md"
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$befehl = "$env:LOCALAPPDATA\Microsoft\WindowsApps\neurogram.cmd"
$nr = 0
function Bild([string]$n) {
    $script:nr++; $f = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $b = New-Object Drawing.Bitmap $f.Width, $f.Height
    [Drawing.Graphics]::FromImage($b).CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save("$Bilder\$('{0:00}' -f $script:nr)-$n.png"); $b.Dispose()
}
function Fort([string]$t) {
    Bild 'fehler'
    $(
        foreach ($d in [F]::Dialoge()) { "Fenster: $([F]::Text($d))"; [F]::Kinder($d) | ForEach-Object { '   ' + [F]::Text($_) } }
        Laufend | ForEach-Object { "Läuft: $($_.ProcessId) $($_.CommandLine)" }
        Get-Content "$daten\protokoll.log" -Tail 20 -ErrorAction SilentlyContinue
    ) | Out-Host
    throw $t
}
function Gut([string]$t) { "OK  $t" }
function Warten([scriptblock]$auf, [string]$sonst, [int]$sek = 60) {
    $bis = (Get-Date).AddSeconds($sek)
    while ((Get-Date) -lt $bis) { $r = & $auf; if ($r) { return $r }; Start-Sleep -Milliseconds 300 }
    Fort $sonst
}
function Laufend { Get-CimInstance Win32_Process | Where-Object { $_.Name -in 'ngr.exe', 'neurogram.exe' -or $_.Name -like 'alt-?-ngr.exe' } }
# through cmd: this PowerShell takes a line on the error output for a failure of its own
function Antwortet { cmd /c "`"$ngr`" status >nul 2>nul"; $LASTEXITCODE -eq 0 }
function Lies([string]$p) { [IO.File]::ReadAllText($p) }
function Schreib([string]$p, [string]$t) { New-Item -ItemType Directory -Force (Split-Path $p) | Out-Null; [IO.File]::WriteAllText($p, $t) }
# presses a button of the dialog that has it: 1 = next, install, remove, finish; 6 = yes; 7 = no
function Druck([int]$id, [string]$was, [int]$sek = 90) {
    $d = Warten { [F]::Dialoge() | Where-Object { [F]::Knopf($_, $id) -ne [IntPtr]::Zero } | Select-Object -First 1 } "Kein Knopf für: $was" $sek
    Start-Sleep -Milliseconds 500; Bild $was
    # WM_COMMAND as if the button had been pressed: a simulated click is lost when the window is not in front
    [F]::PostMessage($d, 0x111, [IntPtr]$id, [F]::Knopf($d, $id)) | Out-Null
    Start-Sleep -Milliseconds 700
}
function Feld([string]$text) { Warten { foreach ($d in [F]::Dialoge()) { [F]::Kinder($d) | Where-Object { [F]::Text($_) -like $text } | Select-Object -First 1 } } "Nicht zu sehen: $text" 30 }
# ticks a box or picks a choice
function Haken([string]$text) {
    $h = Feld $text
    Warten { [F]::SendMessage($h, 0xF5, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; [F]::SendMessage($h, 0xF0, [IntPtr]::Zero, [IntPtr]::Zero) -eq [IntPtr]1 } "Lässt sich nicht wählen: $text" 10 | Out-Null
}
function Still([string]$datei) { $p = Start-Process $datei '/S' -PassThru -Wait; if ($p.ExitCode) { Fort "$datei endet mit $($p.ExitCode)" } }
# answers all pages up to the end of an installation
function Durch([System.Diagnostics.Process]$p, [string]$was) {
    # the last page offers to start the program: that is left on, as most people do
    foreach ($i in 1..8) { if ($p.HasExited) { break }; Druck 1 "$was-$i" 180 }
    if (-not $p.WaitForExit(30000)) { Fort "$was wird nicht fertig" }
}
function Eingetragen { (Lies $claude) -match 'ngr' -and (Lies $cursor) -match 'neurogram' -and (Get-ItemProperty $run -ErrorAction SilentlyContinue).Neurogram }
function Einrichten {
    '{"suchmodell":"","nachsortieren":false,"verlaeufe":false,"eingerichtet":true,"autostart":true,"updates":false,"sprache":"de","notizen":"' + ("$HOME\Documents\Notizen" -replace '\\', '\\') + '"}' | ForEach-Object { Schreib "$daten\einstellungen.json" $_ }
    & $ngr verbinden claude | Out-Null; & $ngr verbinden cursor | Out-Null
    if (-not (Test-Path $run)) { New-Item $run | Out-Null }
    Set-ItemProperty $run Neurogram "`"$app`" --hintergrund"
    if (-not (Eingetragen)) { Fort 'Es wurde nichts eingetragen' }
}
function Urzustand([string]$wann) {
    if ((Lies $claude) -replace '\s' -ne '{"model":"x"}') { Fort "$wann`: settings.json ist $(Lies $claude)" }
    if ((Lies $cursor) -replace '\s' -ne '{"mcpServers":{"anderer":{"command":"npx"}}}') { Fort "$wann`: mcp.json ist $(Lies $cursor)" }
    if ((Get-ItemProperty $run -ErrorAction SilentlyContinue).Neurogram) { Fort "$wann`: der Autostart ist noch da" }
    if (Test-Path $befehl) { Fort "$wann`: der Befehl neurogram ist noch da" }
    foreach ($k in 'HKCU:\Software\Microsoft\Windows\CurrentVersion\App Paths\neurogram.exe', 'HKCU:\Software\Classes\.ng', 'HKCU:\Software\Classes\Neurogram.Wissen', 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Neurogram', 'HKLM:\Software\Neurogram') { if (Test-Path $k) { Fort "$wann`: noch da: $k" } }
    foreach ($o in $prog, "$env:ProgramData\Neurogram", "$env:LOCALAPPDATA\app.neurogram.desktop") { if (Test-Path $o) { Get-ChildItem $o -Recurse | ForEach-Object FullName | Out-Host; Fort "$wann`: noch da: $o" } }
    if (Get-ChildItem "$env:ProgramData\Microsoft\Windows\Start Menu", "$env:APPDATA\Microsoft\Windows\Start Menu" -Recurse -Filter '*Neurogram*') { Fort "$wann`: noch im Startmenü" }
    if (Laufend) { Fort "$wann`: es läuft noch etwas" }
    if ((Lies $notiz) -ne '# Haus') { Fort "$wann`: die Notiz ist verändert" }
}

if (Test-Path $prog) { throw 'Hier gibt es Neurogram schon.' }
Remove-Item $daten -Recurse -Force -ErrorAction SilentlyContinue
Schreib $claude '{"model": "x"}'; Schreib $cursor '{"mcpServers": {"anderer": {"command": "npx"}}}'; Schreib $notiz '# Haus'

'== Doppelklick auf die neue Version über der bisherigen, während alles läuft'
Still $Alt; Einrichten
Start-Process $app '--hintergrund'; Warten { Antwortet } 'Die bisherige Version startet nicht' | Out-Null
$vorher = (Lies $claude), (Lies $cursor), (Get-ItemProperty $run -ErrorAction SilentlyContinue).Neurogram -join '|'
# between two releases both have the same number: then the installer would not take it for an update
Set-ItemProperty 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Neurogram' DisplayVersion '0.0.1'
$p = Start-Process $Neu -PassThru
Druck 1 'aktualisieren-willkommen'
$wahl = Feld '*alles behalten*'
if ([F]::SendMessage($wahl, 0xF0, [IntPtr]::Zero, [IntPtr]::Zero) -ne [IntPtr]1) { Fort 'Vorgeschlagen wird nicht, alles zu behalten' }
Durch $p 'aktualisieren'
if ($vorher -ne ((Lies $claude), (Lies $cursor), (Get-ItemProperty $run -ErrorAction SilentlyContinue).Neurogram -join '|')) { Fort 'Das Aktualisieren hat Einträge verändert' }
if (-not (Test-Path "$daten\neurogram.ng")) { Fort 'Das Wissen ist weg' }
Warten { Antwortet } 'Nach dem Aktualisieren läuft es nicht' | Out-Null
Gut 'Aktualisieren behält alles'

'== Beenden'
if (-not (Get-Process neurogram -ErrorAction SilentlyContinue)) { Start-Process $app '--hintergrund'; Start-Sleep 4 }
& $ngr stop
Warten { -not (Laufend) } 'Nach dem Beenden läuft noch etwas' 20 | Out-Null
$frage = "$env:TEMP\frage.txt"; Schreib $frage '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"recall","arguments":{"query":"Haus"}}}'
$a = cmd /c "`"$ngr`" mcp < `"$frage`"" | Out-String
if ($a -match '"isError":true' -or $a -notmatch 'Neurogram') { Fort "Das Werkzeug antwortet: $a" }
Start-Sleep 3
if (Laufend) { Fort 'Eine KI hat das beendete Neurogram wieder gestartet' }
Start-Process $app '--hintergrund'; Warten { Antwortet } 'Nach dem Öffnen läuft es nicht wieder' | Out-Null
Gut 'Beenden: nichts läuft mehr, erst das Öffnen startet es wieder'

'== Fenster per Befehl'
# the pages the windows show: each has a process of its own, which has to go with its window
function Seiten { @(Get-CimInstance Win32_Process | Where-Object { $_.Name -eq 'msedgewebview2.exe' -and $_.CommandLine -match 'app\.neurogram\.desktop' -and $_.CommandLine -match '--type=renderer' }).Count }
function Offen([string]$titel) { Warten { [F]::Fenster($titel) -ne [IntPtr]::Zero } "Fenster fehlt: $titel (zu sehen: $([F]::Sichtbar() -join ', '))" 30 | Out-Null }
function Zu([string]$titel) { [F]::PostMessage([F]::Fenster($titel), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Warten { [F]::Fenster($titel) -eq [IntPtr]::Zero } "Fenster bleibt: $titel" 20 | Out-Null }
Warten { Test-Path $befehl } 'Der Befehl neurogram wurde nicht angelegt' 20 | Out-Null
"Ordner des Befehls im Suchpfad: $([bool](($env:PATH -split ';') -like '*\Microsoft\WindowsApps*'))"
# as typed in a terminal; the file is named here in case this machine has the folder not on its path
cmd /c "`"$befehl`" -graph"; Offen 'Neurogram Grafik'; Bild 'befehl-graph'
# as typed under "Run"
Start-Process 'neurogram' '--reader'; Offen 'Neurogram Reader'
cmd /c "`"$befehl`" -settings"; Offen 'Neurogram Einstellungen'; Bild 'befehl-alle'
if (@(Get-Process neurogram).Count -ne 1) { Fort 'Ein zweites Programm läuft' }
$offen = Seiten; "Seiten mit drei Fenstern: $offen"
Zu 'Neurogram Grafik'; Zu 'Neurogram Reader'
Warten { (Seiten) -le $offen - 2 } "Geschlossene Fenster geben ihren Prozess nicht frei: $(Seiten) von $offen" 30 | Out-Null
"Seiten danach: $(Seiten)"
Gut 'Fenster per Befehl: öffnen, kein zweites Programm, Schließen gibt den Speicher frei'

'== Neu installieren und dabei „Deinstallieren“ wählen, dann doch alles behalten'
$p = Start-Process $Neu -PassThru
Druck 1 'neu-willkommen'
Haken 'Deinstalliere Neurogram*'
Druck 1 'neu-wahl'; Druck 1 'neu-deinstallieren'; Druck 6 'neu-gleich-wieder'
Durch $p 'neu'
if (-not (Eingetragen)) { Fort 'Einträge sind beim Neuinstallieren verloren gegangen' }
if (-not (Test-Path $app)) { Fort 'Das Programm fehlt' }
Warten { Antwortet } 'Nach dem Neuinstallieren läuft es nicht' | Out-Null
Gut 'Neu installieren behält alles'

'== Deinstallieren, während eine KI offen ist; das Wissen soll bleiben'
$ki = New-Object Diagnostics.Process; $ki.StartInfo = New-Object Diagnostics.ProcessStartInfo $ngr, 'mcp'; $ki.StartInfo.UseShellExecute = $false; $ki.StartInfo.RedirectStandardInput = $true; $ki.Start() | Out-Null
Start-Process "$prog\uninstall.exe"
Haken 'Auch mein gelerntes Wissen*'
Druck 1 'weg-frage'; Druck 7 'weg-wirklich'
Druck 1 'weg-fertig'
Warten { -not (Test-Path $prog) } 'Der Programmordner bleibt' 30 | Out-Null
Urzustand 'Mit Wissen'
if (-not (Test-Path "$daten\neurogram.ng")) { Fort 'Das Wissen ist weg, obwohl es bleiben sollte' }
Gut 'Deinstallieren: alles wie vorher, das Wissen ist noch da'

'== Wieder installieren: das Wissen ist da. Dann samt Wissen weg'
Still $Neu
if ((Lies "$daten\einstellungen.json") -notmatch '"eingerichtet":\s*false') { Fort 'Die neue Installation fragt nicht noch einmal' }
Einrichten
Start-Process $app '--hintergrund'; Warten { Antwortet } 'Es läuft nicht' | Out-Null
Start-Process "$prog\uninstall.exe"
Haken 'Auch mein gelerntes Wissen*'
Druck 1 'ganz-frage'; Druck 6 'ganz-wirklich'; Druck 1 'ganz-fertig'
Warten { -not (Test-Path $prog) } 'Der Programmordner bleibt' 30 | Out-Null
Urzustand 'Ohne Wissen'
if (Test-Path $daten) { Get-ChildItem $daten -Recurse | ForEach-Object FullName | Out-Host; Fort 'Vom Wissen ist noch etwas da' }
Gut 'Deinstallieren samt Wissen: nichts bleibt übrig'
'Alles in Ordnung.'
