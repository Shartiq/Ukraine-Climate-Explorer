#define Product "Ukraine Climate Explorer"
#define Binary "UCE-Atlas.exe"
#define Site "https://github.com/Shartiq/Ukraine-Climate-Explorer"
#define Payload "..\target\x86_64-pc-windows-msvc\release\UCE-Atlas.exe"
#define Identity "Shartiq.UCE.Atlas"
#define Title Product
#define Folder "UCE Atlas"
#ifdef Smoke
  #define Identity "Shartiq.UCE.Atlas.Smoke"
  #define Title "UCE Atlas Installer Test"
  #define Folder "UCE Atlas Installer Test"
  #ifdef Previous
    #define Payload "..\target\installer-test\previous.exe"
  #endif
#endif
#define Version GetStringFileInfo(Payload, "ProductVersion")
#if Version == ""
  #error Missing product version in application executable
#endif

[Setup]
AppId={#Identity}
AppName={#Title}
AppVersion={#Version}
AppPublisher=Shartiq
AppPublisherURL={#Site}
AppSupportURL={#Site}
VersionInfoVersion={#Version}.0
VersionInfoDescription={#Title} Setup
VersionInfoProductName={#Title}
VersionInfoCompany=Shartiq
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\{#Folder}
DisableProgramGroupPage=yes
DisableDirPage=auto
UsePreviousAppDir=yes
UsePreviousTasks=yes
UninstallDisplayIcon={app}\{#Binary}
UninstallDisplayName={#Title}
UninstallFilesDir={app}\Uninstall
SetupIconFile=..\assets\uce.ico
WizardStyle=modern dynamic windows11
WizardImageFile=..\assets\uce.png
WizardSmallImageFile=..\assets\uce.png
DisableWelcomePage=no
ShowLanguageDialog=auto
LanguageDetectionMethod=uilanguage
CloseApplications=yes
RestartApplications=no
CloseApplicationsFilter={#Binary}
Compression=lzma2/fast
SolidCompression=yes
#ifdef Smoke
OutputDir=..\target\installer-test
OutputBaseFilename=smoke-{#Version}
#else
OutputDir=..\dist
OutputBaseFilename=UCE-Atlas-{#Version}-Windows-x64-Setup
#endif

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "uk"; MessagesFile: "compiler:Languages\Ukrainian.isl"

[CustomMessages]
en.NewerInstalled=A newer version of Ukraine Climate Explorer is installed. Setup will exit.
uk.NewerInstalled=Уже встановлено новішу версію Ukraine Climate Explorer. Встановлення буде завершено.
en.Launch=Launch Ukraine Climate Explorer
uk.Launch=Запустити Ukraine Climate Explorer

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#Payload}"; DestDir: "{app}"; DestName: "{#Binary}"; Flags: ignoreversion
Source: "..\LICENSE.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\*OFL.txt"; DestDir: "{app}\Licenses"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\Atlas.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\{#Title}"; Filename: "{app}\{#Binary}"; WorkingDir: "{app}"; AppUserModelID: "{#Identity}"
Name: "{userdesktop}\{#Title}"; Filename: "{app}\{#Binary}"; WorkingDir: "{app}"; AppUserModelID: "{#Identity}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#Binary}"; WorkingDir: "{app}"; Description: "{cm:Launch}"; Flags: nowait postinstall skipifsilent

[Code]
procedure InitializeWizard;
var
  I, Side: Integer;
  Image: TBitmapImage;
begin
  // Keep the square application icon centered on both portrait wizard panels.
  for I := 0 to 1 do begin
    if I = 0 then Image := WizardForm.WizardBitmapImage
    else Image := WizardForm.WizardBitmapImage2;
    Side := Image.Width * 2 div 3;
    Image.SetBounds(Image.Left + (Image.Width - Side) div 2,
      Image.Top + (Image.Height - Side) div 2, Side, Side);
  end;
end;

function IsNewer(const Path: String): Boolean;
var
  Installed, Incoming: Int64;
begin
  Result := GetPackedVersion(Path, Installed) and
    StrToVersion('{#Version}.0', Incoming) and
    (ComparePackedVersion(Installed, Incoming) > 0);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if IsNewer(ExpandConstant('{app}\{#Binary}')) then
    Result := CustomMessage('NewerInstalled');
end;
