Unicode true
RequestExecutionLevel user
SetCompressor /SOLID lzma
AllowSkipFiles off
!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "WordFunc.nsh"
!include "Win\COM.nsh"
!include "x64.nsh"
Name "MatchFrame · 足球复盘"
Caption "MatchFrame ${VER}"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\MatchFrame"
!define MUI_ICON "..\assets\icon.ico"
!define MUI_UNICON "..\assets\icon.ico"
!define MUI_COMPONENTSPAGE_NODESC
!define MUI_COMPONENTSPAGE_TEXT_TOP "为当前用户安装 MatchFrame，升级保留设置与工程。"
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\MatchFrame.exe"
!insertmacro MUI_PAGE_FINISH
!define MUI_UNCONFIRMPAGE_TEXT_TOP "卸载程序和它创建的快捷方式，保留用户工程、原片与个人设置。"
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "SimpChinese"
; Keep the full release identifier in strings, including a possible beta suffix.
!ifndef NUMVER
 !searchparse "${VER}-" "" NUMVER "-"
!endif
VIProductVersion "${NUMVER}.0"
VIAddVersionKey "ProductVersion" "${VER}"
VIAddVersionKey "ProductName" "MatchFrame"
VIAddVersionKey "FileDescription" "MatchFrame · 足球复盘"
VIAddVersionKey "FileVersion" "${VER}"
VIAddVersionKey "LegalCopyright" "MatchFrame"
Var Menu
Var Desk
Var Smoke
Var Registration
Var Destination
Var FromVersion
!macro roots
 SetShellVarContext current
 SetRegView 64
 StrCpy $Smoke 0
 StrCpy $Destination "$LOCALAPPDATA\Programs\MatchFrame"
 StrCpy $Registration "Software\Microsoft\Windows\CurrentVersion\Uninstall\MatchFrame"
 StrCpy $Menu "$SMPROGRAMS\MatchFrame 足球复盘.lnk"
 StrCpy $Desk "$DESKTOP\MatchFrame 足球复盘.lnk"
 ${GetParameters} $0
 ClearErrors
 ${GetOptions} $0 "/SMOKE" $1
 ${IfNot} ${Errors}
  IfSilent +2 0
  Abort
  StrCpy $Smoke 1
  StrCpy $Destination "$TEMP\MatchFrame-Installer-Test\app"
  StrCpy $Registration "Software\MatchFrame.InstallerTest"
  StrCpy $Menu "$TEMP\MatchFrame-Installer-Test\Start.lnk"
  StrCpy $Desk "$TEMP\MatchFrame-Installer-Test\Desktop.lnk"
 ${EndIf}
 ClearErrors
!macroend

; Require the same installation, including its recorded version, for any repair or removal.
!macro checkOwnership conflict
 ReadRegStr $0 HKCU "$Registration" "InstallLocation"
 StrCmp $0 "$INSTDIR" 0 ${conflict}
 ReadRegStr $1 HKCU "$Registration" "DisplayVersion"
 StrCmp $1 "" ${conflict}
 ClearErrors
 FileOpen $0 "$INSTDIR\matchframe.install" r
 IfErrors ${conflict}
 FileRead $0 $2
 FileClose $0
 StrCmp $2 "MatchFrame $1" 0 ${conflict}
!macroend

Function .onInit
 !insertmacro roots
 ${IfNot} ${RunningX64}
  SetErrorLevel 2
  Abort
 ${EndIf}
 StrCpy $INSTDIR "$Destination"
 StrCpy $FromVersion ""
 ${GetParameters} $0
 ClearErrors
 ${GetOptions} $0 "/UPDATE" $1
 ${IfNot} ${Errors}
  IfSilent 0 invalid
  ${GetOptions} $0 "/FROM=" $FromVersion
  IfErrors invalid
  StrCmp $FromVersion "" invalid
 ${EndIf}
 ClearErrors
 Return
 invalid:
 SetErrorLevel 3
 Abort
FunctionEnd

