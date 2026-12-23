; BloodyRAR 2.0.2 — Pure Native Windows x64 Setup Installer (NSIS, Zero-Tauri / Zero-WebView)
; Installs BloodyRAR.exe (Native GPU App), bloodyrar-cli.exe (Blood 0.0.19), bloodyrar_shell.dll (Win11 COM),
; BloodyRAR_Shell.msix (Win11 Primary Context Menu) + Native Classic Explorer Context Menu + Associations + Auto-Updater.

Unicode true
!include "MUI2.nsh"
!include "x64.nsh"

!define APP_NAME "BloodyRAR"
!ifndef APP_VERSION
  !define APP_VERSION "2.0.2"
!endif
!define APP_PUBLISHER "t12lve / BloodyRAR"
!define APP_URL "https://github.com/t12lve/BloodyRAR"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\BloodyRAR"
!define CMDSTORE_KEY "Software\Microsoft\Windows\CurrentVersion\Explorer\CommandStore\shell"
; PowerShell 64 bits (l'installeur NSIS est un processus 32 bits).
!define POWERSHELL '"$WINDIR\Sysnative\WindowsPowerShell\v1.0\powershell.exe"'

Name "${APP_NAME} ${APP_VERSION}"
OutFile "BloodyRAR-${APP_VERSION}-windows-x64-setup.exe"
InstallDir "$PROGRAMFILES64\BloodyRAR"
RequestExecutionLevel admin
SetCompressor /SOLID lzma

!define MUI_ICON "bloodyrar.ico"
!define MUI_UNICON "bloodyrar.ico"
!define MUI_ABORTWARNING
; Via explorer.exe : lancée directement, l'application hériterait des droits administrateur
; et Windows bloquerait le glisser-déposer depuis l'Explorateur.
!define MUI_FINISHPAGE_RUN "$WINDIR\explorer.exe"
!define MUI_FINISHPAGE_RUN_PARAMETERS "$\"$INSTDIR\BloodyRAR.exe$\""
!define MUI_FINISHPAGE_RUN_TEXT "Lancer BloodyRAR maintenant"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "LICENSE"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "French"
!insertmacro MUI_LANGUAGE "English"

; Explorer (dllhost.exe) garde la DLL chargée : impossible de l'écraser ou de la supprimer,
; mais on peut la renommer. Nom unique : un .old précédent peut être encore verrouillé, et une
; suppression différée au redémarrage ne doit jamais viser le nom de la DLL réinstallée.
!macro ReleaseShellDll
  ${If} ${FileExists} "$INSTDIR\bloodyrar_shell.dll"
    GetTempFileName $0 "$INSTDIR"
    Delete $0
    ClearErrors
    Rename "$INSTDIR\bloodyrar_shell.dll" $0
    ${IfNot} ${Errors}
      Delete /REBOOTOK $0
    ${EndIf}
    ClearErrors
    SetRebootFlag false
  ${EndIf}
!macroend

; InstallDirRegKey lirait la vue 32 bits du registre : un dossier personnalisé serait oublié.
Function .onInit
  SetRegView 64
  ${If} $INSTDIR == "$PROGRAMFILES64\BloodyRAR"
    ReadRegStr $0 HKLM "${UNINST_KEY}" "InstallLocation"
    ${If} $0 != ""
      StrCpy $INSTDIR $0
    ${EndIf}
  ${EndIf}
FunctionEnd

Section "BloodyRAR (Application Native GPU + Menu Contextuel Windows 11)" SecMain
  SectionIn RO
  SetRegView 64
  SetOutPath "$INSTDIR"

  ; Close any running instance cleanly before upgrading
  nsExec::ExecToStack /TIMEOUT=5000 'taskkill /IM BloodyRAR.exe /F'
  Pop $0
  Pop $1
  Sleep 500

  !insertmacro ReleaseShellDll

  ; Core native binaries & Windows 11 COM Shell Extension
  File "BloodyRAR.exe"
  File "bloodyrar-cli.exe"
  File "bloodyrar_shell.dll"
  File "BloodyRAR_Shell.msix"
  File "BloodyRAR_Shell.cer"
  File "register-windows-shell.ps1"
  File "bloodyrar.ico"
  File "LICENSE"
  File "README.md"

  ; Shortcuts (Start Menu & Desktop)
  CreateDirectory "$SMPROGRAMS\BloodyRAR"
  CreateShortcut "$SMPROGRAMS\BloodyRAR\BloodyRAR.lnk" "$INSTDIR\BloodyRAR.exe" "" "$INSTDIR\BloodyRAR.exe" 0
  CreateShortcut "$SMPROGRAMS\BloodyRAR\Désinstaller BloodyRAR.lnk" "$INSTDIR\Uninstall.exe"
  CreateShortcut "$DESKTOP\BloodyRAR.lnk" "$INSTDIR\BloodyRAR.exe" "" "$INSTDIR\BloodyRAR.exe" 0

  ; Add/Remove Programs entry
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  WriteRegStr HKLM "${UNINST_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKLM "${UNINST_KEY}" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKLM "${UNINST_KEY}" "Publisher" "${APP_PUBLISHER}"
  WriteRegStr HKLM "${UNINST_KEY}" "URLInfoAbout" "${APP_URL}"
  WriteRegStr HKLM "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\BloodyRAR.exe,0"
  WriteRegStr HKLM "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKLM "${UNINST_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKLM "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKLM "${UNINST_KEY}" "NoRepair" 1

  ; 1. Native instant Classic Explorer Context Menu via HKLM CommandStore (zero PowerShell wait!)
  DetailPrint "Enregistrement du menu contextuel Explorer et des associations..."
  WriteRegStr HKLM "${CMDSTORE_KEY}\BloodyRAR.Open" "" "Ouvrir avec BloodyRAR"
  WriteRegStr HKLM "${CMDSTORE_KEY}\BloodyRAR.Open" "Icon" "$INSTDIR\BloodyRAR.exe,0"
  WriteRegStr HKLM "${CMDSTORE_KEY}\BloodyRAR.Open\command" "" '"$INSTDIR\BloodyRAR.exe" --open "%1"'

  WriteRegStr HKLM "${CMDSTORE_KEY}\BloodyRAR.ExtractDialog" "" "Extraire les fichiers..."
  WriteRegStr HKLM "${CMDSTORE_KEY}\BloodyRAR.ExtractDialog" "Icon" "$INSTDIR\BloodyRAR.exe,0"
  WriteRegStr HKLM "${CMDSTORE_KEY}\BloodyRAR.ExtractDialog\command" "" '"$INSTDIR\BloodyRAR.exe" --extract-dialog "%1"'

  WriteRegStr HKLM "${CMDSTORE_KEY}\BloodyRAR.ExtractFolder" "" "Extraire vers un dossier"
  WriteRegStr HKLM "${CMDSTORE_KEY}\BloodyRAR.ExtractFolder" "Icon" "$INSTDIR\BloodyRAR.exe,0"
  WriteRegStr HKLM "${CMDSTORE_KEY}\BloodyRAR.ExtractFolder\command" "" '"$INSTDIR\BloodyRAR.exe" --extract-to-folder "%1"'

  WriteRegStr HKLM "${CMDSTORE_KEY}\BloodyRAR.ExtractHere" "" "Extraire ici"
  WriteRegStr HKLM "${CMDSTORE_KEY}\BloodyRAR.ExtractHere" "Icon" "$INSTDIR\BloodyRAR.exe,0"
  WriteRegStr HKLM "${CMDSTORE_KEY}\BloodyRAR.ExtractHere\command" "" '"$INSTDIR\BloodyRAR.exe" --extract-here "%1"'

  WriteRegStr HKLM "${CMDSTORE_KEY}\BloodyRAR.Test" "" "Tester l'archive (CRC32)"
  WriteRegStr HKLM "${CMDSTORE_KEY}\BloodyRAR.Test" "Icon" "$INSTDIR\BloodyRAR.exe,0"
  WriteRegStr HKLM "${CMDSTORE_KEY}\BloodyRAR.Test\command" "" '"$INSTDIR\BloodyRAR.exe" --test "%1"'

  WriteRegStr HKLM "${CMDSTORE_KEY}\BloodyRAR.AddDialog" "" "Ajouter à l'archive..."
  WriteRegStr HKLM "${CMDSTORE_KEY}\BloodyRAR.AddDialog" "Icon" "$INSTDIR\BloodyRAR.exe,0"
  WriteRegStr HKLM "${CMDSTORE_KEY}\BloodyRAR.AddDialog\command" "" '"$INSTDIR\BloodyRAR.exe" --add-dialog "%1"'

  WriteRegStr HKLM "${CMDSTORE_KEY}\BloodyRAR.QuickZip" "" "Compresser en .zip (BloodyRAR)"
  WriteRegStr HKLM "${CMDSTORE_KEY}\BloodyRAR.QuickZip" "Icon" "$INSTDIR\BloodyRAR.exe,0"
  WriteRegStr HKLM "${CMDSTORE_KEY}\BloodyRAR.QuickZip\command" "" '"$INSTDIR\BloodyRAR.exe" --quick-zip "%1"'

  ; Cascading BloodyRAR menu on all files (*), folders, and folder backgrounds
  WriteRegStr HKLM "Software\Classes\*\shell\BloodyRAR" "MUIVerb" "BloodyRAR"
  WriteRegStr HKLM "Software\Classes\*\shell\BloodyRAR" "Icon" "$INSTDIR\BloodyRAR.exe,0"
  WriteRegStr HKLM "Software\Classes\*\shell\BloodyRAR" "SubCommands" "BloodyRAR.Open;BloodyRAR.ExtractDialog;BloodyRAR.ExtractFolder;BloodyRAR.ExtractHere;BloodyRAR.Test;BloodyRAR.AddDialog;BloodyRAR.QuickZip"

  WriteRegStr HKLM "Software\Classes\Directory\shell\BloodyRAR" "MUIVerb" "BloodyRAR"
  WriteRegStr HKLM "Software\Classes\Directory\shell\BloodyRAR" "Icon" "$INSTDIR\BloodyRAR.exe,0"
  WriteRegStr HKLM "Software\Classes\Directory\shell\BloodyRAR" "SubCommands" "BloodyRAR.AddDialog;BloodyRAR.QuickZip;BloodyRAR.Open"

  WriteRegStr HKLM "Software\Classes\Directory\Background\shell\BloodyRAR" "MUIVerb" "Ouvrir BloodyRAR ici"
  WriteRegStr HKLM "Software\Classes\Directory\Background\shell\BloodyRAR" "Icon" "$INSTDIR\BloodyRAR.exe,0"
  WriteRegStr HKLM "Software\Classes\Directory\Background\shell\BloodyRAR\command" "" '"$INSTDIR\BloodyRAR.exe" "%V"'

  ; File associations (OpenWithProgids)
  WriteRegStr HKLM "Software\Classes\BloodyRAR.Archive" "" "Archive BloodyRAR"
  WriteRegStr HKLM "Software\Classes\BloodyRAR.Archive\DefaultIcon" "" "$INSTDIR\BloodyRAR.exe,0"
  WriteRegStr HKLM "Software\Classes\BloodyRAR.Archive\shell\open\command" "" '"$INSTDIR\BloodyRAR.exe" --open "%1"'
  WriteRegStr HKLM "Software\Classes\.zip\OpenWithProgids" "BloodyRAR.Archive" ""
  WriteRegStr HKLM "Software\Classes\.rar\OpenWithProgids" "BloodyRAR.Archive" ""
  WriteRegStr HKLM "Software\Classes\.7z\OpenWithProgids" "BloodyRAR.Archive" ""
  WriteRegStr HKLM "Software\Classes\.tar\OpenWithProgids" "BloodyRAR.Archive" ""
  WriteRegStr HKLM "Software\Classes\.gz\OpenWithProgids" "BloodyRAR.Archive" ""
  WriteRegStr HKLM "Software\Classes\.tgz\OpenWithProgids" "BloodyRAR.Archive" ""
  WriteRegStr HKLM "Software\Classes\.zst\OpenWithProgids" "BloodyRAR.Archive" ""
  WriteRegStr HKLM "Software\Classes\.tzst\OpenWithProgids" "BloodyRAR.Archive" ""

  ; 2. Register Windows 11 Primary Context Menu (Sparse MSIX + IExplorerCommand) with -InputFormat None & hard timeout
  DetailPrint "Enregistrement du menu principal Windows 11 (Sparse MSIX)..."
  nsExec::ExecToLog /TIMEOUT=30000 '${POWERSHELL} -NoProfile -NonInteractive -InputFormat None -WindowStyle Hidden -ExecutionPolicy Bypass -File "$INSTDIR\register-windows-shell.ps1" -InstallDir "$INSTDIR" -MsixOnly'
  Pop $0

  ; Notify Windows Shell immediately
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd

Section "Uninstall"
  SetRegView 64
  nsExec::ExecToStack /TIMEOUT=5000 'taskkill /IM BloodyRAR.exe /F'
  Pop $0
  Pop $1

  ; Unregister Windows 11 Sparse MSIX with hard timeout
  nsExec::ExecToLog /TIMEOUT=30000 '${POWERSHELL} -NoProfile -NonInteractive -InputFormat None -WindowStyle Hidden -ExecutionPolicy Bypass -File "$INSTDIR\register-windows-shell.ps1" -InstallDir "$INSTDIR" -MsixOnly -Uninstall'
  Pop $0

  ; Clean Classic Context Menu & File Associations natively in NSIS
  DeleteRegKey HKLM "Software\Classes\*\shell\BloodyRAR"
  DeleteRegKey HKLM "Software\Classes\Directory\shell\BloodyRAR"
  DeleteRegKey HKLM "Software\Classes\Directory\Background\shell\BloodyRAR"
  DeleteRegKey HKLM "Software\Classes\BloodyRAR.Archive"
  ; Menu de secours écrit par l'application (bouton "Enregistrer le menu" sans le script).
  DeleteRegKey HKCU "Software\Classes\*\shell\BloodyRAR"
  DeleteRegKey HKCU "Software\Classes\Directory\shell\BloodyRAR"
  DeleteRegKey HKLM "${CMDSTORE_KEY}\BloodyRAR.Open"
  DeleteRegKey HKLM "${CMDSTORE_KEY}\BloodyRAR.ExtractDialog"
  DeleteRegKey HKLM "${CMDSTORE_KEY}\BloodyRAR.ExtractFolder"
  DeleteRegKey HKLM "${CMDSTORE_KEY}\BloodyRAR.ExtractHere"
  DeleteRegKey HKLM "${CMDSTORE_KEY}\BloodyRAR.Test"
  DeleteRegKey HKLM "${CMDSTORE_KEY}\BloodyRAR.AddDialog"
  DeleteRegKey HKLM "${CMDSTORE_KEY}\BloodyRAR.QuickZip"
  DeleteRegValue HKLM "Software\Classes\.zip\OpenWithProgids" "BloodyRAR.Archive"
  DeleteRegValue HKLM "Software\Classes\.rar\OpenWithProgids" "BloodyRAR.Archive"
  DeleteRegValue HKLM "Software\Classes\.7z\OpenWithProgids" "BloodyRAR.Archive"
  DeleteRegValue HKLM "Software\Classes\.tar\OpenWithProgids" "BloodyRAR.Archive"
  DeleteRegValue HKLM "Software\Classes\.gz\OpenWithProgids" "BloodyRAR.Archive"
  DeleteRegValue HKLM "Software\Classes\.tgz\OpenWithProgids" "BloodyRAR.Archive"
  DeleteRegValue HKLM "Software\Classes\.zst\OpenWithProgids" "BloodyRAR.Archive"
  DeleteRegValue HKLM "Software\Classes\.tzst\OpenWithProgids" "BloodyRAR.Archive"

  Delete "$DESKTOP\BloodyRAR.lnk"
  RMDir /r "$SMPROGRAMS\BloodyRAR"

  Delete "$INSTDIR\BloodyRAR.exe"
  Delete "$INSTDIR\bloodyrar-cli.exe"
  !insertmacro ReleaseShellDll
  Delete "$INSTDIR\bloodyrar_shell.dll.old"
  Delete "$INSTDIR\BloodyRAR_Shell.msix"
  Delete "$INSTDIR\BloodyRAR_Shell.cer"
  Delete "$INSTDIR\register-windows-shell.ps1"
  Delete "$INSTDIR\bloodyrar.ico"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir /REBOOTOK "$INSTDIR"
  SetRebootFlag false

  DeleteRegKey HKLM "${UNINST_KEY}"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd
