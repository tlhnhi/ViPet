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

    # The licenses of the libraries inside the program require their texts to come along.
    $metadata = cargo metadata --format-version 1 --locked --filter-platform $target | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'cargo metadata failed.' }
    $used = cargo tree -p vipet --locked -e normal,no-proc-macro --target $target --prefix none --format '{p}' |
        ForEach-Object { ($_ -split ' ')[0..1] -join ' ' } | Sort-Object -Unique
    if ($LASTEXITCODE) { throw 'cargo tree failed.' }
    $notices = @('ViPet', '', (Get-Content LICENSE -Raw))
    $notices += 'ViPet includes the Rust standard library (MIT or Apache-2.0, https://www.rust-lang.org)', 'and these libraries:', ''
    foreach ($package in $metadata.packages | Sort-Object name) {
        if ($package.name -eq 'vipet' -or $used -notcontains "$($package.name) v$($package.version)") { continue }
        $texts = @(Get-ChildItem (Split-Path $package.manifest_path) -File | Where-Object Name -match '^(LICENSE|LICENCE|COPYING|NOTICE)')
        # Where there is a choice of licenses, ViPet uses MIT.
        $mit = @($texts | Where-Object Name -match 'MIT')
        if ($mit) { $texts = $mit }
        if (-not $texts) { throw "No license text found for $($package.name)." }
        $notices += ('=' * 70), "$($package.name) $($package.version) ($($package.license)) $($package.repository)", ''
        $notices += $texts | ForEach-Object { Get-Content $_.FullName -Raw -Encoding UTF8 }
    }
    [IO.File]::WriteAllLines((Join-Path $dist 'LICENSES.txt'), $notices)

    Get-ChildItem $dist -Filter *.exe | ForEach-Object { '{0}  {1}' -f (Get-FileHash $_.FullName).Hash.ToLower(), $_.Name } |
        Set-Content (Join-Path $dist 'SHA256SUMS.txt') -Encoding ascii
    Get-ChildItem $dist | ForEach-Object { '{0,-32} {1,8:N0} KB' -f $_.Name, ($_.Length / 1KB) }
} finally {
    $env:VIPET_CHARACTER = $before
    Pop-Location
}
