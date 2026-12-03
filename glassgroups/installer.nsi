Unicode True
!include "MUI2.nsh"
Name "悬停分组 · GlassGroups"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\GlassGroups"
RequestExecutionLevel user
SetCompressor /SOLID lzma
Icon "${STAGE}\GlassGroups.ico"
UninstallIcon "${STAGE}\GlassGroups.ico"
VIProductVersion "0.5.1.0"
VIAddVersionKey "ProductName" "GlassGroups"
VIAddVersionKey "FileDescription" "悬停分组 · Windows 安装程序"
VIAddVersionKey "FileVersion" "0.5.1"
VIAddVersionKey "LegalCopyright" "GlassGroups contributors"
!define MUI_ABORTWARNING
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\GlassGroups.exe"
!define MUI_FINISHPAGE_RUN_TEXT "打开悬停分组"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "SimpChinese"
ShowInstDetails show
Section "悬停分组"
  SectionIn RO
  SetRegView 64
  SetShellVarContext current
  IfFileExists "$INSTDIR\GlassGroups.exe" 0 ready
    ExecWait '"$INSTDIR\GlassGroups.exe" --quit' $0
    StrCmp $0 0 ready
    MessageBox MB_ICONSTOP "请先从任务栏托盘退出悬停分组，再重新运行安装程序。"
    Abort
  ready:
  SetOutPath "$INSTDIR"
  File "${STAGE}\GlassGroups.exe"
  File "${STAGE}\GlassGroups.ico"
  File "${STAGE}\开始使用.txt"
  File "${STAGE}\NOTICE.txt"
  File "${STAGE}\LICENSE"
  File "${STAGE}\THIRD-PARTY-LICENSES.txt"
  File /nonfatal "${STAGE}\Rust-Standard-Library.html"
  File "${STAGE}\LICENSE-WebView2Loader.txt"
  SetOutPath "$INSTDIR\engine"
  File "${STAGE}\engine\pecofence.exe"
  File "${STAGE}\engine\pecofence-watchdog.exe"
  File "${STAGE}\engine\pecofence-cli.exe"
  File "${STAGE}\engine\WebView2Loader.dll"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateDirectory "$SMPROGRAMS\悬停分组"
  CreateShortcut "$SMPROGRAMS\悬停分组\悬停分组.lnk" "$INSTDIR\GlassGroups.exe"
  CreateShortcut "$SMPROGRAMS\悬停分组\使用说明.lnk" "$INSTDIR\开始使用.txt"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\GlassGroups" "DisplayName" "悬停分组 · GlassGroups"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\GlassGroups" "DisplayVersion" "0.5.1"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\GlassGroups" "DisplayIcon" "$INSTDIR\GlassGroups.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\GlassGroups" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\GlassGroups" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\GlassGroups" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\GlassGroups" "NoRepair" 1
SectionEnd
Section /o "在桌面创建启动快捷方式"
  SetRegView 64
  CreateShortcut "$DESKTOP\悬停分组.lnk" "$INSTDIR\GlassGroups.exe"
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\GlassGroups" "DesktopShortcut" 1
SectionEnd
Section "Uninstall"
  SetRegView 64
  SetShellVarContext current
  ExecWait '"$INSTDIR\GlassGroups.exe" --quit' $0
  StrCmp $0 0 stopped
    MessageBox MB_ICONSTOP "请退出运行中的悬停分组，再重新运行卸载程序。"
    Abort
  stopped:
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "GlassGroups"
  ReadRegDWORD $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\GlassGroups" "DesktopShortcut"
  StrCmp $0 "1" 0 keepDesktop
    Delete "$DESKTOP\悬停分组.lnk"
  keepDesktop:
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\GlassGroups"
  Delete "$SMPROGRAMS\悬停分组\悬停分组.lnk"
  Delete "$SMPROGRAMS\悬停分组\使用说明.lnk"
  RMDir "$SMPROGRAMS\悬停分组"
  Delete "$INSTDIR\engine\pecofence.exe"
  Delete "$INSTDIR\engine\pecofence-watchdog.exe"
  Delete "$INSTDIR\engine\pecofence-cli.exe"
  Delete "$INSTDIR\engine\WebView2Loader.dll"
  RMDir "$INSTDIR\engine"
  Delete "$INSTDIR\GlassGroups.exe"
  Delete "$INSTDIR\GlassGroups.ico"
  Delete "$INSTDIR\开始使用.txt"
  Delete "$INSTDIR\NOTICE.txt"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\THIRD-PARTY-LICENSES.txt"
  Delete "$INSTDIR\Rust-Standard-Library.html"
  Delete "$INSTDIR\LICENSE-WebView2Loader.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
