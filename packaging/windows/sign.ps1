# Signs files with an Authenticode code-signing certificate (SHA-256, with a timestamp) and checks
# each signature afterwards. Called by build.ps1 (paxon.exe, paxon-flexnet.exe) and by
# paxon.nsi (uninstaller, setup) when a certificate is configured.
#
# Configuration, from the environment:
#   SIGN_THUMBPRINT  SHA-1 thumbprint of the certificate in CurrentUser\My (for the Certum cloud
#                    certificate SimplySign Desktop must be running and logged in). Not set:
#                    nothing is signed, the script only says so.
#   SIGN_TIMESTAMP   RFC 3161 timestamp server (default http://time.certum.pl)
#   SIGNTOOL         path of signtool.exe (default: the newest x64 one of the Windows SDK)
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File packaging\windows\sign.ps1 <file> ...

param(
    [Parameter(Mandatory, ValueFromRemainingArguments)]
    [string[]] $Path
)

$ErrorActionPreference = 'Stop'

$thumbprint = $env:SIGN_THUMBPRINT
if (-not $thumbprint) {
    Write-Host "SIGN_THUMBPRINT not set: not signed: $($Path -join ', ')"
    exit 0
}
$timestamp = $env:SIGN_TIMESTAMP
if (-not $timestamp) { $timestamp = 'http://time.certum.pl' }

$signtool = $env:SIGNTOOL
if (-not $signtool) {
    $signtool = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\signtool.exe" `
        -ErrorAction SilentlyContinue |
        Sort-Object { [version]$_.Directory.Parent.Name } |
        Select-Object -Last 1 -ExpandProperty FullName
    if (-not $signtool) { throw 'signtool.exe not found: install the Windows SDK or set SIGNTOOL.' }
}

# Without the Cert: drive: started from PowerShell 7 (as makensis is from build.ps1), Windows
# PowerShell inherits its PSModulePath and cannot load the module behind it.
$store = New-Object System.Security.Cryptography.X509Certificates.X509Store 'My', 'CurrentUser'
$store.Open('ReadOnly')
try { $found = $store.Certificates.Find('FindByThumbprint', $thumbprint, $false).Count }
finally { $store.Close() }
if (-not $found) {
    throw "Certificate $thumbprint is not in CurrentUser\My (SimplySign Desktop logged in?)"
}

foreach ($file in $Path) {
    $file = (Resolve-Path -LiteralPath $file).Path
    & $signtool sign /q /fd SHA256 /tr $timestamp /td SHA256 /sha1 $thumbprint `
        /d Paxon /du https://www.paxon.app/ $file
    if ($LASTEXITCODE) { throw "signtool could not sign $file (exit code $LASTEXITCODE)." }

    # Valid, by this certificate, with a timestamp (/tw makes a missing one a warning, exit 2)
    & $signtool verify /q /pa /tw /sha1 $thumbprint $file > $null
    if ($LASTEXITCODE) { throw "$file is not validly signed with a timestamp (exit code $LASTEXITCODE)." }
    Write-Host "Signed: $file"
}
