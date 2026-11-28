Unicode true
ManifestDPIAware true
RequestExecutionLevel user
SetCompressor /SOLID lzma

!include MUI2.nsh
!include FileFunc.nsh
!include LogicLib.nsh

!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${PRODUCT}"
!define APP_KEY "Software\${PRODUCT}"
!define CLIENT_KEY "Software\Clients\StartMenuInternet\${CLIENT}"
!define CAPABILITIES_KEY "${CLIENT_KEY}\Capabilities"
!define CLASS_KEY "Software\Classes\${CLASS}"
!define REGISTERED_APPLICATIONS "Software\RegisteredApplications"
!define SHCNE_ASSOCCHANGED 0x08000000
!define SHCNF_DWORD_FLUSH 0x1003
!define ENVIRONMENT_KEY "Environment"
!define PATH_VALUE "Path"
!define PATH_ENTRY "PathEntry"
!define HKEY_CURRENT_USER 0x80000001
!define KEY_READ_WRITE 0x2001F
!define ERROR_FILE_NOT_FOUND 2
!define REG_SZ 1
!define REG_EXPAND_SZ 2
!define SEMICOLON 59
!define HWND_BROADCAST 0xFFFF
!define WM_SETTINGCHANGE 0x001A
!define SMTO_ABORTIFHUNG 0x0002
!define BROADCAST_WAIT 5000

Name "${PRODUCT}"
OutFile "${OUTFILE}"
!ifdef SIGN
  !finalize '${SIGN}' = 0
  !uninstfinalize '${SIGN}' = 0
!endif
InstallDir "$LOCALAPPDATA\Programs\${PRODUCT}"
InstallDirRegKey HKCU "${APP_KEY}" "InstallDir"
BrandingText "${PRODUCT} ${VERSION}"

!define MUI_ICON "${STAGE}\${ICON}"
!define MUI_UNICON "${STAGE}\${ICON}"
!define MUI_ABORTWARNING

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "${LICENSE_FILE}"
!insertmacro MUI_PAGE_DIRECTORY
!define MUI_PAGE_HEADER_TEXT "Command line"
!define MUI_PAGE_HEADER_SUBTEXT "Choose whether ${CLI_NAME} runs from any command prompt."
!define MUI_COMPONENTSPAGE_TEXT_TOP "${CLI_NAME}, the command line of ${PRODUCT}, is installed beside it. Adding its folder to PATH lets a command prompt run it by name."
!define MUI_COMPONENTSPAGE_NODESC
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\${PROGRAM}"
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

Section "-Install"
  SetOutPath "$INSTDIR"
  File /r "${STAGE}\*"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortCut "$SMPROGRAMS\${PRODUCT}.lnk" "$INSTDIR\${PROGRAM}" "" "$INSTDIR\${ICON}"
  WriteRegStr HKCU "${APP_KEY}" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${PRODUCT}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "${PUBLISHER}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "URLInfoAbout" "${URL}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\${ICON}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "EstimatedSize" "$0"
SectionEnd

Section "-Browser registration"
  WriteRegStr HKCU "${CLASS_KEY}" "" "${PRODUCT} link"
  WriteRegStr HKCU "${CLASS_KEY}\DefaultIcon" "" "$INSTDIR\${ICON},0"
  WriteRegStr HKCU "${CLASS_KEY}\shell\open\command" "" '"$INSTDIR\${PROGRAM}" "%1"'
  WriteRegStr HKCU "${CLIENT_KEY}" "" "${PRODUCT}"
  WriteRegStr HKCU "${CLIENT_KEY}\DefaultIcon" "" "$INSTDIR\${ICON},0"
  WriteRegStr HKCU "${CLIENT_KEY}\shell\open\command" "" '"$INSTDIR\${PROGRAM}"'
  WriteRegStr HKCU "${CAPABILITIES_KEY}" "ApplicationName" "${PRODUCT}"
  WriteRegStr HKCU "${CAPABILITIES_KEY}" "ApplicationDescription" "${SUMMARY}"
  WriteRegStr HKCU "${CAPABILITIES_KEY}\StartMenu" "StartMenuInternet" "${CLIENT}"
  WriteRegStr HKCU "${CAPABILITIES_KEY}\URLAssociations" "http" "${CLASS}"
  WriteRegStr HKCU "${CAPABILITIES_KEY}\URLAssociations" "https" "${CLASS}"
  WriteRegStr HKCU "${REGISTERED_APPLICATIONS}" "${PRODUCT}" "${CAPABILITIES_KEY}"
  System::Call 'shell32::SHChangeNotify(i ${SHCNE_ASSOCCHANGED}, i ${SHCNF_DWORD_FLUSH}, p 0, p 0)'
