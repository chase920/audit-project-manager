$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$workspace = (Get-Location).Path
$fixture = Join-Path $workspace ".npm-pin-verifier-test"
$packagePath = Join-Path $fixture "package.json"
$verifier = Join-Path $workspace "scripts/verify-npm-pins.ps1"

function Write-PackageFixture {
    param([hashtable]$Dependencies, [hashtable]$DevDependencies)
    $package = [ordered]@{
        name = "pin-verifier-fixture"
        version = "1.0.0"
        dependencies = $Dependencies
        devDependencies = $DevDependencies
    }
    [System.IO.File]::WriteAllText(
        $packagePath,
        ($package | ConvertTo-Json -Depth 6),
        [System.Text.UTF8Encoding]::new($false)
    )
}

try {
    New-Item -ItemType Directory -Path $fixture -Force | Out-Null
    Write-PackageFixture -Dependencies @{ react = "19.0.0"; "@tauri-apps/api" = "2.1.0" } -DevDependencies @{ typescript = "5.7.2" }
    & $verifier -PackagePath $packagePath

    $invalidVersions = @("^19.0.0", "~19.0.0", ">=19.0.0", "latest", "*", "workspace:*")
    foreach ($version in $invalidVersions) {
        Write-PackageFixture -Dependencies @{ react = $version } -DevDependencies @{}
        $rejected = $false
        try {
            & $verifier -PackagePath $packagePath
        }
        catch {
            $rejected = $true
        }
        if (-not $rejected) {
            throw "Dependency verifier accepted non-exact version '$version'."
        }
    }

    Write-PackageFixture -Dependencies @{} -DevDependencies @{}
    $emptyRejected = $false
    try {
        & $verifier -PackagePath $packagePath
    }
    catch {
        $emptyRejected = $true
    }
    if (-not $emptyRejected) {
        throw "Dependency verifier accepted an empty dependency set."
    }

    Write-Host "npm dependency pin verifier fixture tests passed."
}
finally {
    if (Test-Path -LiteralPath $fixture) {
        Remove-Item -LiteralPath $fixture -Recurse -Force
    }
}
