# Builds the Windows 7 packages in out/:
#   Paxon-<version>-windows7-x86-setup.exe   NSIS installer (paxon.nsi with X86)
#   Paxon-<version>-windows7-x86.zip         the same files to unpack anywhere
# with paxon.exe, paxon-core.exe (starters of paxon_nt.dll) and paxon-flexnet.exe for 32-bit Windows 7 SP1 (they run on
# 64-bit Windows 7 and later as well), README.txt, LICENSE.md and the fonts' licenses.
#
#   pwsh packaging/windows/win7.ps1 [-OnlyBuild | -NoBuild] [-Makensis <path to makensis.exe>]
#
# -OnlyBuild ends after the programs are compiled, -NoBuild packs what is there (release.yml does
# the two in jobs of their own).
#
# Rust's i686-pc-windows-msvc target needs Windows 10. The programs are built for it and
# linked with YY-Thunks (Windows API functions newer than Windows 7, looked up at run time,
# with a fallback where Windows 7 lacks them) and VC-LTL5 (the C runtime of msvcrt.dll instead
# of the Universal CRT), both of the Chuyu-Team, MIT licensed, downloaded at pinned versions
# and checked against their SHA-256. windows-core (behind cpal and trash) imports
# CoTaskMemAlloc, CoTaskMemFree and CoCreateFreeThreadedMarshaler from combase.dll, which
# Windows 7 does not have; ole32.dll exports all three there, so the import is renamed in the
# finished programs and library. The script fails if they import a DLL outside the list below.
#
# Needs: Rust with the target i686-pc-windows-msvc, Visual Studio's C++ tools (dumpbin),
# 7-Zip (7z in PATH or in Program Files), NSIS 3. Signing as in build.ps1 (SIGN_THUMBPRINT).
# Builds in target\win7 (or $CARGO_TARGET_DIR\win7) to keep apart from the normal build.

param(
    [switch]$OnlyBuild,
    [switch]$NoBuild,
    [string]$Makensis
)
$ErrorActionPreference = 'Stop'

$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
. (Join-Path $PSScriptRoot '..\version.ps1')
$v = Get-PaxonVersion $root
$out = Join-Path $root 'out'
$stage = Join-Path $out 'stage\windows7'
$files = Join-Path $stage 'Paxon'
$sign = Join-Path $PSScriptRoot 'sign.ps1'
$base = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root 'target' }
$target = Join-Path $base 'win7'
$tools = Join-Path $target 'thunks'

$downloads = @(
    @{
        Name = 'YY-Thunks-Objs.zip'
        Url = 'https://github.com/Chuyu-Team/YY-Thunks/releases/download/v1.2.3/YY-Thunks-Objs.zip'
        Sha256 = '4dc68ec8784e0afed7284e4393aec672873608161c3a5ae52faf618875d95b81'
        Dir = 'yy'
    },
    @{
        Name = 'VC-LTL-Binary.7z'
        Url = 'https://github.com/Chuyu-Team/VC-LTL5/releases/download/v5.3.1/VC-LTL-Binary.7z'
        Sha256 = '7a18799ed3aa84a225610a5447a56bc534c5c98ccb8dec05caba0e3f633431ad'
        Dir = 'ltl'
    }
)

# The DLLs the programs may import: all of them are in Windows 7 SP1.
$allowed = @(
    'advapi32.dll', 'bcrypt.dll', 'cfgmgr32.dll', 'comctl32.dll', 'comdlg32.dll', 'crypt32.dll',
    'dwmapi.dll', 'gdi32.dll', 'hid.dll', 'imm32.dll', 'kernel32.dll', 'msvcrt.dll', 'ntdll.dll',
    'ole32.dll', 'oleaut32.dll', 'setupapi.dll', 'shell32.dll', 'shlwapi.dll',
    'uiautomationcore.dll', 'user32.dll', 'userenv.dll', 'uxtheme.dll', 'winmm.dll', 'wintrust.dll', 'ws2_32.dll', 'wtsapi32.dll'
)

