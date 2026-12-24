!include "MUI2.nsh"

Name "Deotix"
OutFile "..\..\dist\Deotix-Setup-x64.exe"
InstallDir "$LOCALAPPDATA\Programs\Deotix"
InstallDirRegKey HKCU "Software\Deotix" "Install_Dir"
RequestExecutionLevel user

!define MUI_ABORTWARNING
!define MUI_ICON "..\..\src-tauri\icons\icon.ico"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

Section "Deotix Application (Required)" SecMain
  SectionIn RO
  ; Close any running instance cleanly so in-app updates can overwrite binaries
  nsExec::Exec 'taskkill /F /IM Deotix.exe'
  Sleep 500

  SetOutPath "$INSTDIR"
  File "..\..\dist\stage\Deotix.exe"
  File "..\..\Deotix.bat"
  File "..\..\AGENT.md"
  File "..\..\README.md"

  SetOutPath "$INSTDIR\website"
  File /r "..\..\website\*.*"

  SetOutPath "$INSTDIR\colab"
  File "..\..\colab\Deotix_BYO_Colab.ipynb"

  CreateDirectory "$SMPROGRAMS\Deotix"
  CreateShortCut "$SMPROGRAMS\Deotix\Deotix.lnk" "$INSTDIR\Deotix.exe"
  CreateShortCut "$SMPROGRAMS\Deotix\Deotix Server (.bat).lnk" "$INSTDIR\Deotix.bat"
  CreateShortCut "$DESKTOP\Deotix.lnk" "$INSTDIR\Deotix.exe"

  WriteUninstaller "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Deotix" "DisplayName" "Deotix"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Deotix" "UninstallString" "$\"$INSTDIR\Uninstall.exe$\""
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Deotix" "DisplayVersion" "26.12.25"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Deotix" "Publisher" "Narotech Studio"
SectionEnd

Section "Uninstall"
  nsExec::Exec 'taskkill /F /IM Deotix.exe'
  Sleep 500
  Delete "$SMPROGRAMS\Deotix\*.*"
  RMDir "$SMPROGRAMS\Deotix"
  Delete "$DESKTOP\Deotix.lnk"
  RMDir /r "$INSTDIR"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Deotix"
SectionEnd
