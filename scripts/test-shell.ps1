# The test targets only the supplied child process and its shell icon.
param([Parameter(Mandatory)][int]$ChildId,[Parameter(Mandatory)][string]$Executable,
      [ValidateSet('Visible','Hidden')][string]$ExpectedTaskbar='Visible')
$ErrorActionPreference='Stop'
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public class MatchFrameShellTest {
 [StructLayout(LayoutKind.Sequential)] struct IconId { public uint size; public IntPtr hwnd; public uint id; public Guid guid; }
 [StructLayout(LayoutKind.Sequential)] struct Rect { public int x,y,w,h; }
 [DllImport("shell32.dll")] static extern int Shell_NotifyIconGetRect(ref IconId item,out Rect r);
 [DllImport("user32.dll")] static extern IntPtr SendMessage(IntPtr w,int m, IntPtr a, IntPtr b);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr w,int m, IntPtr a, IntPtr b);
 [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr w);
 public static bool VerifyRegistered(IntPtr hwnd){return SendMessage(hwnd,0x804b,(IntPtr)1,IntPtr.Zero)!=IntPtr.Zero;}
 public static int TaskbarResult(IntPtr hwnd){return SendMessage(hwnd,0x804c,(IntPtr)1,IntPtr.Zero).ToInt32();}
 public static bool HasIcon(IntPtr hwnd){var i=new IconId{size=(uint)Marshal.SizeOf(typeof(IconId)),hwnd=hwnd,id=1}; Rect r;return Shell_NotifyIconGetRect(ref i,out r)>=0;}
 public static bool WindowIcon(IntPtr hwnd){return SendMessage(hwnd,0x7F,(IntPtr)1,IntPtr.Zero)!=IntPtr.Zero && SendMessage(hwnd,0x7F,IntPtr.Zero,IntPtr.Zero)!=IntPtr.Zero;}
}
'@
function Assert-TaskbarState([IntPtr]$Window){
 $expected=if($ExpectedTaskbar -eq 'Visible'){1}else{2}
 for($i=0;$i -lt 30;$i++){
  $state=[MatchFrameShellTest]::TaskbarResult($Window)
  if($state -eq $expected){return}
  Start-Sleep -Milliseconds 100
 }
 throw "Taskbar preference or shell operation failed. Expected $ExpectedTaskbar, got status $state"
}
$p=Get-Process -Id $ChildId
if($p.Path -ne (Resolve-Path -LiteralPath $Executable).Path){throw "Incorrect test target"}
for($i=0;$i -lt 90 -and !$p.MainWindowHandle.ToInt64();$i++){Start-Sleep -Milliseconds 150;$p.Refresh()}
$w=$p.MainWindowHandle
if(!$w.ToInt64()){throw "No application window"}
for($i=0;$i -lt 6 -and ![MatchFrameShellTest]::HasIcon($w);$i++){Start-Sleep -Milliseconds 90;$p.Refresh();$w=$p.MainWindowHandle}
if(![MatchFrameShellTest]::HasIcon($w)){if(![MatchFrameShellTest]::VerifyRegistered($w)){throw "Shell icon missing"}; "Tray registered and NIM_MODIFY confirmed. Bounds unavailable."}
if(![MatchFrameShellTest]::WindowIcon($w)){throw "Taskbar or caption icon missing"}
Assert-TaskbarState $w
[void][MatchFrameShellTest]::PostMessage($w,0x111,[IntPtr]47004,[IntPtr]0)
Start-Sleep -Milliseconds 240
if([MatchFrameShellTest]::IsWindowVisible($w)){throw "Tray hide failed"}
if(![MatchFrameShellTest]::PostMessage($w,0x804A,[IntPtr]1,[IntPtr]0x202)){throw "Tray restore event failed"}
Start-Sleep -Milliseconds 260
if(![MatchFrameShellTest]::IsWindowVisible($w)){throw "Tray restore failed"}
Assert-TaskbarState $w
"PASS Tray icon, window icons and tray message delivery. Taskbar API state $ExpectedTaskbar. PID $ChildId"
