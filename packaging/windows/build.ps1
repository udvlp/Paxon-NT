# Builds the Windows packages in out/:
#   Paxon-<version>-windows-x64-setup.exe   NSIS installer (paxon.nsi; German, English, French, Spanish, Italian, Portuguese, Dutch)
#   Paxon-<version>-windows-x64.zip         the same files to unpack anywhere
# with paxon.exe (the window, x86_64), paxon-core.exe (the core, x86_64; the setup can set it up
# as a service), both small starters of paxon_nt.dll (the window and the core once),
# paxon-flexnet.exe (the 32-bit FlexNet helper, built for i686-pc-windows-msvc),
# README.txt and LICENSE.md. <version> is 4.0.0.4000 from
# the root Cargo.toml (packaging/version.ps1).
#
#   pwsh packaging/windows/build.ps1 [-NoBuild] [-Makensis <path to makensis.exe>]
#
# Needs: Rust with the target i686-pc-windows-msvc (rustup target add i686-pc-windows-msvc) and
# NSIS 3 (makensis from PATH, "Program Files (x86)\NSIS" or "Program Files\NSIS").
#
# The program needs nothing else at run time: forms (all languages), fonts, icons, version
# resource and the default sounds are built in (crates/paxon/build.rs,
# crates/services/src/sounds.rs).
#
# Signing: with SIGN_THUMBPRINT set (certificate thumbprint in CurrentUser\My; see sign.ps1)
# paxon.exe, paxon-core.exe, paxon_nt.dll, paxon-flexnet.exe, the uninstaller and the setup are signed. Without it nothing
# is signed and the packages are built all the same.

param(
    [switch]$NoBuild,
    [string]$Makensis
)
$ErrorActionPreference = 'Stop'

$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
. (Join-Path $PSScriptRoot '..\version.ps1')
$v = Get-PaxonVersion $root
$out = Join-Path $root 'out'
$stage = Join-Path $out 'stage\windows'
$files = Join-Path $stage 'Paxon'
$sign = Join-Path $PSScriptRoot 'sign.ps1'

if (-not $NoBuild) {
    # paxon.exe and paxon-core.exe are small starters of paxon_nt.dll (paxon_core::shared)
    cargo build --profile dist --locked -p paxon -p paxon-core -p paxon-shared --features paxon/shared,paxon-core/shared --manifest-path (Join-Path $root 'Cargo.toml')
    if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }
    # FlexNet helper: flxapi32.dll is 32-bit, so the helper is built for i686
    cargo build --profile dist --locked -p flexnet-helper --target i686-pc-windows-msvc --manifest-path (Join-Path $root 'Cargo.toml')
    if ($LASTEXITCODE -ne 0) { throw 'cargo build of paxon-flexnet (i686) failed (rustup target add i686-pc-windows-msvc?)' }
}
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root 'target' }
$exe = Join-Path $target 'dist\paxon.exe'
if (-not (Test-Path $exe)) { throw "missing $exe" }
$core = Join-Path $target 'dist\paxon-core.exe'
if (-not (Test-Path $core)) { throw "missing $core" }
$shared = Join-Path $target 'dist\paxon_nt.dll'
if (-not (Test-Path $shared)) { throw "missing $shared" }
$helper = Join-Path $target 'i686-pc-windows-msvc\dist\paxon-flexnet.exe'
if (-not (Test-Path $helper)) { throw "missing $helper" }

if (-not $Makensis) {
    $Makensis = @(
        (Get-Command makensis.exe -ErrorAction SilentlyContinue | ForEach-Object Source),
        "${env:ProgramFiles(x86)}\NSIS\makensis.exe",
        "$env:ProgramFiles\NSIS\makensis.exe"
    ) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
    if (-not $Makensis) { throw 'makensis.exe not found: install NSIS 3 or pass -Makensis' }
}

# Stage the files
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force $files | Out-Null
Copy-Item $exe $files
Copy-Item $core $files
Copy-Item $shared $files
Copy-Item $helper $files
Copy-Item (Join-Path $root 'LICENSE.md') $files
# the licenses of the console font IBM Plex Mono and the dialog font Selawik built into paxon.exe
Copy-Item (Join-Path $root 'resources\fonts\IBMPlexMono-LICENSE.txt') $files
Copy-Item (Join-Path $root 'resources\fonts\Selawik-LICENSE.txt') $files
# README with CRLF, for Notepad users
$readme = (Get-Content -Raw (Join-Path $PSScriptRoot '..\README.txt')).Replace('@VERSION@', $v.Display).Replace("`r`n", "`n").Replace("`n", "`r`n")
[IO.File]::WriteAllText((Join-Path $files 'README.txt'), $readme)

# License texts for the license page: UTF-8 with BOM and CRLF (without BOM NSIS reads them in
# the ANSI code page)
$licenses = Join-Path $stage 'license'
New-Item -ItemType Directory -Force $licenses | Out-Null
foreach ($lang in 'de', 'en', 'fr', 'es', 'it', 'pt', 'nl') {
    $text = [IO.File]::ReadAllText((Join-Path $PSScriptRoot "License-$lang.txt"), [Text.Encoding]::UTF8)
    $text = $text.Replace("`r`n", "`n").Replace("`n", "`r`n")
    [IO.File]::WriteAllText((Join-Path $licenses "License-$lang.txt"), $text, (New-Object Text.UTF8Encoding $true))
}

# Sign the programs (only with SIGN_THUMBPRINT)
& $sign (Join-Path $files 'paxon.exe') (Join-Path $files 'paxon-core.exe') (Join-Path $files 'paxon_nt.dll') (Join-Path $files 'paxon-flexnet.exe')

New-Item -ItemType Directory -Force $out | Out-Null
$setup = Join-Path $out "Paxon-$($v.Release)-windows-x64-setup.exe"
if (Test-Path $setup) { Remove-Item $setup }
$defines = @(
    "/DVersion=$($v.Major).$($v.Minor)",
    "/DBuild=$($v.Build)",
    "/DFullVersion=$($v.Full)",
    "/DReleaseVersion=$($v.Release)",
    "/DSourceDir=$files",
    "/DLicenseDir=$licenses",
    "/DOutFile=$setup"
)
if ($env:SIGN_THUMBPRINT) { $defines += "/DSignScript=$sign" }
& $Makensis /V2 /INPUTCHARSET UTF8 @defines (Join-Path $PSScriptRoot 'paxon.nsi')
if ($LASTEXITCODE -ne 0) { throw 'makensis failed' }
Write-Host "installer: $setup"

$zip = Join-Path $out "Paxon-$($v.Release)-windows-x64.zip"
if (Test-Path $zip) { Remove-Item $zip }
Compress-Archive -Path (Join-Path $files '*') -DestinationPath $zip
Write-Host "zip: $zip"
