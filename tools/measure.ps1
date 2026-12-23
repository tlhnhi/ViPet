# Runs the release build and reports memory, CPU and movement.
# Usage: powershell -ExecutionPolicy Bypass -File tools\measure.ps1 [-Seconds 40] [-ShotDir folder]
# -ShotDir also saves small pictures of the screen area around the pet.
param([int]$Seconds = 40, [string]$ShotDir = '')
$ErrorActionPreference = 'Stop'

Add-Type -AssemblyName System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Native {
  [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
  [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string cls, IntPtr title);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out Rect rect);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr window, uint message, IntPtr w, IntPtr l);
}
'@
[void][Native]::SetThreadDpiAwarenessContext([IntPtr](-4))

$exe = Join-Path $PSScriptRoot '..\target\release\vipet.exe'
if ([Native]::FindWindow('ViPetWindow', [IntPtr]::Zero) -ne [IntPtr]::Zero) { throw 'ViPet is already running. Quit it first.' }
$p = Start-Process $exe -ArgumentList '--startup' -PassThru
$null = $p.Handle
try {
    Start-Sleep 2
    $window = [Native]::FindWindow('ViPetWindow', [IntPtr]::Zero)
    if ($window -eq [IntPtr]::Zero) { throw 'The ViPet window was not found.' }
    $p.Refresh()
    $cpu = $p.TotalProcessorTime.TotalMilliseconds
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $xs = @()
    $rect = New-Object Native+Rect
    for ($i = 0; $i -lt $Seconds; $i++) {
        [void][Native]::GetWindowRect($window, [ref]$rect)
        $xs += $rect.Left
        if ($ShotDir -and $i % 6 -eq 1) {
            $bitmap = New-Object Drawing.Bitmap ($rect.Right - $rect.Left), ($rect.Bottom - $rect.Top)
            $graphics = [Drawing.Graphics]::FromImage($bitmap)
            $graphics.CopyFromScreen($rect.Left, $rect.Top, 0, 0, $bitmap.Size)
            $bitmap.Save((Join-Path $ShotDir ('pet{0:00}.png' -f $i)))
            $graphics.Dispose(); $bitmap.Dispose()
        }
        Start-Sleep 1
    }
    $p.Refresh()
    $share = 100 * ($p.TotalProcessorTime.TotalMilliseconds - $cpu) / $clock.ElapsedMilliseconds
    'Program size:   {0:N2} MB' -f ((Get-Item $exe).Length / 1MB)
    'Memory:         {0:N1} MB working set, {1:N1} MB private' -f ($p.WorkingSet64 / 1MB), ($p.PrivateMemorySize64 / 1MB)
    'CPU:            {0:N2}% of one core, {1:N3}% of this PC' -f $share, ($share / [Environment]::ProcessorCount)
    'Window visible: {0}, at {1},{2} to {3},{4}' -f [Native]::IsWindowVisible($window), $rect.Left, $rect.Top, $rect.Right, $rect.Bottom
    'x each second:  {0}' -f ($xs -join ' ')
    [void][Native]::PostMessage($window, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) # WM_CLOSE
    'Closed cleanly: {0}' -f ($p.WaitForExit(3000) -and $p.ExitCode -eq 0)
} finally {
    if (-not $p.HasExited) { Stop-Process -Id $p.Id }
}
