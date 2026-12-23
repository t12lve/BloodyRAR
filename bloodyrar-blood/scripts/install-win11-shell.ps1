# BloodyRAR (Blood 0.0.19) — Installation Windows 11 (x64 & ARM64)
param(
    [ValidateSet("x64", "arm64")]
    [string]$Arch = "x64",
    [string]$InstallDir = "$env:LOCALAPPDATA\Programs\BloodyRAR"
)

$ErrorActionPreference = "Stop"
$Target = if ($Arch -eq "arm64") { "aarch64-windows" } else { "x86_64-windows" }

Write-Host "1/4 Verification Blood 0.0.19..." -ForegroundColor Cyan
blood check
blood test

Write-Host "2/4 Compilation Blood pour $Target (GUI GPU + DLL COM)..." -ForegroundColor Cyan
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
blood build bloodyrar_cli.main --target $Target -o (Join-Path $InstallDir "bloodyrar-cli.exe")
blood build bloodyrar_shell --target $Target --emit cdylib --emit-header (Join-Path $InstallDir "bloodyrar_shell.h") -o (Join-Path $InstallDir "bloodyrar_shell.dll")

Write-Host "3/4 Empaquetage Sparse MSIX Windows 11..." -ForegroundColor Cyan
$MsixPath = Join-Path $InstallDir "BloodyRAR-$Arch.msix"
makeappx pack /d "packaging\windows" /p $MsixPath /nv /o

Write-Host "4/4 Enregistrement dans le menu contextuel principal Windows 11..." -ForegroundColor Green
Add-AppxPackage -Path $MsixPath -ExternalLocation $InstallDir
Write-Host "BloodyRAR (Blood $Arch) est actif dans le menu contextuel principal Windows 11." -ForegroundColor Green
