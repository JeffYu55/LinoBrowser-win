!include "MUI2.nsh"

!define APP_NAME "Lino Browser"
!define APP_VERSION "1.7.7"
!define APP_PUBLISHER "Lino Browser"
!define APP_EXE "Lino.exe"

Name "${APP_NAME} ${APP_VERSION}"
OutFile "..\..\dist\Lino-Browser-${APP_VERSION}-win64-setup.exe"
InstallDir "$LOCALAPPDATA\Lino"
RequestExecutionLevel user
SetCompressor /SOLID lzma

!define MUI_ICON "..\..\resources\assets\lino.ico"
!define MUI_UNICON "..\..\resources\assets\lino.ico"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "SimpChinese"

Section "Lino Browser Core" SecCore
  SetOutPath "$INSTDIR"
  File /r "..\..\build\Release\*.*"

  ; Install lino-agent.exe CLI into user bin folder
  CreateDirectory "$INSTDIR\bin"
  CopyFiles /SILENT "$INSTDIR\lino-agent.exe" "$INSTDIR\bin\lino-agent.exe"

  ; Shortcuts
  CreateDirectory "$SMPROGRAMS\${APP_NAME}"
  CreateShortcut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\resources\assets\lino.ico"
  CreateShortcut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\resources\assets\lino.ico"

  ; Register uninstall metadata & HTTP/HTTPS browser capability (HKCU)
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LinoBrowser" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LinoBrowser" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LinoBrowser" "Publisher" "${APP_PUBLISHER}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LinoBrowser" "UninstallString" '"$INSTDIR\Uninstall.exe"'

  WriteRegStr HKCU "Software\Clients\StartMenuInternet\LinoBrowser" "" "${APP_NAME}"
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\LinoBrowser\Capabilities" "ApplicationName" "${APP_NAME}"
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\LinoBrowser\Capabilities\URLAssociations" "http" "LinoHTML"
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\LinoBrowser\Capabilities\URLAssociations" "https" "LinoHTML"
  WriteRegStr HKCU "Software\Classes\LinoHTML\shell\open\command" "" '"$INSTDIR\${APP_EXE}" "%1"'

  WriteUninstaller "$INSTDIR\Uninstall.exe"
SectionEnd

Section "Uninstall"
  Delete "$DESKTOP\${APP_NAME}.lnk"
  RMDir /r "$SMPROGRAMS\${APP_NAME}"
  RMDir /r "$INSTDIR"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LinoBrowser"
  DeleteRegKey HKCU "Software\Clients\StartMenuInternet\LinoBrowser"
  DeleteRegKey HKCU "Software\Classes\LinoHTML"
SectionEnd
