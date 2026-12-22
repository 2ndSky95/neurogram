# Desktop side of the Windows test: pictures of the real screen, visible windows, clicks on the
# icon next to the clock, and a stand-in for a game. Runs in Windows PowerShell 5.1.
param([string]$Was, [string]$Wert, [int]$Pid_)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
public static class W {
  public delegate bool Jedes(IntPtr h, IntPtr p);
  [StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Re, B; }
  [StructLayout(LayoutKind.Sequential)] public struct NID { public int cb; public IntPtr hWnd; public uint uID; public Guid g; }
  [DllImport("user32")] public static extern bool EnumWindows(Jedes f, IntPtr p);
  [DllImport("user32")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32")] public static extern int GetWindowThreadProcessId(IntPtr h, out int pid);
  [DllImport("user32", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32")] public static extern void mouse_event(uint f, uint x, uint y, uint d, UIntPtr e);
  [DllImport("user32")] public static extern bool SetProcessDPIAware();
  [DllImport("user32")] public static extern IntPtr GetForegroundWindow();
  [DllImport("shell32")] public static extern int Shell_NotifyIconGetRect(ref NID n, out R r);
  public static List<IntPtr> Von(int pid) { var l = new List<IntPtr>(); EnumWindows((h, p) => { int q; GetWindowThreadProcessId(h, out q); if (q == pid) l.Add(h); return true; }, IntPtr.Zero); return l; }
  public static string Titel(IntPtr h) { var s = new StringBuilder(300); GetWindowText(h, s, 300); return s.ToString(); }
  public static string Klasse(IntPtr h) { var s = new StringBuilder(300); GetClassName(h, s, 300); return s.ToString(); }
  public static void Klick(int x, int y) { SetCursorPos(x, y); System.Threading.Thread.Sleep(300); mouse_event(2, 0, 0, 0, UIntPtr.Zero); System.Threading.Thread.Sleep(60); mouse_event(4, 0, 0, 0, UIntPtr.Zero); }
}
'@
[W]::SetProcessDPIAware() | Out-Null
switch ($Was) {
  'bild' {
    $f = [Windows.Forms.Screen]::PrimaryScreen.Bounds
    $b = New-Object Drawing.Bitmap $f.Width, $f.Height
    [Drawing.Graphics]::FromImage($b).CopyFromScreen(0, 0, 0, 0, $b.Size)
    $b.Save($Wert)
  }
  # titles of the windows a person can see
  'sichtbar' { foreach ($h in [W]::Von($Pid_)) { if ([W]::IsWindowVisible($h) -and [W]::Titel($h)) { [W]::Titel($h) } } }
  # a window's own close button
  'zu' { foreach ($h in [W]::Von($Pid_)) { if ([W]::IsWindowVisible($h) -and [W]::Titel($h)) { [W]::PostMessage($h, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null } } }
  'symbol' {
    # Windows hides new icons behind the arrow: show ours, as a person would by dragging it out
    Get-ChildItem 'HKCU:\Control Panel\NotifyIconSettings' -ErrorAction SilentlyContinue |
      Where-Object { (Get-ItemProperty $_.PSPath).ExecutablePath -like '*neurogram.exe' } |
      ForEach-Object { Set-ItemProperty $_.PSPath IsPromoted 1 -Type DWord }
    Start-Sleep 2
    $h = [W]::Von($Pid_) | Where-Object { [W]::Klasse($_) -eq 'tray_icon_app' } | Select-Object -First 1
    if (-not $h) { throw 'Kein Symbol neben der Uhr.' }
    foreach ($id in 0..5) {
      $n = New-Object W+NID; $n.cb = [Runtime.InteropServices.Marshal]::SizeOf($n); $n.hWnd = $h; $n.uID = $id
      $r = New-Object W+R
      if ([W]::Shell_NotifyIconGetRect([ref]$n, [ref]$r) -eq 0 -and $r.Re -gt $r.L) {
        [W]::Klick([int](($r.L + $r.Re) / 2), [int](($r.T + $r.B) / 2))
        "maus $($r.L),$($r.T) bis $($r.Re),$($r.B)"
        exit 0
      }
    }
    'keine Stelle'
  }
  # the message Windows sends for such a click, where the icon has no place on the screen
  'symbol-nachricht' {
    $h = [W]::Von($Pid_) | Where-Object { [W]::Klasse($_) -eq 'tray_icon_app' } | Select-Object -First 1
    [W]::PostMessage($h, 6002, [IntPtr]::Zero, [IntPtr]0x201) | Out-Null
    [W]::PostMessage($h, 6002, [IntPtr]::Zero, [IntPtr]0x202) | Out-Null
  }
  # a program with a window that Neurogram has to take for a game because of its folder
  'spiel-bauen' {
    New-Item -ItemType Directory -Force (Split-Path $Wert) | Out-Null
    Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -OutputType WindowsApplication -OutputAssembly $Wert -TypeDefinition @'
using System.Drawing; using System.Windows.Forms;
static class S { static void Main() { var f = new Form { Text = "Testspiel", Width = 700, Height = 450, StartPosition = FormStartPosition.Manual, Left = 40, Top = 40, BackColor = Color.DarkSlateBlue }; f.Controls.Add(new Label { Text = "Testspiel", ForeColor = Color.White, Font = new Font("Segoe UI", 28), AutoSize = true, Left = 40, Top = 40 }); Application.Run(f); } }
'@
  }
  'nach-vorn' { [W]::Klick(500, 400) }
}
