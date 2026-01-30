; ArcVyn Studio Installer
; Generated NSIS installer script

!include "MUI2.nsh"

; Basic Settings
Name "ArcVyn Studio"
OutFile "ArcVyn-Studio-Setup.exe"
InstallDir "$PROGRAMFILES\ArcVyn Studio"
InstallDirRegKey HKCU "Software\ArcVyn Studio" ""

; Set icon if it exists
!ifdef ICON_PATH
  !define MUI_ICON "${ICON_PATH}"
  !define MUI_UNICON "${ICON_PATH}"
!else
  ; Use default icon if custom one not found
  !define MUI_ICON "icon.ico"
  !define MUI_UNICON "icon.ico"
!endif

; MUI Settings
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_LANGUAGE "English"

; Installer sections
Section "Install"
  SetOutPath "$INSTDIR"
  
  ; Copy the executable
  File "target\release\rust-notepad.exe"
  
  ; Create shortcuts
  CreateDirectory "$SMPROGRAMS\ArcVyn Studio"
  CreateShortcut "$SMPROGRAMS\ArcVyn Studio\ArcVyn Studio.lnk" "$INSTDIR\rust-notepad.exe"
  CreateShortcut "$DESKTOP\ArcVyn Studio.lnk" "$INSTDIR\rust-notepad.exe"
  
  ; Store installation folder
  WriteRegStr HKCU "Software\ArcVyn Studio" "" $INSTDIR
  
  ; Create uninstaller
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\ArcVyn Studio\Uninstall.lnk" "$INSTDIR\Uninstall.exe"
SectionEnd

; Uninstaller section
Section "Uninstall"
  Delete "$INSTDIR\rust-notepad.exe"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  
  Delete "$SMPROGRAMS\ArcVyn Studio\ArcVyn Studio.lnk"
  Delete "$SMPROGRAMS\ArcVyn Studio\Uninstall.lnk"
  RMDir "$SMPROGRAMS\ArcVyn Studio"
  
  Delete "$DESKTOP\ArcVyn Studio.lnk"
  
  DeleteRegKey HKCU "Software\ArcVyn Studio"
SectionEnd
