# Parser and argument-binding checks for scripts/sign-windows.ps1.
# Does not read .signing/secrets.env and does not sign anything.
$ErrorActionPreference = 'Stop'

$Root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$ScriptPath = Join-Path $Root 'scripts\sign-windows.ps1'
if (-not (Test-Path -LiteralPath $ScriptPath)) {
    throw "Cannot find $ScriptPath"
}

function Fail([string]$Message) { throw $Message }

$tokens = $null
$parseErrors = $null
$ast = [System.Management.Automation.Language.Parser]::ParseFile(
    $ScriptPath,
    [ref]$tokens,
    [ref]$parseErrors
)
if ($parseErrors -and $parseErrors.Count -gt 0) {
    throw "sign-windows.ps1 did not parse: $($parseErrors[0].Message)"
}
$definition = $ast.FindAll({
    param($node)
    $node -is [System.Management.Automation.Language.FunctionDefinitionAst] -and
        $node.Name -eq 'Get-DotEnvValue'
}, $true) | Select-Object -First 1
if (-not $definition) { throw 'Get-DotEnvValue was not found' }
Invoke-Expression $definition.Extent.Text

function Expect([string]$Name, [string]$Got, [string]$Want) {
    if ($Got -ne $Want) {
        throw "$Name expected [$Want] got [$Got]"
    }
}

Expect 'quoted comment' (Get-DotEnvValue '"change-me"   # omit when using OIDC federated credentials') 'change-me'
Expect 'empty quoted comment' (Get-DotEnvValue '""   # omit when using OIDC federated credentials') ''
Expect 'single quotes' (Get-DotEnvValue "'secret value'   # note") 'secret value'
Expect 'unquoted comment' (Get-DotEnvValue 'plain   # comment') 'plain'
Expect 'hash inside value' (Get-DotEnvValue 'abc#def') 'abc#def'
Expect 'spaces inside quotes' (Get-DotEnvValue '"Developer ID Application: Name (TEAM)"') 'Developer ID Application: Name (TEAM)'

# The script reports the refusal on the error stream. Continue, or Stop would
# turn that stream into a throw before the exit code can be checked.
$ErrorActionPreference = 'Continue'
$mixedText = & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $ScriptPath `
    program.exe 'Synaplan Desktop_1.0.0_x64-setup.exe' 2>&1 | Out-String
$mixedCode = $LASTEXITCODE
$ErrorActionPreference = 'Stop'
if ($mixedCode -eq 0) {
    throw "Signing a program and an installer together should fail."
}
if ($mixedText -notmatch 'Refusing to sign a program and an installer') {
    throw "The two paths did not both reach the script. Output: $mixedText"
}
if ($mixedText -match 'positional parameter cannot be found') {
    throw "The second path was not bound: $mixedText"
}

Write-Host 'sign-windows tests passed'
