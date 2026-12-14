; Compile via pnpm release:windows; keep AppId stable across releases.
#ifndef AppVersion
  #error AppVersion must be supplied by the release script
#endif
#ifndef PayloadDir
  #error PayloadDir must be supplied by the release script
#endif
#ifndef ReleaseDir
  #define ReleaseDir "..\release"
#endif
#define StableAppId "{16862149-A541-4E10-AD77-8FF551626AD7}"
#define AppExe "Zip Batch Compress.exe"

[Setup]
AppId={{16862149-A541-4E10-AD77-8FF551626AD7}
AppName=Zip Batch Compress
AppVersion={#AppVersion}
AppVerName=Zip Batch Compress {#AppVersion}
AppPublisher=Neil
VersionInfoVersion={#AppVersion}
DefaultDirName={autopf}\Zip Batch Compress
DefaultGroupName=Zip Batch Compress
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir={#ReleaseDir}
OutputBaseFilename=Zip-Batch-Compress-{#AppVersion}-x64-Setup
SetupIconFile=..\src-tauri\icons\icon.ico
UninstallDisplayIcon={app}\{#AppExe}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
LicenseFile=..\LICENSE
InfoBeforeFile=INSTALL-NOTES.txt
CloseApplications=yes
CloseApplicationsFilter=*.exe,*.dll
RestartApplications=no
AppMutex=Local\ZipBatchCompress.Running
UsePreviousAppDir=yes
Uninstallable=yes

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Shortcuts:"; Flags: unchecked

[Files]
Source: "{#PayloadDir}\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#PayloadDir}\7zip\*"; DestDir: "{app}\7zip"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#PayloadDir}\LICENSE.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#PayloadDir}\INSTALL-NOTES.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Zip Batch Compress"; Filename: "{app}\{#AppExe}"
Name: "{autodesktop}\Zip Batch Compress"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExe}"; Description: "Open Zip Batch Compress"; Flags: nowait postinstall skipifsilent unchecked

[Code]
const
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{#StableAppId}_is1';
  WebViewClient = 'Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';

var
  PreviousRoots: array of Integer;
  PreviousPaths: array of String;
  PreviousVersions: array of String;
  PreviousRemovalError: String;

function RuntimeVersionPresent(Root: Integer): Boolean;
var
  Version: String;
  PackedVersion: Int64;
begin
  Result := RegQueryStringValue(Root, WebViewClient, 'pv', Version) and
    StrToVersion(Version, PackedVersion) and (PackedVersion > 0);
end;

function WebViewInstalled: Boolean;
begin
  Result := RuntimeVersionPresent(HKLM32) or RuntimeVersionPresent(HKLM64) or RuntimeVersionPresent(HKCU);
end;

function CheckPreviousInstall(Root: Integer; MachineWide: Boolean): String;
var
  Version, UninstallCommand, UninstallPath: String;
  OldVersion, NewVersion: Int64;
  Count: Integer;
begin
  Result := '';
  if not RegKeyExists(Root, UninstallKey) then exit;
  if MachineWide <> IsAdminInstallMode then begin
    Result := 'A previous Zip Batch Compress installation uses a different installation mode. ' +
      'Run Setup in the same current-user/all-users mode, or uninstall it through Windows Settings first.';
    exit;
  end;
  if not RegQueryStringValue(Root, UninstallKey, 'DisplayVersion', Version) or
     not StrToVersion(Version, OldVersion) or not StrToVersion('{#AppVersion}', NewVersion) then begin
    Result := 'The previous installation has unreadable version information. Uninstall it through Windows Settings first.';
    exit;
  end;
  if ComparePackedVersion(OldVersion, NewVersion) > 0 then begin
    Result := 'A newer Zip Batch Compress version (' + Version + ') is installed. Downgrading is blocked.';
    exit;
  end;
  if not RegQueryStringValue(Root, UninstallKey, 'UninstallString', UninstallCommand) then begin
    Result := 'The previous uninstaller could not be located. Repair or uninstall that version through Windows Settings first.';
    exit;
  end;
  // Inno writes a quoted executable path without arguments. Never run a shell
  // or accept a registry command with additional executable arguments.
  UninstallPath := RemoveQuotes(Trim(UninstallCommand));
  if (UninstallPath = '') or (Pos('"', UninstallPath) <> 0) or
     (Lowercase(ExtractFileExt(UninstallPath)) <> '.exe') or
     (Pos('unins', Lowercase(ExtractFileName(UninstallPath))) <> 1) or
     not FileExists(UninstallPath) then begin
    Result := 'The previous uninstaller path is invalid or missing. Repair or uninstall that version through Windows Settings first.';
    exit;
  end;
  Count := GetArrayLength(PreviousPaths);
  SetArrayLength(PreviousRoots, Count + 1);
  SetArrayLength(PreviousPaths, Count + 1);
  SetArrayLength(PreviousVersions, Count + 1);
  PreviousRoots[Count] := Root;
  PreviousPaths[Count] := UninstallPath;
  PreviousVersions[Count] := Version;
end;

function FindPreviousInstalls: String;
begin
  SetArrayLength(PreviousRoots, 0);
  SetArrayLength(PreviousPaths, 0);
  SetArrayLength(PreviousVersions, 0);
  Result := CheckPreviousInstall(HKCU64, False);
  if Result = '' then Result := CheckPreviousInstall(HKCU32, False);
  if Result = '' then Result := CheckPreviousInstall(HKLM64, True);
  if Result = '' then Result := CheckPreviousInstall(HKLM32, True);
end;

function InitializeSetup: Boolean;
var
  Error: String;
begin
  Result := False;
  if not WebViewInstalled then begin
    MsgBox('Microsoft Edge WebView2 Runtime is required. Install the Evergreen Runtime from ' +
      'https://developer.microsoft.com/microsoft-edge/webview2/ and run Setup again.', mbError, MB_OK);
    exit;
  end;
  Error := FindPreviousInstalls;
  if Error <> '' then begin
    MsgBox(Error, mbError, MB_OK);
    exit;
  end;
  Result := True;
end;

function UpdateReadyMemo(Space, NewLine, MemoUserInfoInfo, MemoDirInfo, MemoTypeInfo,
  MemoComponentsInfo, MemoGroupInfo, MemoTasksInfo: String): String;
var
  I: Integer;
begin
  Result := MemoDirInfo + NewLine + MemoTasksInfo;
  for I := 0 to GetArrayLength(PreviousVersions) - 1 do
    Result := Result + NewLine + 'Remove previous version ' + PreviousVersions[I] + ' before installing.';
  Result := Result + NewLine + 'Your saved settings, queue, and original files will be kept.';
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  I, ResultCode: Integer;
  PreviousDirectory: String;
begin
  if PreviousRemovalError <> '' then begin
    Result := PreviousRemovalError;
    exit;
  end;
  if CheckForMutexes('Local\ZipBatchCompress.Running') then begin
    Result := 'Close Zip Batch Compress before installing or upgrading. Your queued work must finish or be stopped first.';
    exit;
  end;
  Result := FindPreviousInstalls;
  if Result <> '' then exit;
  for I := 0 to GetArrayLength(PreviousPaths) - 1 do begin
    // A shared registry view can expose the same key twice. Only uninstall if
    // that exact application's key is still present after an earlier removal.
    if RegKeyExists(PreviousRoots[I], UninstallKey) then begin
      if not Exec(PreviousPaths[I], '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART',
        ExtractFileDir(PreviousPaths[I]), SW_HIDE, ewWaitUntilTerminated, ResultCode) then begin
        Result := 'Could not start the previous uninstaller. Installation stopped; please uninstall through Windows Settings.';
        exit;
      end;
      if (ResultCode <> 0) or RegKeyExists(PreviousRoots[I], UninstallKey) then begin
        Result := 'The previous uninstall did not finish successfully (exit ' + IntToStr(ResultCode) +
          '). Installation stopped. Resolve the uninstall and run Setup again.';
        PreviousRemovalError := Result;
        exit;
      end;
      PreviousDirectory := AddBackslash(ExtractFileDir(PreviousPaths[I]));
      if FileExists(PreviousDirectory + '{#AppExe}') or
         FileExists(PreviousDirectory + '7zip\7z.exe') or
         FileExists(PreviousDirectory + '7zip\7z.dll') then begin
        Result := 'Some previous program files could not be removed. Close Zip Batch Compress and any running 7-Zip tasks, ' +
          'restart Windows if necessary, then run Setup again. No new version was installed.';
        PreviousRemovalError := Result;
        exit;
      end;
    end;
  end;
end;
