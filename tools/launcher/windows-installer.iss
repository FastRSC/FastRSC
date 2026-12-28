; The launcher's Windows installer (tools/launcher/windows-installer), an Inno Setup script: FastRSC.exe, the window, for
; the user alone (no administrator) in %LOCALAPPDATA%\fastrsc-launcher, with a Start menu entry and a desktop shortcut,
; both named FastRSC, and an entry in Installed apps with the window's icon and version. One click: no page and no
; question, only a small window with the logo and the install's bar, then FastRSC started and the installer gone. A
; running FastRSC is ended before any file is replaced. Its AppId is the launcher's for good, so each release's installer
; upgrades the install before it. The uninstall turns Start at login off.
; Beside FastRSC.exe, its third-party notices, THIRD-PARTY.txt (tools/launcher/notices).
; Defines: Version (x.y.z), App (the folder of FastRSC.exe), Icon (FastRSC.ico), Images (the window's icon PNGs),
; Notices (launcher-gui-rs/THIRD-PARTY.txt).

[Setup]
AppId={{C97142F6-3224-488E-8A94-8D182E085B05}
AppName=FastRSC
AppVersion={#Version}
AppVerName=FastRSC {#Version}
AppPublisher=FastRSC
VersionInfoVersion={#Version}
VersionInfoProductName=FastRSC
VersionInfoDescription=FastRSC installer
UninstallDisplayName=FastRSC
UninstallDisplayIcon={app}\FastRSC.exe
SetupIconFile={#Icon}
SetupArchitecture=x64
PrivilegesRequired=lowest
DefaultDirName={localappdata}\fastrsc-launcher
UsePreviousAppDir=no
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableWelcomePage=yes
DisableReadyPage=yes
DisableFinishedPage=yes
; FastRSC is ended by CurStepChanged, so Restart Manager has nothing to ask about.
CloseApplications=no
RestartApplications=no
; The FastRSC started at the end runs for the session: it must not inherit Setup's mitigation.
RedirectionGuard=no
WizardStyle=modern dynamic
WizardSmallImageFile={#Images}\icon-64.png,{#Images}\icon-128.png
WizardSmallImageFileDynamicDark={#Images}\icon-64.png,{#Images}\icon-128.png
Compression=lzma2/max
SolidCompression=yes

[Files]
Source: "{#App}\FastRSC.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Notices}"; DestDir: "{app}"; DestName: "THIRD-PARTY.txt"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\FastRSC\FastRSC"; Filename: "{app}\FastRSC.exe"; WorkingDir: "{app}"
Name: "{userdesktop}\FastRSC"; Filename: "{app}\FastRSC.exe"; WorkingDir: "{app}"

; Started without waiting, silent or not, as the user who runs the installer: no entry here asks for administrator.
[Run]
Filename: "{app}\FastRSC.exe"; WorkingDir: "{app}"; Flags: nowait

[Code]
const
  // Start at login (launcher-rs/src/login_item.rs): the window's value in the user's Run key, and Task Manager's record.
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  ApprovedKey = 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run';
  RunName = 'FastRSC';

function SetTimer(hWnd: HWND; nIDEvent: UINT_PTR; uElapse: UINT; lpTimerFunc: NativeInt): UINT_PTR;
  external 'SetTimer@user32.dll stdcall';
function KillTimer(hWnd: HWND; nIDEvent: UINT_PTR): BOOL;
  external 'KillTimer@user32.dll stdcall';

var
  InstallTimer: UINT_PTR;

// Every process named FastRSC that the user may end, ended at once, as Task Manager's End task does, and waited for.
procedure StopFastRSC;
var
  ResultCode: Integer;
begin
  Exec(ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe'),
    '-NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "Get-Process -Name FastRSC -ErrorAction Ignore | ' +
    'Stop-Process -Force -PassThru -ErrorAction Ignore | Wait-Process -Timeout 30 -ErrorAction Ignore"',
    '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
end;

// The wizard made the install's window alone: the logo, a line and the bar. The pages and the bevel are hidden; the
// buttons are moved below the window's edge rather than hidden, because Setup clicks Next itself only while it is
// visible.
procedure InitializeWizard;
var
  Line: TNewStaticText;
begin
  WizardForm.Caption := 'FastRSC';
  WizardForm.ClientWidth := ScaleX(400);
  WizardForm.ClientHeight := ScaleY(96);
  WizardForm.OuterNotebook.Visible := False;
  WizardForm.Bevel.Visible := False;
  WizardForm.BackButton.Top := WizardForm.ClientHeight + ScaleY(100);
  WizardForm.NextButton.Top := WizardForm.ClientHeight + ScaleY(100);
  WizardForm.CancelButton.Top := WizardForm.ClientHeight + ScaleY(100);

  with WizardForm.WizardSmallBitmapImage do begin
    Parent := WizardForm;
    Anchors := [akLeft, akTop];
    Stretch := True;
    BackColor := clNone;
    SetBounds(ScaleX(24), ScaleY(24), ScaleX(48), ScaleY(48));
  end;

  Line := TNewStaticText.Create(WizardForm);
  Line.Parent := WizardForm;
  Line.Caption := 'Installing FastRSC' + #$2026;
  Line.Font.Style := [fsBold];
  Line.Left := ScaleX(88);
  Line.Top := ScaleY(24);

  with WizardForm.ProgressGauge do begin
    Parent := WizardForm;
    Anchors := [akLeft, akTop];
    SetBounds(ScaleX(88), ScaleY(52), WizardForm.ClientWidth - ScaleX(112), ScaleY(16));
  end;
end;

procedure ClickInstall(Wnd: HWND; Msg: UINT; Id: UINT_PTR; Time: DWORD);
begin
  KillTimer(0, InstallTimer);
  InstallTimer := 0;
  WizardForm.NextButton.OnClick(WizardForm.NextButton);
end;

// With no page before it, Setup shows the Ready page however DisableReadyPage is set, and starts the install only once
// its window shows: Install is clicked from the message loop, the window showing by then. A silent install clicks it
// itself.
procedure CurPageChanged(CurPageID: Integer);
begin
  if (CurPageID = wpReady) and not WizardSilent then
    InstallTimer := SetTimer(0, 0, 1, CreateCallback(@ClickInstall));
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssInstall then
    StopFastRSC;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then begin
    StopFastRSC;
    RegDeleteValue(HKCU, RunKey, RunName);
    RegDeleteValue(HKCU, ApprovedKey, RunName);
  end;
end;
