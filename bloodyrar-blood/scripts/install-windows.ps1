# BloodyRAR 1.1.0 — Installeur Windows x64 (CLI Blood 0.0.19 + Menu contextuel Explorer sans UAC)
param(
    [string]$InstallDir = "$env:LOCALAPPDATA\Programs\BloodyRAR",
    [switch]$Uninstall
)

$ErrorActionPreference = "Stop"
$Version = "1.1.0"
$Repo = "t12lve/BloodyRAR"

if ($Uninstall) {
    Remove-Item -Path "HKCU:\Software\Classes\SystemFileAssociations\.zip\shell\BloodyRAR" -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item -Path "HKCU:\Software\Classes\Directory\shell\BloodyRAR_QuickZip" -Recurse -Force -ErrorAction SilentlyContinue
    if (Test-Path -LiteralPath $InstallDir) {
        Remove-Item -LiteralPath $InstallDir -Recurse -Force
    }
    Write-Host "BloodyRAR a ete desinstalle de $InstallDir." -ForegroundColor Yellow
    exit 0
}

New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
$ExeDest = Join-Path $InstallDir "bloodyrar.exe"
$CliAlias = Join-Path $InstallDir "bloodyrar-cli.exe"

$LocalExe = $null
foreach ($candidate in @(
    (Join-Path $PSScriptRoot "bloodyrar.exe"),
    (Join-Path $PSScriptRoot "bloodyrar-win-x64.exe"),
    (Join-Path $PSScriptRoot "..\bloodyrar.exe")
)) {
    if (Test-Path -LiteralPath $candidate) {
        $LocalExe = $candidate
        break
    }
}

if ($LocalExe) {
    Copy-Item -LiteralPath $LocalExe -Destination $ExeDest -Force
} else {
    Write-Host "Telechargement de bloodyrar-win-x64.exe (v$Version) depuis GitHub Releases..." -ForegroundColor Cyan
    $Url = "https://github.com/$Repo/releases/download/v$Version/bloodyrar-win-x64.exe"
    Invoke-WebRequest -Uri $Url -OutFile $ExeDest
}
Copy-Item -LiteralPath $ExeDest -Destination $CliAlias -Force

# Ajouter au PATH utilisateur si absent
$UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
if ([string]::IsNullOrEmpty($UserPath)) {
    [Environment]::SetEnvironmentVariable("Path", $InstallDir, "User")
} elseif (($UserPath -split ';') -notcontains $InstallDir) {
    [Environment]::SetEnvironmentVariable("Path", "$UserPath;$InstallDir", "User")
}

# Enregistrer le menu contextuel Windows Explorer (HKCU, sans elevation UAC)
$ZipRoot = "HKCU:\Software\Classes\SystemFileAssociations\.zip\shell\BloodyRAR"
New-Item -Path $ZipRoot -Force | Out-Null
Set-ItemProperty -Path $ZipRoot -Name "MUIVerb" -Value "BloodyRAR"
Set-ItemProperty -Path $ZipRoot -Name "Icon" -Value "$ExeDest,0"
Set-ItemProperty -Path $ZipRoot -Name "SubCommands" -Value ""

$Verbs = @(
    @{ Key = "01_extract_folder"; Label = "Extraire vers un dossier (BloodyRAR)"; Cmd = "`"$ExeDest`" --extract-to-folder `"%1`"" },
    @{ Key = "02_extract_here";   Label = "Extraire ici (BloodyRAR)";            Cmd = "`"$ExeDest`" --extract-here `"%1`"" },
    @{ Key = "03_test";           Label = "Tester l'archive CRC32 (BloodyRAR)";  Cmd = "cmd.exe /k `"`"$ExeDest`" --test `"%1`"`"" }
)
foreach ($v in $Verbs) {
    $k = Join-Path $ZipRoot "shell\$($v.Key)"
    New-Item -Path (Join-Path $k "command") -Force | Out-Null
    Set-ItemProperty -Path $k -Name "MUIVerb" -Value $v.Label
    Set-ItemProperty -Path $k -Name "Icon" -Value "$ExeDest,0"
    Set-ItemProperty -Path (Join-Path $k "command") -Name "(Default)" -Value $v.Cmd
}

$DirRoot = "HKCU:\Software\Classes\Directory\shell\BloodyRAR_QuickZip"
New-Item -Path (Join-Path $DirRoot "command") -Force | Out-Null
Set-ItemProperty -Path $DirRoot -Name "MUIVerb" -Value "Compresser en .zip avec BloodyRAR"
Set-ItemProperty -Path $DirRoot -Name "Icon" -Value "$ExeDest,0"
Set-ItemProperty -Path (Join-Path $DirRoot "command") -Name "(Default)" -Value "`"$ExeDest`" --quick-zip `"%1`""

Write-Host "BloodyRAR v$Version installe dans $InstallDir." -ForegroundColor Green
& $ExeDest --version
