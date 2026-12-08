# Phase 0 spike (REWRITE_PLAN.md section 10): make an app from Pake's
# prebuilt runtime template without a compiler. Copies the runtime exe and
# writes pake-runtime/{pake.json, app.json} next to it, as Pake's
# `runtime-template` feature reads them at launch.
#
# Usage:
#   .\spike\make-app.ps1 -Runtime <pake-runtime.exe> -Out <folder> -Name Twitch `
#       -Identifier app.nativy.spike.twitch -Url https://www.twitch.tv/ [-Block ads,trackers,cookies]
param(
    [Parameter(Mandatory)] [string] $Runtime,
    [Parameter(Mandatory)] [string] $Out,
    [Parameter(Mandatory)] [string] $Name,
    [Parameter(Mandatory)] [string] $Identifier,
    [Parameter(Mandatory)] [string] $Url,
    [string[]] $Block = @(),
    [int] $Width = 1200,
    [int] $Height = 780
)
$ErrorActionPreference = 'Stop'
$clock = [Diagnostics.Stopwatch]::StartNew()

New-Item -ItemType Directory -Force -Path (Join-Path $Out 'pake-runtime') | Out-Null
$exe = Join-Path $Out "$Name.exe"
Copy-Item -LiteralPath $Runtime -Destination $exe -Force

# Every field PakeConfig requires (no serde default), with the CLI's defaults.
$pake = [ordered]@{
    windows = @([ordered]@{
        url = $Url; url_type = 'web'
        hide_title_bar = $false; hide_window_decorations = $false
        fullscreen = $false; maximize = $false
        width = $Width; height = $Height; resizable = $true
        always_on_top = $false; dark_mode = $false
        disabled_web_shortcuts = $false; activation_shortcut = ''
        hide_on_close = $false; incognito = $false
        enable_wasm = $false; start_to_tray = $false
        title = $Name
    })
    # The runtime sets the user agent even when it is empty; these are the
    # defaults from Pake's pake.json template, as the CLI writes them.
    user_agent = [ordered]@{
        macos = 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15'
        linux = 'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15'
        windows = 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/147.0.0.0 Safari/537.36'
    }
    system_tray = [ordered]@{ macos = $false; linux = $false; windows = $false }
    system_tray_path = ''
    proxy_url = ''
    content_blocking = @($Block)
}
$app = [ordered]@{ identifier = $Identifier; productName = $Name }

$utf8 = New-Object System.Text.UTF8Encoding $false
[IO.File]::WriteAllText((Join-Path $Out 'pake-runtime\pake.json'), ($pake | ConvertTo-Json -Depth 5), $utf8)
[IO.File]::WriteAllText((Join-Path $Out 'pake-runtime\app.json'), ($app | ConvertTo-Json), $utf8)

$clock.Stop()
"Created $exe in $($clock.ElapsedMilliseconds) ms"