SectionEnd

Section "Add ${CLI_NAME} to PATH"
  Call AddToPath
SectionEnd

Function AddToPath
  System::Call 'advapi32::RegCreateKeyExW(p ${HKEY_CURRENT_USER}, w "${ENVIRONMENT_KEY}", i 0, p 0, i 0, i ${KEY_READ_WRITE}, p 0, *p .r1, p 0) i .r0'
  ${If} $0 <> 0
    Return
  ${EndIf}
  StrCpy $3 0
  System::Call 'advapi32::RegQueryValueExW(p r1, w "${PATH_VALUE}", p 0, *i .r2, p 0, *i 0 r3) i .r0'
  ${If} $0 = ${ERROR_FILE_NOT_FOUND}
    StrCpy $2 ${REG_EXPAND_SZ}
    StrCpy $3 0
  ${ElseIf} $0 <> 0
    Goto close
  ${EndIf}
  ${If} $2 <> ${REG_SZ}
  ${AndIf} $2 <> ${REG_EXPAND_SZ}
    Goto close
  ${EndIf}
  StrLen $4 "$INSTDIR"
  IntOp $4 $4 + 4
  IntOp $4 $4 * 2
  IntOp $4 $4 + $3
  System::Alloc $4
  Pop $5
  System::Alloc $4
  Pop $6
  ${If} $3 > 0
    System::Call 'advapi32::RegQueryValueExW(p r1, w "${PATH_VALUE}", p 0, p 0, p r5, *i r3 r3) i .r0'
    ${If} $0 <> 0
      Goto free
    ${EndIf}
  ${EndIf}
  System::Call 'kernel32::lstrcpyW(p r6, w ";")'
  System::Call 'kernel32::lstrcatW(p r6, p r5)'
  System::Call 'kernel32::lstrcatW(p r6, w ";")'
  System::Call 'shlwapi::StrStrIW(p r6, w ";$INSTDIR;") p .r0'
  ${If} $0 = 0
    System::Call 'kernel32::lstrlenW(p r5) i .r7'
    ${If} $7 > 0
      IntOp $8 $7 - 1
      IntOp $8 $8 * 2
      IntPtrOp $8 $5 + $8
      System::Call '*$8(&i2 .r8)'
      ${If} $8 <> ${SEMICOLON}
        System::Call 'kernel32::lstrcatW(p r5, w ";")'
      ${EndIf}
    ${EndIf}
    System::Call 'kernel32::lstrcatW(p r5, w "$INSTDIR")'
    System::Call 'kernel32::lstrlenW(p r5) i .r7'
    IntOp $7 $7 + 1
    IntOp $7 $7 * 2
    System::Call 'advapi32::RegSetValueExW(p r1, w "${PATH_VALUE}", i 0, i r2, p r5, i r7) i .r0'
    ${If} $0 = 0
      WriteRegStr HKCU "${APP_KEY}" "${PATH_ENTRY}" "$INSTDIR"
      System::Call 'user32::SendMessageTimeoutW(p ${HWND_BROADCAST}, i ${WM_SETTINGCHANGE}, p 0, w "${ENVIRONMENT_KEY}", i ${SMTO_ABORTIFHUNG}, i ${BROADCAST_WAIT}, *p .r0)'
    ${EndIf}
  ${EndIf}
  free:
  System::Free $5
  System::Free $6
  close:
  System::Call 'advapi32::RegCloseKey(p r1)'
FunctionEnd

