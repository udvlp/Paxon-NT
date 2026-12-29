;------------------------------------------------------------------------------
; Paxon NSIS script
;------------------------------------------------------------------------------
;
; Built by build.ps1, which passes (makensis /INPUTCHARSET UTF8 /D...):
;   Version      4.0           major.minor, as Paxon shows it
;   Build        4000          build number
;   FullVersion  4.0.0.4000    file version of paxon.exe
;   ReleaseVersion  4.0.4000   version in the uninstall entry
;   SourceDir    the staged files: paxon.exe, paxon-core.exe, paxon_nt.dll, paxon-flexnet.exe, README.txt,
;                LICENSE.md, IBMPlexMono-LICENSE.txt, Selawik-LICENSE.txt
;   LicenseDir   License-de/en/fr/es/it/pt/nl.txt as UTF-8 with BOM (what the license page of a Unicode
;                installer reads correctly)
;   OutFile      the setup to write
;   SignScript   (only when signing) sign.ps1: signs the uninstaller before it is embedded
;                and the finished setup; paxon.exe and paxon-flexnet.exe are signed by
;                build.ps1 before this script runs
;   X86          (only the Windows 7 setup of win7.ps1) the 32-bit programs, see below
;
; - x64: installs to "Program Files\Paxon" and writes the 64-bit registry view, so an
;   installed earlier Paxon (Delphi; "Program Files (x86)\Paxon", uninstall key in
;   WOW6432Node) is not touched and stays installed next to it.
; - X86 (Windows 7 and later, 32 or 64 bit): installs to "Program Files\Paxon NT" (on 64-bit
;   Windows "Program Files (x86)\Paxon NT") with the uninstall key and ProgIDs "PaxonNT" in the
;   32-bit registry view, beside the earlier Paxon, which has "Program Files\Paxon" on 32-bit
;   Windows, and beside the x64 Paxon NT.
; - No sound files: the program carries the sounds, the forms in all five languages and the
;   console font, and writes the sound schemes and WAV files to %APPDATA%\Paxon\Sound on its
;   first start.
; - The pages for additional tasks and the uninstallation mode use nsDialogs.
; - Running Paxon is detected by trying to open paxon.exe and paxon-core.exe (a core the window
;   started, which may go on running without it) for writing, not by window class. The
;   setup ends it for the installation, a core without a window too, and starts again what ran
;   (CloseRunning, StartAgain); silent (`/S`) it waits for its end (WaitForPaxon, WaitForUpdate).
; - File types: only those the Rust version uses (.pxd, .pxf, .pxi, .pxs); the icon is the
;   document icon, resource 2 of paxon.exe.
; - The window paxon.exe and the core paxon-core.exe are always installed both, small starters
;   of paxon_nt.dll, which holds both once and runs in their process. The option
;   "Set up Paxon Core as a service" (off; silent: `/SERVICE`) runs
;   `paxon-core --install-service --system` (service PaxonCore under LocalService, its data in
;   %ProgramData%\Paxon NT). An update keeps the service as it is set up (unless the option is
;   taken away), stops it before the files are replaced and starts it again if it ran; the
;   uninstaller removes it. With the service comes the update helper PaxonCoreUpdate
;   (LocalSystem, on demand), which the core starts when a window on another computer asks
;   for a newer release; it runs this setup with `/S`.
; - With the service, an inbound firewall rule "Paxon NT Core" for TCP to paxon-core.exe on
;   private and domain networks: Windows asks about a program that listens on the network,
;   but not about a service. The core listens only where its settings say (loopback unless
;   set otherwise), so the rule names the program, not a port, which the setup cannot know.

Unicode true

!macro Require NAME
	!ifndef ${NAME}
		!error "${NAME} is not defined: build with build.ps1"
	!endif
!macroend
!insertmacro Require Version
!insertmacro Require Build
!insertmacro Require FullVersion
!insertmacro Require ReleaseVersion
!insertmacro Require SourceDir
!insertmacro Require LicenseDir
!insertmacro Require OutFile

!ifdef SignScript
	!define SignCmd 'powershell -NoProfile -ExecutionPolicy Bypass -File "${SignScript}"'
	!uninstfinalize '${SignCmd} "%1"' = 0
	!finalize '${SignCmd} "%1"' = 0
!endif

; Provisional: installed next to the earlier Paxon (Delphi), which keeps its folder,
; uninstall entry, shortcuts and file-type ProgIDs (Paxon.*). Ours carry "64" in their keys and
; "Paxon NT" in their names.
!ifdef X86
	!define UninstKey "Software\Microsoft\Windows\CurrentVersion\Uninstall\PaxonNT"
	!define ProgID "PaxonNT"
	!define BackupValue "PaxonNT.Backup"
	InstallDir "$PROGRAMFILES\Paxon NT"
