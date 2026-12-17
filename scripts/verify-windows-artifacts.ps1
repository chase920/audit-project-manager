[CmdletBinding()]
param(
    [string]$BundleRoot = "src-tauri/target/release/bundle",
    [string]$ManifestPath = "windows-artifact-manifest.json",
    [string]$CommitSha = $env:GITHUB_SHA,
    [string]$RefName = $env:GITHUB_REF
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

function Get-InstallerFiles {
    param([string]$Root)

    $directories = @(
        (Join-Path $Root "nsis"),
        (Join-Path $Root "msi")
    )
    $results = @()
    foreach ($directory in $directories) {
        if (-not (Test-Path -LiteralPath $directory -PathType Container)) {
            continue
        }
        $results += Get-ChildItem -LiteralPath $directory -File -Recurse |
            Where-Object { $_.Extension.ToLowerInvariant() -in @(".exe", ".msi") }
    }
    return @($results)
}

function Assert-InstallerHeader {
    param([System.IO.FileInfo]$File)

    $stream = [System.IO.File]::OpenRead($File.FullName)
    try {
        $header = New-Object byte[] 8
        $read = $stream.Read($header, 0, $header.Length)
        if ($File.Extension -ieq ".msi") {
            $compoundSignature = [byte[]](0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1)
            $stream.Position = 0
            $compoundHeader = New-Object byte[] 8
            $compoundRead = $stream.Read($compoundHeader, 0, 8)
            if ($compoundRead -ne 8 -or [Convert]::ToBase64String($compoundHeader) -ne [Convert]::ToBase64String($compoundSignature)) {
                throw "MSI package does not have the expected compound-file signature: $($File.FullName)"
            }
        }
        elseif ($read -lt 2 -or $header[0] -ne 0x4D -or $header[1] -ne 0x5A) {
            throw "NSIS installer does not have a valid MZ executable header: $($File.FullName)"
        }
    }
    finally {
        $stream.Dispose()
    }
}

$bundle = [System.IO.Path]::GetFullPath($BundleRoot)
if (-not (Test-Path -LiteralPath $bundle -PathType Container)) {
    throw "Windows bundle directory was not created: $bundle"
}

$installers = Get-InstallerFiles -Root $bundle
if ($installers.Count -eq 0) {
    throw "No NSIS EXE or MSI installer was produced."
}

$nsisCount = @($installers | Where-Object { $_.Extension -ieq ".exe" }).Count
$msiCount = @($installers | Where-Object { $_.Extension -ieq ".msi" }).Count
if ($nsisCount -eq 0) { throw "Windows NSIS build produced no .exe installer." }
if ($msiCount -eq 0) { throw "Windows MSI build produced no .msi installer." }

$projectConfigPath = Join-Path (Get-Location).Path "src-tauri/tauri.conf.json"
$packageVersion = "unknown"
if (Test-Path -LiteralPath $projectConfigPath -PathType Leaf) {
    $config = Get-Content -LiteralPath $projectConfigPath -Raw | ConvertFrom-Json
    if ($config.version) {
        $packageVersion = [string]$config.version
    }
}

$records = @()
foreach ($installer in $installers) {
    if ($installer.Length -le 0) {
        throw "Installer is empty: $($installer.FullName)"
    }
    Assert-InstallerHeader -File $installer
    $hash = Get-FileHash -LiteralPath $installer.FullName -Algorithm SHA256
    $rootPrefix = (Get-Location).Path.TrimEnd([System.IO.Path]::DirectorySeparatorChar) + [System.IO.Path]::DirectorySeparatorChar
    $relativePath = $installer.FullName.Substring($rootPrefix.Length)
    $records += [ordered]@{
        fileName = $installer.Name
        relativePath = $relativePath.Replace("\", "/")
        format = $installer.Extension.TrimStart(".").ToUpperInvariant()
        sizeBytes = [long]$installer.Length
        sha256 = $hash.Hash.ToLowerInvariant()
        fileVersion = [string]$installer.VersionInfo.FileVersion
        productVersion = [string]$installer.VersionInfo.ProductVersion
    }
}

$manifest = [ordered]@{
    schemaVersion = 1
    application = "Audit Project Manager"
    packageVersion = $packageVersion
    commitSha = $CommitSha
    refName = $RefName
    generatedAtUtc = [DateTime]::UtcNow.ToString("o")
    installerCounts = [ordered]@{
        nsisExe = $nsisCount
        msi = $msiCount
        total = $installers.Count
    }
    installers = $records
}

$destination = [System.IO.Path]::GetFullPath($ManifestPath)
$destinationDirectory = Split-Path $destination -Parent
if (-not (Test-Path -LiteralPath $destinationDirectory -PathType Container)) {
    New-Item -ItemType Directory -Path $destinationDirectory -Force | Out-Null
}
$temporary = "$destination.$([Guid]::NewGuid().ToString('N')).tmp"
try {
    $json = $manifest | ConvertTo-Json -Depth 8
    [System.IO.File]::WriteAllText($temporary, $json, [System.Text.UTF8Encoding]::new($false))
    Move-Item -LiteralPath $temporary -Destination $destination -Force
}
finally {
    if (Test-Path -LiteralPath $temporary) {
        Remove-Item -LiteralPath $temporary -Force
    }
}

Write-Host "Verified $($installers.Count) Windows installer(s): NSIS=$nsisCount, MSI=$msiCount"
Write-Host "SHA-256 manifest: $destination"
