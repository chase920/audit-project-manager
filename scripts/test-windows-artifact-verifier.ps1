$ErrorActionPreference="Stop";Set-StrictMode -Version Latest
$root=Join-Path (Get-Location).Path ".artifact-verifier-test";$bundle=Join-Path $root "bundle";$nsis=Join-Path $bundle "nsis";$msi=Join-Path $bundle "msi";$manifest=Join-Path $root "manifest.json"
try{
 New-Item -ItemType Directory -Path $nsis,$msi -Force|Out-Null
 [IO.File]::WriteAllBytes((Join-Path $nsis "ok.exe"),[byte[]](0x4D,0x5A,0x90,0,0,0,0,0))
 [IO.File]::WriteAllBytes((Join-Path $msi "ok.msi"),[byte[]](0xD0,0xCF,0x11,0xE0,0xA1,0xB1,0x1A,0xE1))
 & ./scripts/verify-windows-artifacts.ps1 -BundleRoot $bundle -ManifestPath $manifest -CommitSha "fixture" -RefName "test"
 $doc=Get-Content -LiteralPath $manifest -Raw|ConvertFrom-Json
 if($doc.installerCounts.total -ne 2 -or $doc.commitSha -ne "fixture"){throw "Valid fixture manifest is incorrect."}
 [IO.File]::WriteAllBytes((Join-Path $nsis "bad.exe"),[byte[]](0,1,2));$failed=$false
 try{& ./scripts/verify-windows-artifacts.ps1 -BundleRoot $bundle -ManifestPath $manifest}catch{$failed=$true}
 if(-not $failed){throw "Verifier accepted invalid EXE."}
 Remove-Item -LiteralPath (Join-Path $nsis "bad.exe") -Force;Remove-Item -LiteralPath (Join-Path $msi "ok.msi") -Force;$failed=$false
 try{& ./scripts/verify-windows-artifacts.ps1 -BundleRoot $bundle -ManifestPath $manifest}catch{$failed=$true}
 if(-not $failed){throw "Verifier accepted missing MSI."}
 Write-Host "Artifact verifier fixture tests passed."
}finally{if(Test-Path -LiteralPath $root){Remove-Item -LiteralPath $root -Recurse -Force}}
