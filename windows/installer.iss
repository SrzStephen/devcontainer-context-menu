[Setup]
AppName=Open in Devcontainer
AppVersion={#AppVersion}
AppPublisher=code-devcontainer
PrivilegesRequired=lowest
DefaultDirName={userappdata}\OpenInDevcontainer
DisableProgramGroupPage=yes
DisableDirPage=yes
OutputDir=Z:\dist
OutputBaseFilename=code-devcontainer-setup

[Files]
Source: "open-devcontainer.ps1"; DestDir: "{userappdata}\OpenInDevcontainer"; Flags: ignoreversion

[Registry]
Root: HKCU; Subkey: "Software\Classes\Directory\shell\OpenInDevcontainer"; ValueType: string; ValueName: ""; ValueData: "Open in Devcontainer"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Directory\shell\OpenInDevcontainer"; ValueType: string; ValueName: "Icon"; ValueData: "C:\Program Files\Microsoft VS Code\Code.exe,0"
Root: HKCU; Subkey: "Software\Classes\Directory\shell\OpenInDevcontainer\command"; ValueType: string; ValueName: ""; ValueData: "powershell.exe -WindowStyle Hidden -NonInteractive -File ""{userappdata}\OpenInDevcontainer\open-devcontainer.ps1"" -Open ""%1"""
Root: HKCU; Subkey: "Software\Classes\Directory\Background\shell\OpenInDevcontainer"; ValueType: string; ValueName: ""; ValueData: "Open in Devcontainer"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Directory\Background\shell\OpenInDevcontainer"; ValueType: string; ValueName: "Icon"; ValueData: "C:\Program Files\Microsoft VS Code\Code.exe,0"
Root: HKCU; Subkey: "Software\Classes\Directory\Background\shell\OpenInDevcontainer\command"; ValueType: string; ValueName: ""; ValueData: "powershell.exe -WindowStyle Hidden -NonInteractive -File ""{userappdata}\OpenInDevcontainer\open-devcontainer.ps1"" -Open ""%V"""

[UninstallDelete]
Type: filesandordirs; Name: "{userappdata}\OpenInDevcontainer"
