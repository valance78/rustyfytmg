; RustyFytmg installer script (NSIS 3.x, MUI2)
; Per-user install: no administrator rights are required.
; Build from the repository root with:
;   makensis installer/rustyfytmg.nsi
; Output: dist/RustyFytmg-Setup-<VERSION>.exe

Unicode true
SetCompressor /SOLID lzma

!define APP_NAME "RustyFytmg"
!define APP_VERSION "1.0.0"
!define APP_PUBLISHER "RustyFytmg contributors"
!define APP_EXE "rustyfytmg.exe"
!define APP_ID "RustyFytmg"
!define APP_URL "https://github.com/valance78/rustyfytmg"
!define SOURCE_EXE "..\target\x86_64-pc-windows-gnu\release\rustyfytmg.exe"

Name "${APP_NAME} ${APP_VERSION}"
OutFile "..\dist\RustyFytmg-Setup-${APP_VERSION}.exe"
InstallDir "$LOCALAPPDATA\Programs\${APP_NAME}"
InstallDirRegKey HKCU "Software\${APP_ID}" "InstallDir"
RequestExecutionLevel user
ShowInstDetails show
ShowUninstDetails show
BrandingText "${APP_NAME} ${APP_VERSION}"

VIProductVersion "1.0.0.0"
VIAddVersionKey /LANG=1033 "ProductName" "${APP_NAME}"
VIAddVersionKey /LANG=1033 "ProductVersion" "${APP_VERSION}"
VIAddVersionKey /LANG=1033 "FileVersion" "${APP_VERSION}"
VIAddVersionKey /LANG=1033 "FileDescription" "${APP_NAME} Setup"
VIAddVersionKey /LANG=1033 "CompanyName" "${APP_PUBLISHER}"
VIAddVersionKey /LANG=1033 "LegalCopyright" "MIT License"
VIAddVersionKey /LANG=1033 "Comments" "A fast native task manager for Windows with six UI styles"

!include "MUI2.nsh"

!define MUI_ICON "..\assets\icon.ico"
!define MUI_UNICON "..\assets\icon.ico"
!define MUI_ABORTWARNING

; Bitmap sizes required by MUI2: welcome 164x314, header 150x57.
!define MUI_WELCOMEFINISHPAGE_BITMAP "welcome.bmp"
!define MUI_HEADERIMAGE
!define MUI_HEADERIMAGE_BITMAP "header.bmp"
!define MUI_HEADERIMAGE_RIGHT

!define MUI_WELCOMEPAGE_TITLE "Welcome to the ${APP_NAME} Setup Wizard"
!define MUI_WELCOMEPAGE_TEXT "This wizard installs ${APP_NAME} ${APP_VERSION}, a fast native task manager for Windows with six UI styles.$\r$\n$\r$\nThe app installs for your user account only, so administrator rights are not required.$\r$\n$\r$\nClick Next to continue."
!define MUI_FINISHPAGE_TITLE "${APP_NAME} is installed"
!define MUI_FINISHPAGE_TEXT "${APP_NAME} ${APP_VERSION} has been installed. You can start it from the Start Menu, the optional Desktop shortcut, or any of the six UI style shortcuts under Start Menu > ${APP_NAME} > UI Styles."
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Run ${APP_NAME}"
!define MUI_LICENSEPAGE_CHECKBOX
!define MUI_LICENSEPAGE_CHECKBOX_TEXT "I accept the terms of the MIT License"
!define MUI_DIRECTORYPAGE_TEXT_TOP "Choose a folder for ${APP_NAME}. The default location is inside your user profile and does not need administrator rights."

!define MUI_STARTMENUPAGE_REGISTRY_ROOT "HKCU"
!define MUI_STARTMENUPAGE_REGISTRY_KEY "Software\${APP_ID}"
!define MUI_STARTMENUPAGE_REGISTRY_VALUENAME "StartMenuFolder"
!define MUI_STARTMENUPAGE_DEFAULTFOLDER "${APP_NAME}"
!define MUI_STARTMENUPAGE_NODISABLE

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "..\LICENSE"
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_STARTMENU "Start Menu" $StartMenuFolder
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

