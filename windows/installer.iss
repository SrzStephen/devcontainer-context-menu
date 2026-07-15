[Setup]
AppName=Open in Devcontainer
AppVersion={#AppVersion}
AppPublisher=code-devcontainer
PrivilegesRequired=lowest
DefaultDirName={userappdata}\OpenInDevcontainer
DisableProgramGroupPage=yes
DisableDirPage=yes
OutputDir=..\dist
OutputBaseFilename=code-devcontainer-setup

[Files]
; The DLL is built on the Windows runner and staged next to this script.
Source: "open_devcontainer.dll"; DestDir: "{userappdata}\OpenInDevcontainer"; Flags: ignoreversion

[Registry]
; Register the COM server (in-process, apartment-threaded).
Root: HKCU; Subkey: "Software\Classes\CLSID\{{7B9E4C2A-1F3D-4E5A-8C6B-9D0E1F2A3B4C}"; ValueType: string; ValueName: ""; ValueData: "Open in Devcontainer"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\CLSID\{{7B9E4C2A-1F3D-4E5A-8C6B-9D0E1F2A3B4C}\InprocServer32"; ValueType: string; ValueName: ""; ValueData: "{userappdata}\OpenInDevcontainer\open_devcontainer.dll"
Root: HKCU; Subkey: "Software\Classes\CLSID\{{7B9E4C2A-1F3D-4E5A-8C6B-9D0E1F2A3B4C}\InprocServer32"; ValueType: string; ValueName: "ThreadingModel"; ValueData: "Apartment"

; Clean up any legacy PS1-based registration left by older releases: those
; wrote a `\command` subkey (a classic verb) under the same shell keys we now
; reuse for the ExplorerCommandHandler. Left in place it would show a duplicate,
; broken entry. deletekey fires at install time (uninsdeletekey only at uninstall).
Root: HKCU; Subkey: "Software\Classes\Directory\shell\OpenInDevcontainer\command"; ValueType: none; Flags: deletekey
Root: HKCU; Subkey: "Software\Classes\Directory\Background\shell\OpenInDevcontainer\command"; ValueType: none; Flags: deletekey

; Attach the command to folders and to the folder background. The default value
; ("") is the label shown in the classic ("Show more options") context menu,
; which — unlike the ExplorerCommandHandler entry — does not read GetTitle.
Root: HKCU; Subkey: "Software\Classes\Directory\shell\OpenInDevcontainer"; ValueType: string; ValueName: ""; ValueData: "Open in Devcontainer"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Directory\shell\OpenInDevcontainer"; ValueType: string; ValueName: "ExplorerCommandHandler"; ValueData: "{{7B9E4C2A-1F3D-4E5A-8C6B-9D0E1F2A3B4C}"
Root: HKCU; Subkey: "Software\Classes\Directory\Background\shell\OpenInDevcontainer"; ValueType: string; ValueName: ""; ValueData: "Open in Devcontainer"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Directory\Background\shell\OpenInDevcontainer"; ValueType: string; ValueName: "ExplorerCommandHandler"; ValueData: "{{7B9E4C2A-1F3D-4E5A-8C6B-9D0E1F2A3B4C}"

; ── Terminal command (CLSID B48BDE79-E341-414C-A061-FF88C4DE5896) ──
; Register the second COM server (same DLL, apartment-threaded).
Root: HKCU; Subkey: "Software\Classes\CLSID\{{B48BDE79-E341-414C-A061-FF88C4DE5896}"; ValueType: string; ValueName: ""; ValueData: "Open in Devcontainer Terminal"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\CLSID\{{B48BDE79-E341-414C-A061-FF88C4DE5896}\InprocServer32"; ValueType: string; ValueName: ""; ValueData: "{userappdata}\OpenInDevcontainer\open_devcontainer.dll"
Root: HKCU; Subkey: "Software\Classes\CLSID\{{B48BDE79-E341-414C-A061-FF88C4DE5896}\InprocServer32"; ValueType: string; ValueName: "ThreadingModel"; ValueData: "Apartment"

; Attach the terminal command to folders and to the folder background, with the
; classic-menu label in the default value (see note above).
Root: HKCU; Subkey: "Software\Classes\Directory\shell\OpenInDevcontainerTerminal\command"; ValueType: none; Flags: deletekey
Root: HKCU; Subkey: "Software\Classes\Directory\Background\shell\OpenInDevcontainerTerminal\command"; ValueType: none; Flags: deletekey
Root: HKCU; Subkey: "Software\Classes\Directory\shell\OpenInDevcontainerTerminal"; ValueType: string; ValueName: ""; ValueData: "Open in Devcontainer Terminal"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Directory\shell\OpenInDevcontainerTerminal"; ValueType: string; ValueName: "ExplorerCommandHandler"; ValueData: "{{B48BDE79-E341-414C-A061-FF88C4DE5896}"
Root: HKCU; Subkey: "Software\Classes\Directory\Background\shell\OpenInDevcontainerTerminal"; ValueType: string; ValueName: ""; ValueData: "Open in Devcontainer Terminal"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Directory\Background\shell\OpenInDevcontainerTerminal"; ValueType: string; ValueName: "ExplorerCommandHandler"; ValueData: "{{B48BDE79-E341-414C-A061-FF88C4DE5896}"

[InstallDelete]
; Remove the orphaned launcher script from the PS1-based release.
Type: files; Name: "{userappdata}\OpenInDevcontainer\open-devcontainer.ps1"

[UninstallDelete]
Type: filesandordirs; Name: "{userappdata}\OpenInDevcontainer"
