; The Windows installer. scripts/build-windows.sh builds it with makensis.
; It installs for the current user only, so it needs no administrator.
Target amd64-unicode
!include MUI2.nsh
!include x64.nsh
!include WinVer.nsh
!include FileFunc.nsh

!define APP "Paint-Craft"
!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP}"
!define CLASSES "Software\Classes"

Name "${APP}"
OutFile "${OUT}\Paint-Craft-${VERSION}-setup.exe"
InstallDir "$LOCALAPPDATA\Programs\${APP}"
InstallDirRegKey HKCU "Software\${APP}" "Folder"
RequestExecutionLevel user
SetCompressor /SOLID lzma
ManifestDPIAware true
ManifestSupportedOS Win10
BrandingText "${APP} ${VERSION}"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${APP}"
VIAddVersionKey "FileDescription" "${APP} setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "${APP}"

!define MUI_ICON "paintcraft.ico"
!define MUI_UNICON "paintcraft.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "side.bmp"
!define MUI_ABORTWARNING
!define MUI_COMPONENTSPAGE_SMALLDESC
!define MUI_FINISHPAGE_RUN "$INSTDIR\Paint-Craft.exe"
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

; A running copy would keep its files from being replaced, and might hold unsaved work.
!macro WaitForApp
  retry:
  FindWindow $0 "Paint-Craft"
  StrCmp $0 0 closed
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "${APP} is open. Save your work, close it, and choose Retry." /SD IDCANCEL IDRETRY retry
    SetErrorLevel 2
    Quit
  closed:
!macroend

Function .onInit
  ${IfNot} ${RunningX64}
  ${OrIfNot} ${AtLeastWin10}
    MessageBox MB_OK|MB_ICONSTOP "${APP} needs 64-bit Windows 10 or 11." /SD IDOK
    SetErrorLevel 2
    Quit
  ${EndIf}
  !insertmacro WaitForApp
FunctionEnd
Function un.onInit
  !insertmacro WaitForApp
FunctionEnd

Section "${APP}" SecApp
  SectionIn RO
  SetOutPath "$INSTDIR"
  File "${OUT}\Paint-Craft\Paint-Craft.exe"
  File "${OUT}\Paint-Craft\NOTICE.txt"
  File "${OUT}\Paint-Craft\Open Sans license.txt"
  File /r "${OUT}\Paint-Craft\example-plugins"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortcut "$SMPROGRAMS\${APP}.lnk" "$INSTDIR\Paint-Craft.exe"

  WriteRegStr HKCU "Software\${APP}" "Folder" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayName" "${APP}"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayIcon" "$INSTDIR\Paint-Craft.exe"
  WriteRegStr HKCU "${UNINSTALL}" "Publisher" "${APP}"
  WriteRegStr HKCU "${UNINSTALL}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL}" "NoRepair" 1
SectionEnd

Section "Support for .dll plugins" SecHost
  SetOutPath "$INSTDIR"
  ; What an older version left would be mixed with the new files.
  RMDir /r "$INSTDIR\plugin-host"
  File /r "${OUT}\Paint-Craft\plugin-host"
SectionEnd

Section "Show in Open with" SecOpenWith
  WriteRegStr HKCU "${CLASSES}\Applications\Paint-Craft.exe" "FriendlyAppName" "${APP}"
  WriteRegStr HKCU "${CLASSES}\Applications\Paint-Craft.exe\shell\open\command" "" '"$INSTDIR\Paint-Craft.exe" "%1"'
  WriteRegStr HKCU "${CLASSES}\Applications\Paint-Craft.exe\SupportedTypes" ".png" ""
  WriteRegStr HKCU "${CLASSES}\Applications\Paint-Craft.exe\SupportedTypes" ".jpg" ""
  WriteRegStr HKCU "${CLASSES}\Applications\Paint-Craft.exe\SupportedTypes" ".jpeg" ""
  WriteRegStr HKCU "${CLASSES}\Applications\Paint-Craft.exe\SupportedTypes" ".bmp" ""
  WriteRegStr HKCU "${CLASSES}\Applications\Paint-Craft.exe\SupportedTypes" ".ora" ""
  WriteRegStr HKCU "${CLASSES}\PaintCraft.Picture" "" "Picture"
  WriteRegStr HKCU "${CLASSES}\PaintCraft.Picture\DefaultIcon" "" "$INSTDIR\Paint-Craft.exe,0"
  WriteRegStr HKCU "${CLASSES}\PaintCraft.Picture\shell\open\command" "" '"$INSTDIR\Paint-Craft.exe" "%1"'
  ; It is offered for these, and takes none of them over.
  WriteRegStr HKCU "${CLASSES}\.png\OpenWithProgids" "PaintCraft.Picture" ""
  WriteRegStr HKCU "${CLASSES}\.jpg\OpenWithProgids" "PaintCraft.Picture" ""
  WriteRegStr HKCU "${CLASSES}\.jpeg\OpenWithProgids" "PaintCraft.Picture" ""
  WriteRegStr HKCU "${CLASSES}\.bmp\OpenWithProgids" "PaintCraft.Picture" ""
  WriteRegStr HKCU "${CLASSES}\.ora\OpenWithProgids" "PaintCraft.Picture" ""
SectionEnd

Section /o "Desktop shortcut" SecDesktop
  SetOutPath "$INSTDIR"
  CreateShortcut "$DESKTOP\${APP}.lnk" "$INSTDIR\Paint-Craft.exe"
SectionEnd

Section "-Finish"
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${UNINSTALL}" "EstimatedSize" $0
  ${RefreshShellIcons}
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecApp} "The app, with a Start menu shortcut and example plugins."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecHost} "Runs paint.net effect plugins. This is most of the size, since it has all of .NET that they need."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecOpenWith} "Offers Paint-Craft when you right-click a PNG, JPEG, BMP or ORA picture. Your usual program for them stays."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop} "A shortcut on the desktop."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

; Settings and plugins in %APPDATA%\Paint-Craft stay, since they are the user's.
; Only what the installer put there is removed, in case the folder holds anything else.
Section "Uninstall"
  Delete "$INSTDIR\Paint-Craft.exe"
  Delete "$INSTDIR\NOTICE.txt"
  Delete "$INSTDIR\Open Sans license.txt"
  RMDir /r "$INSTDIR\example-plugins"
  RMDir /r "$INSTDIR\plugin-host"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${APP}.lnk"
  Delete "$DESKTOP\${APP}.lnk"
  DeleteRegKey HKCU "${UNINSTALL}"
  DeleteRegKey HKCU "Software\${APP}"
  DeleteRegKey HKCU "${CLASSES}\Applications\Paint-Craft.exe"
  DeleteRegKey HKCU "${CLASSES}\PaintCraft.Picture"
  DeleteRegValue HKCU "${CLASSES}\.png\OpenWithProgids" "PaintCraft.Picture"
  DeleteRegValue HKCU "${CLASSES}\.jpg\OpenWithProgids" "PaintCraft.Picture"
  DeleteRegValue HKCU "${CLASSES}\.jpeg\OpenWithProgids" "PaintCraft.Picture"
  DeleteRegValue HKCU "${CLASSES}\.bmp\OpenWithProgids" "PaintCraft.Picture"
  DeleteRegValue HKCU "${CLASSES}\.ora\OpenWithProgids" "PaintCraft.Picture"
  ${RefreshShellIcons}
SectionEnd
