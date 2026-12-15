#define AppName "PulseControl"
#define AppVersion "0.5.0"
[Setup]
AppId={{16D0DC97-7507-4DF0-B288-34F18AC31F27}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=PulseControl
DefaultDirName={localappdata}\Programs\PulseControl
DefaultGroupName=PulseControl
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\..\outputs
OutputBaseFilename=PulseControl_Setup_0.5.0
SetupIconFile=assets\PulseControl.ico
UninstallDisplayIcon={app}\PulseControl.ico
UninstallDisplayName=PulseControl
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
WizardImageFile=assets\wizard.bmp
WizardSmallImageFile=assets\wizard-small.bmp
DisableWelcomePage=no
DisableProgramGroupPage=yes
DisableDirPage=auto
CloseApplications=no
RestartApplications=no
SetupLogging=yes
[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
[Tasks]
Name: "startup"; Description: "Start PulseControl automatically in the background when I sign in"; GroupDescription: "Background operation:"
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Shortcuts:"; Flags: unchecked
[Files]
Source: "target\release\pulsecontrol.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "assets\PulseControl.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "ThirdPartyNotices.zip"; DestDir: "{app}"; Flags: ignoreversion
[Icons]
Name: "{autoprograms}\PulseControl"; Filename: "{app}\pulsecontrol.exe"; IconFilename: "{app}\PulseControl.ico"; WorkingDir: "{app}"
Name: "{autodesktop}\PulseControl"; Filename: "{app}\pulsecontrol.exe"; IconFilename: "{app}\PulseControl.ico"; WorkingDir: "{app}"; Tasks: desktopicon
[Registry]
Root: HKCU; Subkey: "Software\PulseControl"; ValueType: string; ValueName: "InstallPath"; ValueData: "{app}"; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "PulseControl"; ValueData: """{app}\pulsecontrol.exe"" --background"; Flags: uninsdeletevalue; Tasks: startup
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "PulseControl"; Flags: deletevalue; Tasks: not startup
[Run]
Filename: "{app}\pulsecontrol.exe"; Description: "Open PulseControl and finish setup"; Flags: nowait postinstall skipifsilent

[Code]
function OpenEvent(dwDesiredAccess: Cardinal; bInheritHandle: Boolean; lpName: String): THandle;
  external 'OpenEventW@kernel32.dll stdcall';
function SetEvent(hEvent: THandle): Boolean;
  external 'SetEvent@kernel32.dll stdcall';
function CloseHandle(hObject: THandle): Boolean;
  external 'CloseHandle@kernel32.dll stdcall';
function GetWindowThreadProcessId(hWnd: HWND; var ProcessId: Cardinal): Cardinal;
  external 'GetWindowThreadProcessId@user32.dll stdcall';
function OpenProcess(dwDesiredAccess: Cardinal; bInheritHandle: Boolean; dwProcessId: Cardinal): THandle;
  external 'OpenProcess@kernel32.dll stdcall';
function QueryFullProcessImageName(hProcess: THandle; dwFlags: Cardinal; lpExeName: String; var lpdwSize: Cardinal): Boolean;
  external 'QueryFullProcessImageNameW@kernel32.dll stdcall';
function TerminateProcess(hProcess: THandle; uExitCode: Cardinal): Boolean;
  external 'TerminateProcess@kernel32.dll stdcall';
function PulseRunning(): Boolean;
begin
  Result := CheckForMutexes('Local\PulseControl.Native.02') or (FindWindowByWindowName('PulseControl') <> 0);
end;
function StopPulse(): Boolean;
var H: THandle; I, ResultCode: Integer; PID, ImageSize: Cardinal; OldDir, Target, Script, ImagePath: String; W: HWND;
begin
  Result := True;
  if not PulseRunning() then exit;
  H := OpenEvent(2, False, 'Local\PulseControl.Native.Exit.04');
  if H <> 0 then begin SetEvent(H); CloseHandle(H); end;
  for I := 1 to 30 do begin
    if not PulseRunning() then exit;
    Sleep(100);
  end;
  { Compatibility with existing builds which intercept WM_CLOSE and have no exit signal. Only stop the identified PulseControl executable. }
  OldDir := ExpandConstant('{app}');
  if not RegQueryStringValue(HKCU, 'Software\PulseControl', 'InstallPath', OldDir) then OldDir := ExpandConstant('{app}');
  Target := ExpandConstant('{app}');
  PID := 0; W := FindWindowByWindowName('PulseControl');
  if W <> 0 then GetWindowThreadProcessId(W, PID);
  if PID <> 0 then begin
    H := OpenProcess($1001, False, PID);
    if H <> 0 then begin
      ImageSize := 32768; SetLength(ImagePath, ImageSize);
      if QueryFullProcessImageName(H, 0, ImagePath, ImageSize) then begin
        SetLength(ImagePath, ImageSize);
        if CompareText(ExtractFileName(ImagePath), 'pulsecontrol.exe') = 0 then TerminateProcess(H, 0);
      end;
      CloseHandle(H);
    end;
  end;
  for I := 1 to 20 do begin if not PulseRunning() then exit; Sleep(100); end;
  StringChangeEx(Target, #39, #39#39, True);
  StringChangeEx(OldDir, #39, #39#39, True);
  { Build a command from the two confirmed installation paths and window PID. Paths are encoded safely by using Pascal single-quote escaping. }
  Script := '$a=' + #39 + Target + #39 + ';$b=' + #39 + OldDir + #39 + ';$id=' + IntToStr(PID) + ';Get-Process -Name pulsecontrol -ErrorAction SilentlyContinue | Where-Object { ($_.Id -eq $id -and $id -ne 0) -or ($_.Path -ieq (Join-Path $a ''pulsecontrol.exe'')) -or ($_.Path -ieq (Join-Path $b ''pulsecontrol.exe'')) } | Stop-Process -Force -ErrorAction SilentlyContinue';
  Exec(ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe'), '-NoProfile -NonInteractive -Command ' + AddQuotes(Script), '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  for I := 1 to 40 do begin
    if not PulseRunning() then exit;
    Sleep(100);
  end;
  Result := False;
end;
function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if not StopPulse() then Result := 'PulseControl could not be stopped. It may be running as administrator. Exit it from the tray or Settings, then retry installation.';
end;
function InitializeUninstall(): Boolean;
begin
  Result := StopPulse();
  if not Result then MsgBox('PulseControl could not be stopped. Exit it before uninstalling.', mbError, MB_OK);
end;

