; Kerangka penginstal Inno Setup untuk Recco di Windows. BELUM DIUJI: belum pernah dikompilasi maupun dijalankan.
; Masukan: folder hasil scripts/package-windows.ps1 (tanpa zip). Tanpa penandatanganan kode.
;   iscc /DSourceDir=dist\windows\recco-windows-x86_64-<versi>-EKSPERIMENTAL-belum-diuji /DAppVersion=<versi> recco.iss
#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef SourceDir
  #error SourceDir belum diberikan
#endif

[Setup]
AppId={{9B7E4C35-2E0B-4E5D-9F5C-6A1E1E7C2A41}
AppName=Recco
AppVersion={#AppVersion}
AppPublisher=Kodinus Group
AppPublisherURL=https://github.com/kodinusdotid/recco
DefaultDirName={autopf}\Recco
DefaultGroupName=Recco
DisableProgramGroupPage=yes
LicenseFile={#SourceDir}\LICENSE
OutputBaseFilename=recco-{#AppVersion}-x86_64-setup-EKSPERIMENTAL
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequiredOverridesAllowed=dialog
Compression=lzma2
SolidCompression=yes

[Files]
Source: "{#SourceDir}\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion

[Icons]
Name: "{autoprograms}\Recco"; Filename: "{app}\bin\recco.exe"