if (-not $NoBuild) {
    $7z = @(
        (Get-Command 7z.exe -ErrorAction SilentlyContinue | ForEach-Object Source),
        "$env:ProgramFiles\7-Zip\7z.exe"
    ) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
    if (-not $7z) { throw '7z.exe not found: install 7-Zip' }

    # YY-Thunks and VC-LTL5
    New-Item -ItemType Directory -Force $tools | Out-Null
    foreach ($d in $downloads) {
        $file = Join-Path $tools $d.Name
        if (-not (Test-Path $file) -or (Get-FileHash -Algorithm SHA256 $file).Hash -ne $d.Sha256) {
            Invoke-WebRequest -Uri $d.Url -OutFile $file
        }
        $hash = (Get-FileHash -Algorithm SHA256 $file).Hash
        if ($hash -ne $d.Sha256) { throw "$($d.Name) has SHA-256 $hash, not $($d.Sha256)" }
        $dir = Join-Path $tools $d.Dir
        if (Test-Path $dir) { Remove-Item -Recurse -Force $dir }
        & $7z x -y -bso0 "-o$dir" $file
        if ($LASTEXITCODE) { throw "7z could not unpack $($d.Name)" }
    }
    $thunks = Join-Path $tools 'yy\objs\x86\YY_Thunks_for_Win7.obj'
    $crt = Join-Path $tools 'ltl\TargetPlatform\6.0.6000.0\lib\Win32'
    foreach ($p in $thunks, $crt) { if (-not (Test-Path $p)) { throw "missing $p" } }

    # Build
    $oldTarget = $env:CARGO_TARGET_DIR
    $env:CARGO_TARGET_DIR = $target
    $env:CARGO_TARGET_I686_PC_WINDOWS_MSVC_RUSTFLAGS = "-L native=$crt -C link-arg=$thunks"
    try {
        cargo build --profile dist --locked --target i686-pc-windows-msvc -p paxon --bin paxon -p paxon-core --bin paxon-core -p paxon-shared --lib --features paxon/shared,paxon-core/shared --manifest-path (Join-Path $root 'Cargo.toml')
        if ($LASTEXITCODE) { throw 'cargo build of paxon and paxon-core (Windows 7) failed' }
        cargo build --profile dist --locked --target i686-pc-windows-msvc -p flexnet-helper --manifest-path (Join-Path $root 'Cargo.toml')
        if ($LASTEXITCODE) { throw 'cargo build of paxon-flexnet (Windows 7) failed' }
    } finally {
        Remove-Item Env:\CARGO_TARGET_I686_PC_WINDOWS_MSVC_RUSTFLAGS
        $env:CARGO_TARGET_DIR = $oldTarget
    }
}
if ($OnlyBuild) { return }
$release = Join-Path $target 'i686-pc-windows-msvc\dist'
foreach ($f in 'paxon.exe', 'paxon-core.exe', 'paxon_nt.dll', 'paxon-flexnet.exe') {
    if (-not (Test-Path (Join-Path $release $f))) { throw "missing $(Join-Path $release $f)" }
}

$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$dumpbin = & $vswhere -latest -prerelease -products * -find 'VC\Tools\MSVC\**\bin\Hostx64\x86\dumpbin.exe' |
    Select-Object -First 1
if (-not $dumpbin) { throw 'dumpbin.exe not found: install the C++ tools of Visual Studio' }

# Stage the files
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force $files | Out-Null
Copy-Item (Join-Path $release 'paxon-flexnet.exe') $files

# combase.dll -> ole32.dll in the import table: the name's bytes, padded with zeros
# (paxon_nt.dll imports it, the window and the core in it; the starters may not)
$latin1 = [Text.Encoding]::Latin1
foreach ($exe in 'paxon.exe', 'paxon-core.exe', 'paxon_nt.dll') {
    $bytes = [IO.File]::ReadAllBytes((Join-Path $release $exe))
    $text = $latin1.GetString($bytes)
    $from = "combase.dll`0"
    $count = ([regex]::Matches($text, [regex]::Escape($from))).Count
    if ($count -gt 1) { throw "$exe names combase.dll $count times, not once" }
    if ($count -eq 1) {
        $at = $text.IndexOf($from)
        $to = $latin1.GetBytes("ole32.dll`0`0`0")
        [Array]::Copy($to, 0, $bytes, $at, $to.Length)
    } elseif ($exe -eq 'paxon_nt.dll') {
        throw 'paxon_nt.dll does not name combase.dll'
    }
    [IO.File]::WriteAllBytes((Join-Path $files $exe), $bytes)
}

