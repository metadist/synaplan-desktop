# Sign Synaplan Desktop for Windows so it can be distributed.
#
# Uses Azure Artifact Signing, the path chosen for this app: Microsoft holds
# the private key, and the certificate users see carries the validated legal
# name. This script never creates a self-signed certificate. A self-signed
# signature still says "Unknown publisher" and does not get past SmartScreen.
#
# Run it on Windows, from the repository root, after the installer exists:
#
#   powershell -ExecutionPolicy Bypass -File scripts\sign-windows.ps1 `
#     src-tauri\target\release\synaplan-desktop.exe `
#     src-tauri\target\release\bundle\nsis\Synaplan-Desktop-setup.exe
#
# Sign the program first and the installer second. The values come from
# .signing\secrets.env (see .signing\README.md). Nothing from that file is
# printed.

[CmdletBinding()]
param(
    [Parameter(Mandatory = $true, Position = 0)]
    [string[]]$Files
)

$ErrorActionPreference = 'Stop'
$ClientVersion = '1.0.95'
$TimestampUrl = 'http://timestamp.acs.microsoft.com'

function Fail([string]$Message) {
    Write-Error $Message
    exit 1
}

$Root = Split-Path -Parent $PSScriptRoot
$SecretsPath = Join-Path $Root '.signing\secrets.env'
if (-not (Test-Path -LiteralPath $SecretsPath)) {
    Fail "Missing $SecretsPath. Copy .signing\secrets.env.example and fill in the Azure Artifact Signing values. There is no certificate on this machine to fall back to."
}

$secrets = @{}
foreach ($line in Get-Content -LiteralPath $SecretsPath) {
    $trimmed = $line.Trim()
    if ($trimmed.Length -eq 0 -or $trimmed.StartsWith('#')) { continue }
    $eq = $trimmed.IndexOf('=')
    if ($eq -lt 1) { continue }
    $name = $trimmed.Substring(0, $eq).Trim()
    $value = $trimmed.Substring($eq + 1).Trim().Trim('"').Trim("'")
    $secrets[$name] = $value
}

$required = @(
    'TRUSTED_SIGNING_ENDPOINT',
    'TRUSTED_SIGNING_ACCOUNT_NAME',
    'TRUSTED_SIGNING_CERT_PROFILE_NAME',
    'AZURE_TENANT_ID',
    'AZURE_CLIENT_ID',
    'AZURE_CLIENT_SECRET'
)
$missing = @($required | Where-Object { -not $secrets.ContainsKey($_) -or [string]::IsNullOrWhiteSpace($secrets[$_]) })
if ($missing.Count -gt 0) {
    Fail ("Azure Artifact Signing is not ready. Empty in .signing\secrets.env: " + ($missing -join ', ') + ". Create the certificate profile after identity validation is Completed, give the signer the role Artifact Signing Certificate Profile Signer, and put its tenant, client id and secret here. This script will not self-sign.")
}

foreach ($file in $Files) {
    if (-not (Test-Path -LiteralPath $file)) {
        Fail "Cannot find $file"
    }
}

$tools = Join-Path $Root '.signing\windows\trusted-signing-client'
$dlib = Join-Path $tools 'bin\x64\Azure.CodeSigning.Dlib.dll'
if (-not (Test-Path -LiteralPath $dlib)) {
    New-Item -ItemType Directory -Force -Path $tools | Out-Null
    $nupkg = Join-Path $tools "microsoft.trusted.signing.client.$ClientVersion.nupkg"
    $url = "https://api.nuget.org/v3-flatcontainer/microsoft.trusted.signing.client/$ClientVersion/microsoft.trusted.signing.client.$ClientVersion.nupkg"
    Write-Host "Downloading the Artifact Signing client $ClientVersion"
    Invoke-WebRequest -Uri $url -OutFile $nupkg
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    [System.IO.Compression.ZipFile]::ExtractToDirectory($nupkg, $tools)
}
if (-not (Test-Path -LiteralPath $dlib)) {
    Fail "The Artifact Signing client did not contain $dlib"
}

$signtool = Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin' -Recurse -Filter signtool.exe -ErrorAction SilentlyContinue |
    Where-Object { $_.FullName -match '\\x64\\signtool.exe$' } |
    Sort-Object FullName -Descending |
    Select-Object -First 1 -ExpandProperty FullName
if (-not $signtool) {
    Fail "signtool.exe was not found. Install the Windows SDK."
}

$metadata = New-TemporaryFile
$metadataJson = @{
    Endpoint               = $secrets['TRUSTED_SIGNING_ENDPOINT']
    CodeSigningAccountName = $secrets['TRUSTED_SIGNING_ACCOUNT_NAME']
    CertificateProfileName = $secrets['TRUSTED_SIGNING_CERT_PROFILE_NAME']
} | ConvertTo-Json
Set-Content -LiteralPath $metadata -Value $metadataJson -Encoding ascii

$env:AZURE_TENANT_ID = $secrets['AZURE_TENANT_ID']
$env:AZURE_CLIENT_ID = $secrets['AZURE_CLIENT_ID']
$env:AZURE_CLIENT_SECRET = $secrets['AZURE_CLIENT_SECRET']

try {
    foreach ($file in $Files) {
        Write-Host "Signing $file"
        & $signtool sign /fd SHA256 /td SHA256 /tr $TimestampUrl /d "Synaplan Desktop" /dlib $dlib /dmdf $metadata $file
        if ($LASTEXITCODE -ne 0) {
            Fail "Signing failed for $file (signtool exit $LASTEXITCODE). The usual cause is an identity validation that is not Completed, or a signer without the Certificate Profile Signer role."
        }
        & $signtool verify /pa $file
        if ($LASTEXITCODE -ne 0) {
            Fail "The signature on $file does not verify."
        }
        Write-Host "Signed and verified: $file"
    }
}
finally {
    Remove-Item -LiteralPath $metadata -Force -ErrorAction SilentlyContinue
    Remove-Item Env:AZURE_CLIENT_SECRET -ErrorAction SilentlyContinue
}
