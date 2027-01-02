Unicode true
!include "MUI2.nsh"
!include "x64.nsh"
!include "WinVer.nsh"
Name "Horizon Standard"
!ifndef DIST
 !define DIST "..\outputs"
!endif
OutFile "${DIST}\Horizon-Standard-Setup.exe"
InstallDir "$LOCALAPPDATA\Horizon Standard"
RequestExecutionLevel user
SetCompressor /SOLID lzma
BrandingText "Horizon Standard   /   0.5.3"
VIProductVersion "0.5.3.0"
VIAddVersionKey "ProductVersion" "0.5.3"
VIAddVersionKey "ProductName" "Horizon Standard"
VIAddVersionKey "FileDescription" "Horizon Standard for Windows 11"
VIAddVersionKey "FileVersion" "0.5.3"
VIAddVersionKey "LegalCopyright" "Horizon Standard"
!define APPKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\HorizonStandard"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TITLE "$(HSWelcome)"
!define MUI_WELCOMEPAGE_TEXT "$(HSIntro)"
!insertmacro MUI_PAGE_WELCOME
!define MUI_COMPONENTSPAGE_SMALLDESC
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\HorizonStandard.exe"
!define MUI_FINISHPAGE_RUN_TEXT "$(HSLaunch)"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Swedish"
LangString HSWelcome ${LANG_ENGLISH} "Welcome to Horizon Standard"
LangString HSWelcome ${LANG_SWEDISH} "Välkommen till Horizon Standard"
LangString HSIntro ${LANG_ENGLISH} "A floating Windows 11 toolbar for apps, system stats, media and weather.$\r$\n$\r$\nHorizon hides the taskbar and Start button on your primary screen. Press the Windows key to open Start. Exit Horizon to bring the taskbar back.$\r$\n$\r$\nClose Horizon Standard before updating.$\r$\n$\r$\nPrivacy: settings stay local. GitHub receives update checks. Optional weather sends city and coordinates to Open-Meteo. Both services receive your IP address. Select Offline on the next page to disable both and pause servers. You can enable each later."
LangString HSIntro ${LANG_SWEDISH} "Ett flytande verktygsfält för Windows 11 med dina egna program, systemvärden, musik och väder.$\r$\n$\r$\nFältet installeras för ditt konto. Horizon döljer Windows aktivitetsfält och Start-knappen på huvudskärmen. Windows-tangenten öppnar Start. Fältet kommer tillbaka när Horizon avslutas.$\r$\n$\r$\nAvsluta Horizon Standard före en uppdatering.$\r$\n$\r$\nIntegritet: inställningar sparas lokalt. GitHub får versionsfrågor. Valfritt väder skickar ort och koordinater till Open-Meteo. Båda ser din IP-adress. Välj Offline på nästa sida för att stänga av båda och pausa servrar. De kan aktiveras separat senare."
LangString HSLaunch ${LANG_ENGLISH} "Launch Horizon Standard"
LangString HSLaunch ${LANG_SWEDISH} "Starta Horizon Standard"
LangString HSX64 ${LANG_ENGLISH} "Windows x64 is required."
LangString HSX64 ${LANG_SWEDISH} "Windows x64 krävs."
LangString HSRunning ${LANG_ENGLISH} "Close Horizon Standard and try again."
LangString HSRunning ${LANG_SWEDISH} "Avsluta Horizon Standard och försök igen."
LangString HSShortcut ${LANG_ENGLISH} "Desktop shortcut"
LangString HSShortcut ${LANG_SWEDISH} "Genväg på skrivbordet"
LangString HSStartup ${LANG_ENGLISH} "Start at sign-in"
LangString HSStartup ${LANG_SWEDISH} "Starta vid inloggning"
LangString HSAppDesc ${LANG_ENGLISH} "Toolbar, manuals and Start menu shortcut."
LangString HSAppDesc ${LANG_SWEDISH} "Verktygsfält, manual och genväg i Start-menyn."
LangString HSDeskDesc ${LANG_ENGLISH} "Open Horizon Standard from your desktop."
LangString HSDeskDesc ${LANG_SWEDISH} "Öppna Horizon Standard från skrivbordet."
LangString HSAutoDesc ${LANG_ENGLISH} "Start automatically when you sign in."
LangString HSAutoDesc ${LANG_SWEDISH} "Starta automatiskt när du loggar in på ditt konto."

!include "Sections.nsh"
!macro QUIETCHECK
 ${IfNot} ${RunningX64}
 MessageBox MB_OK "$(HSX64)" /SD IDOK
 Abort
 ${EndIf}
 FindWindow $0 "StandardFloat01"
 ${If} $0 != 0
 MessageBox MB_OK "$(HSRunning)" /SD IDOK
 Abort
 ${EndIf}
