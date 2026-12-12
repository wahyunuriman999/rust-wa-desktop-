; Inno Setup Script for WhatsApp Desktop (Rust + Native WebView2)
; Per-user installer (no Administrator / UAC prompt required).

#ifndef AppVersion
  #define AppVersion "1.0.0"
#endif

[Setup]
AppId={{8D6B4F2C-1A7E-4D95-B014-6E2A839C10B7}
AppName=WhatsApp Desktop (Rust)
AppVersion={#AppVersion}
AppPublisher=wa-desktop-rust Contributors
AppPublisherURL=https://github.com/wahyunuriman999/rust-wa-desktop-
AppSupportURL=https://github.com/wahyunuriman999/rust-wa-desktop-/issues
DefaultDirName={localappdata}\Programs\WaDesktopRust
DefaultGroupName=WhatsApp Desktop (Rust)
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
SetupIconFile=..\assets\app.ico
UninstallDisplayIcon={app}\wa-desktop-rust.exe
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
OutputDir=..\dist
OutputBaseFilename=WaDesktopRust-v{#AppVersion}-win-x64-setup
CloseApplications=yes
CloseApplicationsFilter=wa-desktop-rust.exe

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a &Desktop shortcut"; GroupDescription: "Additional shortcuts:"
Name: "autostart"; Description: "Start minimized to system tray when Windows starts"; GroupDescription: "Startup:"
Name: "protocol"; Description: "Register whatsapp:// deep-link protocol handler"; GroupDescription: "System integration:"

[Files]
Source: "..\target\release\wa-desktop-rust.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\app.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\WhatsApp Desktop (Rust)"; Filename: "{app}\wa-desktop-rust.exe"; IconFilename: "{app}\app.ico"
Name: "{autodesktop}\WhatsApp Desktop (Rust)"; Filename: "{app}\wa-desktop-rust.exe"; IconFilename: "{app}\app.ico"; Tasks: desktopicon

[Registry]
; Optional boot-time autostart minimized to tray (HKCU only).
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "WaDesktopRust"; ValueData: """{app}\wa-desktop-rust.exe"" --minimized"; Flags: uninsdeletevalue; Tasks: autostart

; Optional whatsapp:// protocol registration (HKCU only, removed cleanly on uninstall).
Root: HKCU; Subkey: "Software\Classes\whatsapp"; ValueType: string; ValueName: ""; ValueData: "URL:WhatsApp Protocol"; Flags: uninsdeletekey; Tasks: protocol
Root: HKCU; Subkey: "Software\Classes\whatsapp"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""; Tasks: protocol
Root: HKCU; Subkey: "Software\Classes\whatsapp\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\wa-desktop-rust.exe"",0"; Tasks: protocol
Root: HKCU; Subkey: "Software\Classes\whatsapp\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\wa-desktop-rust.exe"" ""%1"""; Tasks: protocol

[Run]
Filename: "{app}\wa-desktop-rust.exe"; Description: "Launch WhatsApp Desktop (Rust)"; Flags: nowait postinstall skipifsilent
