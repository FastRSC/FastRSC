# installer-smoke.ps1 -Installer <exe> -App <app folder> -Version <x.y.z> -Logs <dir>: the Windows installer
# (windows-installer, Inno Setup's) on this desktop, which must be this user's interactive one, run each way it is run:
# a first install as a double click runs it (no option: its small window and bar, nothing asked), screenshotted while it
# installs; a reinstall over the running FastRSC as the launcher's update runs it (/SILENT: the same window, nothing
# asked), screenshotted in dark mode; an uninstall by its entry in Installed apps, silent, while FastRSC runs; then, when
# the latest published release is older and its installer is Inno Setup's, an upgrade from it while it runs, as the
# update of a launcher started unseen runs it (/VERYSILENT: nothing shown), and an uninstall.
# Each install exits 0 (no reboot asked for), ends the FastRSC that ran before it, has this build's FastRSC.exe (that of
# -App), the tree's THIRD-PARTY.txt and the uninstaller alone in %LOCALAPPDATA%\fastrsc-launcher, and leaves exactly one
# FastRSC running from there, as this user, its window on this desktop. Each install has one Start menu entry and one
# desktop shortcut, both to the installed FastRSC.exe, and one entry in Installed apps, FastRSC at this version with its
# icon, naming the folder. An uninstall ends FastRSC, starts nothing, removes the folder, the shortcuts and the entry,
# and turns Start at login off. The reinstall and the upgrade keep Start at login. No install or uninstall touches the launcher's data folder,
# %LOCALAPPDATA%\fastrsc, which holds files of the test's own from the start.
# Each run's log goes into -Logs, the screenshots into -Logs\shots; a failure prints the logs' ends.
# GH_TOKEN and REPO (owner/name) name the releases. release.yml runs it on each release's installer, checks.yml on a lab
# tree's (gh-check full --installer).
param(
  [Parameter(Mandatory)] [string] $Installer,
  [Parameter(Mandatory)] [string] $App,
  [Parameter(Mandatory)] [string] $Version,
  [Parameter(Mandatory)] [string] $Logs
)
$ErrorActionPreference = 'Stop'
$Installer = (Resolve-Path $Installer).Path
# The build's folder, by a name of its own: PowerShell's names ignore case, and $app is the installed program.
$build = (Resolve-Path $App).Path
$dir = Join-Path $env:LOCALAPPDATA 'fastrsc-launcher'
$app = Join-Path $dir 'FastRSC.exe'
# The launcher's data folder on Windows (Places.java).
$data = Join-Path $env:LOCALAPPDATA 'fastrsc'
$kept = @((Join-Path $data 'installer-smoke.txt'), (Join-Path $data 'installer-smoke\nested\kept.txt'))
$programs = [Environment]::GetFolderPath('Programs')
$desktop = [Environment]::GetFolderPath('Desktop')
# Start at login (launcher-rs/src/login_item.rs): the window's value in the user's Run key, and Task Manager's record of it.
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$approvedKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'
$startAtLogin = "`"$app`" --hidden"
# The install's entry in Installed apps: Inno Setup's key, the AppId and _is1.
$appId = (Select-String -Path (Join-Path $PSScriptRoot 'windows-installer.iss') -Pattern '^AppId=\{(\{[0-9A-F-]+\})$').Matches[0].Groups[1].Value
$uninstallKeys = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall'
$entryKey = Join-Path $uninstallKeys "${appId}_is1"
$themeKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
$shotDir = Join-Path $Logs 'shots'
New-Item -ItemType Directory -Force $Logs, $shotDir | Out-Null
$session = (Get-Process -Id $PID).SessionId

Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
namespace Smoke {
  public static class Win {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
    delegate bool EnumProc(IntPtr hWnd, IntPtr lParam);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc f, IntPtr lParam);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr hWnd, StringBuilder s, int n);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint pid);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    // The visible top-level windows titled `title`, each with its process id.
    public static KeyValuePair<IntPtr, uint>[] Titled(string title) {
      var found = new List<KeyValuePair<IntPtr, uint>>();
      EnumWindows((h, _) => {
        var s = new StringBuilder(256);
        if (IsWindowVisible(h) && GetWindowText(h, s, s.Capacity) > 0 && s.ToString() == title) {
          uint pid;
          GetWindowThreadProcessId(h, out pid);
          found.Add(new KeyValuePair<IntPtr, uint>(h, pid));
        }
        return true;
      }, IntPtr.Zero);
      return found.ToArray();
    }
  }
}
'@
[void][Smoke.Win]::SetProcessDPIAware()

# FastRSC's processes from the installed folder.
function Launchers {
  @(Get-CimInstance Win32_Process -Filter "Name = 'FastRSC.exe'" | Where-Object { $_.ExecutablePath -eq $app })
}

# A part of the screen saved as a PNG.
function Save-Shot([string] $file, [int] $left, [int] $top, [int] $width, [int] $height) {
  $bmp = New-Object System.Drawing.Bitmap $width, $height
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  try {
    $g.CopyFromScreen($left, $top, 0, 0, $bmp.Size)
    $bmp.Save($file, [System.Drawing.Imaging.ImageFormat]::Png)
  } finally { $g.Dispose(); $bmp.Dispose() }
}

# The installer's window while it runs, a few times: the window with a margin, and the whole screen once. Its window is
# Setup's, in the process the installer unpacks into the temp folder (a .tmp program), titled FastRSC.
function Watch-Shots([System.Diagnostics.Process] $p, [string] $what) {
  $n = 0
  while (-not $p.HasExited -and $n -lt 12) {
    # Delphi's application window is visible too, at no size.
    $r = New-Object Smoke.Win+RECT
    $w = [Smoke.Win]::Titled('FastRSC') | Where-Object {
      (Get-Process -Id $_.Value -ErrorAction Ignore).Path -like '*.tmp' -and
        [Smoke.Win]::GetWindowRect($_.Key, [ref] $r) -and $r.Right - $r.Left -gt 50
    } | Select-Object -First 1
    if ($w) {
      [void][Smoke.Win]::GetWindowRect($w.Key, [ref] $r)
      $n++
      $m = 24
      Save-Shot (Join-Path $shotDir "$what-$n.png") ($r.Left - $m) ($r.Top - $m) ($r.Right - $r.Left + 2 * $m) ($r.Bottom - $r.Top + 2 * $m)
      if ($n -eq 1) {
        $screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
        Save-Shot (Join-Path $shotDir "$what-screen.png") $screen.Left $screen.Top $screen.Width $screen.Height
        Write-Host "${what}: the installer's window is $($r.Right - $r.Left)x$($r.Bottom - $r.Top) at $($r.Left),$($r.Top)"
      }
    }
    Start-Sleep -Milliseconds 250
  }
  if ($n -eq 0) { Write-Host "::warning::${what}: no installer window was seen to screenshot" }
}

# An installer or uninstaller run one way: `click` as a double click (nothing but its log), `silent` (/SILENT, the
# update's), `verysilent` (/VERYSILENT, a launcher started unseen's update, and the uninstall here).
function Run([string] $exe, [string] $what, [string] $how, [switch] $Shots) {
  $log = Join-Path $Logs "$what.log"
  $options = switch ($how) {
    'click' { @() }
    'silent' { @('/SILENT', '/SUPPRESSMSGBOXES', '/NORESTART') }
    'verysilent' { @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART') }
  }
  $p = Start-Process -FilePath $exe -ArgumentList ($options + @("`"/LOG=$log`"")) -PassThru
  $null = $p.Handle
  if ($Shots) { Watch-Shots $p $what }
  if (-not $p.WaitForExit(300000)) { $p.Kill(); throw "${what}: the installer did not finish within 5 minutes" }
  if ($p.ExitCode -ne 0) { throw "${what}: the installer exited with $($p.ExitCode)" }
}

