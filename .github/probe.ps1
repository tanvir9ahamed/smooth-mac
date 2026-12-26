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
 public static void Mouse(int x,int y){ SetCursorPos(x,y); }
 public static void Shot(string name){ var b=System.Windows.Forms.Screen.PrimaryScreen.Bounds; using(var i=new Bitmap(b.Width,b.Height)){ using(var g=Graphics.FromImage(i)) g.CopyFromScreen(0,0,0,0,b.Size); var m=new MemoryStream(); var e=ImageCodecInfo.GetImageEncoders()[1]; var q=new EncoderParameters(1); q.Param[0]=new EncoderParameter(System.Drawing.Imaging.Encoder.Quality,70L); i.Save(m,e,q); var s=Convert.ToBase64String(m.ToArray()); Console.WriteLine("SHOTBEGIN "+name+" "+b.Width+"x"+b.Height); for(int k=0;k<s.Length;k+=2000) Console.WriteLine("B64 "+s.Substring(k,Math.Min(2000,s.Length-k))); Console.WriteLine("SHOTEND"); } }
}
"@
if (-not (Get-Process explorer -ea 0)) { Start-Process explorer; Start-Sleep 10 }
Get-Process explorer | ft Id,SessionId; "session " + (Get-Process -Id $PID).SessionId
[Environment]::OSVersion.Version.ToString()
"start: " + [P]::State(); [P]::Shot("windows")
function Go($exe, $name, $toml) {
  $env:SMOOTH_HOME = "$env:RUNNER_TEMP\$name"; New-Item -Force -ItemType Directory $env:SMOOTH_HOME | Out-Null
  # Without a byte order mark.
  [IO.File]::WriteAllText("$env:SMOOTH_HOME\config.toml", $toml)
  $p = Start-Process $exe -PassThru; Start-Sleep 8
  "== $name running=$(-not $p.HasExited) " + [P]::State()
  "quiet: " + [P]::Watch(10000, $false)
  "poked: " + [P]::Watch(8000, $true)
  [P]::Mouse(500, 767); "edge: " + [P]::Watch(4000, $false); [P]::Mouse(500, 400)
  Start-Sleep 1; [P]::Shot($name)
  if ($name -like 'new*') { Set-Clipboard "Hello from the clipboard"; Start-Sleep 1; [P]::Shot("$name-copied") }
  "cpu seconds: " + (Get-Process -Id $p.Id -ea 0).CPU
  Start-Process $exe '--quit' -Wait; Start-Sleep 5
  "after quit: running=$(-not $p.HasExited) " + [P]::State()
  Get-ChildItem $env:SMOOTH_HOME -Recurse -Filter crash.txt | % { Get-Content $_.FullName }
}
$g = "[general]`nwelcomed = true`n"
Go "$PWD\old\smooth.exe" "old" $g
Go "$PWD\target\release\smooth.exe" "new" $g
Go "$PWD\target\release\smooth.exe" "new-mac" "$g`n[mac]`non = true`n"
Go "$PWD\target\release\smooth.exe" "new-top" "$g`n[bar]`nedge = `"top`"`n"
[P]::Shot("end")
exit 0