; Never delete or overwrite a link which points to another application.
!macro inspectLink
 StrCpy $4 0
 !insertmacro ComHlpr_CreateInProcInstance ${CLSID_ShellLink} ${IID_IShellLink} r0 ""
 ${If} $0 P<> 0
  ${IUnknown::QueryInterface} $0 '("${IID_IPersistFile}",.r1)'
  ${If} $1 P<> 0
   ${IPersistFile::Load} $1 '(r5,0).r2'
   ${If} $2 = 0
    ${IShellLink::GetPath} $0 '(.r3,${NSIS_MAX_STRLEN},0,0).r2'
    ${If} $2 = 0
    ${AndIf} $3 == "$INSTDIR\MatchFrame.exe"
     StrCpy $4 1
    ${EndIf}
   ${EndIf}
   ${IUnknown::Release} $1 ""
  ${EndIf}
  ${IUnknown::Release} $0 ""
 ${EndIf}
!macroend

Function InstallLink
 Pop $5
 IfFileExists "$5" 0 create
 !insertmacro inspectLink
 StrCmp $4 1 create
 DetailPrint "保留原有的同名快捷方式 $5"
 Return
 create:
 ClearErrors
 CreateShortcut "$5" "$INSTDIR\MatchFrame.exe" "" "$INSTDIR\MatchFrame.exe" 0
 IfErrors 0 done
 SetErrorLevel 5
 Abort
 done:
FunctionEnd

!macro verifyWritable file
 ${If} ${FileExists} "$INSTDIR\${file}"
  ClearErrors
  FileOpen $0 "$INSTDIR\${file}" a
  IfErrors occupied
  FileClose $0
 ${EndIf}
!macroend

; Before 0.2.0 none of these filenames belonged to MatchFrame.
!macro requireUnusedSpotting
 IfFileExists "$INSTDIR\models\spivak-resnet152.uint8.onnx" occupied
 IfFileExists "$INSTDIR\models\spivak-heads.onnx" occupied
 IfFileExists "$INSTDIR\models\SPIVAK-NOTICES.txt" occupied
 IfFileExists "$INSTDIR\models\CC-BY-4.0.txt" occupied
!macroend

Section "MatchFrame ${VER} 与开始菜单快捷方式" Main
 SectionIn RO
 ReadRegStr $0 HKCU "$Registration" "InstallLocation"
 StrCmp $0 "" fresh
 !insertmacro checkOwnership occupied
 ${If} $FromVersion != ""
  ; Never apply a pending update after a repair, removal or other upgrade.
  StrCmp $1 "$FromVersion" 0 occupied
  IfFileExists "$INSTDIR\MatchFrame.exe" 0 occupied
  IfFileExists "$INSTDIR\Uninstall.exe" 0 occupied
 ${EndIf}
 ${VersionCompare} "$1" "0.2.0" $3
 ${If} $3 = 2
  !insertmacro requireUnusedSpotting
 ${Else}
  !insertmacro verifyWritable "models\spivak-resnet152.uint8.onnx"
  !insertmacro verifyWritable "models\spivak-heads.onnx"
  !insertmacro verifyWritable "models\SPIVAK-NOTICES.txt"
  !insertmacro verifyWritable "models\CC-BY-4.0.txt"
 ${EndIf}
 !insertmacro verifyWritable "MatchFrame.exe"
 !insertmacro verifyWritable "Uninstall.exe"
 !insertmacro verifyWritable "matchframe.install"
 !insertmacro verifyWritable "START_HERE.txt"
 !insertmacro verifyWritable "THIRD-PARTY-NOTICES.txt"
 !insertmacro verifyWritable "models\onnxruntime.dll"
 !insertmacro verifyWritable "models\rf-detr-nano.uint8.onnx"
 !insertmacro verifyWritable "models\rf-detr-medium.uint8.onnx"
 Goto install
 fresh:
 StrCmp $FromVersion "" 0 occupied
 IfFileExists "$INSTDIR\MatchFrame.exe" occupied
 IfFileExists "$INSTDIR\Uninstall.exe" occupied
 IfFileExists "$INSTDIR\matchframe.install" occupied
 IfFileExists "$INSTDIR\START_HERE.txt" occupied
 IfFileExists "$INSTDIR\THIRD-PARTY-NOTICES.txt" occupied
 IfFileExists "$INSTDIR\models\onnxruntime.dll" occupied
 IfFileExists "$INSTDIR\models\rf-detr-nano.uint8.onnx" occupied
 IfFileExists "$INSTDIR\models\rf-detr-medium.uint8.onnx" occupied
 !insertmacro requireUnusedSpotting
 Goto install
 occupied:
 MessageBox MB_ICONEXCLAMATION "请先从托盘退出 MatchFrame，或检查安装目录和安装记录是否冲突。" /SD IDOK
 SetErrorLevel 3
 Abort
 install:
 ClearErrors
 SetOutPath "$INSTDIR"
 File "${STAGE}\MatchFrame.exe"
 File "${STAGE}\START_HERE.txt"
 File "${STAGE}\THIRD-PARTY-NOTICES.txt"
 SetOutPath "$INSTDIR\models"
 File "${STAGE}\models\onnxruntime.dll"
 File "${STAGE}\models\rf-detr-nano.uint8.onnx"
 File "${STAGE}\models\rf-detr-medium.uint8.onnx"
 File "${STAGE}\models\spivak-resnet152.uint8.onnx"
 File "${STAGE}\models\spivak-heads.onnx"
 File "${STAGE}\models\SPIVAK-NOTICES.txt"
 File "${STAGE}\models\CC-BY-4.0.txt"
 SetOutPath "$INSTDIR"
 IfErrors failed
 WriteUninstaller "$INSTDIR\Uninstall.exe"
 IfErrors failed
 FileOpen $0 "$INSTDIR\matchframe.install" w
 IfErrors failed
 FileWrite $0 "MatchFrame ${VER}"
 FileClose $0
 IfErrors failed
 WriteRegStr HKCU "$Registration" "DisplayName" "MatchFrame 足球复盘"
 WriteRegStr HKCU "$Registration" "DisplayVersion" "${VER}"
 WriteRegStr HKCU "$Registration" "InstallLocation" "$INSTDIR"
 WriteRegStr HKCU "$Registration" "DisplayIcon" "$INSTDIR\MatchFrame.exe,0"
 WriteRegStr HKCU "$Registration" "UninstallString" '"$INSTDIR\Uninstall.exe"'
 WriteRegStr HKCU "$Registration" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
 WriteRegDWORD HKCU "$Registration" "NoModify" 1
 WriteRegDWORD HKCU "$Registration" "NoRepair" 1
 IfErrors failed
 ; The installed path is unchanged. Respect removed or customized shortcuts.
 StrCmp $FromVersion "" 0 done
 Push "$Menu"
 Call InstallLink
 Goto done
 failed:
 SetErrorLevel 5
 Abort
 done:
