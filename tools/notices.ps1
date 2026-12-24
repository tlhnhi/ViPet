# Writes the license texts that must come along with a ViPet program. Used by the package scripts.
param([string]$Package, [string]$Target, [string]$Out)
$ErrorActionPreference = 'Stop'
# The licenses of the libraries inside the program require their texts to come along.
$metadata = cargo metadata --format-version 1 --locked --filter-platform $Target | ConvertFrom-Json
if ($LASTEXITCODE) { throw 'cargo metadata failed.' }
$used = cargo tree -p $Package --locked -e normal,no-proc-macro --target $Target --prefix none --format '{p}' |
    ForEach-Object { ($_ -split ' ')[0..1] -join ' ' } | Sort-Object -Unique
if ($LASTEXITCODE) { throw 'cargo tree failed.' }
$notices = @('ViPet', '', (Get-Content LICENSE -Raw))
$notices += 'ViPet includes the Rust standard library (MIT or Apache-2.0, https://www.rust-lang.org)', 'and these libraries:', ''
foreach ($library in $metadata.packages | Sort-Object name) {
    $ours = $metadata.workspace_members -contains $library.id
    if ($ours -or $used -notcontains "$($library.name) v$($library.version)") { continue }
    $texts = @(Get-ChildItem (Split-Path $library.manifest_path) -File | Where-Object Name -match '^(LICENSE|LICENCE|COPYING|NOTICE)')
    # Where there is a choice of licenses, ViPet uses MIT.
    $mit = @($texts | Where-Object Name -match 'MIT')
    if ($mit) { $texts = $mit }
    # Some come with only a copyright file that names the MIT license. Its terms then follow.
    $terms = @()
    if (-not $texts -and $library.license -match 'MIT') {
        $texts = @(Get-ChildItem (Split-Path $library.manifest_path) -File | Where-Object Name -match '^COPYRIGHT')
        if ($texts) { $terms = 'The terms of the MIT license:', '', ((Get-Content LICENSE -Raw) -replace '(?s)^.*?(?=Permission is hereby granted)') }
    }
    if (-not $texts) { throw "No license text found for $($library.name)." }
    $notices += ('=' * 70), "$($library.name) $($library.version) ($($library.license)) $($library.repository)", ''
    $notices += $texts | ForEach-Object { Get-Content $_.FullName -Raw -Encoding UTF8 }
    $notices += $terms
}
[IO.File]::WriteAllLines($Out, [string[]]$notices)
