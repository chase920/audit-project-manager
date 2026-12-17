param([string]$PackagePath = (Join-Path $PSScriptRoot "..\package.json"))

$ErrorActionPreference = "Stop"

$packagePath = [System.IO.Path]::GetFullPath($PackagePath)
$package = Get-Content -Raw -Path $packagePath | ConvertFrom-Json
$allDependencies = @()
if ($package.dependencies) { $allDependencies += $package.dependencies.PSObject.Properties }
if ($package.devDependencies) { $allDependencies += $package.devDependencies.PSObject.Properties }

if ($allDependencies.Count -eq 0) {
    throw "package.json does not declare any direct dependencies."
}

$unpinned = @($allDependencies | Where-Object { $_.Value -notmatch '^\d+\.\d+\.\d+([+-][0-9A-Za-z.-]+)?
if ($unpinned.Count -gt 0) {
    $names = ($unpinned | ForEach-Object { "$($_.Name)=$($_.Value)" }) -join ", "
    throw "Direct npm dependencies must use exact versions. Unpinned: $names"
}

Write-Host "Verified $($allDependencies.Count) exact direct npm dependency versions."
 })
if ($unpinned.Count -gt 0) {
    $names = ($unpinned | ForEach-Object { "$($_.Name)=$($_.Value)" }) -join ", "
    throw "Direct npm dependencies must use exact versions. Unpinned: $names"
}

Write-Host "Verified $($allDependencies.Count) exact direct npm dependency versions."
