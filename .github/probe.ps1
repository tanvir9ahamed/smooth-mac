$ErrorActionPreference = 'Continue'
Add-Type -ReferencedAssemblies System.Drawing,System.Windows.Forms @"
using System; using System.Text; using System.Threading; using System.Runtime.InteropServices; using System.Drawing; using System.Drawing.Imaging; using System.IO;
public static class P {
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr p, IntPtr a, string c, string t);
 [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
 [DllImport("user32.dll")] static extern bool GetLayeredWindowAttributes(IntPtr h, out uint k, out byte a, out uint f);
 [DllImport("user32.dll")] static extern IntPtr GetWindowLongPtr(IntPtr h, int i);
 [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
 [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
 [DllImport("user32.dll")] static extern bool ShowWindowAsync(IntPtr h, int c);
 [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
 [StructLayout(LayoutKind.Sequential)] public struct R { public int l,t,r,b; }
 public static IntPtr Bar() { IntPtr a=IntPtr.Zero; while((a=FindWindowEx(IntPtr.Zero,a,"Shell_TrayWnd",null))!=IntPtr.Zero){ uint pid; GetWindowThreadProcessId(a,out pid); try { if(System.Diagnostics.Process.GetProcessById((int)pid).ProcessName=="explorer") return a; } catch {} } return a; }
 public static string State() { var h=Bar(); uint k,f; byte a=255; bool l=GetLayeredWindowAttributes(h,out k,out a,out f); R r; GetWindowRect(h,out r); return "bar="+h+" visible="+IsWindowVisible(h)+" layered="+(((long)GetWindowLongPtr(h,-20)&0x80000)!=0)+" alpha="+(l?a.ToString():"-")+" rect="+r.l+","+r.t+","+r.r+","+r.b; }
 // How often Explorer's bar becomes visible, and how often anybody could see it.
 public static string Watch(int ms, bool poke) { int shown=0, seen=0, seenMs=0; bool was=false, wasSeen=false; var h=Bar(); var w=System.Diagnostics.Stopwatch.StartNew(); long last=0, p=0;
  while(w.ElapsedMilliseconds<ms){ if(poke && w.ElapsedMilliseconds-p>1000){ p=w.ElapsedMilliseconds; ShowWindowAsync(h,8); }
   bool v=IsWindowVisible(h); uint k,f; byte a=255; bool l=GetLayeredWindowAttributes(h,out k,out a,out f); bool s=v&&!(l&&a==0);
   if(v&&!was)shown++; if(s&&!wasSeen)seen++; if(s)seenMs+=(int)(w.ElapsedMilliseconds-last); last=w.ElapsedMilliseconds; was=v; wasSeen=s; Thread.Sleep(2);} return "shown "+shown+"x, seen "+seen+"x for "+seenMs+" ms of "+ms; }
 [DllImport("user32.dll")] static extern bool IsIconic(IntPtr h);
 [DllImport("user32.dll")] static extern bool IsZoomed(IntPtr h);
 [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h,int x,int y,int w,int e,bool r);
 [DllImport("user32.dll")] static extern bool EnumWindows(EP p, IntPtr l); delegate bool EP(IntPtr h, IntPtr l);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
 public static IntPtr Find(string part){ IntPtr f=IntPtr.Zero; EnumWindows(delegate(IntPtr h, IntPtr l){ var s=new StringBuilder(300); GetWindowText(h,s,300); if(IsWindowVisible(h)&&s.ToString().Contains(part)){ f=h; return false;} return true; },IntPtr.Zero); return f; }
 public static string Win(IntPtr h){ R r; GetWindowRect(h,out r); return (IsIconic(h)?"away":IsZoomed(h)?"max":"normal")+" "+r.l+","+r.t+","+r.r+","+r.b; }
 public static void Show(IntPtr h,int c){ ShowWindowAsync(h,c); Thread.Sleep(500); }
 public static void Right(int x,int y){ SetCursorPos(x,y); Thread.Sleep(120); mouse_event(8,0,0,0,IntPtr.Zero); Thread.Sleep(60); mouse_event(16,0,0,0,IntPtr.Zero); Thread.Sleep(400); }
 [DllImport("user32.dll")] static extern void keybd_event(byte k, byte s, uint f, IntPtr x);
 [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, uint d, IntPtr e);
 [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
 public static string Front(){ var h=GetForegroundWindow(); uint pid; GetWindowThreadProcessId(h,out pid); var s=new StringBuilder(99); GetClassName(h,s,99); try { return System.Diagnostics.Process.GetProcessById((int)pid).ProcessName+" "+s; } catch { return "nobody"; } }
 public static void Key(byte k){ keybd_event(k,0,0,IntPtr.Zero); Thread.Sleep(30); keybd_event(k,0,2,IntPtr.Zero); Thread.Sleep(50); }
 public static void Type(string t){ foreach(char c in t.ToUpper()) Key((byte)c); }
 public static void Click(int x,int y){ SetCursorPos(x,y); Thread.Sleep(120); mouse_event(2,0,0,0,IntPtr.Zero); Thread.Sleep(60); mouse_event(4,0,0,0,IntPtr.Zero); Thread.Sleep(200); }
 public static void Drag(int x,int y,int u,int v){ SetCursorPos(x,y); Thread.Sleep(150); mouse_event(2,0,0,0,IntPtr.Zero); for(int i=1;i<=25;i++){ SetCursorPos(x+(u-x)*i/25,y+(v-y)*i/25); Thread.Sleep(16);} Thread.Sleep(200); mouse_event(4,0,0,0,IntPtr.Zero); Thread.Sleep(900); }
 public static void Wheel(int n){ mouse_event(0x800,0,0,(uint)(n*120),IntPtr.Zero); Thread.Sleep(400); }
 public static void Chord(byte a, byte b){ keybd_event(a,0,0,IntPtr.Zero); Thread.Sleep(40); Key(b); keybd_event(a,0,2,IntPtr.Zero); Thread.Sleep(300); }
 public static void Mouse(int x,int y){ SetCursorPos(x,y); }
 public static void Shot(string name){ var b=System.Windows.Forms.Screen.PrimaryScreen.Bounds; using(var i=new Bitmap(b.Width,b.Height)){ using(var g=Graphics.FromImage(i)) g.CopyFromScreen(0,0,0,0,b.Size); var m=new MemoryStream(); var e=ImageCodecInfo.GetImageEncoders()[1]; var q=new EncoderParameters(1); q.Param[0]=new EncoderParameter(System.Drawing.Imaging.Encoder.Quality,70L); i.Save(m,e,q); var s=Convert.ToBase64String(m.ToArray()); Console.WriteLine("SHOTBEGIN "+name+" "+b.Width+"x"+b.Height); for(int k=0;k<s.Length;k+=2000) Console.WriteLine("B64 "+s.Substring(k,Math.Min(2000,s.Length-k))); Console.WriteLine("SHOTEND"); } }
}
"@
if (-not (Get-Process explorer -ea 0)) { Start-Process explorer; Start-Sleep 10 }
Get-Process explorer | ft Id,SessionId; "session " + (Get-Process -Id $PID).SessionId
[Environment]::OSVersion.Version.ToString()
"start: " + [P]::State(); [P]::Shot("windows")


$exe = "$PWD\target\release\smooth.exe"
$t = "[general]`nwelcomed = true`n[look]`nfinish = `"liquid`"`nglass = `"wallpaper`"`ntheme = `"dark`"`n[tools]`nscreenshot = `"screen`"`n[mac]`non = true`n[bar]`npins = [`"C:\\Windows\\System32\\notepad.exe`"]`n"
$d = "$env:LOCALAPPDATA\Smooth"; New-Item -Force -ItemType Directory $d | Out-Null
[IO.File]::WriteAllText("$d\config.toml", $t)
[IO.File]::WriteAllText("$env:RUNNER_TEMP\tray.ps1", @'
Add-Type -AssemblyName System.Windows.Forms,System.Drawing
$n = New-Object System.Windows.Forms.NotifyIcon
$n.Icon = [System.Drawing.SystemIcons]::Shield; $n.Text = "Probe tray app"; $n.Visible = $true
[System.Windows.Forms.Application]::Run()
'@)
$tray = Start-Process powershell -PassThru -WindowStyle Hidden -ArgumentList "-NoProfile","-ExecutionPolicy","Bypass","-File","$env:RUNNER_TEMP\tray.ps1"; Start-Sleep 4
$sh = New-Object -ComObject Shell.Application; $sh.MinimizeAll(); Start-Sleep 1
# The downloaded copy offers to install itself; Yes is the default button.
Start-Process $exe; Start-Sleep 3; [P]::Shot("setup"); "front: " + [P]::Front(); [P]::Key(0x0D); Start-Sleep 9
"installed: " + (Test-Path "$env:LOCALAPPDATA\Programs\Smooth\smooth.exe") + " desktop: " + (Test-Path "$([Environment]::GetFolderPath('Desktop'))\Smooth.lnk") + " entry: " + (Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Smooth -ea 0).DisplayVersion
Get-Process smooth -ea 0 | ft Id,Path; [P]::State(); [P]::Shot("mac")
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $w = $b.Width; $h = $b.Height

[P]::Click(764, 15); Start-Sleep 2; [P]::Shot("tray")
[P]::Click(887, 15); Start-Sleep 2; [P]::Shot("cc"); [P]::Right(690, 400); Start-Sleep 1; [P]::Shot("ccright"); [P]::Key(0x1B); [P]::Key(0x1B); Start-Sleep 1
[P]::Key(0x5B); Start-Sleep 2; [P]::Type("SCREENSHOT"); Start-Sleep 2; [P]::Key(0x0D); Start-Sleep 2; [P]::Shot("still")
$pics = "$([Environment]::GetFolderPath('MyPictures'))\Screenshots"
Get-ChildItem $pics -ea 0 | % { "picture: $($_.Name) $($_.Length)"; $i = [System.Drawing.Image]::FromFile($_.FullName); "size: $($i.Width)x$($i.Height)"; $px = ([System.Drawing.Bitmap]$i).GetPixel(8, 5); "corner: $px" }
Start-Sleep 6
[P]::Key(0x5B); Start-Sleep 2; [P]::Type("RECORD"); Start-Sleep 2; [P]::Key(0x0D); Start-Sleep 5
[P]::Click(542, 59); Start-Sleep 5; [P]::Shot("paused"); [P]::Click(542, 59); Start-Sleep 3; [P]::Shot("resumed")
[P]::Click(609, 59); Start-Sleep 2; [P]::Shot("saved")
Start-Process $exe "--quit" -Wait; Start-Sleep 4
Get-ChildItem "$([Environment]::GetFolderPath('MyVideos'))\Smooth" -ea 0 | % { "video: $($_.Name) $($_.Length)"; $f = $sh.Namespace($_.DirectoryName).ParseName($_.Name); "length: " + $sh.Namespace($_.DirectoryName).GetDetailsOf($f, 27) }
"after quit: " + [P]::State()
Start-Process "$env:LOCALAPPDATA\Programs\Smooth\smooth.exe" "--uninstall"; Start-Sleep 3; [P]::Shot("uninstall")
Get-ChildItem $d -Filter crash.txt | % { Get-Content $_.FullName }
Stop-Process $tray -ea 0; exit 0
