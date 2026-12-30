[Setup]
AppId=io.github.ca-x.nettsminibox
AppName=Netts Mini Box
AppVersion={#Version}
DefaultDirName={localappdata}\Programs\Netts Mini Box
PrivilegesRequired=lowest
OutputDir=..\dist
OutputBaseFilename=netts-mini-box-windows-x64-setup
ArchitecturesAllowed=x64compatible
Compression=lzma2
SolidCompression=yes
[Files]
Source: "{#Stage}\*"; DestDir: "{app}"; Flags: recursesubdirs createallsubdirs ignoreversion
[Icons]
Name: "{userprograms}\Netts Mini Box"; Filename: "{app}\{#Runner}"
