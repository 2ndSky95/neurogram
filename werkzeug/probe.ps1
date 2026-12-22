$ErrorActionPreference = 'Continue'
[Environment]::OSVersion.Version; whoami; (Get-ItemProperty HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System).EnableLUA
$t = "$env:RUNNER_TEMP\paket"; New-Item -ItemType Directory $t, "$env:LOCALAPPDATA\Neurogram" -Force | Out-Null
$k = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock'
New-Item $k -Force | Out-Null; Set-ItemProperty $k AllowDevelopmentWithoutDevLicense 1 -Type DWord
Add-Type -OutputAssembly "$t\app.exe" -OutputType ConsoleApplication -TypeDefinition @"
using System; using System.IO; using System.Text; using System.Diagnostics; using System.Runtime.InteropServices;
class P {
  [DllImport("kernel32.dll", CharSet=CharSet.Unicode)] static extern int GetCurrentPackageFamilyName(ref int l, StringBuilder s);
  static void Main(string[] a) {
    string d = AppDomain.CurrentDomain.BaseDirectory; int l = 300; var s = new StringBuilder(300); int r = GetCurrentPackageFamilyName(ref l, s);
    string w = a.Length > 0 ? a[0] : "ohne";
    string z = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData) + "\\Neurogram\\";
    string f = ""; try { File.WriteAllText(z + "app-" + w + ".txt", "x"); } catch (Exception e) { f = e.Message; }
    var p = Process.Start(new ProcessStartInfo("cmd.exe", "/c echo x > \"" + z + "kind-" + w + ".txt\"") { UseShellExecute = false }); p.WaitForExit();
    File.WriteAllText(d + "bericht-" + w + ".txt", "paket " + r + " " + s + " " + f + " in " + z);
  }
}
"@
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
$fam = (Get-AppxPackage Neurogram.Pakettest).PackageFamilyName; $fam
'== A Invoke mit PreventBreakaway'
Invoke-CommandInDesktopPackage -PackageFamilyName $fam -AppId App -Command "$t\app.exe" -Args 'A' -PreventBreakaway; Start-Sleep 4
'== B Invoke ohne'
Invoke-CommandInDesktopPackage -PackageFamilyName $fam -AppId App -Command "$t\app.exe" -Args 'B'; Start-Sleep 4
'== C explorer AppsFolder'
Start-Process explorer.exe "shell:AppsFolder\$fam!App"; Start-Sleep 8
'== D Start-Process AppsFolder'
Start-Process "shell:AppsFolder\$fam!App" -ArgumentList D; Start-Sleep 6
'== Berichte'
Get-ChildItem $t -Filter bericht* | ForEach-Object { $_.Name; Get-Content $_.FullName }
'== echter Ordner'; Get-ChildItem "$env:LOCALAPPDATA\Neurogram" | ForEach-Object FullName
'== Paketordner'; Get-ChildItem "$env:LOCALAPPDATA\Packages\$fam" -Recurse | ForEach-Object FullName
'== Ereignisse'; Get-WinEvent -LogName 'Microsoft-Windows-AppModel-Runtime/Admin' -MaxEvents 10 -ErrorAction SilentlyContinue | ForEach-Object { $_.Message }
exit 0
