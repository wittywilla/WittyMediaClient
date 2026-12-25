; The Windows setup, made with NSIS:
;   makensis /DVERSION=0.10.0 /DDIST=<folder with witty-client.exe and its DLLs> /DOUT=<setup.exe> installer.nsi
; It installs for the person who runs it, with no administrator. Removing the app removes the files this setup put there
; and nothing else, and asks whether the settings go too. Silently (/S) they stay, unless /RemoveData is given. Setting
; up a newer version never asks and never removes them.
Unicode true
!include MUI2.nsh
!include LogicLib.nsh
!include FileFunc.nsh

!define NAME "WittyMediaClient"
!define EXE "witty-client.exe"
!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\${NAME}"
!define CLASS "WittyMediaClient.Media"
!define INVITE "WittyMediaClient.Invitation"

Name "${NAME}"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\${NAME}"
InstallDirRegKey HKCU "Software\${NAME}" "Folder"
RequestExecutionLevel user
SetCompressor /SOLID lzma
!define MUI_ICON "..\icons\icon.ico"
!define MUI_UNICON "..\icons\icon.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\${EXE}"

!insertmacro MUI_PAGE_LICENSE "..\..\LICENSE"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

; Stops when the app is open: its files can't be replaced then.
!macro NotRunning un
Function ${un}NotRunning
  again:
  IfFileExists "$INSTDIR\${EXE}" 0 done
  ClearErrors
  FileOpen $0 "$INSTDIR\${EXE}" a
  ${If} ${Errors}
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "${NAME} is open. Quit it, then try again." /SD IDCANCEL IDRETRY again
    SetErrorLevel 2
    Abort "${NAME} is open. Nothing was changed."
  ${EndIf}
  FileClose $0
  done:
FunctionEnd
!macroend
!insertmacro NotRunning ""
!insertmacro NotRunning "un."

!macro Opens ENDING
  WriteRegStr HKCU "Software\Classes\.${ENDING}\OpenWithProgids" "${CLASS}" ""
  WriteRegStr HKCU "Software\${NAME}\Capabilities\FileAssociations" ".${ENDING}" "${CLASS}"
!macroend
!macro OpensNoMore ENDING
  DeleteRegValue HKCU "Software\Classes\.${ENDING}\OpenWithProgids" "${CLASS}"
!macroend
; The same list as KINDS in crates/witty-client/src/system/links.rs.
!macro EveryEnding DO
  !insertmacro ${DO} mkv
  !insertmacro ${DO} mp4
  !insertmacro ${DO} m4v
  !insertmacro ${DO} mov
  !insertmacro ${DO} webm
  !insertmacro ${DO} avi
  !insertmacro ${DO} ts
  !insertmacro ${DO} m2ts
  !insertmacro ${DO} mts
  !insertmacro ${DO} mpg
  !insertmacro ${DO} mpeg
  !insertmacro ${DO} wmv
  !insertmacro ${DO} flv
  !insertmacro ${DO} ogv
  !insertmacro ${DO} 3gp
  !insertmacro ${DO} mp3
  !insertmacro ${DO} m4a
  !insertmacro ${DO} m4b
  !insertmacro ${DO} flac
  !insertmacro ${DO} ogg
  !insertmacro ${DO} opus
  !insertmacro ${DO} wav
  !insertmacro ${DO} aac
  !insertmacro ${DO} wma
!macroend

!macro Scheme NAMED
  WriteRegStr HKCU "Software\Classes\${NAMED}" "" "URL:${NAME}"
  WriteRegStr HKCU "Software\Classes\${NAMED}" "URL Protocol" ""
  WriteRegStr HKCU "Software\Classes\${NAMED}\shell\open\command" "" '"$INSTDIR\${EXE}" "%1"'
!macroend

Section
  Call NotRunning
  SetOutPath "$INSTDIR"
  File "${DIST}\${EXE}"
  File "${DIST}\*.dll"
  File "..\..\LICENSE"
  File "..\..\NOTICE"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\${EXE}"
  CreateShortcut "$DESKTOP\${NAME}.lnk" "$INSTDIR\${EXE}"

  ; Offered under "Open with"; what opens these files now stays as it is.
  WriteRegStr HKCU "Software\Classes\${CLASS}" "" "Movie or music"
  WriteRegStr HKCU "Software\Classes\${CLASS}\DefaultIcon" "" "$INSTDIR\${EXE},0"
  WriteRegStr HKCU "Software\Classes\${CLASS}\shell\open\command" "" '"$INSTDIR\${EXE}" "%1"'
  WriteRegStr HKCU "Software\${NAME}\Capabilities" "ApplicationName" "${NAME}"
  WriteRegStr HKCU "Software\${NAME}\Capabilities" "ApplicationDescription" "Connect to your WittyMediaServer"
  WriteRegStr HKCU "Software\RegisteredApplications" "${NAME}" "Software\${NAME}\Capabilities"
  !insertmacro EveryEnding Opens
  ; An invitation's file is the app's own.
  WriteRegStr HKCU "Software\Classes\${INVITE}" "" "WittyRelay invitation"
  WriteRegStr HKCU "Software\Classes\${INVITE}\DefaultIcon" "" "$INSTDIR\${EXE},0"
  WriteRegStr HKCU "Software\Classes\${INVITE}\shell\open\command" "" '"$INSTDIR\${EXE}" "%1"'
  WriteRegStr HKCU "Software\Classes\.wittyrelay" "" "${INVITE}"
  WriteRegStr HKCU "Software\Classes\.wittyrelay" "Content Type" "application/vnd.wittyrelay"
  WriteRegStr HKCU "Software\${NAME}\Capabilities\FileAssociations" ".wittyrelay" "${INVITE}"
  !insertmacro Scheme wittymedia
  !insertmacro Scheme wms

  WriteRegStr HKCU "Software\${NAME}" "Folder" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayIcon" "$INSTDIR\${EXE}"
  WriteRegStr HKCU "${UNINSTALL}" "Publisher" "WittyWilla"
  WriteRegStr HKCU "${UNINSTALL}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${UNINSTALL}" "EstimatedSize" $0
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd

Section "Uninstall"
  Call un.NotRunning
  ; Only what the setup put there, by name: a folder someone chose may hold other things.
  Delete "$INSTDIR\${EXE}"
  Delete "$INSTDIR\av*.dll"
  Delete "$INSTDIR\sw*.dll"
  Delete "$INSTDIR\lib*.dll"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\NOTICE"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${NAME}.lnk"
  Delete "$DESKTOP\${NAME}.lnk"
  !insertmacro EveryEnding OpensNoMore
  DeleteRegKey HKCU "Software\Classes\${INVITE}"
  DeleteRegKey HKCU "Software\Classes\.wittyrelay"
  DeleteRegKey HKCU "Software\Classes\${CLASS}"
  DeleteRegKey HKCU "Software\Classes\wittymedia"
  DeleteRegKey HKCU "Software\Classes\wms"
  DeleteRegValue HKCU "Software\RegisteredApplications" "${NAME}"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${NAME}"
  DeleteRegKey HKCU "Software\${NAME}"
  DeleteRegKey HKCU "${UNINSTALL}"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'

  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/RemoveData" $1
  ${IfNot} ${Errors}
    Goto data
  ${EndIf}
  MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 \
    "Remove your settings, sign-ins and downloads too?$\r$\n$\r$\nThey are in $APPDATA\${NAME}. Your servers are not touched." \
    /SD IDNO IDYES data
  Goto kept
  data:
  RMDir /r "$APPDATA\${NAME}"
  kept:
SectionEnd