!else
	!define UninstKey "Software\Microsoft\Windows\CurrentVersion\Uninstall\Paxon64"
	!define ProgID "Paxon64"
	; Value under .pxd etc. holding the association we replaced (the earlier Paxon uses
	; Paxon.Backup)
	!define BackupValue "Paxon64.Backup"
	InstallDir "$PROGRAMFILES64\Paxon"
!endif
!define ShortcutName "Paxon NT"
; the shortcuts' name up to 4.0.4001, removed on an update
!define OldShortcutName "Paxon (64-Bit)"

Name "Paxon"
OutFile "${OutFile}"
CRCCheck on
SetCompressor /SOLID lzma
; Writes to Program Files and HKLM
RequestExecutionLevel admin
; A file that cannot be replaced ends the installation. With the default, `on`, a silent setup
; would leave it out and tell of success, with programs of two versions side by side.
AllowSkipFiles off
ManifestDPIAware true

VIProductVersion "${FullVersion}"
VIFileVersion "${FullVersion}"
VIAddVersionKey /LANG=0 "ProductName" "Paxon Packet Radio Terminal"
VIAddVersionKey /LANG=0 "ProductVersion" "${Version}.0"
VIAddVersionKey /LANG=0 "FileDescription" "Paxon Setup"
VIAddVersionKey /LANG=0 "FileVersion" "${FullVersion}"
VIAddVersionKey /LANG=0 "CompanyName" "Ulf Haueisen, Frankfurt am Main, Germany"
VIAddVersionKey /LANG=0 "LegalCopyright" "1996-2026 Ulf Haueisen, Frankfurt, Germany. MIT License."

!include "MUI2.nsh"
!include "nsDialogs.nsh"
!include "LogicLib.nsh"
!include "x64.nsh"
!include "FileFunc.nsh"

!if ! /FileExists "${SourceDir}\paxon-core.exe"
	!error "${SourceDir}\paxon-core.exe is missing: build with build.ps1"
!endif
!if ! /FileExists "${SourceDir}\paxon_nt.dll"
	!error "${SourceDir}\paxon_nt.dll is missing: build with build.ps1"
!endif


;------------------------------------------------------------------------------
; Configuration
;------------------------------------------------------------------------------

!define MUI_ICON "${NSISDIR}\Contrib\Graphics\Icons\box-install.ico"
!define MUI_UNICON "${NSISDIR}\Contrib\Graphics\Icons\box-uninstall.ico"

!define MUI_WELCOMEFINISHPAGE_BITMAP "setup.bmp"
!define MUI_HEADERIMAGE
!define MUI_HEADERIMAGE_BITMAP "setup-header.bmp"
!define MUI_HEADERIMAGE_RIGHT

