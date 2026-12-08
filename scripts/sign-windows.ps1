# Sign Synaplan Desktop for Windows so it can be distributed.
#
# Uses Azure Artifact Signing: Microsoft holds the private key, and the
# certificate users see carries the validated legal name. This script never
# creates a self-signed certificate. A self-signed signature still says
# "Unknown publisher" and does not get past SmartScreen.
#
# Tauri calls this as the Windows sign hook (bundle.windows.signCommand), once
# per file, from the repository root. It signs the program after the bundle
# patch and before NSIS or WiX packages that copy, then signs the installer.
# Signing a program that is already sitting next to a finished installer does
# not change the copy inside the installer. Passing both paths in one run is
# rejected for that reason.
#
# Without .signing\secrets.env the hook leaves the file unsigned and exits 0,
# so a build that is not meant to be signed still finishes. An explicit run
# without those values stops instead.
#
# Checking an installer unpacks it with 7-Zip and verifies the program inside.
# signtool verify on the installer alone can pass while that program is unsigned.

[CmdletBinding()]
param(
    [switch]$Hook,

    [Parameter(Mandatory = $true, Position = 0, ValueFromRemainingArguments = $true)]
    [string[]]$Files
)

$ErrorActionPreference = 'Stop'
$ClientVersion = '1.0.95'
$TimestampUrl = 'http://timestamp.acs.microsoft.com'

function Fail([string]$Message) {
    Write-Error $Message
    exit 1
}

function Get-DotEnvValue([string]$Raw) {
    $value = $Raw.Trim()
    if ($value.Length -eq 0) { return '' }
    # A quote starts the value and the matching quote ends it. Anything after
    # that quote is a comment, not part of the credential. Trim() cannot do
    # this: it would keep the comment and, for an empty pair of quotes, leave
    # a non-empty string that passes the missing-value check.
    $quote = $value.Substring(0, 1)
    if ($quote -eq '"' -or $quote -eq "'") {
        $end = $value.IndexOf($quote, 1)
        if ($end -lt 1) {
            Fail 'A quoted value in .signing\secrets.env has no closing quote.'
        }
        return $value.Substring(1, $end - 1)
    }
    $comment = $value.IndexOf(' #')
    if ($comment -ge 0) {
        $value = $value.Substring(0, $comment)
    }
    return $value.Trim()
}

function Test-PackagedInstaller([string]$Path) {
    $name = [System.IO.Path]::GetFileName($Path)
    return ($name -like '*-setup.exe') -or ([System.IO.Path]::GetExtension($name) -eq '.msi')
}

function Find-SevenZip {
    $candidates = @()
    if ($env:ProgramFiles) {
        $candidates += (Join-Path $env:ProgramFiles '7-Zip\7z.exe')
    }
    if (${env:ProgramFiles(x86)}) {
        $candidates += (Join-Path ${env:ProgramFiles(x86)} '7-Zip\7z.exe')
    }
    foreach ($candidate in $candidates) {
        if (Test-Path -LiteralPath $candidate) {
            return $candidate
        }
    }
    $cmd = Get-Command 7z.exe -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    return $null
}

# 7-Zip unpacks the NSIS or MSI archive without running it. The program
# copied in at package time is what users install; the wrapper's own signature
# says nothing about that program.
function Assert-PackagedProgramSigned([string]$Installer, [string]$Signtool) {
    $sevenZip = Find-SevenZip
    if (-not $sevenZip) {
        Fail "7-Zip is required to check the program inside $Installer. signtool verify on the installer alone can pass while that program is unsigned. Install 7-Zip and run the build again."
    }
    $root = if ($env:PUBLIC) { $env:PUBLIC } else { Join-Path $env:SystemDrive 'Users\Public' }
    $dest = Join-Path $root ('synaplan-sign-check\' + [guid]::NewGuid().ToString('n'))
    New-Item -ItemType Directory -Force -Path $dest | Out-Null
    try {
        & $sevenZip x "-o$dest" -y -- $Installer > $null
        if ($LASTEXITCODE -ne 0) {
            Fail "7-Zip could not unpack $Installer, so the program inside it was not checked."
        }
        $programs = @(Get-ChildItem -LiteralPath $dest -Recurse -Filter *.exe -ErrorAction SilentlyContinue |
            Where-Object { $_.Name -notlike 'uninstall*' })
        if ($programs.Count -eq 0) {
            Fail "No program executable was found inside $Installer. The setup can verify while the program it installs is unsigned."
        }
        foreach ($program in $programs) {
            & $Signtool verify /pa $program.FullName > $null
            if ($LASTEXITCODE -ne 0) {
                Fail "The program inside $Installer is not signed ($($program.FullName)). Sign that program before NSIS or WiX packages it. tauri build does this when this script is the Windows sign hook, then signs the installer."
            }
        }
        Write-Host "The program inside $Installer is signed."
    }
    finally {
        Remove-Item -LiteralPath $dest -Recurse -Force -ErrorAction SilentlyContinue
    }
}

$packaged = @($Files | Where-Object { Test-PackagedInstaller $_ })
$others = @($Files | Where-Object { -not (Test-PackagedInstaller $_) })
if ($packaged.Count -gt 0 -and $others.Count -gt 0) {
    Fail "Refusing to sign a program and an installer in one run. The installer already holds the copy of the program from when it was built, and signing the other file does not change that copy. From the repository root, run tauri build: the Windows sign hook signs the program before packaging, then signs the installer and checks the program inside it."
}

$Root = Split-Path -Parent $PSScriptRoot
$SecretsPath = Join-Path $Root '.signing\secrets.env'
if (-not (Test-Path -LiteralPath $SecretsPath)) {
    if ($Hook) {
        Write-Host "Windows signing is not configured ($SecretsPath). Leaving $(@($Files) -join ', ') unsigned."
        exit 0
    }
    Fail "Missing $SecretsPath. Copy .signing\secrets.env.example and fill in the Azure Artifact Signing values. There is no certificate on this machine to fall back to."
}

$secrets = @{}
foreach ($line in Get-Content -LiteralPath $SecretsPath) {
    $trimmed = $line.Trim()
    if ($trimmed.Length -eq 0 -or $trimmed.StartsWith('#')) { continue }
    $eq = $trimmed.IndexOf('=')
    if ($eq -lt 1) { continue }
    $name = $trimmed.Substring(0, $eq).Trim()
    $secrets[$name] = Get-DotEnvValue $trimmed.Substring($eq + 1)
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
        if (Test-PackagedInstaller $file) {
            Assert-PackagedProgramSigned $file $signtool
        }
    }
}
finally {
    Remove-Item -LiteralPath $metadata -Force -ErrorAction SilentlyContinue
    Remove-Item Env:AZURE_CLIENT_SECRET -ErrorAction SilentlyContinue
}
