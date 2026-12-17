$ErrorActionPreference = "Stop"

$workspace = $env:GITHUB_WORKSPACE
if ([string]::IsNullOrWhiteSpace($workspace)) {
    $workspace = (Get-Location).Path
}
$bundleRoot = Join-Path $workspace "src-tauri\target\release\bundle"
$nsisDirectory = Join-Path $bundleRoot "nsis"
$msiDirectory = Join-Path $bundleRoot "msi"

$executables = @()
$installers = @()
if (Test-Path $nsisDirectory) {
    $executables = @(Get-ChildItem -Path $nsisDirectory -Filter "*.exe" -File -Recurse)
}
if (Test-Path $msiDirectory) {
    $installers = @(Get-ChildItem -Path $msiDirectory -Filter "*.msi" -File -Recurse)
}

if ($executables.Count -eq 0) {
    throw "Windows NSIS build produced no .exe installer."
}
if ($installers.Count -eq 0) {
    throw "Windows MSI build produced no .msi installer."
}

$allArtifacts = @($executables) + @($installers)
$manifestPath = Join-Path $workspace "windows-artifact-checksums.txt"
$lines = foreach ($artifact in $allArtifacts) {
    if ($artifact.Length -le 0) {
        throw "Installer is empty: $($artifact.FullName)"
    }
    $hash = (Get-FileHash -Path $artifact.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    $relative = $artifact.FullName.Substring($workspace.Length).TrimStart([char[]]@('\', '/'))
    "$hash  $relative"
}
$lines | Set-Content -Path $manifestPath -Encoding utf8

if ($env:GITHUB_STEP_SUMMARY) {
    Add-Content -Path $env:GITHUB_STEP_SUMMARY -Value "### Windows installer verification"
    Add-Content -Path $env:GITHUB_STEP_SUMMARY -Value "- NSIS installers: $($executables.Count)"
    Add-Content -Path $env:GITHUB_STEP_SUMMARY -Value "- MSI installers: $($installers.Count)"
    Add-Content -Path $env:GITHUB_STEP_SUMMARY -Value "- SHA-256 manifest: windows-artifact-checksums.txt"
}

Write-Host "Verified $($executables.Count) NSIS and $($installers.Count) MSI installer(s)."
