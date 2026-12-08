# Phase 0 spike: how long an app takes to show its window, and how its page
# loads. Starts the exe with WebView2's DevTools port open, polls for the
# first visible window of the process, then asks the page for its navigation
# timings (page-timing.mjs). Runs are cold or warm as the caller arranges.
#
# Usage: .\spike\start-timing.ps1 -Exe <app.exe> [-Port 9224] [-Runs 3]
param(
    [Parameter(Mandatory)] [string] $Exe,
    [int] $Port = 9224,
    [int] $Runs = 3
)
$ErrorActionPreference = 'Stop'
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class T {
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc f, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
}
"@
$name = [IO.Path]::GetFileNameWithoutExtension($Exe)
$timing = Join-Path $PSScriptRoot 'page-timing.mjs'
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-port=$Port"

for ($run = 1; $run -le $Runs; $run++) {
    Get-Process -Name $name -ErrorAction SilentlyContinue | Stop-Process -Force
    Start-Sleep -Milliseconds 800
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $proc = Start-Process -FilePath $Exe -PassThru
    $script:visible = $false
    while (-not $script:visible -and $clock.ElapsedMilliseconds -lt 20000) {
        [void][T]::EnumWindows({ param($h, $l)
            $wpid = 0; [void][T]::GetWindowThreadProcessId($h, [ref]$wpid)
            if ($wpid -eq $proc.Id -and [T]::IsWindowVisible($h)) { $script:visible = $true; return $false }
            $true }, [IntPtr]::Zero)
        if (-not $script:visible) { Start-Sleep -Milliseconds 20 }
    }
    $shown = $clock.ElapsedMilliseconds
    # Let the page finish before reading its timings.
    Start-Sleep -Seconds 8
    $page = node $timing $Port 2>&1
    "run ${run}: window visible after $shown ms; page $page"
}
Get-Process -Name $name -ErrorAction SilentlyContinue | Stop-Process -Force
Remove-Item Env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS
