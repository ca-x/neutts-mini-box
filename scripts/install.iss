[Setup]
AppId=io.github.ca-x.neuttsminibox
AppName=NeuTTS Mini Box
AppVersion={#Version}
DefaultDirName={localappdata}\Programs\NeuTTS Mini Box
PrivilegesRequired=lowest
OutputDir=..\dist
OutputBaseFilename=neutts-mini-box-windows-x64-setup
ArchitecturesAllowed=x64compatible
Compression=lzma2
SolidCompression=yes
[Files]
Source: "{#Stage}\*"; DestDir: "{app}"; Flags: recursesubdirs createallsubdirs ignoreversion
[Icons]
Name: "{userprograms}\NeuTTS Mini Box"; Filename: "{app}\{#Runner}"