Section "RustyFytmg (required)" SecMain
    SectionIn RO
    SetShellVarContext current
    SetOutPath "$INSTDIR"
    SetOverwrite on

    File "/oname=${APP_EXE}" "${SOURCE_EXE}"
    File "/oname=LICENSE.txt" "..\LICENSE"

    WriteUninstaller "$INSTDIR\uninstall.exe"

    ; Start Menu: main shortcut and uninstaller.
    !insertmacro MUI_STARTMENU_WRITE_BEGIN "Start Menu"
        CreateDirectory "$SMPROGRAMS\$StartMenuFolder"
        CreateShortcut "$SMPROGRAMS\$StartMenuFolder\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0 SW_SHOWNORMAL "" "Fast native task manager for Windows"
        CreateDirectory "$SMPROGRAMS\$StartMenuFolder\UI Styles"
        CreateShortcut "$SMPROGRAMS\$StartMenuFolder\Uninstall ${APP_NAME}.lnk" "$INSTDIR\uninstall.exe" "" "$INSTDIR\uninstall.exe" 0
    !insertmacro MUI_STARTMENU_WRITE_END

    ; Per-user Add/Remove Programs entry.
    WriteRegStr HKCU "Software\${APP_ID}" "InstallDir" "$INSTDIR"
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}" "DisplayName" "${APP_NAME}"
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}" "DisplayVersion" "${APP_VERSION}"
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}" "Publisher" "${APP_PUBLISHER}"
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}" "DisplayIcon" "$INSTDIR\${APP_EXE},0"
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}" "UninstallString" "$\"$INSTDIR\uninstall.exe$\""
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}" "QuietUninstallString" "$\"$INSTDIR\uninstall.exe$\" /S"
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}" "URLInfoAbout" "${APP_URL}"
    WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}" "NoModify" 1
    WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}" "NoRepair" 1
    WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}" "EstimatedSize" 6200

    ; Remember whether style shortcuts were installed so the uninstaller can clean them up.
    WriteRegStr HKCU "Software\${APP_ID}" "StartMenuFolder" "$StartMenuFolder"
SectionEnd

Section "Desktop shortcut" SecDesktop
    SetShellVarContext current
    CreateShortcut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0 SW_SHOWNORMAL "" "Fast native task manager for Windows"
SectionEnd

Section "Start Menu shortcuts for all six UI styles" SecStyles
    SetShellVarContext current
    !insertmacro MUI_STARTMENU_WRITE_BEGIN "Start Menu"
        CreateDirectory "$SMPROGRAMS\$StartMenuFolder\UI Styles"
        CreateShortcut "$SMPROGRAMS\$StartMenuFolder\UI Styles\${APP_NAME} (Classic).lnk" "$INSTDIR\${APP_EXE}" "--ui=classic" "$INSTDIR\${APP_EXE}" 0
        CreateShortcut "$SMPROGRAMS\$StartMenuFolder\UI Styles\${APP_NAME} (Fluent).lnk" "$INSTDIR\${APP_EXE}" "--ui=fluent" "$INSTDIR\${APP_EXE}" 0
        CreateShortcut "$SMPROGRAMS\$StartMenuFolder\UI Styles\${APP_NAME} (Dashboard).lnk" "$INSTDIR\${APP_EXE}" "--ui=dashboard" "$INSTDIR\${APP_EXE}" 0
        CreateShortcut "$SMPROGRAMS\$StartMenuFolder\UI Styles\${APP_NAME} (Compact).lnk" "$INSTDIR\${APP_EXE}" "--ui=compact" "$INSTDIR\${APP_EXE}" 0
        CreateShortcut "$SMPROGRAMS\$StartMenuFolder\UI Styles\${APP_NAME} (Sidebar).lnk" "$INSTDIR\${APP_EXE}" "--ui=sidebar" "$INSTDIR\${APP_EXE}" 0
        CreateShortcut "$SMPROGRAMS\$StartMenuFolder\UI Styles\${APP_NAME} (Focus).lnk" "$INSTDIR\${APP_EXE}" "--ui=focus" "$INSTDIR\${APP_EXE}" 0
    !insertmacro MUI_STARTMENU_WRITE_END
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
    !insertmacro MUI_DESCRIPTION_TEXT ${SecMain} "Installs ${APP_NAME} ${APP_VERSION}, the license file, the uninstaller, Start Menu shortcuts, and the Add/Remove Programs entry. Required."
    !insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop} "Creates a ${APP_NAME} shortcut on your Desktop."
    !insertmacro MUI_DESCRIPTION_TEXT ${SecStyles} "Adds six Start Menu shortcuts under ${APP_NAME} > UI Styles, one for each built-in interface style."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Function .onInit
    SetShellVarContext current
FunctionEnd

Section "Uninstall"
    SetShellVarContext current

    ; Remove Desktop shortcut.
    Delete "$DESKTOP\${APP_NAME}.lnk"

    ; Remove Start Menu folder and all shortcuts under it.
    ReadRegStr $0 HKCU "Software\${APP_ID}" "StartMenuFolder"
    StrCmp $0 "" 0 +2
        StrCpy $0 "${APP_NAME}"
    Delete "$SMPROGRAMS\$0\${APP_NAME}.lnk"
    Delete "$SMPROGRAMS\$0\Uninstall ${APP_NAME}.lnk"
    Delete "$SMPROGRAMS\$0\UI Styles\*.lnk"
    RMDir "$SMPROGRAMS\$0\UI Styles"
    RMDir "$SMPROGRAMS\$0"

    ; Remove registry entries.
    DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}"
    DeleteRegKey HKCU "Software\${APP_ID}"

    ; Remove installed files and the install folder if it is empty afterwards.
    Delete "$INSTDIR\${APP_EXE}"
    Delete "$INSTDIR\LICENSE.txt"
    Delete "$INSTDIR\uninstall.exe"
    RMDir "$INSTDIR"

    ; Remove the default parent folder only if it is empty.
    RMDir "$LOCALAPPDATA\Programs\${APP_NAME}"
SectionEnd