!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_NOREBOOTSUPPORT
; Start Paxon via Explorer, i.e. as the logged-on user without elevation (an elevated
; Paxon would use the admin's settings and could not receive drag and drop)
!define MUI_FINISHPAGE_RUN ""
!define MUI_FINISHPAGE_RUN_FUNCTION RunPaxon
!define MUI_FINISHPAGE_RUN_NOTCHECKED

!define MUI_LANGDLL_WINDOWTITLE "Paxon ${Version}.${Build} Setup"
; "Language" in the languages of the setup, in the order of their names (Deutsch, English,
; Español, Français, Italiano, Nederlands, Português: as in Spanish); the dialog of LangDLL has
; room for three lines
!define MUI_LANGDLL_INFO "Sprache / Language / Idioma$\r$\nLangue / Lingua / Taal"
!define MUI_LANGDLL_ALWAYSSHOW
; The uninstaller takes the language of the setup
!define MUI_LANGDLL_REGISTRY_ROOT "HKLM"
!define MUI_LANGDLL_REGISTRY_KEY "${UninstKey}"
!define MUI_LANGDLL_REGISTRY_VALUENAME "SetupLanguage"

Caption "$(CAPTION)"
BrandingText "$(BRANDINGTEXT)"


;------------------------------------------------------------------------------
; Variables
;------------------------------------------------------------------------------

Var STARTMENU_FOLDER
Var DesktopIcon      ; 1/0, state of the check box "Create Icon on Desktop"
Var Filetypes        ; 1/0, state of the check box "Register Filetypes"
Var DesktopCheck
Var FiletypesCheck
Var CompleteRadio
Var Complete         ; 1: uninstall completely (with settings and station database)
Var Service          ; 1/0, state of the check box "Set up Paxon Core as a service"
Var ServiceCheck
Var ServiceWas       ; 1: the service PaxonCore was there before this setup
Var ServiceRan       ; 1: it ran and was stopped for the update


;------------------------------------------------------------------------------
; Pages
;------------------------------------------------------------------------------

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "$(LICENSE)"
!insertmacro MUI_PAGE_DIRECTORY

; The page suggests the folder of the previous installation; the uninstaller reads it from there
!define MUI_STARTMENUPAGE_REGISTRY_ROOT "HKLM"
!define MUI_STARTMENUPAGE_REGISTRY_KEY "${UninstKey}"
!define MUI_STARTMENUPAGE_REGISTRY_VALUENAME "SetupStartMenu"
!insertmacro MUI_PAGE_STARTMENU "Application" $STARTMENU_FOLDER

Page custom OptionsPage OptionsLeave

!insertmacro MUI_PAGE_INSTFILES
!define MUI_PAGE_CUSTOMFUNCTION_SHOW FinishShow
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
UninstPage custom un.ModePage un.ModeLeave
!insertmacro MUI_UNPAGE_INSTFILES


;------------------------------------------------------------------------------
; Languages (the first is the default)
;------------------------------------------------------------------------------

!include /CHARSET=UTF8 "lang-english.nsh"
!include /CHARSET=UTF8 "lang-german.nsh"
!include /CHARSET=UTF8 "lang-french.nsh"
!include /CHARSET=UTF8 "lang-spanish.nsh"
!include /CHARSET=UTF8 "lang-italian.nsh"
!include /CHARSET=UTF8 "lang-portuguese.nsh"
!include /CHARSET=UTF8 "lang-dutch.nsh"

!insertmacro MUI_RESERVEFILE_LANGDLL


;------------------------------------------------------------------------------
; Macros
;------------------------------------------------------------------------------

; $0 = 1 while paxon.exe in $INSTDIR runs, or paxon-core.exe there other than as the service
; PaxonCore (which the setup stops itself): a running program cannot be opened for writing.
!macro Running UN
Function ${UN}Running
	StrCpy $0 0
	${If} ${FileExists} "$INSTDIR\paxon.exe"
		ClearErrors
		FileOpen $1 "$INSTDIR\paxon.exe" a
		${If} ${Errors}
			StrCpy $0 1
			Return
		${EndIf}
		FileClose $1
	${EndIf}
	${If} $ServiceWas != 1
	${AndIf} ${FileExists} "$INSTDIR\paxon-core.exe"
		ClearErrors
		FileOpen $1 "$INSTDIR\paxon-core.exe" a
		${If} ${Errors}
			StrCpy $0 1
			Return
		${EndIf}
		FileClose $1
	${EndIf}
FunctionEnd
!macroend
!insertmacro Running ""
!insertmacro Running "un."

; Silent (the program's update, `/S /RELAUNCH`, or an uninstallation with `/S`): waits up to a
; minute for the Paxon that started the update to end (and the core it started, which ends
; after its last window), or for a scanner to let go of a file just written, without asking;
; still running then, the setup or uninstaller ends unchanged with exit code 2. The program's
; update waits in WaitForUpdate.
!macro WaitForPaxon UN
Function ${UN}WaitForPaxon
	StrCpy $2 0
	${Do}
		Call ${UN}Running
		${If} $0 == 0
			Return
		${EndIf}
		IntOp $2 $2 + 1
		${If} $2 > 120
			SetErrorLevel 2
			Quit
		${EndIf}
		Sleep 500
	${Loop}
FunctionEnd
!macroend
!insertmacro WaitForPaxon ""
!insertmacro WaitForPaxon "un."

; Ends the windows and cores that run from $INSTDIR, as the end of the session does (settings
; and links are kept), and waits for it (`paxon-core --close-running`, of this setup: it knows
; the programs of older versions too). PROGRAM: the paxon-core.exe to run; ARGS: more for it.
; Only if some do not end (of another user, or one that hangs) is the user asked to end them:
; OK tries again, Cancel ends the setup.
!macro CloseRunning UN PROGRAM ARGS
	${Do}
		Call ${UN}Running
		${If} $0 == 1
			DetailPrint "$(${UN}CLOSING)"
		${EndIf}
		; (always: beside the service Running does not look at the cores)
		nsExec::Exec '"${PROGRAM}" --close-running "$INSTDIR" ${ARGS}'
		Pop $0
		; (a scanner may hold a program that has just ended)
		${For} $2 1 10
			Call ${UN}Running
			${If} $0 == 0
				${Break}
			${EndIf}
			Sleep 500
		${Next}
		${If} $0 == 0
			${Break}
		${EndIf}
		MessageBox MB_OKCANCEL|MB_ICONEXCLAMATION "$(${UN}CLOSEPAXON)" IDOK +2
		Abort
	${Loop}
!macroend

; The programs CloseRunning has ended, as they ran: NOTE is core.txt or window.txt
!macro StartAgain NOTE
	${If} ${FileExists} "$PLUGINSDIR\${NOTE}"
		nsExec::Exec '"$PLUGINSDIR\paxon-core.exe" --start-again "$PLUGINSDIR\${NOTE}"'
		Pop $0
		Delete "$PLUGINSDIR\${NOTE}"
	${EndIf}
!macroend

; The program's update (`/S /RELAUNCH`): waits as WaitForPaxon does. A core that goes on
; without a window is asked to end after 10 seconds (`paxon-core --step-aside` of this setup, for
; the settings of this user; programs from 4.0.4045 on do so themselves): the new Paxon starts
; it again. Paxon still running after a minute: says so, for the program that started the update
; has closed, and starts that again.
Function WaitForUpdate
	StrCpy $2 0
	${Do}
		Call Running
		${If} $0 == 0
			Return
		${EndIf}
		IntOp $2 $2 + 1
		${If} $2 == 20
			InitPluginsDir
			SetOutPath "$PLUGINSDIR"
			File "${SourceDir}\paxon-core.exe"
			File "${SourceDir}\paxon_nt.dll"
			nsExec::Exec '"$PLUGINSDIR\paxon-core.exe" --step-aside'
			Pop $0
			; not the folder in use, so that it can be removed
			SetOutPath "$TEMP"
		${EndIf}
		${If} $2 > 120
			MessageBox MB_OK|MB_ICONEXCLAMATION|MB_TOPMOST|MB_SETFOREGROUND "$(NOTUPDATED)"
			; (not a second window beside one still open)
			ClearErrors
			FileOpen $1 "$INSTDIR\paxon.exe" a
			${IfNot} ${Errors}
				FileClose $1
				Call RunPaxon
			${EndIf}
			SetErrorLevel 2
			Quit
		${EndIf}
		Sleep 500
	${Loop}
FunctionEnd

; $0 = 1 while a program or the library in $INSTDIR cannot be replaced
Function Held
	StrCpy $0 0
	!macro HeldFile NAME
		${If} ${FileExists} "$INSTDIR\${NAME}"
			ClearErrors
			FileOpen $1 "$INSTDIR\${NAME}" a
			${If} ${Errors}
				StrCpy $0 1
				Return
			${EndIf}
			FileClose $1
		${EndIf}
	!macroend
	!insertmacro HeldFile "paxon-core.exe"
	!insertmacro HeldFile "paxon_nt.dll"
	!insertmacro HeldFile "paxon.exe"
	!insertmacro HeldFile "paxon-flexnet.exe"
FunctionEnd

; Silent, with the service stopped and before the first file is replaced: a core may run beside
; the service, with settings of its own (Running does not look at the cores there). Those of this
; desktop are ended as CloseRunning does and run again afterwards; others, and a scanner, are
; waited for up to a minute. Then the setup gives up, with all files as they were.
Function WaitForFiles
	StrCpy $2 0
	${Do}
		Call Held
		${If} $0 == 0
			Return
		${EndIf}
		IntOp $2 $2 + 1
		${If} $2 == 4
			InitPluginsDir
			SetOutPath "$PLUGINSDIR"
			File "${SourceDir}\paxon-core.exe"
			File "${SourceDir}\paxon_nt.dll"
			nsExec::Exec '"$PLUGINSDIR\paxon-core.exe" --close-running "$INSTDIR" --again "$PLUGINSDIR"'
			Pop $0
			SetOutPath "$INSTDIR"
		${EndIf}
		${If} $2 > 120
			Abort
		${EndIf}
		Sleep 500
	${Loop}
FunctionEnd

; The inbound firewall rule of the service (see the top): removed and added again, so that an
; update leaves one rule with the program's path of now.
!define FirewallRuleName "Paxon NT Core"
!macro NoFirewallRule
	nsExec::Exec '"$SYSDIR\netsh.exe" advfirewall firewall delete rule name="${FirewallRuleName}" program="$INSTDIR\paxon-core.exe"'
	Pop $0
!macroend
!macro FirewallRule
	!insertmacro NoFirewallRule
	nsExec::ExecToLog '"$SYSDIR\netsh.exe" advfirewall firewall add rule name="${FirewallRuleName}" dir=in action=allow protocol=TCP profile=private,domain program="$INSTDIR\paxon-core.exe" enable=yes'
	Pop $0
!macroend

!macro CreateFileAssociation EXTENSION INTERNALNAME DESCRIPTION
	; Back up an existing association of another program, also that of the earlier Paxon
	; (Paxon.*); it is restored on uninstall. Do not back up our own entry (on an update).
	ReadRegStr $R0 HKCR "${EXTENSION}" ""
	${If} $R0 != ""
	${AndIf} $R0 != "${INTERNALNAME}"
		WriteRegStr HKCR "${EXTENSION}" "${BackupValue}" $R0
	${EndIf}
	WriteRegStr HKCR "${EXTENSION}" "" "${INTERNALNAME}"
	WriteRegStr HKCR "${INTERNALNAME}" "" "${DESCRIPTION}"
	WriteRegStr HKCR "${INTERNALNAME}" "NoOpen" ""
	; resource ID 2 of paxon.exe: the document icon (crates/paxon/build.rs)
	WriteRegStr HKCR "${INTERNALNAME}\DefaultIcon" "" "$INSTDIR\paxon.exe,-2"
!macroend

!macro DeleteFileAssociation EXTENSION INTERNALNAME
	; Only change the association if it still points to us; then restore the backed-up
	; association if its program is still registered (the earlier Paxon may have been
	; uninstalled in between) or else remove the entry
	ReadRegStr $R0 HKCR "${EXTENSION}" ""
	${If} $R0 == "${INTERNALNAME}"
		ReadRegStr $R1 HKCR "${EXTENSION}" "${BackupValue}"
		StrCpy $R2 ""
		${If} $R1 != ""
			EnumRegKey $R2 HKCR "$R1" 0
			ReadRegStr $R3 HKCR "$R1" ""
			StrCpy $R2 "$R2$R3"
		${EndIf}
		${If} $R2 == ""
			DeleteRegValue HKCR "${EXTENSION}" ""
			DeleteRegValue HKCR "${EXTENSION}" "${BackupValue}"
			DeleteRegKey /ifempty HKCR "${EXTENSION}"
		${Else}
			WriteRegStr HKCR "${EXTENSION}" "" $R1
			DeleteRegValue HKCR "${EXTENSION}" "${BackupValue}"
		${EndIf}
	${Else}
		; now belongs to another program: only remove our own backup
		DeleteRegValue HKCR "${EXTENSION}" "${BackupValue}"
	${EndIf}
	DeleteRegKey HKCR "${INTERNALNAME}"
!macroend

; SHChangeNotify(SHCNE_ASSOCCHANGED): Explorer shows the new icons at once
!macro NotifyAssociations
	System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend


;------------------------------------------------------------------------------
; Installer
;------------------------------------------------------------------------------

Section "Paxon"

	SetShellVarContext all

	${IfNot} ${Silent}
		InitPluginsDir
		SetOutPath "$PLUGINSDIR"
		File "${SourceDir}\paxon-core.exe"
		File "${SourceDir}\paxon_nt.dll"
		!insertmacro CloseRunning "" "$PLUGINSDIR\paxon-core.exe" '--again "$PLUGINSDIR"'
	${EndIf}

	SetOutPath "$INSTDIR"
	; the files of a running service cannot be replaced; `net stop` waits for its end. The
	; update helper (PaxonCoreUpdate) may have started this setup and be ending.
	nsExec::Exec '"$SYSDIR\net.exe" stop PaxonCoreUpdate'
	Pop $0
	StrCpy $ServiceRan 0
	${If} $ServiceWas == 1
		nsExec::Exec '"$SYSDIR\net.exe" stop PaxonCore'
		Pop $0
		${If} $0 == 0
			StrCpy $ServiceRan 1
		${EndIf}
	${EndIf}
	${If} ${Silent}
		Call WaitForFiles
	${EndIf}
	File "${SourceDir}\paxon-core.exe"
	File "${SourceDir}\paxon_nt.dll"
	File "${SourceDir}\paxon.exe"
	; 32-bit helper that loads PC/FlexNet's flxapi32.dll for the 64-bit program
	File "${SourceDir}\paxon-flexnet.exe"
	File "${SourceDir}\README.txt"
	File "${SourceDir}\LICENSE.md"
	File "${SourceDir}\IBMPlexMono-LICENSE.txt"
	File "${SourceDir}\Selawik-LICENSE.txt"

	; Start menu: on an update to another folder (or without shortcuts: ">folder"), remove the
	; old shortcut
	ReadRegStr $R0 HKLM "${UninstKey}" "SetupStartMenu"
	${If} $R0 != ""
		Delete "$SMPROGRAMS\$R0\${OldShortcutName}.lnk"
	${EndIf}
	Delete "$DESKTOP\${OldShortcutName}.lnk"
	${If} $R0 != ""
	${AndIf} $R0 != $STARTMENU_FOLDER
		Delete "$SMPROGRAMS\$R0\${ShortcutName}.lnk"
		RMDir "$SMPROGRAMS\$R0"
	${EndIf}
	; Also written when no shortcuts are created, so that the page remembers this choice
	WriteRegStr HKLM "${UninstKey}" "SetupStartMenu" "$STARTMENU_FOLDER"
	!insertmacro MUI_STARTMENU_WRITE_BEGIN "Application"
		CreateDirectory "$SMPROGRAMS\$STARTMENU_FOLDER"
		CreateShortCut "$SMPROGRAMS\$STARTMENU_FOLDER\${ShortcutName}.lnk" "$INSTDIR\paxon.exe"
	!insertmacro MUI_STARTMENU_WRITE_END

	; Desktop icon
	WriteRegStr HKLM "${UninstKey}" "SetupDesktopIcon" $DesktopIcon
	${If} $DesktopIcon == 1
		CreateShortCut "$DESKTOP\${ShortcutName}.lnk" "$INSTDIR\paxon.exe"
	${Else}
		; deselected on an update: remove the shortcut of the previous installation
		Delete "$DESKTOP\${ShortcutName}.lnk"
	${EndIf}

	; File types
	WriteRegStr HKLM "${UninstKey}" "SetupRegisterFiletypes" $Filetypes
	${If} $Filetypes == 1
		!insertmacro CreateFileAssociation ".pxd" "${ProgID}.Database" "Paxon Database"
		!insertmacro CreateFileAssociation ".pxf" "${ProgID}.IncompleteFile" "Paxon Incomplete File"
		!insertmacro CreateFileAssociation ".pxi" "${ProgID}.IndexFile" "Paxon Index File"
		!insertmacro CreateFileAssociation ".pxs" "${ProgID}.SoundScheme" "Paxon Sound Scheme"
		!insertmacro NotifyAssociations
	${EndIf}

	; Uninstaller
	WriteRegStr HKLM "${UninstKey}" "Comments" "Paxon Packet Radio Terminal"
	WriteRegStr HKLM "${UninstKey}" "DisplayIcon" "$INSTDIR\paxon.exe"
	WriteRegStr HKLM "${UninstKey}" "DisplayName" "Paxon NT ${Version}"
	WriteRegStr HKLM "${UninstKey}" "DisplayVersion" "${ReleaseVersion}"
	WriteRegStr HKLM "${UninstKey}" "SetupPath" "$INSTDIR"
	WriteRegStr HKLM "${UninstKey}" "Publisher" "Ulf Haueisen"
	WriteRegStr HKLM "${UninstKey}" "URLInfoAbout" "mailto:ulf@paxon.app"
	WriteRegStr HKLM "${UninstKey}" "URLUpdateInfo" "https://www.paxon.app/"
	WriteRegStr HKLM "${UninstKey}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
	WriteRegStr HKLM "${UninstKey}" "InstallLocation" "$INSTDIR"
	WriteRegStr HKLM "${UninstKey}" "Version" "${Version}"
	WriteRegDWORD HKLM "${UninstKey}" "NoModify" 1
	WriteRegDWORD HKLM "${UninstKey}" "NoRepair" 1
	WriteUninstaller "$INSTDIR\Uninstall.exe"

	${If} $Service == 1
		${If} $ServiceWas == 1
			; the update helper of the core, also where an older version set up the service, and
			; the service with the program of $INSTDIR, if that is another folder now
			nsExec::ExecToLog '"$INSTDIR\paxon-core.exe" --install-update-helper'
			Pop $0
			${If} $ServiceRan == 1
				nsExec::Exec '"$SYSDIR\net.exe" start PaxonCore'
				Pop $0
			${EndIf}
			!insertmacro FirewallRule
		${Else}
			nsExec::ExecToLog '"$INSTDIR\paxon-core.exe" --install-service --system'
			Pop $0
			${If} $0 == 0
				!insertmacro FirewallRule
			${EndIf}
		${EndIf}
	${ElseIf} $ServiceWas == 1
		nsExec::ExecToLog '"$INSTDIR\paxon-core.exe" --uninstall-service --system'
		Pop $0
		!insertmacro NoFirewallRule
	${EndIf}

	; a core that ran without a window runs again at once; the windows with the last page
	!insertmacro StartAgain "core.txt"

SectionEnd


Function .onInit

	!ifndef X86
		${IfNot} ${RunningX64}
			MessageBox MB_OK|MB_ICONSTOP "$(NEEDS64BIT)" /SD IDOK
			SetErrorLevel 2
			Abort
		${EndIf}
		SetRegView 64
	!endif

	!insertmacro MUI_LANGDLL_DISPLAY

	UserInfo::GetAccountType
	Pop $R0
	${If} $R0 != "Admin"
		MessageBox MB_OK|MB_ICONEXCLAMATION "$(MUSTBEADMIN)" /SD IDOK
		SetErrorLevel 2
		Abort
	${EndIf}

	; Update: the folder and the choices of the previous installation
	ReadRegStr $R0 HKLM "${UninstKey}" "SetupPath"
	${If} $R0 != ""
		StrCpy $INSTDIR $R0
	${EndIf}
	ReadRegStr $DesktopIcon HKLM "${UninstKey}" "SetupDesktopIcon"
	${If} $DesktopIcon == ""
		StrCpy $DesktopIcon 1
	${EndIf}
	ReadRegStr $Filetypes HKLM "${UninstKey}" "SetupRegisterFiletypes"
	${If} $Filetypes == ""
		StrCpy $Filetypes 1
	${EndIf}
	; the service as it is set up now, or `/SERVICE`
	StrCpy $ServiceWas 0
	nsExec::Exec '"$SYSDIR\sc.exe" query PaxonCore'
	Pop $0
	${If} $0 == 0
		StrCpy $ServiceWas 1
	${EndIf}
	StrCpy $Service $ServiceWas
	${GetParameters} $0
	ClearErrors
	${GetOptions} $0 "/SERVICE" $1
	${IfNot} ${Errors}
		StrCpy $Service 1
	${EndIf}
	; silent there are no pages, and so no question while Paxon still runs: wait for it
	${If} ${Silent}
		ReadRegStr $STARTMENU_FOLDER HKLM "${UninstKey}" "SetupStartMenu"
		${If} $STARTMENU_FOLDER == ""
			StrCpy $STARTMENU_FOLDER "Paxon"
		${EndIf}
		${GetParameters} $0
		ClearErrors
		${GetOptions} $0 "/RELAUNCH" $1
		${If} ${Errors}
			Call WaitForPaxon
		${Else}
			Call WaitForUpdate
		${EndIf}
	${EndIf}

FunctionEnd


; `/RELAUNCH` (the program's update): starts the new Paxon once installed
Function .onInstSuccess
	${GetParameters} $0
	ClearErrors
	${GetOptions} $0 "/RELAUNCH" $1
	${IfNot} ${Errors}
		Call RunPaxon
	${EndIf}
FunctionEnd


; What was ended for an installation that failed or was cancelled runs again
Function .onInstFailed
	; not the folder in use, so that it can be removed
	SetOutPath "$TEMP"
	${If} $ServiceRan == 1
		nsExec::Exec '"$SYSDIR\net.exe" start PaxonCore'
		Pop $0
	${EndIf}
	!insertmacro StartAgain "core.txt"
	!insertmacro StartAgain "window.txt"
	; the program's update: says so and starts the window again, which has closed for it
	${GetParameters} $0
	ClearErrors
	${GetOptions} $0 "/RELAUNCH" $1
	${IfNot} ${Errors}
		MessageBox MB_OK|MB_ICONEXCLAMATION|MB_TOPMOST|MB_SETFOREGROUND "$(NOTUPDATED)"
		Call RunPaxon
	${EndIf}
FunctionEnd


; The last page: "Run Paxon" is ticked if a window was open before
Function FinishShow
	${If} ${FileExists} "$PLUGINSDIR\window.txt"
		${NSD_Check} $mui.FinishPage.Run
	${EndIf}
FunctionEnd


Function OptionsPage

	!insertmacro MUI_HEADER_TEXT "$(IOTITLE2)" "$(IOTITLE3)"
	nsDialogs::Create 1018
	Pop $0
	${If} $0 == error
		Abort
	${EndIf}
	${NSD_CreateLabel} 0 0 100% 20u "$(FIELD1)"
	Pop $0
	${NSD_CreateCheckbox} 0 24u 100% 10u "$(FIELD2)"
	Pop $DesktopCheck
	${If} $DesktopIcon == 1
		${NSD_Check} $DesktopCheck
	${EndIf}
	${NSD_CreateCheckbox} 0 38u 100% 10u "$(FIELD3)"
	Pop $FiletypesCheck
	${If} $Filetypes == 1
		${NSD_Check} $FiletypesCheck
	${EndIf}
	${NSD_CreateCheckbox} 0 52u 100% 10u "$(FIELD4)"
	Pop $ServiceCheck
	${If} $Service == 1
		${NSD_Check} $ServiceCheck
	${EndIf}
	nsDialogs::Show

FunctionEnd


Function OptionsLeave
	${NSD_GetState} $DesktopCheck $DesktopIcon
	${NSD_GetState} $FiletypesCheck $Filetypes
	${NSD_GetState} $ServiceCheck $Service
FunctionEnd


Function RunPaxon
	${If} ${FileExists} "$PLUGINSDIR\window.txt"
		!insertmacro StartAgain "window.txt"
		Return
	${EndIf}
	Exec '"$WINDIR\explorer.exe" "$INSTDIR\paxon.exe"'
FunctionEnd


;------------------------------------------------------------------------------
; Uninstaller
;------------------------------------------------------------------------------

Section "Uninstall"

	SetShellVarContext all

	${IfNot} ${Silent}
		!insertmacro CloseRunning "un." "$INSTDIR\paxon-core.exe" ""
	${EndIf}

	; the system service, its firewall rule, and the task of the user's service of the account
	; uninstalling
	!insertmacro NoFirewallRule
	nsExec::ExecToLog '"$INSTDIR\paxon-core.exe" --uninstall-service --system'
	Pop $0
	nsExec::ExecToLog '"$INSTDIR\paxon-core.exe" --uninstall-service --user'
	Pop $0
	Delete "$INSTDIR\paxon-core.exe"
	Delete "$INSTDIR\paxon_nt.dll"
	Delete "$INSTDIR\paxon.exe"
	Delete "$INSTDIR\paxon-flexnet.exe"
	Delete "$INSTDIR\README.txt"
	Delete "$INSTDIR\LICENSE.md"
	Delete "$INSTDIR\IBMPlexMono-LICENSE.txt"
	Delete "$INSTDIR\Selawik-LICENSE.txt"
	Delete "$INSTDIR\Uninstall.exe"
	; the update helper's log and downloads
	Delete "$INSTDIR\update.log"
	RMDir /r "$INSTDIR\update"
	RMDir "$INSTDIR"

	ReadRegStr $R0 HKLM "${UninstKey}" "SetupStartMenu"
	${If} $R0 != ""
		Delete "$SMPROGRAMS\$R0\${ShortcutName}.lnk"
		Delete "$SMPROGRAMS\$R0\${OldShortcutName}.lnk"
		RMDir "$SMPROGRAMS\$R0"
	${EndIf}
	Delete "$DESKTOP\${ShortcutName}.lnk"
	Delete "$DESKTOP\${OldShortcutName}.lnk"

	!insertmacro DeleteFileAssociation ".pxd" "${ProgID}.Database"
	!insertmacro DeleteFileAssociation ".pxf" "${ProgID}.IncompleteFile"
	!insertmacro DeleteFileAssociation ".pxi" "${ProgID}.IndexFile"
	!insertmacro DeleteFileAssociation ".pxs" "${ProgID}.SoundScheme"
	!insertmacro NotifyAssociations

	; Settings, station database, sounds: %APPDATA%\Paxon of the user running the uninstaller
	; (with elevation by another account that account's). The earlier Paxon's data in
	; %APPDATA%\Ulf Haueisen\Paxon and its registry branch stay.
	SetShellVarContext current
	RMDir /r "$APPDATA\Paxon\Incomplete Files"
	${If} $Complete == 1
		RMDir /r "$APPDATA\Paxon"
		; the data of the system service
		ReadEnvStr $0 ProgramData
		${If} $0 != ""
			RMDir /r "$0\Paxon NT"
		${EndIf}
	${EndIf}

	; the App Paths entry the program writes at each start, unless another Paxon (the earlier
	; one) has taken it over since
	ReadRegStr $0 HKCU "Software\Microsoft\Windows\CurrentVersion\App Paths\paxon.exe" ""
	${If} $0 == "$INSTDIR\paxon.exe"
		DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\App Paths\paxon.exe"
	${EndIf}
	DeleteRegKey HKLM "${UninstKey}"

SectionEnd


Function un.onInit

	!ifndef X86
		SetRegView 64
	!endif
	!insertmacro MUI_UNGETLANGUAGE

	UserInfo::GetAccountType
	Pop $R0
	${If} $R0 != "Admin"
		MessageBox MB_OK|MB_ICONEXCLAMATION "$(un.MUSTBEADMIN)" /SD IDOK
		SetErrorLevel 2
		Abort
	${EndIf}
	; a running service is no reason to wait: the uninstaller removes it
	StrCpy $ServiceWas 0
	nsExec::Exec '"$SYSDIR\sc.exe" query PaxonCore'
	Pop $0
	${If} $0 == 0
		StrCpy $ServiceWas 1
	${EndIf}
	; silent, it asks no one; else the uninstallation ends Paxon (CloseRunning)
	${If} ${Silent}
		Call un.WaitForPaxon
	${EndIf}
	StrCpy $Complete 0

FunctionEnd


Function un.ModePage

	!insertmacro MUI_HEADER_TEXT "$(un.IOTITLE2)" "$(un.IOTITLE3)"
	nsDialogs::Create 1018
	Pop $0
	${If} $0 == error
		Abort
	${EndIf}
	${NSD_CreateLabel} 0 0 100% 16u "$(un.FIELD1)"
	Pop $0
	${NSD_CreateRadioButton} 0 24u 100% 12u "$(un.FIELD2)"
	Pop $0
	${NSD_AddStyle} $0 ${WS_GROUP}
	${NSD_CreateLabel} 12u 36u -12u 27u "$(un.FIELD4)"
	Pop $1
	${NSD_CreateRadioButton} 0 64u 100% 12u "$(un.FIELD3)"
	Pop $CompleteRadio
	${NSD_CreateLabel} 12u 76u -12u 27u "$(un.FIELD5)"
	Pop $1
	${If} $Complete == 1
		${NSD_Check} $CompleteRadio
	${Else}
		${NSD_Check} $0
	${EndIf}
	nsDialogs::Show

FunctionEnd


Function un.ModeLeave
	${NSD_GetState} $CompleteRadio $Complete
FunctionEnd
