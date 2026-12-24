# Builds one APK per character into dist-android/. GitHub runs this, see .github/workflows/android.yml.
# Needs PowerShell 7, Gradle, the Android SDK, ANDROID_NDK_HOME, and the Rust targets below.
# VIPET_KEYSTORE and VIPET_KEYSTORE_PASSWORD sign the APKs with the real key.
param(
    [string[]]$Characters = @('masked-lovebird', 'euwing-lovebird'),
    # x86_64 is for emulators.
    [string[]]$Abis = @('arm64-v8a', 'armeabi-v7a', 'x86_64')
)
$ErrorActionPreference = 'Stop'
$targets = @{
    'arm64-v8a' = 'aarch64-linux-android', 'aarch64-linux-android21-clang'
    'armeabi-v7a' = 'armv7-linux-androideabi', 'armv7a-linux-androideabi21-clang'
    'x86_64' = 'x86_64-linux-android', 'x86_64-linux-android21-clang'
}
$root = Split-Path $PSScriptRoot
$tools = (Get-Item "$env:ANDROID_NDK_HOME/toolchains/llvm/prebuilt/*/bin").FullName
Push-Location $root
try {
    $dist = Join-Path $root 'dist-android'
    if (Test-Path $dist) { Remove-Item $dist -Recurse -Force }
    $null = New-Item -ItemType Directory $dist
    $libraries = Join-Path $root 'android/app/src/main/jniLibs'
    foreach ($character in $Characters) {
        $env:VIPET_CHARACTER = $character
        foreach ($abi in $Abis) {
            $target, $linker = $targets[$abi]
            $name = $target.ToUpper().Replace('-', '_')
            Set-Item "env:CARGO_TARGET_${name}_LINKER" (Join-Path $tools $linker)
            # Newer phones load memory in pages of 16 KB.
            Set-Item "env:CARGO_TARGET_${name}_RUSTFLAGS" '-C link-arg=-Wl,-z,max-page-size=16384'
            cargo build --release --locked -p vipet-android --target $target
            if ($LASTEXITCODE) { throw "The build with $character for $abi failed." }
            $null = New-Item -ItemType Directory "$libraries/$abi" -Force
            Copy-Item "target/$target/release/libvipet_android.so" "$libraries/$abi/"
        }
        gradle -p android assembleRelease "-Pcharacter=$character" --console=plain
        if ($LASTEXITCODE) { throw "The app with $character failed." }
        Copy-Item 'android/app/build/outputs/apk/release/app-release.apk' "$dist/ViPet-$character.apk"
    }
    & (Join-Path $PSScriptRoot 'notices.ps1') -Package vipet-android -Target 'aarch64-linux-android' -Out (Join-Path $dist 'LICENSES.txt')
    Get-ChildItem $dist -Filter *.apk | ForEach-Object { '{0}  {1}' -f (Get-FileHash $_.FullName).Hash.ToLower(), $_.Name } |
        Set-Content (Join-Path $dist 'SHA256SUMS.txt') -Encoding ascii
    Get-ChildItem $dist | ForEach-Object { '{0,-32} {1,8:N0} KB' -f $_.Name, ($_.Length / 1KB) }
} finally {
    Pop-Location
}
