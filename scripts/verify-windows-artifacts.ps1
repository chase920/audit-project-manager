[CmdletBinding()]
param([string]$BundleRoot="src-tauri/target/release/bundle",[string]$ManifestPath="windows-artifact-manifest.json",[string]$CommitSha=$env:GITHUB_SHA,[string]$RefName=$env:GITHUB_REF)
$ErrorActionPreference="Stop"; Set-StrictMode -Version Latest
$bundle=[IO.Path]::GetFullPath($BundleRoot)
if(-not(Test-Path -LiteralPath $bundle -PathType Container)){throw "Windows bundle directory was not created: $bundle"}
$installers=@(Get-ChildItem -LiteralPath $bundle -File -Recurse|Where-Object{$_.Extension.ToLowerInvariant() -in @(".exe",".msi")})
if($installers.Count -eq 0){throw "No NSIS EXE or MSI installer was produced."}
$nsisCount=@($installers|Where-Object{$_.Extension -ieq ".exe"}).Count
$msiCount=@($installers|Where-Object{$_.Extension -ieq ".msi"}).Count
if($nsisCount -eq 0 -or $msiCount -eq 0){throw "Both NSIS EXE and MSI installers are required (found EXE=$nsisCount MSI=$msiCount)."}
$records=@()
foreach($installer in $installers){
 if($installer.Length -le 0){throw "Installer is empty: $($installer.FullName)"}
 $stream=[IO.File]::OpenRead($installer.FullName)
 try{$header=New-Object byte[] 8;$read=$stream.Read($header,0,8)
  if($installer.Extension -ieq ".msi"){$expected=[byte[]](0xD0,0xCF,0x11,0xE0,0xA1,0xB1,0x1A,0xE1);if($read -ne 8 -or [Convert]::ToBase64String($header) -ne [Convert]::ToBase64String($expected)){throw "Invalid MSI signature: $($installer.FullName)"}}
  elseif($read -lt 2 -or $header[0] -ne 0x4D -or $header[1] -ne 0x5A){throw "Invalid NSIS executable header: $($installer.FullName)"}
 }finally{$stream.Dispose()}
 $hash=Get-FileHash -LiteralPath $installer.FullName -Algorithm SHA256
 $prefix=(Get-Location).Path.TrimEnd([IO.Path]::DirectorySeparatorChar)+[IO.Path]::DirectorySeparatorChar
 $records += [ordered]@{fileName=$installer.Name;relativePath=$installer.FullName.Substring($prefix.Length).Replace("\","/");format=$installer.Extension.TrimStart(".").ToUpperInvariant();sizeBytes=[long]$installer.Length;sha256=$hash.Hash.ToLowerInvariant();fileVersion=[string]$installer.VersionInfo.FileVersion;productVersion=[string]$installer.VersionInfo.ProductVersion}
}
$config=Get-Content -LiteralPath "src-tauri/tauri.conf.json" -Raw|ConvertFrom-Json
$manifest=[ordered]@{schemaVersion=1;application="Audit Project Manager";packageVersion=[string]$config.version;commitSha=$CommitSha;refName=$RefName;generatedAtUtc=[DateTime]::UtcNow.ToString("o");installerCounts=[ordered]@{nsisExe=$nsisCount;msi=$msiCount;total=$installers.Count};installers=$records}
$destination=[IO.Path]::GetFullPath($ManifestPath);$temp="$destination.$([Guid]::NewGuid().ToString('N')).tmp"
try{$manifest|ConvertTo-Json -Depth 8|Set-Content -LiteralPath $temp -Encoding utf8;Move-Item -LiteralPath $temp -Destination $destination -Force}
finally{if(Test-Path -LiteralPath $temp){Remove-Item -LiteralPath $temp -Force}}
Write-Host "Verified NSIS=$nsisCount MSI=$msiCount; SHA-256 manifest: $destination"
