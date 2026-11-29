; Windows installer for Harmonic Compressor: VST3, CLAP and LV2, one choice per format.
; Built by .github/workflows/native-builds.yml:
;   iscc /DVersion=1.6.0 /DDist=<plug-ins> /DRoot=<repository> /DOut=<output folder> Scripts\windows.iss
#ifndef Version
  #define Version "0.0.0"
#endif
#ifndef Dist
  #define Dist "..\out"
#endif
#ifndef Root
  #define Root ".."
#endif
#ifndef Out
  #define Out "..\dist"
#endif

[Setup]
AppId={{07840553-2284-473B-AE93-9F4A79473123}
AppName=Harmonic Compressor
AppVersion={#Version}
AppPublisher=OpenGrid
AppPublisherURL=https://opengrid.studio
DefaultDirName={commonpf64}\OpenGrid\Harmonic Compressor
DisableDirPage=yes
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
PrivilegesRequired=admin
LicenseFile={#Root}\LICENSE-BINARIES.txt
OutputBaseFilename=Harmonic-Compressor-{#Version}-windows-x64-setup
OutputDir={#Out}
Compression=lzma2
SolidCompression=yes
UninstallDisplayName=Harmonic Compressor {#Version}

[Types]
Name: "full"; Description: "VST3, CLAP and LV2"
Name: "custom"; Description: "Choose formats"; Flags: iscustom

[Components]
Name: "vst3"; Description: "VST3 plug-in"; Types: full
Name: "clap"; Description: "CLAP plug-in"; Types: full
Name: "lv2"; Description: "LV2 plug-in"; Types: full

[Files]
Source: "{#Dist}\Harmonic Compressor.vst3\*"; DestDir: "{commoncf64}\VST3\Harmonic Compressor.vst3"; Components: vst3; Flags: recursesubdirs ignoreversion
Source: "{#Dist}\Harmonic Compressor.clap"; DestDir: "{commoncf64}\CLAP"; Components: clap; Flags: ignoreversion
Source: "{#Dist}\HarmonicCompressor.lv2\*"; DestDir: "{commoncf64}\LV2\HarmonicCompressor.lv2"; Components: lv2; Flags: recursesubdirs ignoreversion
Source: "{#Root}\LICENSE"; DestDir: "{app}"; DestName: "LICENSE (MIT, source code).txt"
Source: "{#Root}\LICENSE-BINARIES.txt"; DestDir: "{app}"; DestName: "ReadMe - License (Freeware).txt"
Source: "{#Root}\THIRD_PARTY_LICENSES.md"; DestDir: "{app}"
Source: "{#Root}\RELEASE_NOTES.md"; DestDir: "{app}"
Source: "{#Root}\Docs\UserManual.md"; DestDir: "{app}"
; the licences of what is in these binaries (no Audio Unit, no AAX, nothing of the 1.5.x source)
Source: "{#Root}\Licenses\third-party\OpenPluginSDK-LICENSE-MIT.txt"; DestDir: "{app}\Licenses\third-party"
Source: "{#Root}\Licenses\third-party\OpenPluginSDK-LICENSE-APACHE.txt"; DestDir: "{app}\Licenses\third-party"
Source: "{#Root}\Licenses\third-party\Apache-2.0.txt"; DestDir: "{app}\Licenses\third-party"
Source: "{#Root}\Licenses\third-party\GoodLookinDri-LICENSE.txt"; DestDir: "{app}\Licenses\third-party"
Source: "{#Root}\Licenses\third-party\Inter-OFL-1.1.txt"; DestDir: "{app}\Licenses\third-party"
Source: "{#Root}\Licenses\third-party\SourceSansPro-OFL-1.1.txt"; DestDir: "{app}\Licenses\third-party"
Source: "{#Root}\Licenses\third-party\VST3-SDK-LICENSE.txt"; DestDir: "{app}\Licenses\third-party"
Source: "{#Root}\Licenses\third-party\CLAP-LICENSE.txt"; DestDir: "{app}\Licenses\third-party"
Source: "{#Root}\Licenses\third-party\Rust-crates-LICENSES.txt"; DestDir: "{app}\Licenses\third-party"
