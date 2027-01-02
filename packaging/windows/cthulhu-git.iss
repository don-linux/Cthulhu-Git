#ifndef AppVersion
  #error Falta /DAppVersion
#endif
#ifndef Payload
  #error Falta /DPayload
#endif
[Setup]
AppId={{586A23B1-DB1A-4D89-8AD7-152384E6B801}
AppName=Cthulhu Git
AppVersion={#AppVersion}
AppPublisher=don-linux
AppPublisherURL=https://github.com/don-linux/Cthulhu-Git
DefaultDirName={autopf}\Cthulhu Git
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir=..\..\dist
OutputBaseFilename=cthulhu-git-windows-setup
UninstallDisplayIcon={app}\cthulhu-git.exe
[Files]
Source: "{#Payload}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs
[Icons]
Name: "{autoprograms}\Cthulhu Git"; Filename: "{app}\cthulhu-git.exe"
[Run]
Filename: "{app}\cthulhu-git.exe"; Description: "Cthulhu Git"; Flags: nowait postinstall skipifsilent

[Code]
// winit ignores the WM_ENDSESSION that Restart Manager sends, so the running
// app is asked to close with WM_CLOSE, as its close button does, and puts
// back what the commit window staged. It is never killed. CloseApplications
// keeps its default: it runs after PrepareToInstall and still catches any
// other program that holds cthulhu-git.exe.
//
// THandle, HWND, UINT_PTR and INT_PTR exist in Inno Setup 6.3 and 7 and are
// as wide as a pointer, so this builds as a 32-bit or a 64-bit installer.

const
  AppExe = 'cthulhu-git.exe';
  // The app gives itself up to 5 seconds to put staging back and 2 more to
  // close its terminal.
  CloseWaitMs = 15000;
  PollMs = 100;
  // The longest path Windows has.
  PathChars = 32768;
  WaitingText = 'Waiting for Cthulhu Git to close...';

  PROCESS_QUERY_LIMITED_INFORMATION = $1000;
  SYNCHRONIZE = $100000;
  WAIT_OBJECT_0 = 0;
  FILE_SHARE_ALL = 7;
  OPEN_EXISTING = 3;
  WM_CLOSE = $0010;
  GW_OWNER = 4;
  GWL_EXSTYLE = -20;
  WS_EX_TOOLWINDOW = $80;

  // KEYRING_USER and KEYRING_SERVICE of src/github/token.rs, joined with a
  // dot as windows-native-keyring-store names the entry.
  TokenTarget = 'github.com.io.github.don-linux.cthulhu-git';
  CRED_TYPE_GENERIC = 1;
  ERROR_NOT_FOUND = 1168;

type
  TAppProcess = record
    Pid: DWORD;
    Process: THandle;
    Asked: Boolean;
  end;

var
  AppPath, AppFinalPath: String;
  AppProcesses: array of TAppProcess;

function EnumProcesses(var Pids: DWORD; Bytes: DWORD; var Needed: DWORD): BOOL;
  external 'K32EnumProcesses@kernel32.dll stdcall';
function OpenProcess(Access: DWORD; Inherit: BOOL; Pid: DWORD): THandle;
  external 'OpenProcess@kernel32.dll stdcall';
function QueryFullProcessImageNameW(Process: THandle; Flags: DWORD;
  Buffer: String; var Chars: DWORD): BOOL;
  external 'QueryFullProcessImageNameW@kernel32.dll stdcall';
function WaitForSingleObject(Process: THandle; Milliseconds: DWORD): DWORD;
  external 'WaitForSingleObject@kernel32.dll stdcall';
function CloseHandle(Process: THandle): BOOL;
  external 'CloseHandle@kernel32.dll stdcall';
function GetTickCount64: Int64;
  external 'GetTickCount64@kernel32.dll stdcall';
// Signed, so that INVALID_HANDLE_VALUE is -1 on 32 and on 64 bits.
function CreateFileW(FileName: String; Access, Share: DWORD; Security: UINT_PTR;
  Disposition, Flags: DWORD; Template: UINT_PTR): INT_PTR;
  external 'CreateFileW@kernel32.dll stdcall';
function GetFinalPathNameByHandleW(FileHandle: INT_PTR; Buffer: String;
  Chars, Flags: DWORD): DWORD;
  external 'GetFinalPathNameByHandleW@kernel32.dll stdcall';
function CloseFileHandle(FileHandle: INT_PTR): BOOL;
  external 'CloseHandle@kernel32.dll stdcall';
// Pointers for the class and the title, so that 0 passes NULL and matches
// every window.
function FindWindowExW(Parent, After: HWND; ClassName, Title: UINT_PTR): HWND;
  external 'FindWindowExW@user32.dll stdcall';
function GetWindowThreadProcessId(Wnd: HWND; var Pid: DWORD): DWORD;
  external 'GetWindowThreadProcessId@user32.dll stdcall';
function IsWindowVisible(Wnd: HWND): BOOL;
  external 'IsWindowVisible@user32.dll stdcall';
function GetWindow(Wnd: HWND; Command: UINT): HWND;
  external 'GetWindow@user32.dll stdcall';
function GetWindowLongW(Wnd: HWND; Index: Integer): Integer;
  external 'GetWindowLongW@user32.dll stdcall';
function CredDeleteW(Target: String; Kind, Flags: DWORD): BOOL;
  external 'CredDeleteW@advapi32.dll stdcall uninstallonly';

// The path with junctions, subst drives and 8.3 names resolved, or '' when
// Windows cannot tell.
function FinalPath(const FileName: String): String;
var
  FileHandle: INT_PTR;
  Buffer: String;
  Chars: DWORD;
begin
  Result := '';
  FileHandle := CreateFileW(FileName, 0, FILE_SHARE_ALL, 0, OPEN_EXISTING, 0, 0);
  if FileHandle = -1 then
    Exit;
  Buffer := StringOfChar(' ', PathChars);
  Chars := GetFinalPathNameByHandleW(FileHandle, Buffer, PathChars, 0);
  CloseFileHandle(FileHandle);
  if (Chars > 0) and (Chars < PathChars) then
    Result := Copy(Buffer, 1, Chars);
end;

// Whether Image is the executable in {app}. A portable copy in another
// folder has the same name and is left alone.
function IsAppImage(const Image: String): Boolean;
var
  FileName: String;
begin
  Result := SameText(Image, AppPath);
  if Result or (AppFinalPath = '') then
    Exit;
  // Windows reports an image without the junctions and subst drives that
  // {app} may go through, and may keep 8.3 names. Only candidates are
  // resolved: another image may sit on a network share that does not answer.
  FileName := ExtractFileName(Image);
  if SameText(FileName, AppExe) or (Pos('~', FileName) > 0) then
    Result := SameText(FinalPath(Image), AppFinalPath);
end;

function IsRunning(Process: THandle): Boolean;
begin
  Result := WaitForSingleObject(Process, 0) <> WAIT_OBJECT_0;
end;

procedure FindAppProcesses;
var
  Pids: array of DWORD;
  Capacity, Count, I, Found: Integer;
  Needed, Chars: DWORD;
  Process: THandle;
  Buffer: String;
  Keep: Boolean;
begin
  SetArrayLength(AppProcesses, 0);
  Capacity := 1024;
  repeat
    SetArrayLength(Pids, Capacity);
    Needed := 0;
    if not EnumProcesses(Pids[0], Capacity * 4, Needed) then
    begin
      Log('Could not list the running processes: ' + SysErrorMessage(DLLGetLastError));
      Exit;
    end;
    Count := Needed div 4;
    // A full buffer may have cut the list short.
    if Count < Capacity then
      Break;
    Capacity := Capacity * 2;
  until False;

  Buffer := StringOfChar(' ', PathChars);
  Found := 0;
  for I := 0 to Count - 1 do
  begin
    if Pids[I] = 0 then
      Continue;
    Process := OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION or SYNCHRONIZE, False, Pids[I]);
    if Process = 0 then
      Continue;
    Keep := False;
    Chars := PathChars;
    if QueryFullProcessImageNameW(Process, 0, Buffer, Chars) then
      Keep := IsAppImage(Copy(Buffer, 1, Chars)) and IsRunning(Process);
    if Keep then
    begin
      Log('Cthulhu Git is running as process ' + IntToStr(Pids[I]) + '.');
      SetArrayLength(AppProcesses, Found + 1);
      AppProcesses[Found].Pid := Pids[I];
      AppProcesses[Found].Process := Process;
      AppProcesses[Found].Asked := False;
      Found := Found + 1;
    end
    else
      CloseHandle(Process);
  end;
end;

// The handles stay open until here, so that no Pid goes to another process.
procedure ReleaseAppProcesses;
var
  I: Integer;
begin
  for I := 0 to GetArrayLength(AppProcesses) - 1 do
    CloseHandle(AppProcesses[I].Process);
  SetArrayLength(AppProcesses, 0);
end;

function IsMainWindowOf(Wnd: HWND; Pid: DWORD): Boolean;
var
  WndPid: DWORD;
begin
  Result := False;
  WndPid := 0;
  GetWindowThreadProcessId(Wnd, WndPid);
  if WndPid <> Pid then
    Exit;
  if not IsWindowVisible(Wnd) then
    Exit;
  // The folder dialog is owned by the main window and goes with it. winit
  // keeps a helper window marked visible that nobody sees, a tool window:
  // closing it would break the event loop.
  Result := (GetWindow(Wnd, GW_OWNER) = 0) and
    ((GetWindowLongW(Wnd, GWL_EXSTYLE) and WS_EX_TOOLWINDOW) = 0);
end;

// Whether the process shows a window. With AskToClose, WM_CLOSE is posted
// to each one: sending it would hang on a hung window.
function VisitAppWindows(Pid: DWORD; AskToClose: Boolean): Boolean;
var
  Wnd: HWND;
begin
  Result := False;
  Wnd := FindWindowExW(0, 0, 0, 0);
  while Wnd <> 0 do
  begin
    if IsMainWindowOf(Wnd, Pid) then
    begin
      Result := True;
      if not AskToClose then
        Exit;
      if PostMessage(Wnd, WM_CLOSE, 0, 0) then
        Log('Asked process ' + IntToStr(Pid) + ' to close.')
      else
        Log('Could not ask process ' + IntToStr(Pid) + ' to close.');
    end;
    Wnd := FindWindowExW(0, Wnd, 0, 0);
  end;
end;

procedure ShowWaiting;
begin
  if IsUninstaller then
  begin
    UninstallProgressForm.StatusLabel.Caption := WaitingText;
    UninstallProgressForm.Refresh;
  end
  else
  begin
    WizardForm.PreparingLabel.Caption := WaitingText;
    WizardForm.PreparingLabel.AdjustHeight;
    WizardForm.PreparingLabel.Visible := True;
    WizardForm.Refresh;
  end;
end;

// Closes every process run from {app}\cthulhu-git.exe. Returns '' once none
// is left, or why one still runs.
function CloseApp(Silent: Boolean; const Caller: String): String;
var
  Allowed, Shown, Cancelled: Boolean;
  Deadline: Int64;
  I, Running: Integer;
  Reason: String;
begin
  Result := '';
  AppPath := AddBackslash(ExpandConstant('{app}')) + AppExe;
  AppFinalPath := FinalPath(AppPath);
  Allowed := Silent;
  Cancelled := False;
  Deadline := 0;

  while True do
  begin
    FindAppProcesses;
    if GetArrayLength(AppProcesses) = 0 then
      Exit;

    repeat
      Running := 0;
      Shown := False;
      for I := 0 to GetArrayLength(AppProcesses) - 1 do
      begin
        if not IsRunning(AppProcesses[I].Process) then
          Continue;
        Running := Running + 1;
        // Looked for on every round, so that a window still opening when
        // the wait began is closed too. A process without one is only
        // waited for: it may be finishing a Git command.
        if not VisitAppWindows(AppProcesses[I].Pid, False) then
          Continue;
        Shown := True;
        if AppProcesses[I].Asked then
          Continue;
        if not Allowed then
        begin
          if MsgBox('Cthulhu Git is open and has to close before ' + Caller +
            ' can continue.'#13#10#13#10 +
            'Click OK to close it and continue, or Cancel to stop.',
            mbConfirmation, MB_OKCANCEL) <> IDOK then
          begin
            Cancelled := True;
            Break;
          end;
          Allowed := True;
          Deadline := 0;
        end;
        VisitAppWindows(AppProcesses[I].Pid, True);
        AppProcesses[I].Asked := True;
      end;
      if Cancelled or (Running = 0) then
        Break;
      if Deadline = 0 then
      begin
        Deadline := GetTickCount64 + CloseWaitMs;
        ShowWaiting;
      end;
      if GetTickCount64 >= Deadline then
        Break;
      Sleep(PollMs);
    until False;

    ReleaseAppProcesses;

    if Cancelled then
    begin
      Result := 'Cthulhu Git is still open.';
      Exit;
    end;
    // Look again: another one may have started meanwhile.
    if Running = 0 then
      Continue;

    if Shown then
      Reason := 'Cthulhu Git did not close. Close its window yourself, then try again.'
    else
      Reason := 'Cthulhu Git is still running in the background, without a window. ' +
        'It may be finishing a Git command, which can take up to 10 minutes. ' +
        'Wait for it to finish, then try again.';
    Log(Reason);

    if Silent then
    begin
      Result := Reason;
      Exit;
    end;
    if MsgBox(Reason, mbError, MB_RETRYCANCEL) <> IDRETRY then
    begin
      Result := Reason;
      Exit;
    end;
    Deadline := 0;
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := CloseApp(WizardSilent, 'Setup');
  // Restart Manager may use this page next.
  if Result = '' then
    WizardForm.PreparingLabel.Visible := False;
end;

// Settings and the avatar cache stay, for a later install or a portable
// copy. settings.json is left to the app, which clears
// github_token_in_keyring when it next finds no token.
procedure RemoveToken;
var
  Code: Integer;
begin
  if CredDeleteW(TokenTarget, CRED_TYPE_GENERIC, 0) then
  begin
    Log('Removed the GitHub token from Credential Manager.');
    Exit;
  end;
  Code := DLLGetLastError;
  if Code = ERROR_NOT_FOUND then
    Log('No GitHub token in Credential Manager.')
  else
    Log('Could not remove the GitHub token from Credential Manager: ' + SysErrorMessage(Code));
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Reason, Status: String;
begin
  // After the user confirmed, and before anything is deleted.
  if CurUninstallStep = usUninstall then
  begin
    Status := UninstallProgressForm.StatusLabel.Caption;
    Reason := CloseApp(UninstallSilent, 'Uninstall');
    if Reason <> '' then
    begin
      // An interactive user has seen it already. A silent run reports it
      // the way Setup does when PrepareToInstall fails.
      if UninstallSilent then
        SuppressibleMsgBox(Reason, mbCriticalError, MB_OK, IDOK);
      Abort;
    end;
    UninstallProgressForm.StatusLabel.Caption := Status;
    // Here and not in usPostUninstall, which runs after the caller of
    // unins000.exe has its exit code.
    RemoveToken;
  end;
end;
