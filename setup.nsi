Unicode true
!include "MUI2.nsh"
!include "x64.nsh"
!include "WinVer.nsh"
Name "Horizon Standard"
OutFile "..\outputs\Horizon-Standard-Setup.exe"
InstallDir "$LOCALAPPDATA\Horizon Standard"
RequestExecutionLevel user
SetCompressor /SOLID lzma
BrandingText "Horizon Standard   /   0.3.3"
VIProductVersion "0.3.3.0"
VIAddVersionKey "ProductName" "Horizon Standard"
VIAddVersionKey "FileDescription" "Horizon Standard för Windows 11"
VIAddVersionKey "FileVersion" "0.3.3"
VIAddVersionKey "LegalCopyright" "Horizon Standard"
!define APPKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\HorizonStandard"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TITLE "Välkommen till Horizon Standard"
!define MUI_WELCOMEPAGE_TEXT "Ett flytande verktygsfält för Windows 11 med dina egna program, systemvärden, musik och väder.$\r$\n$\r$\nFältet installeras för ditt konto. Horizon döljer Windows aktivitetsfält och Start-knappen på huvudskärmen. Windows-tangenten öppnar Start. Fältet kommer tillbaka när Horizon avslutas.$\r$\n$\r$\nAvsluta Horizon Standard före en uppdatering."
!insertmacro MUI_PAGE_WELCOME
!define MUI_COMPONENTSPAGE_SMALLDESC
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\HorizonStandard.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Starta Horizon Standard"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Swedish"
!include "Sections.nsh"
!macro QUIETCHECK
 ${IfNot} ${RunningX64}
 MessageBox MB_OK "Windows x64 krävs." /SD IDOK
 Abort
 ${EndIf}
 FindWindow $0 "StandardFloat01"
 ${If} $0 != 0
 MessageBox MB_OK "Avsluta Horizon Standard och försök igen." /SD IDOK
 Abort
 ${EndIf}
!macroend
Function .onInit
 SetShellVarContext current
 StrCpy $INSTDIR "$LOCALAPPDATA\Horizon Standard"
 !insertmacro QUIETCHECK
FunctionEnd
Section "Horizon Standard" Core
 SectionIn RO
 SetOutPath "$INSTDIR"
 File /oname=HorizonStandard.exe "${BIN}"
 File /oname=horizon-standard-guard.exe "${GUARD}"
 File "Manual.txt"
 File "Licenses.txt"
 WriteUninstaller "$INSTDIR\Avinstallera.exe"
 CreateShortcut "$SMPROGRAMS\Horizon Standard.lnk" "$INSTDIR\HorizonStandard.exe"
 CreateShortcut "$SMPROGRAMS\Horizon Standard – återställ Windows aktivitetsfält.lnk" "$INSTDIR\horizon-standard-guard.exe" "--restore" "$INSTDIR\HorizonStandard.exe"
 WriteRegStr HKCU "${APPKEY}" "DisplayName" "Horizon Standard"
 WriteRegStr HKCU "${APPKEY}" "DisplayVersion" "0.3.3"
 WriteRegStr HKCU "${APPKEY}" "DisplayIcon" "$INSTDIR\HorizonStandard.exe"
 WriteRegStr HKCU "${APPKEY}" "UninstallString" '"$INSTDIR\Avinstallera.exe"'
 WriteRegDWORD HKCU "${APPKEY}" "NoModify" 1
 WriteRegDWORD HKCU "${APPKEY}" "NoRepair" 1
SectionEnd
Section "Genväg på skrivbordet" Desk
 CreateShortcut "$DESKTOP\Horizon Standard.lnk" "$INSTDIR\HorizonStandard.exe"
SectionEnd
Section "Starta vid inloggning" Auto
 CreateShortcut "$SMSTARTUP\Horizon Standard.lnk" "$INSTDIR\HorizonStandard.exe"
SectionEnd
Section -Finish
 ${IfNot} ${SectionIsSelected} ${Auto}
 Delete "$SMSTARTUP\Horizon Standard.lnk"
 ${EndIf}
 ${IfNot} ${SectionIsSelected} ${Desk}
 Delete "$DESKTOP\Horizon Standard.lnk"
 ${EndIf}
SectionEnd
!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
 !insertmacro MUI_DESCRIPTION_TEXT ${Core} "Verktygsfält, manual och genväg i Start-menyn."
 !insertmacro MUI_DESCRIPTION_TEXT ${Desk} "Öppna Horizon Standard från skrivbordet."
 !insertmacro MUI_DESCRIPTION_TEXT ${Auto} "Starta automatiskt när du loggar in på ditt konto."
!insertmacro MUI_FUNCTION_DESCRIPTION_END
Function un.onInit
 SetShellVarContext current
 !insertmacro QUIETCHECK
FunctionEnd
Section "Uninstall"
 Delete "$SMPROGRAMS\Horizon Standard – återställ Windows aktivitetsfält.lnk"
 Delete "$INSTDIR\horizon-standard-guard.exe"
 Delete "$INSTDIR\HorizonStandard.exe"
 Delete "$INSTDIR\Manual.txt"
 Delete "$INSTDIR\Licenses.txt"
 Delete "$INSTDIR\Avinstallera.exe"
 Delete "$SMPROGRAMS\Horizon Standard.lnk"
 Delete "$DESKTOP\Horizon Standard.lnk"
 Delete "$SMSTARTUP\Horizon Standard.lnk"
 DeleteRegKey HKCU "${APPKEY}"
 RMDir "$INSTDIR"
SectionEnd