# Only DLLs of Windows 7
foreach ($exe in 'paxon.exe', 'paxon-core.exe', 'paxon_nt.dll', 'paxon-flexnet.exe') {
    $imports = & $dumpbin /nologo /imports (Join-Path $files $exe)
    if ($LASTEXITCODE) { throw "dumpbin failed on $exe" }
    $dlls = $imports | Where-Object { $_ -match '^\s{4}(\S+\.dll)\s*$' } | ForEach-Object { $Matches[1].ToLowerInvariant() } |
        Sort-Object -Unique
    $foreign = $dlls | Where-Object { $_ -notin $allowed }
    if ($foreign) { throw "$exe imports DLLs Windows 7 may not have: $($foreign -join ', ')" }
    Write-Host "$exe imports: $($dlls -join ', ')"
}

Copy-Item (Join-Path $root 'LICENSE.md') $files
Copy-Item (Join-Path $root 'resources\fonts\IBMPlexMono-LICENSE.txt') $files
Copy-Item (Join-Path $root 'resources\fonts\Selawik-LICENSE.txt') $files
# README with CRLF, for Notepad users, and what is different in this build
$note = @'
Windows 7
---------
This build is for Windows 7 SP1 (32 or 64 bit) and later. It is the Windows
program built for 32-bit Windows, with substitutes for the functions Windows 7
lacks (YY-Thunks and VC-LTL5 of the Chuyu-Team, MIT License). Installed with
the Windows 7 setup it updates itself; unpacked from the zip, the program says
when there is a new release, and the new zip replaces the files. On Windows 10
and 11 take the x64 package.

'@
$readme = (Get-Content -Raw (Join-Path $PSScriptRoot '..\README.txt')).Replace('@VERSION@', $v.Display)
$readme = $readme.Replace("License`n-------`n", "$note" + "License`n-------`n")
if (-not $readme.Contains('Windows 7')) { throw 'README.txt: no place for the Windows 7 note' }
$readme = $readme.Replace("`r`n", "`n").Replace("`n", "`r`n")
[IO.File]::WriteAllText((Join-Path $files 'README.txt'), $readme)

# Sign the programs (only with SIGN_THUMBPRINT)
& $sign (Join-Path $files 'paxon.exe') (Join-Path $files 'paxon-core.exe') (Join-Path $files 'paxon_nt.dll') (Join-Path $files 'paxon-flexnet.exe')

# The setup: paxon.nsi with X86 (Program Files\Paxon NT, 32-bit registry view)
$licenses = Join-Path $stage 'license'
New-Item -ItemType Directory -Force $licenses | Out-Null
foreach ($lang in 'de', 'en', 'fr', 'es', 'it', 'pt', 'nl') {
    $text = [IO.File]::ReadAllText((Join-Path $PSScriptRoot "License-$lang.txt"), [Text.Encoding]::UTF8)
    $text = $text.Replace("`r`n", "`n").Replace("`n", "`r`n")
    [IO.File]::WriteAllText((Join-Path $licenses "License-$lang.txt"), $text, (New-Object Text.UTF8Encoding $true))
}
if (-not $Makensis) {
    $Makensis = @(
        (Get-Command makensis.exe -ErrorAction SilentlyContinue | ForEach-Object Source),
        "${env:ProgramFiles(x86)}\NSIS\makensis.exe",
        "$env:ProgramFiles\NSIS\makensis.exe"
    ) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
    if (-not $Makensis) { throw 'makensis.exe not found: install NSIS 3 or pass -Makensis' }
}
New-Item -ItemType Directory -Force $out | Out-Null
$setup = Join-Path $out "Paxon-$($v.Release)-windows7-x86-setup.exe"
if (Test-Path $setup) { Remove-Item $setup }
$defines = @(
    "/DVersion=$($v.Major).$($v.Minor)",
    "/DBuild=$($v.Build)",
    "/DFullVersion=$($v.Full)",
    "/DReleaseVersion=$($v.Release)",
    "/DSourceDir=$files",
    "/DLicenseDir=$licenses",
    "/DOutFile=$setup",
    '/DX86'
)
if ($env:SIGN_THUMBPRINT) { $defines += "/DSignScript=$sign" }
& $Makensis /V2 /INPUTCHARSET UTF8 @defines (Join-Path $PSScriptRoot 'paxon.nsi')
if ($LASTEXITCODE -ne 0) { throw 'makensis failed' }
Write-Host "installer: $setup"

$zip = Join-Path $out "Paxon-$($v.Release)-windows7-x86.zip"
if (Test-Path $zip) { Remove-Item $zip }
Compress-Archive -Path (Join-Path $files '*') -DestinationPath $zip
Write-Host "zip: $zip"