SectionEnd
Section "创建桌面快捷方式" Desktop
 ${If} $FromVersion == ""
  Push "$Desk"
  Call InstallLink
 ${EndIf}
SectionEnd
Function un.onInit
 !insertmacro roots
 StrCmp $INSTDIR "$Destination" 0 conflict
 !insertmacro checkOwnership conflict
 Return
 conflict:
 SetErrorLevel 4
 Abort
FunctionEnd
Function un.Link
 Pop $5
 IfFileExists "$5" 0 end
 !insertmacro inspectLink
 StrCmp $4 1 0 end
 ClearErrors
 Delete "$5"
 IfErrors 0 end
 SetErrorLevel 5
 Abort
 end:
FunctionEnd
Section "Uninstall"
 Delete "$INSTDIR\MatchFrame.exe"
 IfFileExists "$INSTDIR\MatchFrame.exe" 0 removed
 MessageBox MB_ICONEXCLAMATION "请先从托盘退出 MatchFrame。" /SD IDOK
 SetErrorLevel 3
 Abort
 removed:
 Push "$Desk"
 Call un.Link
 Push "$Menu"
 Call un.Link
 ClearErrors
 Delete "$INSTDIR\models\onnxruntime.dll"
 Delete "$INSTDIR\models\rf-detr-nano.uint8.onnx"
 Delete "$INSTDIR\models\rf-detr-medium.uint8.onnx"
 Delete "$INSTDIR\models\spivak-resnet152.uint8.onnx"
 Delete "$INSTDIR\models\spivak-heads.onnx"
 Delete "$INSTDIR\models\SPIVAK-NOTICES.txt"
 Delete "$INSTDIR\models\CC-BY-4.0.txt"
 Delete "$INSTDIR\START_HERE.txt"
 Delete "$INSTDIR\THIRD-PARTY-NOTICES.txt"
 IfErrors failed
 RMDir "$INSTDIR\models"
 ClearErrors
 DeleteRegKey HKCU "$Registration"
 IfErrors failed
 Delete "$INSTDIR\matchframe.install"
 Delete "$INSTDIR\Uninstall.exe"
 RMDir "$INSTDIR"
 Goto done
 failed:
 SetErrorLevel 5
 Abort
 done:
SectionEnd