function Assert-Started([string] $what, [int[]] $before = @()) {
  $deadline = (Get-Date).AddSeconds(90)
  while (-not (Launchers | Where-Object { $before -notcontains $_.ProcessId })) {
    if ((Get-Date) -gt $deadline) { throw "${what}: FastRSC did not start from $app within 90 s" }
    Start-Sleep -Seconds 1
  }
  # Process.MainWindowHandle finds a visible top-level window on the caller's desktop only.
  $deadline = (Get-Date).AddSeconds(60)
  while (-not (Launchers | ForEach-Object { Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue } |
      Where-Object { $_.MainWindowHandle -ne 0 })) {
    if ((Get-Date) -gt $deadline) {
      $sessions = (Launchers | ForEach-Object { $_.SessionId }) -join ', '
      throw "${what}: FastRSC runs (session $sessions; this one $session) but shows no window on this desktop"
    }
    Start-Sleep -Seconds 1
  }
  Start-Sleep -Seconds 10
  $i = Launchers
  if ($i.Count -ne 1) { throw "${what}: $($i.Count) FastRSC instances run 10 s after the start, not 1" }
  $owner = $i[0] | Invoke-CimMethod -MethodName GetOwner
  if ($owner.User -ne $env:USERNAME) { throw "${what}: FastRSC runs as $($owner.User), not $env:USERNAME" }
  Write-Host "${what}: FastRSC runs from $app as $($owner.User), its window on this desktop"
}

