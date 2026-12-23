; BloodyRAR 2.0.0 — Pure Native Windows x64 Setup Installer (NSIS, Zero-Tauri / Zero-WebView)
; Installs BloodyRAR.exe (Native GPU App), bloodyrar-cli.exe (Blood 0.0.19), bloodyrar_shell.dll (Win11 COM),
; BloodyRAR_Shell.msix (Win11 Primary Context Menu) + Classic Explorer Context Menu + Associations + Auto-Updater.

Unicode true
!include "MUI2.nsh"
!include "x64.nsh"

!define APP_NAME "BloodyRAR"
!ifndef APP_VERSION
  !define APP_VERSION "2.0.0"
!endif
!define APP_PUBLISHER "t12lve / BloodyRAR"
!define APP_URL "https://github.com/t12lve/BloodyRAR"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\BloodyRAR"

Name "${APP_NAME} ${APP_VERSION}"
OutFile "BloodyRAR-${APP_VERSION}-windows-x64-setup.exe"
InstallDir "$PROGRAMFILES64\BloodyRAR"
InstallDirRegKey HKLM "${UNINST_KEY}" "InstallLocation"
RequestExecutionLevel admin
SetCompressor /SOLID lzma

!define MUI_ICON "bloodyrar.ico"
!define MUI_UNICON "bloodyrar.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\BloodyRAR.exe"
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

Section "BloodyRAR (Application Native GPU + Menu Contextuel Windows 11)" SecMain
  SectionIn RO
  SetRegView 64
  SetOutPath "$INSTDIR"

  ; Close any running instance cleanly before upgrading
  nsExec::ExecToStack 'taskkill /IM BloodyRAR.exe /F'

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

  ; Register BOTH Windows 11 Primary Context Menu (Sparse MSIX + IExplorerCommand) AND Classic Context Menu (CommandStore)
  DetailPrint "Enregistrement du menu contextuel Windows 11 et du menu classique Explorer..."
  nsExec::ExecToLog 'powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$INSTDIR\register-windows-shell.ps1" -InstallDir "$INSTDIR"'

  ; Notify Windows Shell immediately
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd

Section "Uninstall"
  SetRegView 64
  nsExec::ExecToStack 'taskkill /IM BloodyRAR.exe /F'

  ; Unregister Windows 11 Sparse MSIX + Classic Explorer Context Menu + Associations
  nsExec::ExecToLog 'powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$INSTDIR\register-windows-shell.ps1" -InstallDir "$INSTDIR" -Uninstall'

  Delete "$DESKTOP\BloodyRAR.lnk"
  RMDir /r "$SMPROGRAMS\BloodyRAR"

  Delete "$INSTDIR\BloodyRAR.exe"
  Delete "$INSTDIR\bloodyrar-cli.exe"
  Delete "$INSTDIR\bloodyrar_shell.dll"
  Delete "$INSTDIR\BloodyRAR_Shell.msix"
  Delete "$INSTDIR\BloodyRAR_Shell.cer"
  Delete "$INSTDIR\register-windows-shell.ps1"
  Delete "$INSTDIR\bloodyrar.ico"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"

  DeleteRegKey HKLM "${UNINST_KEY}"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd
