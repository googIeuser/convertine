; Custom choices are declared globally; the Tauri template owns welcome/license/uninstall pages.
!include nsDialogs.nsh
Var ConvertineExplorer
Var ConvertineExplorerCheck
Var ConvertineEngines
Var ConvertineEnginesCheck
Page custom ConvertineChoices ConvertineChoicesLeave
Function ConvertineChoices
  IfSilent 0 +2
    Abort
  ${If} $LANGUAGE == 1055
    !insertmacro MUI_HEADER_TEXT "Convertine" "Kurulum seçenekleri"
  ${Else}
    !insertmacro MUI_HEADER_TEXT "Convertine" "Setup options"
  ${EndIf}
  nsDialogs::Create 1018
  Pop $0
  ${If} $LANGUAGE == 1055
    ${NSD_CreateLabel} 0 0 100% 30u "İsteğe bağlı kullanıcı menüsü. Yönetici izni gerekmez."
  ${Else}
    ${NSD_CreateLabel} 0 0 100% 30u "Optional per-user integration. No administrator permission is required."
  ${EndIf}
  Pop $0
  ${If} $LANGUAGE == 1055
    ${NSD_CreateCheckbox} 0 40u 100% 20u "Dosya menüsüne ekle"
  ${Else}
    ${NSD_CreateCheckbox} 0 40u 100% 20u "Add Explorer menu"
  ${EndIf}
  Pop $ConvertineExplorerCheck
  ${NSD_Check} $ConvertineExplorerCheck
  ClearErrors
  ReadRegDWORD $0 HKCU "Software\ConvertineDesktop" "ExplorerEnabled"
  IfErrors +3
  IntCmp $0 0 0 +2 +2
    ${NSD_Uncheck} $ConvertineExplorerCheck
  ${If} $LANGUAGE == 1055
    ${NSD_CreateCheckbox} 0 66u 100% 20u "Eksik dönüştürme motorlarını kur"
  ${Else}
    ${NSD_CreateCheckbox} 0 66u 100% 20u "Install missing conversion engines"
  ${EndIf}
  Pop $ConvertineEnginesCheck
  ${NSD_Check} $ConvertineEnginesCheck
  ${If} $LANGUAGE == 1055
    ${NSD_CreateLabel} 0 90u 100% 42u "LibreDWG, HEIC, PDFium, FFmpeg, Pandoc ve LibreOffice indirilir. Bu seçim motorların lisans koşullarını kabul eder. LibreOffice yönetici izni isteyebilir."
  ${Else}
    ${NSD_CreateLabel} 0 90u 100% 42u "Downloads LibreDWG, HEIC, PDFium, FFmpeg, Pandoc and LibreOffice. This selection accepts the engine licenses. LibreOffice may request administrator permission."
  ${EndIf}
  Pop $0
  nsDialogs::Show
FunctionEnd
Function ConvertineChoicesLeave
  ${NSD_GetState} $ConvertineExplorerCheck $ConvertineExplorer
  ${NSD_GetState} $ConvertineEnginesCheck $ConvertineEngines
FunctionEnd
!macro NSIS_HOOK_PREINSTALL
  ${If} $ConvertineExplorer == ""
    StrCpy $ConvertineExplorer 1
    ClearErrors
    ReadRegDWORD $0 HKCU "Software\ConvertineDesktop" "ExplorerEnabled"
    ${IfNot} ${Errors}
      StrCpy $ConvertineExplorer $0
    ${EndIf}
  ${EndIf}
  ClearErrors
  ${GetOptions} $CMDLINE "/NOEXPLORER" $0
  ${IfNot} ${Errors}
    StrCpy $ConvertineExplorer 0
  ${EndIf}
!macroend
!macro CONVERTINE_REFRESH_ICONS
  ; The shell caches icons by path; after a reinstall into the same folder it can
  ; keep showing an older icon. SHCNE_ASSOCCHANGED with SHCNF_FLUSH asks Explorer
  ; to refresh, and ie4uinit -show rebuilds the per-user icon cache.
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0x1000, p 0, p 0)'
  nsExec::Exec '"$SYSDIR\ie4uinit.exe" -show'
  Pop $0
!macroend
!macro NSIS_HOOK_POSTINSTALL
  nsExec::ExecToLog '"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$INSTDIR\setup-prerequisites.ps1"'
  Pop $0
  ${If} $0 == 3010
    SetRebootFlag true
  ${EndIf}
  ${If} $0 != 0
  ${AndIf} $0 != 1638
  ${AndIf} $0 != 3010
    SetErrorLevel 1
    ${If} $LANGUAGE == 1055
      Abort "Microsoft Visual C++ x64 çalışma zamanı kurulamadı."
    ${Else}
      Abort "Microsoft Visual C++ x64 runtime installation failed."
    ${EndIf}
  ${EndIf}
  ; Silent installs require explicit license acceptance through /ENGINES.
  ClearErrors
  ${GetOptions} $CMDLINE "/ENGINES" $0
  ${IfNot} ${Errors}
    StrCpy $ConvertineEngines 1
  ${EndIf}
  ${If} $ConvertineEngines == 1
  ${AndIf} $UpdateMode <> 1
    DetailPrint "Installing conversion engines..."
    nsExec::ExecToLog '"$INSTDIR\cli\convertine.exe" engines install-missing --accept-license'
    Pop $0
    nsExec::ExecToLog '"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$INSTDIR\setup-prerequisites.ps1" -LibreOffice'
    Pop $1
    ${If} $1 == 3010
      SetRebootFlag true
      StrCpy $1 0
    ${EndIf}
    ${If} $0 != 0
    ${OrIf} $1 != 0
      SetErrorLevel 1
      ${If} $LANGUAGE == 1055
        MessageBox MB_OK|MB_ICONEXCLAMATION "Bazı motorlar kurulamadı. Mevcut motorları Ayarlar → Motorlar altında görebilirsin." /SD IDOK
      ${Else}
        MessageBox MB_OK|MB_ICONEXCLAMATION "Some engines could not be installed. See Settings → Engines for available engines." /SD IDOK
      ${EndIf}
    ${EndIf}
  ${EndIf}
  WriteRegDWORD HKCU "Software\ConvertineDesktop" "ExplorerEnabled" $ConvertineExplorer
  ${If} $ConvertineExplorer = 1
    ClearErrors
    ReadRegStr $0 HKCU "Software\ConvertineDesktop" "UILanguage"
    ${If} $0 == "tr"
      WriteRegStr HKCU "Software\Classes\*\shell\Convertine" "" "Convertine ile dönüştür"
    ${ElseIf} $0 == "en"
      WriteRegStr HKCU "Software\Classes\*\shell\Convertine" "" "Convert with Convertine"
    ${ElseIf} $LANGUAGE == 1055
      WriteRegStr HKCU "Software\Classes\*\shell\Convertine" "" "Convertine ile dönüştür"
    ${Else}
      WriteRegStr HKCU "Software\Classes\*\shell\Convertine" "" "Convert with Convertine"
    ${EndIf}
    WriteRegStr HKCU "Software\Classes\*\shell\Convertine" "Icon" "$INSTDIR\convertine.exe"
    WriteRegStr HKCU "Software\Classes\*\shell\Convertine" "MultiSelectModel" "Player"
    WriteRegStr HKCU "Software\Classes\*\shell\Convertine\command" "" '$\"$INSTDIR\convertine.exe$\" --quick $\"%1$\"'
  ${Else}
    DeleteRegKey HKCU "Software\Classes\*\shell\Convertine"
  ${EndIf}
  ClearErrors
  ${GetOptions} $CMDLINE "/NODESKTOP" $0
  ${IfNot} ${Errors}
    Delete "$DESKTOP\Convertine.lnk"
  ${EndIf}
  !insertmacro CONVERTINE_REFRESH_ICONS
!macroend
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegKey HKCU "Software\Classes\*\shell\Convertine"
    DeleteRegKey HKCU "Software\ConvertineDesktop"
    DeleteRegKey HKCU "Software\convertine\Convertine"
    DeleteRegKey /ifempty HKCU "Software\convertine"
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Convertine"
  ${EndIf}
!macroend
