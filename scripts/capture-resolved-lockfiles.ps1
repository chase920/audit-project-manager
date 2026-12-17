$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$workspace = (Get-Location).Path
$npmLock = Join-Path $workspace "package-lock.json"
$cargoLock = Join-Path $workspace "src-tauri/Cargo.lock"
if (-not (Test-Path -LiteralPath $npmLock -PathType Leaf)) {
    throw "npm did not generate package-lock.json; dependency resolution cannot be captured."
}
if (-not (Test-Path -LiteralPath $cargoLock -PathType Leaf)) {
    throw "Cargo did not generate src-tauri/Cargo.lock; dependency resolution cannot be captured."
}

# Confirm Cargo can consume the generated lockfile without changing the resolution.
cargo metadata --locked --format-version 1 --manifest-path src-tauri/Cargo.toml --no-deps | Out-Null
if ($LASTEXITCODE -ne 0) {
    throw "cargo metadata --locked rejected the generated Cargo.lock."
}

$destination = Join-Path $workspace "resolved-dependencies"
New-Item -ItemType Directory -Path $destination -Force | Out-Null
Copy-Item -LiteralPath $npmLock -Destination (Join-Path $destination "package-lock.json") -Force
Copy-Item -LiteralPath $cargoLock -Destination (Join-Path $destination "Cargo.lock") -Force

$records = @()
foreach ($path in @(
    (Join-Path $destination "package-lock.json"),
    (Join-Path $destination "Cargo.lock")
)) {
    $file = Get-Item -LiteralPath $path
    $hash = Get-FileHash -LiteralPath $path -Algorithm SHA256
    $records += [ordered]@{
        fileName = $file.Name
        sizeBytes = [long]$file.Length
        sha256 = $hash.Hash.ToLowerInvariant()
    }
}

$manifest = [ordered]@{
    schemaVersion = 1
    commitSha = $env:GITHUB_SHA
    refName = $env:GITHUB_REF
    generatedAtUtc = [DateTime]::UtcNow.ToString("o")
    nodeVersion = (node --version)
    npmVersion = (npm --version)
    rustcVersion = (rustc --version)
    cargoVersion = (cargo --version)
    lockfiles = $records
}
$json = $manifest | ConvertTo-Json -Depth 6
$manifestPath = Join-Path $destination "manifest.json"
$tempPath = "$manifestPath.$([Guid]::NewGuid().ToString('N')).tmp"
try {
    [System.IO.File]::WriteAllText($tempPath, $json, [System.Text.UTF8Encoding]::new($false))
    Move-Item -LiteralPath $tempPath -Destination $manifestPath -Force
}
finally {
    if (Test-Path -LiteralPath $tempPath) {
        Remove-Item -LiteralPath $tempPath -Force
    }
}

Write-Host "Captured npm and Cargo dependency lockfiles with SHA-256 metadata."