function Assert-Ended([string] $what, [int[]] $before) {
  $left = @(Get-CimInstance Win32_Process -Filter "Name = 'FastRSC.exe'" | Where-Object { $before -contains $_.ProcessId })
  if ($left) { throw "${what}: the FastRSC that ran before it still runs ($($left.ProcessId -join ', '))" }
}

function Assert-ThisBuild([string] $what) {
  if ((Get-FileHash $app).Hash -ne (Get-FileHash (Join-Path $build 'FastRSC.exe')).Hash) {
    throw "${what}: the installed FastRSC.exe is not this build's"
  }
  $notices = Join-Path $PSScriptRoot '..\..\launcher-gui-rs\THIRD-PARTY.txt'
  if ((Get-FileHash (Join-Path $dir 'THIRD-PARTY.txt')).Hash -ne (Get-FileHash $notices).Hash) {
    throw "${what}: the installed THIRD-PARTY.txt is not the tree's launcher-gui-rs/THIRD-PARTY.txt"
  }
  $files = (@(Get-ChildItem -LiteralPath $dir -Force | ForEach-Object { $_.Name }) | Sort-Object) -join ', '
  if ($files -ne 'FastRSC.exe, THIRD-PARTY.txt, unins000.dat, unins000.exe') {
    throw "${what}: $dir holds $files, not FastRSC.exe, its notices and its uninstaller"
  }
}

# The entries in Installed apps named FastRSC.
function Entries {
  @(Get-ChildItem $uninstallKeys -ErrorAction Ignore | ForEach-Object { Get-ItemProperty $_.PSPath } |
    Where-Object { $_.DisplayName -eq 'FastRSC' })
}

# The shortcuts in the user's Start menu and on the desktop, with their targets.
function Shortcuts {
  $shell = New-Object -ComObject WScript.Shell
  @(Get-ChildItem -Path $programs, $desktop -Filter '*.lnk' -Recurse -ErrorAction Ignore | ForEach-Object {
    [pscustomobject]@{ Path = $_.FullName; Target = $shell.CreateShortcut($_.FullName).TargetPath }
  })
}

