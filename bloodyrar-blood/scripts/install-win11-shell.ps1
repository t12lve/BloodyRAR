# BloodyRAR (Blood 0.0.19) — Installation Windows 11 (x64 & ARM64)
param(
    [ValidateSet("x64", "arm64")]
    [string]$Arch = "x64",
    [string]$InstallDir = "$env:LOCALAPPDATA\Programs\BloodyRAR"
)

$ErrorActionPreference = "Stop"
$Target = if ($Arch -eq "arm64") { "aarch64-windows" } else { "x86_64-windows" }

Write-Host "1/4 Verification, lint et tests Blood 0.0.19..." -ForegroundColor Cyan
blood load .
blood check
blood lint
blood test --engine vm --all-reaching

Write-Host "2/4 Compilation Blood pour $Target (CLI + DLL COM cdylib)..." -ForegroundColor Cyan
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
blood build bloodyrar_cli.main --release --target $Target -o (Join-Path $InstallDir "bloodyrar.exe")
blood build bloodyrar_shell --release --target $Target --emit cdylib --emit-header (Join-Path $InstallDir "bloodyrar_shell.h") -o (Join-Path $InstallDir "bloodyrar_shell.dll")

Write-Host "3/4 Empaquetage Sparse MSIX Windows 11 ($Arch)..." -ForegroundColor Cyan
$StageDir = Join-Path $env:TEMP "BloodyRAR-msix-$Arch"
if (Test-Path $StageDir) { Remove-Item -Recurse -Force $StageDir }
Copy-Item -Recurse "packaging\windows" $StageDir
$ManifestPath = Join-Path $StageDir "AppxManifest.xml"
(Get-Content $ManifestPath -Raw).Replace('ProcessorArchitecture="x64"', "ProcessorArchitecture=`"$Arch`"") | Set-Content $ManifestPath -Encoding UTF8
$MsixPath = Join-Path $InstallDir "BloodyRAR-$Arch.msix"
makeappx pack /d $StageDir /p $MsixPath /nv /o

Write-Host "4/4 Enregistrement dans le menu contextuel principal Windows 11..." -ForegroundColor Green
Add-AppxPackage -Path $MsixPath -ExternalLocation $InstallDir
Write-Host "BloodyRAR (Blood $Arch) est actif dans le menu contextuel principal Windows 11." -ForegroundColor Green
