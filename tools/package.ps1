# Builds what a release needs into dist\: one program per character, license texts and checksums.
# Usage: powershell -ExecutionPolicy Bypass -File tools\package.ps1 [-Characters masked-lovebird]
param([string[]]$Characters = @('masked-lovebird', 'green-lovebird', 'euwing-lovebird'))
$ErrorActionPreference = 'Stop'
$Characters = $Characters -split ',' # With -File, a list arrives as one text.
$root = Split-Path $PSScriptRoot
$target = 'x86_64-pc-windows-msvc'
$before = $env:VIPET_CHARACTER
Push-Location $root
try {
    $dist = Join-Path $root 'dist'
    # Windows cannot delete a program that is running, but it can move it out of the way.
    $aside = Join-Path $root 'target\package\replaced'
    $null = New-Item -ItemType Directory $aside -Force
    Get-ChildItem $aside -File | Remove-Item -Force -ErrorAction SilentlyContinue
    Get-ChildItem $dist -Filter *.exe -ErrorAction SilentlyContinue |
        Move-Item -Destination { Join-Path $aside "$([guid]::NewGuid()).exe" }
    # The folder itself stays, because a running program can hold it open too.
    $null = New-Item -ItemType Directory $dist -Force
    Get-ChildItem $dist | Remove-Item -Recurse -Force
    foreach ($character in $Characters) {
        $env:VIPET_CHARACTER = $character
        # A folder of its own, because a running ViPet locks target\release\vipet.exe.
        cargo build --release --locked -p vipet --target $target --target-dir target\package
        if ($LASTEXITCODE) { throw "The build with $character failed." }
        Copy-Item "target\package\$target\release\vipet.exe" (Join-Path $dist "ViPet-$character.exe")
    }

    & (Join-Path $PSScriptRoot 'notices.ps1') -Package vipet -Target $target -Out (Join-Path $dist 'LICENSES.txt')

    Get-ChildItem $dist -Filter *.exe | ForEach-Object { '{0}  {1}' -f (Get-FileHash $_.FullName).Hash.ToLower(), $_.Name } |
        Set-Content (Join-Path $dist 'SHA256SUMS.txt') -Encoding ascii
    Get-ChildItem $dist | ForEach-Object { '{0,-32} {1,8:N0} KB' -f $_.Name, ($_.Length / 1KB) }
} finally {
    $env:VIPET_CHARACTER = $before
    Pop-Location
}
