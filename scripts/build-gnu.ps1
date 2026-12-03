#requires -Version 5.1
# Build and stage the three release binaries with the workspace-local native Rust SDK.
# .\scripts\build-gnu.ps1 -Offline
# .\scripts\build-gnu.ps1 -CargoArguments @('test', '--locked', '-p', 'pecofence-core', '--lib')
[CmdletBinding()]
param(
    [string] $SdkRoot = $env:GLASSGROUPS_BUILD_HOME,
    [string] $MingwBin = $env:GLASSGROUPS_MINGW_BIN,
    [string] $TargetDir = (Join-Path ([IO.Path]::GetTempPath()) 'pecofence-x64-target'),
    [string[]] $CargoArguments,
    [switch] $DebugBuild,
    [switch] $Offline
)

$ErrorActionPreference = 'Stop'
$repo = [IO.DirectoryInfo](Split-Path $PSScriptRoot -Parent)
if (!$SdkRoot) {
    for ($parent = $repo; $parent; $parent = $parent.Parent) {
        $candidate = Join-Path $parent.FullName '.build-tools\pecofence'
        if (Test-Path -LiteralPath (Join-Path $candidate 'x86_64-pc-windows-gnu\bin\rustc.exe')) {
            $SdkRoot = $candidate
            break
        }
    }
}
if (!$SdkRoot) { throw 'Set -SdkRoot to the directory containing x86_64-pc-windows-gnu and cargo-home.' }
$SdkRoot = (Get-Item -LiteralPath $SdkRoot).FullName
if (!$MingwBin) {
    $savedMingw = Join-Path $SdkRoot 'mingw-bin.txt'
    if (Test-Path -LiteralPath $savedMingw) {
        $MingwBin = (Get-Content -LiteralPath $savedMingw -Raw).Trim()
    } else {
        $MingwBin = Split-Path (Get-Command gcc.exe -ErrorAction Stop).Source -Parent
    }
}
$MingwBin = (Get-Item -LiteralPath $MingwBin).FullName
if (!(Test-Path -LiteralPath (Join-Path $MingwBin 'windres.exe'))) {
    throw "Set -MingwBin to an x64 MinGW-w64 bin directory with gcc and windres."
}

# GNU ld uses the system code page for its response files. Keep both driver and output paths ASCII.
# Only the junction lives in Temp; the verified SDK and crate sources remain in the workspace.
if ($SdkRoot -match '[^\x00-\x7F]') {
    $aliasPath = Join-Path ([IO.Path]::GetTempPath()) 'pecofence-x64-toolchain'
    if (!(Test-Path -LiteralPath $aliasPath)) {
        New-Item -ItemType Junction -Path $aliasPath -Target $SdkRoot | Out-Null
    } elseif ((Get-Item -LiteralPath $aliasPath).Target -ne $SdkRoot) {
        throw "The build junction $aliasPath already belongs to another directory. Select an ASCII SDK path."
    }
    $SdkRoot = $aliasPath
}
$TargetDir = [IO.Path]::GetFullPath($TargetDir)
if ($TargetDir -match '[^\x00-\x7F]') { throw 'Select an ASCII -TargetDir for the GNU linker.' }
$rust = Join-Path $SdkRoot 'x86_64-pc-windows-gnu'
$rustBin = Join-Path $rust 'bin'
$cargo = Join-Path $rustBin 'cargo.exe'
$mingwLib = Join-Path (Split-Path $MingwBin -Parent) 'lib'
$webview = Join-Path $repo.FullName 'third_party\webview2\WebView2Loader.x64.dll'
$runtime = Join-Path $TargetDir 'runtime'
$loader = Join-Path $runtime 'WebView2Loader.dll'
New-Item -Path $runtime -ItemType Directory -Force | Out-Null
if (!(Test-Path -LiteralPath $loader) -or (Get-FileHash -LiteralPath $loader).Hash -ne (Get-FileHash -LiteralPath $webview).Hash) {
    Copy-Item -LiteralPath $webview -Destination $loader
}
$flags = @(
    ('--sysroot=' + $rust)
    '-Clink-self-contained=yes'
    ('--remap-path-prefix=' + $repo.FullName + '=/source/glassgroups')
    ('--remap-path-prefix=' + $SdkRoot + '=/toolchain')
    ('--remap-path-prefix=' + $TargetDir + '=/build')
) -join [char]31
$vars = @{
    PATH = (@($rustBin, $MingwBin, $runtime, $env:PATH) -join ';')
    LIBRARY_PATH = (@($mingwLib, $env:LIBRARY_PATH) | Where-Object { $_ }) -join ';'
    CARGO_HOME = Join-Path $SdkRoot 'cargo-home'
    CARGO_TARGET_DIR = $TargetDir
    CARGO_ENCODED_RUSTFLAGS = $flags
    CARGO_ENCODED_RUSTDOCFLAGS = $flags
}
if ($Offline) { $vars['CARGO_NET_OFFLINE'] = 'true' }
$original = @{}
Push-Location -LiteralPath $repo.FullName
try {
    foreach ($key in $vars.Keys) {
        $original[$key] = [Environment]::GetEnvironmentVariable($key)
        [Environment]::SetEnvironmentVariable($key, $vars[$key], 'Process')
    }
    if ($CargoArguments) {
        & $cargo @CargoArguments
        if ($LASTEXITCODE -ne 0) { throw "Cargo exited with code $LASTEXITCODE." }
        return
    }
    $options = @('build', '--locked')
    $profile = 'debug'
    if (!$DebugBuild) {
        $options += '--release'
        $profile = 'release'
    }
    & $cargo @options -p pecofence -p pecofence-watchdog
    if ($LASTEXITCODE -ne 0) { throw 'App or watchdog build failed.' }
    # The CLI enables schemars features that are unnecessary in the GUI.
    & $cargo @options -p pecofence-cli
    if ($LASTEXITCODE -ne 0) { throw 'CLI build failed.' }
    $source = Join-Path $TargetDir $profile
    $out = Join-Path $repo.FullName "target\$profile"
    New-Item -Path $out -ItemType Directory -Force | Out-Null
    $ship = Join-Path $TargetDir "ship\$profile"
    if (!$DebugBuild) { New-Item -Path $ship -ItemType Directory -Force | Out-Null }
    foreach ($name in 'pecofence.exe', 'pecofence-watchdog.exe', 'pecofence-cli.exe') {
        $binary = Join-Path $source $name
        if (!$DebugBuild) {
            # The GNU target embeds DWARF in the executable. Keep Cargo's symbolized copy for debugging.
            $forShipping = Join-Path $ship $name
            & (Join-Path $MingwBin 'strip.exe') --preserve-dates --strip-unneeded -o $forShipping $binary
            if ($LASTEXITCODE -ne 0) { throw "Cannot strip $name." }
            $binary = $forShipping
        }
        Copy-Item -LiteralPath $binary -Destination (Join-Path $out $name)
    }
    Copy-Item -LiteralPath $loader -Destination (Join-Path $out 'WebView2Loader.dll')
    Copy-Item -LiteralPath (Join-Path $repo.FullName 'third_party\webview2\LICENSE.txt') -Destination (Join-Path $out 'LICENSE-WebView2Loader.txt')
    Write-Output "Built x64 binaries in $out"
} finally {
    foreach ($key in $original.Keys) {
        [Environment]::SetEnvironmentVariable($key, $original[$key], 'Process')
    }
    Pop-Location
}
