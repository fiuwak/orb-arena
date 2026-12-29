param([string]$WixDir = '')
$ErrorActionPreference='Stop'
Push-Location "$PSScriptRoot\.."
try {
    $version = (Select-String '^version = "([0-9.]+)"' Cargo.toml).Matches[0].Groups[1].Value
    $work = (New-Item -ItemType Directory -Force '.orb-check\msi-build').FullName
    if (!$WixDir) {
        $WixDir = "$work\wix314"
        $zip = "$work\wix314-binaries.zip"
        if (!(Test-Path $zip)) {
            & curl.exe -fsSL --max-time 120 -o $zip 'https://github.com/wixtoolset/wix3/releases/download/wix3141rtm/wix314-binaries.zip'
            if ($LASTEXITCODE) {throw 'Cannot download WiX 3.14.1'}
        }
        if ((Get-FileHash $zip).Hash -ne '6AC824E1642D6F7277D0ED7EA09411A508F6116BA6FAE0AA5F2C7DAA2FF43D31') {throw 'WiX package mismatch'}
        Expand-Archive $zip $WixDir -Force
    }
    if (!(Test-Path '.godot\extension_list.cfg')) {
        New-Item -ItemType Directory -Force '.godot' | Out-Null
        'res://orb_arena.gdextension' | Set-Content -Encoding Ascii '.godot\extension_list.cfg'
    }
    New-Item -ItemType Directory -Force 'dist' | Out-Null
    $msi="dist\ORB-ARENA-$version-Win64.msi"
    & "$WixDir\candle.exe" -nologo -arch x64 "-dVersion=$version" -out "$work\orb.wixobj" tools\installer.wxs
    if ($LASTEXITCODE) {throw 'WiX compilation failed'}
    & "$WixDir\light.exe" -nologo -ext "$WixDir\WixUIExtension.dll" -cultures:ru-ru -spdb -out $msi "$work\orb.wixobj"
    if ($LASTEXITCODE) {throw 'WiX link failed'}
    Get-Item $msi | Select-Object FullName,Length
} finally {Pop-Location}