!macroend
Function .onInit
 !insertmacro MUI_LANGDLL_DISPLAY
 SetShellVarContext current
 StrCpy $INSTDIR "$LOCALAPPDATA\Horizon Standard"
 !insertmacro QUIETCHECK
FunctionEnd
Section "Horizon Standard" Core
 SectionIn RO
 SetOutPath "$INSTDIR"
 File /oname=HorizonStandard.exe "${BIN}"
 File /oname=horizon-standard-guard.exe "${GUARD}"
 File "Servers.txt"
 File "Manual.txt"
 File "Manual.sv.txt"
 File "Licenses.txt"
 File "LICENSE"
 File "PRIVACY.md"
 WriteUninstaller "$INSTDIR\Avinstallera.exe"
 CreateShortcut "$SMPROGRAMS\Horizon Standard.lnk" "$INSTDIR\HorizonStandard.exe"
 Delete "$SMPROGRAMS\Horizon Standard – återställ Windows aktivitetsfält.lnk"
 Delete "$SMPROGRAMS\Horizon Standard – Restore Windows taskbar.lnk"
 ${If} $LANGUAGE == ${LANG_SWEDISH}
  CreateShortcut "$SMPROGRAMS\Horizon Standard – återställ Windows aktivitetsfält.lnk" "$INSTDIR\horizon-standard-guard.exe" "--restore" "$INSTDIR\HorizonStandard.exe"
 ${Else}
  CreateShortcut "$SMPROGRAMS\Horizon Standard – Restore Windows taskbar.lnk" "$INSTDIR\horizon-standard-guard.exe" "--restore" "$INSTDIR\HorizonStandard.exe"
 ${EndIf}
 WriteRegStr HKCU "${APPKEY}" "DisplayName" "Horizon Standard"
 WriteRegStr HKCU "${APPKEY}" "DisplayVersion" "0.5.3"
 WriteRegStr HKCU "${APPKEY}" "DisplayIcon" "$INSTDIR\HorizonStandard.exe"
 WriteRegStr HKCU "${APPKEY}" "UninstallString" '"$INSTDIR\Avinstallera.exe"'
 WriteRegDWORD HKCU "${APPKEY}" "NoModify" 1
 WriteRegDWORD HKCU "${APPKEY}" "NoRepair" 1
SectionEnd
Section "$(HSShortcut)" Desk
 CreateShortcut "$DESKTOP\Horizon Standard.lnk" "$INSTDIR\HorizonStandard.exe"
SectionEnd
Section "$(HSStartup)" Auto
 CreateShortcut "$SMSTARTUP\Horizon Standard.lnk" "$INSTDIR\HorizonStandard.exe"
SectionEnd
LangString HSOffline ${LANG_ENGLISH} "Offline (pause servers, disable updates and clear weather)"
LangString HSOffline ${LANG_SWEDISH} "Offline (pausa servrar, stäng av versionskontroll och rensa ort)"
Section /o "$(HSOffline)" Offline
 ClearErrors
 FileOpen $0 "$INSTDIR\offline.once" w
 IfErrors 0 +2
 Abort
 FileClose $0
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
 !insertmacro MUI_DESCRIPTION_TEXT ${Core} "$(HSAppDesc)"
 !insertmacro MUI_DESCRIPTION_TEXT ${Desk} "$(HSDeskDesc)"
 !insertmacro MUI_DESCRIPTION_TEXT ${Auto} "$(HSAutoDesc)"
!insertmacro MUI_FUNCTION_DESCRIPTION_END
Function un.onInit
 SetShellVarContext current
 !insertmacro QUIETCHECK
FunctionEnd
Section "Uninstall"
 Delete "$SMPROGRAMS\Horizon Standard – återställ Windows aktivitetsfält.lnk"
 Delete "$INSTDIR\horizon-standard-guard.exe"
 Delete "$INSTDIR\HorizonStandard.exe"
 Delete "$INSTDIR\Servers.txt"
 Delete "$INSTDIR\Manual.txt"
 Delete "$INSTDIR\Manual.sv.txt"
 Delete "$INSTDIR\release.json"
 Delete "$SMPROGRAMS\Horizon Standard – Restore Windows taskbar.lnk"
 Delete "$INSTDIR\Licenses.txt"
 Delete "$INSTDIR\LICENSE"
 Delete "$INSTDIR\PRIVACY.md"
 Delete "$INSTDIR\offline.once"
 Delete "$INSTDIR\Avinstallera.exe"
 Delete "$SMPROGRAMS\Horizon Standard.lnk"
 Delete "$DESKTOP\Horizon Standard.lnk"
 Delete "$SMSTARTUP\Horizon Standard.lnk"
 DeleteRegKey HKCU "${APPKEY}"
 RMDir "$INSTDIR"
SectionEnd





