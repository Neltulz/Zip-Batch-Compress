[CmdletBinding()]
param(
    [string]$InnoCompiler,
    [switch]$SkipBuild
)

$ErrorActionPreference = 'Stop'
function Get-Sha256([string]$LiteralPath) {
    # Use the framework directly: pnpm can inherit PowerShell 7's module paths
    # when launching Windows PowerShell 5.1, which can hide Get-FileHash.
    $stream = [IO.File]::OpenRead($LiteralPath)
    $algorithm = [Security.Cryptography.SHA256]::Create()
    try { return [BitConverter]::ToString($algorithm.ComputeHash($stream)).Replace('-', '').ToLowerInvariant() }
    finally { $algorithm.Dispose(); $stream.Dispose() }
}
$repoRoot = Split-Path -Parent $PSScriptRoot
Push-Location -LiteralPath $repoRoot
try {
    $package = Get-Content -LiteralPath 'package.json' -Raw | ConvertFrom-Json
    $tauri = Get-Content -LiteralPath 'src-tauri\tauri.conf.json' -Raw | ConvertFrom-Json
    $version = $package.version
    if ($version -notmatch '^\d+\.\d+\.\d+$' -or $tauri.version -ne $version) {
        throw 'package.json and tauri.conf.json must have the same release version.'
    }
    $cargoMetadata = Get-Content -LiteralPath 'src-tauri\Cargo.toml' -Raw
    if ($cargoMetadata -notmatch ('(?m)^version = "' + [regex]::Escape($version) + '"\s*$')) {
        throw 'Cargo.toml must have the same release version.'
    }
    $resources = Join-Path $repoRoot 'src-tauri\resources\7zip'
    $distribution = Get-Content -LiteralPath (Join-Path $resources 'distribution.json') -Raw | ConvertFrom-Json
    foreach ($file in $distribution.files.PSObject.Properties) {
        $actualHash = Get-Sha256 (Join-Path $resources $file.Name)
        if ($actualHash -ne $file.Value) { throw "Bundled 7-Zip checksum mismatch: $($file.Name)" }
    }

    if (-not $InnoCompiler) {
        $compilerCommand = Get-Command ISCC.exe -ErrorAction SilentlyContinue
        if ($compilerCommand) { $InnoCompiler = $compilerCommand.Source }
        else {
            foreach ($candidate in @(
                "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
                "$env:ProgramFiles\Inno Setup 6\ISCC.exe",
                "$env:ProgramFiles\Inno Setup 7\ISCC.exe"
            )) {
                if (Test-Path -LiteralPath $candidate -PathType Leaf) { $InnoCompiler = $candidate; break }
            }
        }
    }
    if (-not $InnoCompiler -or -not (Test-Path -LiteralPath $InnoCompiler -PathType Leaf)) {
        throw 'Inno Setup 6.3 or later is required. Install it or pass -InnoCompiler with ISCC.exe path.'
    }
    if (-not $env:CARGO_TARGET_DIR) {
        $env:CARGO_TARGET_DIR = Join-Path $env:LOCALAPPDATA 'DragDropPaths\target'
    }
    if ($env:CARGO_BUILD_TARGET -and $env:CARGO_BUILD_TARGET -ne 'x86_64-pc-windows-msvc') {
        throw 'This release packages x64 Windows binaries; unset CARGO_BUILD_TARGET or use x86_64-pc-windows-msvc.'
    }
    $targetRoot = if ([IO.Path]::IsPathRooted($env:CARGO_TARGET_DIR)) {
        [IO.Path]::GetFullPath($env:CARGO_TARGET_DIR)
    } else {
        [IO.Path]::GetFullPath((Join-Path $repoRoot $env:CARGO_TARGET_DIR))
    }
    $env:CARGO_TARGET_DIR = $targetRoot
    if (-not $SkipBuild) {
        & pnpm tauri build --no-bundle
        if ($LASTEXITCODE -ne 0) { throw "Tauri build failed (exit $LASTEXITCODE)." }
    }
    $executableDirectory = if ($env:CARGO_BUILD_TARGET) { 'x86_64-pc-windows-msvc\release' } else { 'release' }
    $executable = Join-Path $targetRoot (Join-Path $executableDirectory 'drag-drop-paths.exe')
    if (-not (Test-Path -LiteralPath $executable -PathType Leaf)) { throw "Build executable missing: $executable" }
    $binaryVersion = (Get-Item -LiteralPath $executable).VersionInfo.ProductVersion
    if ($binaryVersion -ne $version -and $binaryVersion -ne "$version.0") {
        throw "Executable version $binaryVersion does not match release $version. Rebuild first."
    }
    $binaryStream = [IO.File]::OpenRead($executable)
    $binaryReader = New-Object IO.BinaryReader($binaryStream)
    try {
        $binaryStream.Position = 0x3c
        $peOffset = $binaryReader.ReadInt32()
        $binaryStream.Position = $peOffset
        if ($binaryReader.ReadUInt32() -ne 0x00004550 -or $binaryReader.ReadUInt16() -ne 0x8664) {
            throw 'The built executable is not a Windows x64 PE binary.'
        }
    }
    finally { $binaryReader.Dispose(); $binaryStream.Dispose() }

    $releaseRoot = Join-Path $repoRoot 'release'
    New-Item -ItemType Directory -Path $releaseRoot -Force | Out-Null
    # Unique staging keeps failed or repeated builds from mixing payloads.
    $stage = Join-Path $repoRoot ('.release-work\payload-' + [Guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $stage -Force | Out-Null
    Copy-Item -LiteralPath $executable -Destination (Join-Path $stage 'Zip Batch Compress.exe')
    Copy-Item -LiteralPath $resources -Destination (Join-Path $stage '7zip') -Recurse
    Copy-Item -LiteralPath (Join-Path $repoRoot 'LICENSE') -Destination (Join-Path $stage 'LICENSE.txt')
    Copy-Item -LiteralPath (Join-Path $repoRoot 'installer\INSTALL-NOTES.txt') -Destination (Join-Path $stage 'INSTALL-NOTES.txt')
    & $InnoCompiler "/DAppVersion=$version" "/DPayloadDir=$stage" "/DReleaseDir=$releaseRoot" (Join-Path $repoRoot 'installer\ZipBatchCompress.iss')
    if ($LASTEXITCODE -ne 0) { throw "Inno Setup compilation failed (exit $LASTEXITCODE)." }
    $installer = Join-Path $releaseRoot "Zip-Batch-Compress-$version-x64-Setup.exe"
    if (-not (Test-Path -LiteralPath $installer -PathType Leaf)) { throw 'Inno Setup did not produce the expected installer.' }
    $hash = Get-Sha256 $installer
    "$hash  $([IO.Path]::GetFileName($installer))" | Set-Content -LiteralPath ($installer + '.sha256') -Encoding ascii
    Write-Output "Installer: $installer"
    Write-Output "SHA-256: $hash"
    Write-Output "Payload: $stage"
}
finally {
    Pop-Location
}
