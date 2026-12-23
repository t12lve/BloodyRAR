# BloodyRAR 2.0.1 — Enregistrement du menu contextuel Windows 11 (principal) + menu classique
# Enregistre :
#  1. Le menu contextuel principal Windows 11 (Sparse MSIX + IExplorerCommand COM DLL)
#  2. Le menu contextuel classique (HKLM CommandStore + * + Directory + Background)
#  3. Les associations de fichiers (.zip, .rar, .7z, .tar, .gz, .tgz, .zst)

param(
    [string]$InstallDir = (Split-Path -Parent $MyInvocation.MyCommand.Path),
    [switch]$MsixOnly,
    [switch]$Uninstall
)

$ErrorActionPreference = "Continue"
$ProgressPreference = "SilentlyContinue"
$ConfirmPreference = "None"

$InstallDir = $InstallDir.Trim('"')
if ($InstallDir.Length -gt 3) { $InstallDir = $InstallDir.TrimEnd('\') }

$ExePath = Join-Path $InstallDir "BloodyRAR.exe"
$MsixPath = Join-Path $InstallDir "BloodyRAR_Shell.msix"
$CerPath = Join-Path $InstallDir "BloodyRAR_Shell.cer"

function Notify-Explorer {
    try {
        Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class BloodyShellNotify {
    [DllImport("shell32.dll")]
    public static extern void SHChangeNotify(int wEventId, uint uFlags, IntPtr dwItem1, IntPtr dwItem2);
}
"@ -ErrorAction SilentlyContinue
        [BloodyShellNotify]::SHChangeNotify(0x08000000, 0x0000, [IntPtr]::Zero, [IntPtr]::Zero)
    } catch {}
}

$CommandKeys = @(
    "BloodyRAR.Open",
    "BloodyRAR.ExtractDialog",
    "BloodyRAR.ExtractFolder",
    "BloodyRAR.ExtractHere",
    "BloodyRAR.Test",
    "BloodyRAR.AddDialog",
    "BloodyRAR.QuickZip"
)

if ($Uninstall) {
    try {
        Get-AppxPackage -Name "BloodyRAR.Shell" -ErrorAction SilentlyContinue | Remove-AppxPackage -ErrorAction SilentlyContinue
    } catch {}

    if (-not $MsixOnly) {
        foreach ($root in @("HKLM:\Software\Classes", "HKCU:\Software\Classes")) {
            Remove-Item -Path "$root\*\shell\BloodyRAR" -Recurse -Force -ErrorAction SilentlyContinue
            Remove-Item -Path "$root\Directory\shell\BloodyRAR" -Recurse -Force -ErrorAction SilentlyContinue
            Remove-Item -Path "$root\Directory\Background\shell\BloodyRAR" -Recurse -Force -ErrorAction SilentlyContinue
            Remove-Item -Path "$root\BloodyRAR.Archive" -Recurse -Force -ErrorAction SilentlyContinue
            foreach ($ext in @(".zip", ".rar", ".7z", ".tar", ".gz", ".tgz", ".zst", ".tzst")) {
                Remove-ItemProperty -Path "$root\$ext\OpenWithProgids" -Name "BloodyRAR.Archive" -ErrorAction SilentlyContinue
            }
        }
        foreach ($k in $CommandKeys) {
            Remove-Item -Path "HKLM:\Software\Microsoft\Windows\CurrentVersion\Explorer\CommandStore\shell\$k" -Recurse -Force -ErrorAction SilentlyContinue
        }
        Notify-Explorer
    }
    Write-Output "BloodyRAR Windows shell unregistered."
    exit 0
}

if (-not $MsixOnly) {
    # 1. Classic Cascading Menu via HKLM CommandStore (works on EVERY file, even when WinRAR owns .zip/.rar)
    $CmdStore = "HKLM:\Software\Microsoft\Windows\CurrentVersion\Explorer\CommandStore\shell"
    $Verbs = @(
        @{ Id = "BloodyRAR.Open";          Label = "Ouvrir avec BloodyRAR";          Cmd = "`"$ExePath`" --open `"%1`"" },
        @{ Id = "BloodyRAR.ExtractDialog"; Label = "Extraire les fichiers...";       Cmd = "`"$ExePath`" --extract-dialog `"%1`"" },
        @{ Id = "BloodyRAR.ExtractFolder"; Label = "Extraire vers un dossier";       Cmd = "`"$ExePath`" --extract-to-folder `"%1`"" },
        @{ Id = "BloodyRAR.ExtractHere";   Label = "Extraire ici";                   Cmd = "`"$ExePath`" --extract-here `"%1`"" },
        @{ Id = "BloodyRAR.Test";          Label = "Tester l'archive (CRC32)";       Cmd = "`"$ExePath`" --test `"%1`"" },
        @{ Id = "BloodyRAR.AddDialog";     Label = "Ajouter à l'archive...";         Cmd = "`"$ExePath`" --add-dialog `"%1`"" },
        @{ Id = "BloodyRAR.QuickZip";      Label = "Compresser en .zip (BloodyRAR)"; Cmd = "`"$ExePath`" --quick-zip `"%1`"" }
    )

    foreach ($v in $Verbs) {
        $k = Join-Path $CmdStore $v.Id
        New-Item -Path (Join-Path $k "command") -Force | Out-Null
        Set-ItemProperty -Path $k -Name "(Default)" -Value $v.Label
        Set-ItemProperty -Path $k -Name "Icon" -Value "$ExePath,0"
        Set-ItemProperty -Path (Join-Path $k "command") -Name "(Default)" -Value $v.Cmd
    }

    $FileMenuKey = "HKLM:\Software\Classes\*\shell\BloodyRAR"
    New-Item -Path $FileMenuKey -Force | Out-Null
    Set-ItemProperty -Path $FileMenuKey -Name "MUIVerb" -Value "BloodyRAR"
    Set-ItemProperty -Path $FileMenuKey -Name "Icon" -Value "$ExePath,0"
    Set-ItemProperty -Path $FileMenuKey -Name "SubCommands" -Value "BloodyRAR.Open;BloodyRAR.ExtractDialog;BloodyRAR.ExtractFolder;BloodyRAR.ExtractHere;BloodyRAR.Test;BloodyRAR.AddDialog;BloodyRAR.QuickZip"

    $DirMenuKey = "HKLM:\Software\Classes\Directory\shell\BloodyRAR"
    New-Item -Path $DirMenuKey -Force | Out-Null
    Set-ItemProperty -Path $DirMenuKey -Name "MUIVerb" -Value "BloodyRAR"
    Set-ItemProperty -Path $DirMenuKey -Name "Icon" -Value "$ExePath,0"
    Set-ItemProperty -Path $DirMenuKey -Name "SubCommands" -Value "BloodyRAR.AddDialog;BloodyRAR.QuickZip;BloodyRAR.Open"

    $BgMenuKey = "HKLM:\Software\Classes\Directory\Background\shell\BloodyRAR"
    New-Item -Path (Join-Path $BgMenuKey "command") -Force | Out-Null
    Set-ItemProperty -Path $BgMenuKey -Name "MUIVerb" -Value "Ouvrir BloodyRAR ici"
    Set-ItemProperty -Path $BgMenuKey -Name "Icon" -Value "$ExePath,0"
    Set-ItemProperty -Path (Join-Path $BgMenuKey "command") -Name "(Default)" -Value "`"$ExePath`" `"%V`""

    $ProgId = "HKLM:\Software\Classes\BloodyRAR.Archive"
    New-Item -Path "$ProgId\DefaultIcon" -Force | Out-Null
    New-Item -Path "$ProgId\shell\open\command" -Force | Out-Null
    Set-ItemProperty -Path $ProgId -Name "(Default)" -Value "Archive BloodyRAR"
    Set-ItemProperty -Path "$ProgId\DefaultIcon" -Name "(Default)" -Value "$ExePath,0"
    Set-ItemProperty -Path "$ProgId\shell\open\command" -Name "(Default)" -Value "`"$ExePath`" --open `"%1`""

    foreach ($ext in @(".zip", ".rar", ".7z", ".tar", ".gz", ".tgz", ".zst", ".tzst")) {
        $owp = "HKLM:\Software\Classes\$ext\OpenWithProgids"
        New-Item -Path $owp -Force | Out-Null
        New-ItemProperty -Path $owp -Name "BloodyRAR.Archive" -PropertyType String -Value "" -Force | Out-Null
    }
}

# 2. Trust certificate silently (Import-Certificate never pops up blocking UI) & register Windows 11 Primary Context Menu
if (Test-Path -LiteralPath $CerPath) {
    try {
        Import-Certificate -FilePath $CerPath -CertStoreLocation "Cert:\LocalMachine\Root" -ErrorAction Stop | Out-Null
        Import-Certificate -FilePath $CerPath -CertStoreLocation "Cert:\LocalMachine\TrustedPeople" -ErrorAction Stop | Out-Null
        Write-Output "Certificat BloodyRAR installe."
    } catch {
        Write-Output "Avertissement certificat : $($_.Exception.Message)"
    }
}

if (Test-Path -LiteralPath $MsixPath) {
    try {
        Get-AppxPackage -Name "BloodyRAR.Shell" -ErrorAction SilentlyContinue | Remove-AppxPackage -ErrorAction SilentlyContinue
        Add-AppxPackage -Path $MsixPath -ExternalLocation $InstallDir -ErrorAction Stop
        Write-Output "Menu contextuel principal Windows 11 (Sparse MSIX + IExplorerCommand) enregistre."
    } catch {
        Write-Output "Info Sparse MSIX Windows 11 : $($_.Exception.Message)"
    }
}

if (-not $MsixOnly) {
    Notify-Explorer
}
exit 0
