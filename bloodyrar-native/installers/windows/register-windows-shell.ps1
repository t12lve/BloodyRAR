# BloodyRAR 2.0.2 — Enregistrement du menu contextuel Windows 11 (principal) + menu classique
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

    # Retire les certificats auto-signés ajoutés à l'installation (un par version installée).
    foreach ($store in @("Cert:\LocalMachine\Root", "Cert:\LocalMachine\TrustedPeople")) {
        try {
            Get-ChildItem -Path $store -ErrorAction Stop |
                Where-Object { $_.Subject -eq "CN=BloodyRAR" } |
                Remove-Item -ErrorAction SilentlyContinue
        } catch {}
    }

    if (-not $MsixOnly) {
        # Use .NET Registry API directly for literal "*" key (never use PowerShell -Path with "\*", which globs all 15,000+ HKLM:\Software\Classes subkeys!)
        foreach ($hive in @([Microsoft.Win32.Registry]::LocalMachine, [Microsoft.Win32.Registry]::CurrentUser)) {
            foreach ($subKey in @(
                "Software\Classes\*\shell\BloodyRAR",
                "Software\Classes\Directory\shell\BloodyRAR",
                "Software\Classes\Directory\Background\shell\BloodyRAR",
                "Software\Classes\BloodyRAR.Archive"
            )) {
                try { $hive.DeleteSubKeyTree($subKey, $false) } catch {}
            }
            foreach ($ext in @(".zip", ".rar", ".7z", ".tar", ".gz", ".tgz", ".zst", ".tzst")) {
                try {
                    $k = $hive.OpenSubKey("Software\Classes\$ext\OpenWithProgids", $true)
                    if ($null -ne $k) {
                        $k.DeleteValue("BloodyRAR.Archive", $false)
                        $k.Close()
                    }
                } catch {}
            }
        }
        foreach ($k in $CommandKeys) {
            try { [Microsoft.Win32.Registry]::LocalMachine.DeleteSubKeyTree("Software\Microsoft\Windows\CurrentVersion\Explorer\CommandStore\shell\$k", $false) } catch {}
        }
        Notify-Explorer
    }
    Write-Output "BloodyRAR Windows shell unregistered."
    exit 0
}

if (-not $MsixOnly) {
    # 1. Classic Cascading Menu via HKLM CommandStore (uses .NET Registry API so literal "*" never triggers PowerShell wildcard globbing)
    $hklm = [Microsoft.Win32.Registry]::LocalMachine
    $cmdStoreRel = "Software\Microsoft\Windows\CurrentVersion\Explorer\CommandStore\shell"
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
        $vk = $hklm.CreateSubKey("$cmdStoreRel\$($v.Id)")
        $vk.SetValue("", $v.Label)
        $vk.SetValue("Icon", "$ExePath,0")
        $vk.Close()
        $ck = $hklm.CreateSubKey("$cmdStoreRel\$($v.Id)\command")
        $ck.SetValue("", $v.Cmd)
        $ck.Close()
    }

    $fk = $hklm.CreateSubKey("Software\Classes\*\shell\BloodyRAR")
    $fk.SetValue("MUIVerb", "BloodyRAR")
    $fk.SetValue("Icon", "$ExePath,0")
    $fk.SetValue("SubCommands", "BloodyRAR.Open;BloodyRAR.ExtractDialog;BloodyRAR.ExtractFolder;BloodyRAR.ExtractHere;BloodyRAR.Test;BloodyRAR.AddDialog;BloodyRAR.QuickZip")
    $fk.Close()

    $dk = $hklm.CreateSubKey("Software\Classes\Directory\shell\BloodyRAR")
    $dk.SetValue("MUIVerb", "BloodyRAR")
    $dk.SetValue("Icon", "$ExePath,0")
    $dk.SetValue("SubCommands", "BloodyRAR.AddDialog;BloodyRAR.QuickZip;BloodyRAR.Open")
    $dk.Close()

    $bk = $hklm.CreateSubKey("Software\Classes\Directory\Background\shell\BloodyRAR")
    $bk.SetValue("MUIVerb", "Ouvrir BloodyRAR ici")
    $bk.SetValue("Icon", "$ExePath,0")
    $bk.Close()
    $bck = $hklm.CreateSubKey("Software\Classes\Directory\Background\shell\BloodyRAR\command")
    $bck.SetValue("", "`"$ExePath`" `"%V`"")
    $bck.Close()

    $pk = $hklm.CreateSubKey("Software\Classes\BloodyRAR.Archive")
    $pk.SetValue("", "Archive BloodyRAR")
    $pk.Close()
    $pik = $hklm.CreateSubKey("Software\Classes\BloodyRAR.Archive\DefaultIcon")
    $pik.SetValue("", "$ExePath,0")
    $pik.Close()
    $pck = $hklm.CreateSubKey("Software\Classes\BloodyRAR.Archive\shell\open\command")
    $pck.SetValue("", "`"$ExePath`" --open `"%1`"")
    $pck.Close()

    foreach ($ext in @(".zip", ".rar", ".7z", ".tar", ".gz", ".tgz", ".zst", ".tzst")) {
        $ek = $hklm.CreateSubKey("Software\Classes\$ext\OpenWithProgids")
        $ek.SetValue("BloodyRAR.Archive", "")
        $ek.Close()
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
