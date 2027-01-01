param([Parameter(Mandatory=$true)][string]$Installer,[Parameter(Mandatory=$true)][string]$Output)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
public static class NativeSetupSmoke {
  public delegate bool EnumProc(IntPtr hwnd,IntPtr lParam);
  [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left,Top,Right,Bottom; }
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc fn, IntPtr param);
  [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr parent,EnumProc fn,IntPtr param);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd,out uint pid);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hwnd);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hwnd,out Rect r);
  [DllImport("user32.dll")] public static extern int GetWindowLong(IntPtr hwnd,int index);
  [DllImport("user32.dll")] public static extern int GetDlgCtrlID(IntPtr hwnd);
  [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr hwnd,StringBuilder s,int n);
  [DllImport("user32.dll",CharSet=CharSet.Unicode,SetLastError=true)] static extern IntPtr SendMessageTimeout(IntPtr hwnd,uint msg,UIntPtr wp,StringBuilder lp,uint flags,uint timeout,out UIntPtr result);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hwnd,uint msg,IntPtr wp,IntPtr lp);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hwnd,IntPtr dc,uint flags);
  public static IntPtr FindMain(int pid){ IntPtr result=IntPtr.Zero; EnumWindows((h,p)=>{uint i;GetWindowThreadProcessId(h,out i);if(i==(uint)pid&&IsWindowVisible(h)&&Class(h)=="#32770"){result=h;return false;}return true;},IntPtr.Zero);return result; }
  public static IntPtr[] Children(IntPtr parent){var items=new List<IntPtr>();EnumChildWindows(parent,(h,p)=>{items.Add(h);return true;},IntPtr.Zero);return items.ToArray();}
  public static string Text(IntPtr hwnd){var b=new StringBuilder(2048);UIntPtr result;SendMessageTimeout(hwnd,0x000D,(UIntPtr)2048,b,2,1000,out result);return b.ToString();}
  public static string Class(IntPtr hwnd){var s=new StringBuilder(128);GetClassName(hwnd,s,s.Capacity);return s.ToString();}
  public static Rect Bounds(IntPtr hwnd){Rect r;GetWindowRect(hwnd,out r);return r;}
  public static bool Intersects(Rect a,Rect b){return a.Left<b.Right&&a.Right>b.Left&&a.Top<b.Bottom&&a.Bottom>b.Top;}
}
'@
$installer = (Resolve-Path $Installer).Path
New-Item $Output -ItemType Directory -Force | Out-Null
foreach ($lang in @(@{Id=1049;Title='Время начать игру.';Status='Установка завершена';Run='Запустить лаунчер';Shortcut='Создать ярлык на рабочем столе';Finish='Готово'},@{Id=1033;Title='Time to play.';Status='Installation Complete';Run='Launch the launcher';Shortcut='Create desktop shortcut';Finish='Finish'})) {
    $process = Start-Process $installer -ArgumentList "/LANG=$($lang.Id)" -PassThru
    try {
        $found = $false
        $texts = @($lang.Title,$lang.Status,$lang.Run,$lang.Shortcut,$lang.Finish,'BlockEra Launcher','blockera.space')
        foreach ($attempt in 1..60) {
            Start-Sleep -Milliseconds 500
            $main = [NativeSetupSmoke]::FindMain($process.Id)
            if ($main -eq [IntPtr]::Zero) { continue }
            $controls = @([NativeSetupSmoke]::Children($main) | Where-Object { [NativeSetupSmoke]::IsWindowVisible($_) } | ForEach-Object {
                [pscustomobject]@{ Handle=$_; Text=([NativeSetupSmoke]::Text($_) -replace '&',''); Class=[NativeSetupSmoke]::Class($_); Style=[NativeSetupSmoke]::GetWindowLong($_,-16); Rect=[NativeSetupSmoke]::Bounds($_); Id=[NativeSetupSmoke]::GetDlgCtrlID($_) }
            })
            $missing = @($texts | Where-Object { $controls.Text -notcontains $_ })
            if ($missing.Count -eq 0) { $found=$true; break }
            # nsDialogs creates controls sequentially; do not capture half a page.
            if ($controls.Text -contains $lang.Title) { continue }
            # The payload-free fixture may leave the user on the completed install page.
            # Click an enabled Next if it exists; never click Cancel or uninstall anything.
            $next = $controls | Where-Object { $_.Id -eq 1 -and ($_.Style -band 0x08000000) -eq 0 } | Select-Object -First 1
            if ($next -and $next.Text -ne $lang.Finish) { [NativeSetupSmoke]::PostMessage($next.Handle,0x00F5,[IntPtr]::Zero,[IntPtr]::Zero) | Out-Null }
        }
        if (!$found) { throw "Missing finished controls in language $($lang.Id): $($missing -join ', ')" }
        Start-Sleep -Milliseconds 400
        $controls | ConvertTo-Json -Depth 4 | Set-Content (Join-Path $Output "controls-$($lang.Id).json")
        $picture = $controls | Where-Object { $_.Class -eq 'Static' -and ($_.Style -band 31) -eq 14 } | Sort-Object { ($_.Rect.Right-$_.Rect.Left)*($_.Rect.Bottom-$_.Rect.Top) } -Descending | Select-Object -First 1
        if (!$picture) { throw 'Portal bitmap is missing' }
        foreach ($text in $texts) {
            $visible = $controls | Where-Object { $_.Text -eq $text } | Select-Object -First 1
            if (!$visible) { throw "Missing visible control: $text ($($lang.Id))" }
            if ([NativeSetupSmoke]::Intersects($visible.Rect,$picture.Rect)) { throw "Portal image covers $text ($($lang.Id))" }
        }
        $bounds = [NativeSetupSmoke]::Bounds($main)
        $bmp = [System.Drawing.Bitmap]::new($bounds.Right-$bounds.Left,$bounds.Bottom-$bounds.Top)
        $graphics = [System.Drawing.Graphics]::FromImage($bmp); $dc=$graphics.GetHdc()
        $printed = [NativeSetupSmoke]::PrintWindow($main,$dc,2); $graphics.ReleaseHdc($dc)
        if ($printed) { $bmp.Save((Join-Path $Output "finish-$($lang.Id).png")) }
        $graphics.Dispose(); $bmp.Dispose()
        $button=$controls | Where-Object { $_.Class -eq 'Button' -and $_.Text -eq $lang.Finish } | Select-Object -First 1
        if (!$button -or $button.Id -eq 1) { throw 'Native localized child Finish button is missing' }
        [NativeSetupSmoke]::PostMessage($button.Handle,0x00F5,[IntPtr]::Zero,[IntPtr]::Zero) | Out-Null
        if (!$process.WaitForExit(10000)) { throw 'Native Finish button did not exit the installer' }
        if ($process.ExitCode -ne 0) { throw "Installer exit $($process.ExitCode)" }
        Write-Host "Native finish visible and localized; no overlap; successful Finish exit for $($lang.Id)."
    } finally { if (!$process.HasExited) { Stop-Process -Id $process.Id -Force } }
}
