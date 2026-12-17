$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$workspace = (Get-Location).Path
$fixtureRoot = Join-Path $workspace ".windows-artifact-verifier-test"
$bundleRoot = Join-Path $fixtureRoot "bundle"
$nsis = Join-Path $bundleRoot "nsis"
$msi = Join-Path $bundleRoot "msi"
$manifest = Join-Path $fixtureRoot "manifest.json"
$verifier = Join-Path $workspace "scripts/verify-windows-artifacts.ps1"

try {
    New-Item -ItemType Directory -Path $nsis, $msi -Force | Out-Null
    [System.IO.File]::WriteAllBytes(
        (Join-Path $nsis "valid-installer.exe"),
        [byte[]](0x4D, 0x5A, 0x90, 0x00, 0x03, 0x00, 0x00, 0x00)
    )
    [System.IO.File]::WriteAllBytes(
        (Join-Path $msi "valid-installer.msi"),
        [byte[]](0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1)
    )

    & $verifier -BundleRoot $bundleRoot -ManifestPath $manifest -CommitSha "test-commit" -RefName "test-ref"
    if (-not (Test-Path -LiteralPath $manifest -PathType Leaf)) {
        throw "Verifier did not create the JSON manifest."
    }
    $result = Get-Content -LiteralPath $manifest -Raw | ConvertFrom-Json
    if ($result.installerCounts.total -ne 2 -or $result.installerCounts.nsisExe -ne 1 -or $result.installerCounts.msi -ne 1) {
        throw "Manifest installer counts are incorrect."
    }
    if ($result.commitSha -ne "test-commit" -or $result.installers.Count -ne 2) {
        throw "Manifest commit or installer inventory is incorrect."
    }
    foreach ($item in $result.installers) {
        if ($item.sha256 -notmatch '^[0-9a-f]{64}$' -or $item.sizeBytes -le 0) {
            throw "Manifest contains invalid integrity metadata for $($item.fileName)."
        }
    }

    # A malformed NSIS output must fail closed instead of being added to a manifest.
    [System.IO.File]::WriteAllBytes((Join-Path $nsis "invalid-installer.exe"), [byte[]](0x00, 0x01, 0x02))
    $rejected = $false
    try {
        & $verifier -BundleRoot $bundleRoot -ManifestPath $manifest -CommitSha "test-commit" -RefName "test-ref"
    }
    catch {
        $rejected = $true
    }
    if (-not $rejected) {
        throw "Verifier accepted an invalid executable header."
    }

    $manifestBeforeFailure = Get-Content -LiteralPath $manifest -Raw

    # Both supported installer formats are mandatory; a partial package set must fail.
    Remove-Item -LiteralPath (Join-Path $nsis "invalid-installer.exe") -Force
    Remove-Item -LiteralPath (Join-Path $msi "valid-installer.msi") -Force
    $missingFormatRejected = $false
    try {
        & $verifier -BundleRoot $bundleRoot -ManifestPath $manifest -CommitSha "test-commit" -RefName "test-ref"
    }
    catch {
        $missingFormatRejected = $true
    }
    if (-not $missingFormatRejected) {
        throw "Verifier accepted a package set without an MSI installer."
    }
    if ((Get-Content -LiteralPath $manifest -Raw) -ne $manifestBeforeFailure) {
        throw "A failed verification replaced the previous manifest."
    }

    # Restore a valid MSI so the next check isolates the zero-byte package case.
    [System.IO.File]::WriteAllBytes(
        (Join-Path $msi "valid-installer.msi"),
        [byte[]](0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1)
    )

    # A zero-byte MSI must fail even when both installer formats are present.
    [System.IO.File]::WriteAllBytes((Join-Path $msi "empty-installer.msi"), [byte[]]@())
    $emptyRejected = $false
    try {
        & $verifier -BundleRoot $bundleRoot -ManifestPath $manifest -CommitSha "test-commit" -RefName "test-ref"
    }
    catch {
        $emptyRejected = $true
    }
    if (-not $emptyRejected) {
        throw "Verifier accepted a zero-byte MSI installer."
    }
    if ((Get-Content -LiteralPath $manifest -Raw) -ne $manifestBeforeFailure) {
        throw "A failed empty-installer verification replaced the previous manifest."
    }

    Write-Host "Windows artifact verifier fixture tests passed."
}
finally {
    if (Test-Path -LiteralPath $fixtureRoot) {
        Remove-Item -LiteralPath $fixtureRoot -Recurse -Force
    }
}