# One Start menu entry and one desktop shortcut, FastRSC.lnk, both to the installed FastRSC.exe, and no other FastRSC.lnk;
# one entry in Installed apps, FastRSC at `wantVersion`, its icon the installed program's, naming the installed folder.
function Assert-Installed([string] $what, [string] $wantVersion = $Version) {
  $ours = @(Shortcuts | Where-Object { (Split-Path $_.Path -Leaf) -eq 'FastRSC.lnk' })
  $want = @((Join-Path $programs 'FastRSC\FastRSC.lnk'), (Join-Path $desktop 'FastRSC.lnk'))
  $listed = ($ours | ForEach-Object { "$($_.Path) -> $($_.Target)" }) -join '; '
  if ($ours.Count -ne 2 -or @($ours | Where-Object { $want -contains $_.Path -and $_.Target -eq $app }).Count -ne 2) {
    throw "${what}: the shortcuts are not one Start menu entry and one desktop shortcut to ${app}: $listed"
  }
  $entries = Entries
  $e = Get-ItemProperty $entryKey -ErrorAction Ignore
  if ($entries.Count -ne 1 -or -not $e) {
    throw "${what}: Installed apps lists $($entries.Count) FastRSC entries$(if (-not $e) { ", none under $entryKey" })"
  }
  $got = "version $($e.DisplayVersion), icon $($e.DisplayIcon), folder $($e.InstallLocation)"
  if ($e.DisplayVersion -ne $wantVersion -or $e.DisplayIcon -ne $app -or $e.InstallLocation.TrimEnd('\') -ne $dir) {
    throw "${what}: the entry in Installed apps has $got, not version $wantVersion, icon $app, folder $dir"
  }
  Write-Host "${what}: shortcuts $listed; Installed apps: FastRSC, $got"
}

# The data folder's files the test put there at its start, unchanged.
function Assert-DataKept([string] $what) {
  foreach ($f in $kept) {
    if (-not (Test-Path -LiteralPath $f -PathType Leaf) -or (Get-Content -Raw -LiteralPath $f) -ne "kept`n") {
      throw "${what}: $f, in the launcher's data folder, is gone or changed"
    }
  }
}

# Start at login turned on as the window turns it on, and off in Task Manager.
function Set-StartAtLogin {
  Set-ItemProperty -Path $runKey -Name FastRSC -Value $startAtLogin
  if (-not (Test-Path $approvedKey)) { New-Item -Path $approvedKey -Force | Out-Null }
  Set-ItemProperty -Path $approvedKey -Name FastRSC -Type Binary -Value ([byte[]](3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0))
}

function StartAtLogin([string] $key = $runKey) {
  (Get-ItemProperty -Path $key -Name FastRSC -ErrorAction Ignore).FastRSC
}

function Assert-StartAtLoginKept([string] $what) {
  $v = StartAtLogin
  if ($v -ne $startAtLogin) { throw "${what}: the Run key's FastRSC is '$v', not '$startAtLogin'" }
  Write-Host "${what}: Start at login kept ($v)"
}

# The uninstall as Installed apps starts it (its entry's command), silent, FastRSC running. The uninstaller returns
# while its copy in the temp folder still removes the folder.
function Uninstall([string] $what) {
  $before = @((Launchers).ProcessId)
  if (-not $before) { throw "${what}: FastRSC does not run before the uninstall" }
  $command = (Get-ItemProperty $entryKey).UninstallString
  if ($command -notmatch '^"([^"]+)"$') { throw "${what}: the entry's command is '$command', not a quoted program" }
  Run $Matches[1] $what 'verysilent'
  $deadline = (Get-Date).AddSeconds(60)
  while (Test-Path $dir) {
    if ((Get-Date) -gt $deadline) { throw "${what}: $dir is still there 60 s after the uninstall" }
    Start-Sleep -Seconds 1
  }
  Assert-Ended $what $before
  Start-Sleep -Seconds 10
  if (Get-Process -Name FastRSC -ErrorAction SilentlyContinue) { throw "${what}: FastRSC started" }
  $left = @(Shortcuts | Where-Object { (Split-Path $_.Path -Leaf) -eq 'FastRSC.lnk' -or $_.Target -eq $app })
  if ($left) { throw "${what}: shortcuts are left: $(($left | ForEach-Object { $_.Path }) -join ', ')" }
  if (Test-Path (Join-Path $programs 'FastRSC')) { throw "${what}: the Start menu folder FastRSC is left" }
  if (Entries) { throw "${what}: Installed apps still lists FastRSC" }
  if ($null -ne (StartAtLogin) -or $null -ne (StartAtLogin $approvedKey)) { throw "${what}: Start at login is left in the registry" }
  Assert-DataKept $what
  Write-Host "${what}: FastRSC ended, the folder, the shortcuts, the entry and Start at login gone"
}

function Test-Installer {
  if ($dir -eq $data) { throw "the install folder $dir is the launcher's data folder" }
  foreach ($f in $kept) {
    New-Item -ItemType Directory -Force (Split-Path $f) | Out-Null
    Set-Content -NoNewline -LiteralPath $f -Value "kept`n"
  }

  Run $Installer 'install' 'click' -Shots
  Assert-ThisBuild 'install'
  Assert-Started 'install'
  Assert-Installed 'install'
  Assert-DataKept 'install'

  Set-StartAtLogin
  $before = @((Launchers).ProcessId)
  # The update's way, in dark mode, which the installer follows (its style is `dynamic`).
  $light = (Get-ItemProperty $themeKey -Name AppsUseLightTheme -ErrorAction Ignore).AppsUseLightTheme
  if (-not (Test-Path $themeKey)) { New-Item -Path $themeKey -Force | Out-Null }
  Set-ItemProperty -Path $themeKey -Name AppsUseLightTheme -Type DWord -Value 0
  try {
    Run $Installer 'reinstall' 'silent' -Shots
  } finally {
    if ($null -eq $light) { Remove-ItemProperty -Path $themeKey -Name AppsUseLightTheme -ErrorAction Ignore }
    else { Set-ItemProperty -Path $themeKey -Name AppsUseLightTheme -Type DWord -Value $light }
  }
  Assert-Ended 'reinstall' $before
  Assert-ThisBuild 'reinstall'
  Assert-Started 'reinstall' $before
  Assert-Installed 'reinstall'
  Assert-DataKept 'reinstall'
  Assert-StartAtLoginKept 'reinstall'

  Uninstall 'uninstall'

  $latest = gh api "repos/$env:REPO/releases/latest" --jq .tag_name
  if ($LASTEXITCODE -ne 0) { throw 'the latest release cannot be read' }
  $previousVersion = $latest.TrimStart('v')
  if ([version]$previousVersion -ge [version]$Version) {
    Write-Host "::notice::the latest release, $latest, is not older than ${Version}: no upgrade tested"
    return
  }
  $previous = Join-Path ([IO.Path]::GetTempPath()) 'fastrsc-previous-installer'
  gh release download $latest -R $env:REPO -p fastrsc-launcher-windows-x64.exe -D $previous --clobber
  if ($LASTEXITCODE -ne 0) { throw "$latest's installer cannot be downloaded" }
  $previousInstaller = Join-Path $previous 'fastrsc-launcher-windows-x64.exe'
  if (-not [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($previousInstaller)).Contains('Inno Setup')) {
    Write-Host "::notice::the latest release's installer, $latest's, is not Inno Setup's: no upgrade from it tested"
    return
  }
  Run $previousInstaller "previous-$latest" 'verysilent'
  Assert-Installed "previous-$latest" $previousVersion
  Assert-Started "previous-$latest"

  Set-StartAtLogin
  $before = @((Launchers).ProcessId)
  Run $Installer 'upgrade' 'verysilent'
  Assert-Ended 'upgrade' $before
  Assert-ThisBuild 'upgrade'
  Assert-Started 'upgrade' $before
  Assert-Installed 'upgrade'
  Assert-DataKept 'upgrade'
  Assert-StartAtLoginKept 'upgrade'

  Uninstall 'uninstall-after-upgrade'
  Write-Host "FastRSC $Version's installer: install, reinstall, uninstall and the upgrade from $latest pass"
}

try {
  Test-Installer
} catch {
  Get-ChildItem $Logs -Filter '*.log' | ForEach-Object {
    Write-Host "--- $($_.Name)"
    Get-Content -Tail 40 $_.FullName | ForEach-Object { Write-Host $_ }
  }
  throw
}