Function un.RemoveFromPath
  ReadRegStr $9 HKCU "${APP_KEY}" "${PATH_ENTRY}"
  ${If} $9 == ""
    Return
  ${EndIf}
  System::Call 'advapi32::RegOpenKeyExW(p ${HKEY_CURRENT_USER}, w "${ENVIRONMENT_KEY}", i 0, i ${KEY_READ_WRITE}, *p .r1) i .r0'
  ${If} $0 <> 0
    Return
  ${EndIf}
  StrCpy $3 0
  System::Call 'advapi32::RegQueryValueExW(p r1, w "${PATH_VALUE}", p 0, *i .r2, p 0, *i 0 r3) i .r0'
  ${If} $0 <> 0
  ${OrIf} $3 = 0
    Goto close
  ${EndIf}
  IntOp $4 $3 + 8
  System::Alloc $4
  Pop $5
  System::Alloc $4
  Pop $6
  System::Call 'advapi32::RegQueryValueExW(p r1, w "${PATH_VALUE}", p 0, p 0, p r5, *i r3 r3) i .r0'
  ${If} $0 <> 0
    Goto free
  ${EndIf}
  System::Call 'kernel32::lstrcpyW(p r6, w ";")'
  System::Call 'kernel32::lstrcatW(p r6, p r5)'
  System::Call 'kernel32::lstrcatW(p r6, w ";")'
  System::Call 'shlwapi::StrStrIW(p r6, w ";$9;") p .r7'
  ${If} $7 = 0
    Goto free
  ${EndIf}
  StrLen $8 "$9"
  IntOp $8 $8 + 1
  IntOp $8 $8 * 2
  IntPtrOp $8 $7 + $8
  System::Call 'kernel32::lstrlenW(p r8) i .r0'
  IntOp $0 $0 + 1
  IntOp $0 $0 * 2
  System::Call 'kernel32::RtlMoveMemory(p r7, p r8, i r0)'
  System::Call 'kernel32::lstrlenW(p r6) i .r0'
  IntOp $0 $0 - 1
  IntOp $0 $0 * 2
  IntPtrOp $0 $6 + $0
  System::Call '*$0(&i2 0)'
  IntPtrOp $8 $6 + 2
  System::Call 'kernel32::lstrlenW(p r8) i .r0'
  IntOp $0 $0 + 1
  IntOp $0 $0 * 2
  System::Call 'advapi32::RegSetValueExW(p r1, w "${PATH_VALUE}", i 0, i r2, p r8, i r0) i .r0'
  System::Call 'user32::SendMessageTimeoutW(p ${HWND_BROADCAST}, i ${WM_SETTINGCHANGE}, p 0, w "${ENVIRONMENT_KEY}", i ${SMTO_ABORTIFHUNG}, i ${BROADCAST_WAIT}, *p .r0)'
  free:
  System::Free $5
  System::Free $6
  close:
  System::Call 'advapi32::RegCloseKey(p r1)'
FunctionEnd

Section "Uninstall"
  Call un.RemoveFromPath
  Delete "$SMPROGRAMS\${PRODUCT}.lnk"
  Delete "$INSTDIR\${PROGRAM}"
  Delete "$INSTDIR\${CLI_PROGRAM}"
  Delete "$INSTDIR\${ICON}"
  Delete "$INSTDIR\${LICENSE_NAME}"
  Delete "$INSTDIR\${FONT_LICENSE_NAME}"
  Delete "$INSTDIR\${CHROMIUM_LICENSE_NAME}"
  Delete "$INSTDIR\${MOZILLA_LICENSE_NAME}"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegValue HKCU "${REGISTERED_APPLICATIONS}" "${PRODUCT}"
  DeleteRegKey HKCU "${CLIENT_KEY}"
  DeleteRegKey HKCU "${CLASS_KEY}"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
  DeleteRegKey HKCU "${APP_KEY}"
  System::Call 'shell32::SHChangeNotify(i ${SHCNE_ASSOCCHANGED}, i ${SHCNF_DWORD_FLUSH}, p 0, p 0)'
SectionEnd
