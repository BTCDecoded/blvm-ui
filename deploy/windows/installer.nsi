; Commons Node (blvm-ui) Windows Installer (NSIS 3 Modern UI)
; Installs the native WebView2 desktop container (commons-node.exe), the headless
; console/agent binary (blvm-ui-next.exe), web assets, and offline GeoIP database
; into %LOCALAPPDATA%\Programs\Commons Node (per-user, no UAC prompt required).

Unicode True
SetCompressor /SOLID lzma

!ifndef APP_VERSION
  !define APP_VERSION "0.0.0"
!endif
!ifndef STAGE_DIR
  !error "STAGE_DIR must be defined (-DSTAGE_DIR=...)"
!endif
!ifndef OUT_FILE
  !error "OUT_FILE must be defined (-DOUT_FILE=...)"
!endif
!ifndef REPO_ROOT
  !define REPO_ROOT "..\.."
!endif

!define APP_NAME "Commons Node"
!define APP_PUBLISHER "Bitcoin Commons"
!define APP_URL "https://thebitcoincommons.org/"
!define APP_EXE "commons-node.exe"
!define CLI_EXE "blvm-ui-next.exe"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\CommonsNode"
!define WEBVIEW2_CLIENT_GUID "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"

Name "${APP_NAME} ${APP_VERSION}"
OutFile "${OUT_FILE}"
InstallDir "$LOCALAPPDATA\Programs\${APP_NAME}"
InstallDirRegKey HKCU "${UNINST_KEY}" "InstallLocation"
RequestExecutionLevel user

!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "FileFunc.nsh"

!define MUI_ABORTWARNING
!define MUI_ICON "${REPO_ROOT}\deploy\windows\commons-node.ico"
!define MUI_UNICON "${REPO_ROOT}\deploy\windows\commons-node.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Launch ${APP_NAME}"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "${REPO_ROOT}\LICENSE"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

Function EnsureWebView2
  ; Check per-machine (WOW6432Node and native) and per-user WebView2 Runtime keys.
  ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\${WEBVIEW2_CLIENT_GUID}" "pv"
  ${If} $0 != ""
  ${AndIf} $0 != "0.0.0.0"
    Return
  ${EndIf}

  ReadRegStr $0 HKLM "SOFTWARE\Microsoft\EdgeUpdate\Clients\${WEBVIEW2_CLIENT_GUID}" "pv"
  ${If} $0 != ""
  ${AndIf} $0 != "0.0.0.0"
    Return
  ${EndIf}

  ReadRegStr $0 HKCU "Software\Microsoft\EdgeUpdate\Clients\${WEBVIEW2_CLIENT_GUID}" "pv"
  ${If} $0 != ""
  ${AndIf} $0 != "0.0.0.0"
    Return
  ${EndIf}

  DetailPrint "Microsoft Edge WebView2 Runtime not found; installing..."
  nsExec::ExecToLog 'powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "$$p = Join-Path $$env:TEMP \"MicrosoftEdgeWebview2Setup.exe\"; Invoke-WebRequest -UseBasicParsing -Uri \"https://go.microsoft.com/fwlink/p/?LinkId=2124703\" -OutFile $$p; Start-Process -FilePath $$p -ArgumentList \"/silent\",\"/install\" -Wait; Remove-Item -Force -ErrorAction SilentlyContinue $$p"'
  Pop $1
  ${If} $1 != 0
    DetailPrint "WebView2 Runtime automatic install returned code $1; continuing."
  ${EndIf}
FunctionEnd

Section "${APP_NAME} (required)" SecCore
  SectionIn RO

  ; Stop any running tray/desktop instance cleanly before replacing binaries.
  DetailPrint "Stopping any running ${APP_NAME} instance..."
  nsExec::ExecToLog 'taskkill /IM ${APP_EXE}'
  Pop $0
  ${If} $0 == 0
    Sleep 1500
    nsExec::ExecToLog 'taskkill /F /IM ${APP_EXE}'
    Pop $0
    Sleep 400
  ${EndIf}

  Call EnsureWebView2

  SetOutPath "$INSTDIR"
  File /r "${STAGE_DIR}\*.*"
  File "${REPO_ROOT}\deploy\windows\commons-node.ico"

  ; Start Menu shortcuts
  CreateDirectory "$SMPROGRAMS\${APP_NAME}"
  CreateShortcut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\commons-node.ico" 0
  CreateShortcut "$SMPROGRAMS\${APP_NAME}\Uninstall ${APP_NAME}.lnk" "$INSTDIR\Uninstall.exe" "" "$INSTDIR\commons-node.ico" 0

  WriteUninstaller "$INSTDIR\Uninstall.exe"

  ; Add/Remove Programs registration (per-user HKCU)
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0

  WriteRegStr HKCU "${UNINST_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "${UNINST_KEY}" "Publisher" "${APP_PUBLISHER}"
  WriteRegStr HKCU "${UNINST_KEY}" "URLInfoAbout" "${APP_URL}"
  WriteRegStr HKCU "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\commons-node.ico"
  WriteRegStr HKCU "${UNINST_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${UNINST_KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoRepair" 1
  WriteRegDWORD HKCU "${UNINST_KEY}" "EstimatedSize" "$0"
SectionEnd

Section "Desktop Shortcut" SecDesktop
  CreateShortcut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\commons-node.ico" 0
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecCore} "Installs ${APP_NAME}, the native Windows console application, web assets, and offline peer map data."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop} "Creates a ${APP_NAME} shortcut on your Desktop."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  DetailPrint "Stopping ${APP_NAME}..."
  nsExec::ExecToLog 'taskkill /IM ${APP_EXE}'
  Pop $0
  ${If} $0 == 0
    Sleep 1500
    nsExec::ExecToLog 'taskkill /F /IM ${APP_EXE}'
    Pop $0
    Sleep 400
  ${EndIf}

  Delete "$DESKTOP\${APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\Uninstall ${APP_NAME}.lnk"
  RMDir "$SMPROGRAMS\${APP_NAME}"

  Delete "$INSTDIR\${APP_EXE}"
  Delete "$INSTDIR\${APP_EXE}.prev"
  Delete "$INSTDIR\${CLI_EXE}"
  Delete "$INSTDIR\${CLI_EXE}.prev"
  Delete "$INSTDIR\commons-node.ico"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir /r "$INSTDIR\web"
  RMDir /r "$INSTDIR\web.prev"
  RMDir /r "$INSTDIR\geo"
  RMDir "$INSTDIR"

  DeleteRegKey HKCU "${UNINST_KEY}"
  ; Blockchain data and console.json in %APPDATA%\blvm are intentionally preserved.
SectionEnd
