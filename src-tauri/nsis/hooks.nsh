; BloodyRAR NSIS Installer Hooks — Windows Explorer Context Menu Integration
; Registers cascading "BloodyRAR" menu for .zip archives and quick compression for folders (HKCU, zero-UAC).

!macro NSIS_HOOK_POSTINSTALL
  ; Cascading submenu on .zip files
  WriteRegStr HKCU "Software\Classes\SystemFileAssociations\.zip\shell\BloodyRAR" "MUIVerb" "BloodyRAR"
  WriteRegStr HKCU "Software\Classes\SystemFileAssociations\.zip\shell\BloodyRAR" "Icon" "$INSTDIR\bloodyrar.exe,0"
  WriteRegStr HKCU "Software\Classes\SystemFileAssociations\.zip\shell\BloodyRAR" "SubCommands" ""

  WriteRegStr HKCU "Software\Classes\SystemFileAssociations\.zip\shell\BloodyRAR\shell\01_open" "MUIVerb" "Ouvrir avec BloodyRAR"
  WriteRegStr HKCU "Software\Classes\SystemFileAssociations\.zip\shell\BloodyRAR\shell\01_open" "Icon" "$INSTDIR\bloodyrar.exe,0"
  WriteRegStr HKCU "Software\Classes\SystemFileAssociations\.zip\shell\BloodyRAR\shell\01_open\command" "" '"$INSTDIR\bloodyrar.exe" --open "%1"'

  WriteRegStr HKCU "Software\Classes\SystemFileAssociations\.zip\shell\BloodyRAR\shell\02_extract_folder" "MUIVerb" "Extraire vers un dossier (BloodyRAR)"
  WriteRegStr HKCU "Software\Classes\SystemFileAssociations\.zip\shell\BloodyRAR\shell\02_extract_folder" "Icon" "$INSTDIR\bloodyrar.exe,0"
  WriteRegStr HKCU "Software\Classes\SystemFileAssociations\.zip\shell\BloodyRAR\shell\02_extract_folder\command" "" '"$INSTDIR\bloodyrar-cli.exe" --extract-to-folder "%1"'

  WriteRegStr HKCU "Software\Classes\SystemFileAssociations\.zip\shell\BloodyRAR\shell\03_extract_here" "MUIVerb" "Extraire ici (BloodyRAR)"
  WriteRegStr HKCU "Software\Classes\SystemFileAssociations\.zip\shell\BloodyRAR\shell\03_extract_here" "Icon" "$INSTDIR\bloodyrar.exe,0"
  WriteRegStr HKCU "Software\Classes\SystemFileAssociations\.zip\shell\BloodyRAR\shell\03_extract_here\command" "" '"$INSTDIR\bloodyrar-cli.exe" --extract-here "%1"'

  WriteRegStr HKCU "Software\Classes\SystemFileAssociations\.zip\shell\BloodyRAR\shell\04_test" "MUIVerb" "Tester l'archive CRC32 (BloodyRAR)"
  WriteRegStr HKCU "Software\Classes\SystemFileAssociations\.zip\shell\BloodyRAR\shell\04_test" "Icon" "$INSTDIR\bloodyrar.exe,0"
  WriteRegStr HKCU "Software\Classes\SystemFileAssociations\.zip\shell\BloodyRAR\shell\04_test\command" "" 'cmd.exe /k ""$INSTDIR\bloodyrar-cli.exe" --test "%1""'

  ; Quick ZIP compression on folders
  WriteRegStr HKCU "Software\Classes\Directory\shell\BloodyRAR_QuickZip" "MUIVerb" "Compresser en .zip avec BloodyRAR"
  WriteRegStr HKCU "Software\Classes\Directory\shell\BloodyRAR_QuickZip" "Icon" "$INSTDIR\bloodyrar.exe,0"
  WriteRegStr HKCU "Software\Classes\Directory\shell\BloodyRAR_QuickZip\command" "" '"$INSTDIR\bloodyrar-cli.exe" --quick-zip "%1"'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  DeleteRegKey HKCU "Software\Classes\SystemFileAssociations\.zip\shell\BloodyRAR"
  DeleteRegKey HKCU "Software\Classes\Directory\shell\BloodyRAR_QuickZip"
!macroend
