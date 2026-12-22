$ErrorActionPreference = 'Continue'
[Environment]::OSVersion.Version; whoami; (Get-ItemProperty HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System).EnableLUA
New-Item -ItemType Directory C:\ngtest -Force | Out-Null; icacls C:\ngtest /grant "*S-1-5-32-545:(OI)(CI)F" | Out-Null
$t = "C:\ngpaket"; New-Item -ItemType Directory $t, "$env:LOCALAPPDATA\Neurogram" -Force | Out-Null
$k = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock'
New-Item $k -Force | Out-Null; Set-ItemProperty $k AllowDevelopmentWithoutDevLicense 1 -Type DWord
Add-Type -OutputAssembly "$t\app.exe" -OutputType ConsoleApplication -TypeDefinition @"
using System; using System.IO; using System.Text; using System.Diagnostics; using System.Runtime.InteropServices;
class P {
  [DllImport("kernel32.dll", CharSet=CharSet.Unicode)] static extern int GetCurrentPackageFamilyName(ref int l, StringBuilder s);
  static void Main(string[] a) {
    string d = @"C:\ngtest\"; int l = 300; var s = new StringBuilder(300); int r = GetCurrentPackageFamilyName(ref l, s);
    string w = a.Length > 0 ? a[0] : "ohne";
    string z = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData) + "\\Neurogram\\";
    string f = ""; try { File.WriteAllText(z + "app-" + w + ".txt", "x"); } catch (Exception e) { f = e.Message; }
    try { Directory.CreateDirectory(z + "..\\NgNeu-" + w); File.WriteAllText(z + "..\\NgNeu-" + w + "\\x.txt", "x"); } catch (Exception e) { f += e.Message; }
    bool hoch = new System.Security.Principal.WindowsPrincipal(System.Security.Principal.WindowsIdentity.GetCurrent()).IsInRole(System.Security.Principal.WindowsBuiltInRole.Administrator);
    var p = Process.Start(new ProcessStartInfo("cmd.exe", "/c echo x > \"" + z + "kind-" + w + ".txt\"") { UseShellExecute = false }); p.WaitForExit();
    File.WriteAllText(d + "bericht-" + w + ".txt", "admin " + hoch + " paket " + r + " " + s + " " + f + " in " + z);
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
$famR = (Get-AppxPackage Neurogram.Pakettest).PackageFamilyName; $famR
# the same as a packed and signed package
$t2 = 'C:\ngpaket2'; New-Item -ItemType Directory $t2 -Force | Out-Null; Copy-Item "$t\app.exe", "$t\logo.png" $t2
(Get-Content "$t\AppxManifest.xml" -Raw).Replace('Neurogram.Pakettest', 'Neurogram.Pakettest2') | Set-Content "$t2\AppxManifest.xml" -Encoding utf8
$sdk = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10*\x64" -Directory | Where-Object { Test-Path "$($_.FullName)\makeappx.exe" } | Select-Object -Last 1 -ExpandProperty FullName
& "$sdk\makeappx.exe" pack /d $t2 /p C:\ngpaket2.msix /o | Select-Object -Last 2
$c = New-SelfSignedCertificate -Type CodeSigningCert -Subject 'CN=Neurogram' -CertStoreLocation Cert:\LocalMachine\My
Export-Certificate $c -FilePath C:\ng.cer | Out-Null; Import-Certificate C:\ng.cer -CertStoreLocation Cert:\LocalMachine\TrustedPeople | Out-Null
& "$sdk\signtool.exe" sign /fd SHA256 /sm /sha1 $c.Thumbprint C:\ngpaket2.msix | Select-Object -Last 2
Add-AppxPackage C:\ngpaket2.msix
$famS = (Get-AppxPackage Neurogram.Pakettest2).PackageFamilyName; $famS
$exeS = (Get-AppxPackage Neurogram.Pakettest2).InstallLocation + '\app.exe'
Invoke-CommandInDesktopPackage -PackageFamilyName $famR -AppId App -Command "$t\app.exe" -Args 'R-hoch' -PreventBreakaway
Invoke-CommandInDesktopPackage -PackageFamilyName $famS -AppId App -Command $exeS -Args 'S-hoch' -PreventBreakaway
Start-Sleep 4
@"
Invoke-CommandInDesktopPackage -PackageFamilyName $famR -AppId App -Command '$t\app.exe' -Args 'R-normal' -PreventBreakaway
Invoke-CommandInDesktopPackage -PackageFamilyName $famS -AppId App -Command '$exeS' -Args 'S-normal' -PreventBreakaway
Start-Process 'shell:AppsFolder\$famS!App' -ArgumentList 'S-start'
whoami /groups | Select-String 'Label' | Set-Content C:\ngtest\bericht-aufgabe.txt
Start-Sleep 5
"@ | Set-Content C:\ngtest\aufgabe.ps1 -Encoding ascii
$a = New-ScheduledTaskAction -Execute powershell.exe -Argument '-NoProfile -ExecutionPolicy Bypass -File C:\ngtest\aufgabe.ps1'
$p = New-ScheduledTaskPrincipal -UserId "$env:USERDOMAIN\$env:USERNAME" -LogonType Interactive -RunLevel Limited
Register-ScheduledTask ngprobe -Action $a -Principal $p | Out-Null; Start-ScheduledTask ngprobe; Start-Sleep 15
(Get-ScheduledTaskInfo ngprobe).LastTaskResult; query user
'== Berichte'
Get-ChildItem C:\ngtest -Filter bericht* | ForEach-Object { $_.Name; Get-Content $_.FullName }
'== echte'; Get-ChildItem "$env:LOCALAPPDATA\Neurogram", "$env:LOCALAPPDATA\NgNeu*" | ForEach-Object FullName
'== private'; Get-ChildItem "$env:LOCALAPPDATA\Packages\Neurogram.Paket*\LocalCache\Local" -Recurse -File | ForEach-Object FullName
exit 0
