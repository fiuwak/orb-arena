param([ValidatePattern('^[a-zA-Z0-9_-]+$')][string]$Tag = 'test', [ValidatePattern('^\d+x\d+$')][string]$Resolution='1280x720')
$ErrorActionPreference = 'Stop'
Push-Location "$PSScriptRoot\.."
$old = $env:APPDATA
$localOnly = $env:ORB_LOOPBACK_ONLY
try {
    $env:ORB_CHECK = $Tag
    $env:ORB_LOOPBACK_ONLY = '1'
    $env:APPDATA = (New-Item -ItemType Directory -Force ".orb-check\$Tag").FullName
    & '.\tools\godot\Godot_v4.7.2-stable_win64_console.exe' --path . --script res://tools/check_game.gd --disable-vsync --audio-driver Dummy --resolution $Resolution
    if ($LASTEXITCODE) { throw "Godot exited with $LASTEXITCODE" }
} finally {
    $env:APPDATA = $old
    $env:ORB_LOOPBACK_ONLY = $localOnly
    Remove-Item Env:ORB_CHECK
    Pop-Location
}
