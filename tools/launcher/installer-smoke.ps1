# installer-smoke.ps1 -Installer <exe> -App <app folder> -Version <x.y.z> -Logs <dir>: the Windows installer
# (windows-installer) as the launcher's update runs it (/passive: its progress, no question), on this desktop, which
# must be this user's interactive one. A first install; a reinstall over the running FastRSC; an uninstall; then, when the latest published release is
# older, an upgrade from its installer while it runs, and an uninstall. Each install exits 0 (no reboot asked for), ends
# the FastRSC that ran before it, has this build's FastRSC.exe (that of -App) alone in
# %LOCALAPPDATA%\fastrsc-launcher and leaves exactly
# one FastRSC running from there, as this user, its window on this desktop. Each install has one Start menu entry and
# one desktop shortcut, both to the installed FastRSC.exe, the uninstall entry names the folder, and the user's PATH
# does not name it. An uninstall starts nothing, removes the folder and the shortcuts, and turns Start at login off. The
# upgrade replaces the earlier version in the same folder, and takes the earlier one's PATH entry with it; the reinstall
# and the upgrade keep Start at login. No install or uninstall
# touches the launcher's data folder, %LOCALAPPDATA%\fastrsc, which holds files of the test's own from the start.
# The installer's and Windows Installer's logs go into -Logs, one per run; a failure prints their lines about the
# install's own actions. An installer of an earlier release made by jpackage takes Windows Installer's log option,
# /L*v; WiX's installer program takes /log.
# GH_TOKEN and REPO (owner/name) name the releases. release.yml runs it on each release's installer, checks.yml on a lab
# tree's (gh-check run --installer).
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
# Start at login (launcher-gui-rs/src/login.rs): the window's value in the user's Run key, and Task Manager's record of it.
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$approvedKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'
$startAtLogin = "`"$app`" --hidden"
$upgradeCode = '{' + (Select-String -Path (Join-Path $PSScriptRoot 'wix\main.wxs') -Pattern 'UpgradeCode="([0-9a-f-]+)"').Matches[0].Groups[1].Value.ToUpper() + '}'
New-Item -ItemType Directory -Force $Logs | Out-Null
$session = (Get-Process -Id $PID).SessionId

# FastRSC's processes from an installed folder, this build's by default. An earlier release's, made by jpackage, starts
# itself again as its child, which runs Java: an instance is a process whose parent is none of them.
function Launchers([string] $exe = $app) {
  @(Get-CimInstance Win32_Process -Filter "Name = 'FastRSC.exe'" | Where-Object { $_.ExecutablePath -eq $exe })
}
function Instances([string] $exe = $app) {
  $all = Launchers $exe
  $ids = @($all.ProcessId)
  @($all | Where-Object { $ids -notcontains $_.ParentProcessId })
}

# A WiX installer (its log option /log) runs as the launcher's update runs it: its progress shown, no question asked,
# where a double click shows its Install button; jpackage's asked none.
function Run([string] $exe, [string] $what, [string[]] $more = @(), [string] $logOption = '/log') {
  $log = Join-Path $Logs "$what.log"
  $quiet = if ($logOption -eq '/log') { @('/passive', '/norestart') } else { @() }
  $p = Start-Process -FilePath $exe -ArgumentList ($quiet + @($logOption, $log) + $more) -PassThru
  $null = $p.Handle
  if (-not $p.WaitForExit(300000)) { $p.Kill(); throw "${what}: the installer did not finish within 5 minutes" }
  if ($p.ExitCode -ne 0) { throw "${what}: the installer exited with $($p.ExitCode)" }
}

function Assert-Started([string] $what, [int[]] $before = @(), [string] $exe = $app) {
  $deadline = (Get-Date).AddSeconds(90)
  while (-not (Instances $exe | Where-Object { $before -notcontains $_.ProcessId })) {
    if ((Get-Date) -gt $deadline) { throw "${what}: FastRSC did not start from $exe within 90 s" }
    Start-Sleep -Seconds 1
  }
  # Process.MainWindowHandle finds a visible top-level window on the caller's desktop only.
  $deadline = (Get-Date).AddSeconds(60)
  while (-not (Launchers $exe | ForEach-Object { Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue } |
      Where-Object { $_.MainWindowHandle -ne 0 })) {
    if ((Get-Date) -gt $deadline) {
      $sessions = (Launchers $exe | ForEach-Object { $_.SessionId }) -join ', '
      throw "${what}: FastRSC runs (session $sessions; this one $session) but shows no window on this desktop"
    }
    Start-Sleep -Seconds 1
  }
  Start-Sleep -Seconds 10
  $i = Instances $exe
  if ($i.Count -ne 1) { throw "${what}: $($i.Count) FastRSC instances run 10 s after the start, not 1" }
  $owner = $i[0] | Invoke-CimMethod -MethodName GetOwner
  if ($owner.User -ne $env:USERNAME) { throw "${what}: FastRSC runs as $($owner.User), not $env:USERNAME" }
  Write-Host "${what}: FastRSC runs from $exe as $($owner.User), its window on this desktop"
}

function Assert-Ended([string] $what, [int[]] $before) {
  $left = @(Get-CimInstance Win32_Process -Filter "Name = 'FastRSC.exe'" | Where-Object { $before -contains $_.ProcessId })
  if ($left) { throw "${what}: the FastRSC that ran before it still runs ($($left.ProcessId -join ', '))" }
}

function Assert-ThisBuild([string] $what) {
  if ((Get-FileHash $app).Hash -ne (Get-FileHash (Join-Path $build 'FastRSC.exe')).Hash) {
    throw "${what}: the installed FastRSC.exe is not this build's"
  }
  $files = @(Get-ChildItem -LiteralPath $dir -File | ForEach-Object { $_.Name })
  if (($files -join ', ') -ne 'FastRSC.exe') { throw "${what}: $dir holds $($files -join ', '), not FastRSC.exe alone" }
}

# The user's PATH entries naming a folder, the installed one by default, as the registry holds them for a new console.
function PathEntries([string] $folder = $dir) {
  @(([Environment]::GetEnvironmentVariable('Path', 'User') -split ';') | Where-Object { $_ -and $_.TrimEnd('\') -eq $folder })
}

# The installed products of the installer's upgrade code, each with its folder as Windows Installer records it (the
# uninstall entry's install location).
function Installed {
  $msi = New-Object -ComObject WindowsInstaller.Installer
  @(foreach ($code in $msi.RelatedProducts($upgradeCode)) {
    [pscustomobject]@{ Code = $code; Folder = ([string]$msi.ProductInfo($code, 'InstallLocation')).TrimEnd('\') }
  })
}

# The shortcuts in the user's Start menu and on the desktop, with their targets.
function Shortcuts {
  $shell = New-Object -ComObject WScript.Shell
  @(Get-ChildItem -Path $programs, $desktop -Filter '*.lnk' -Recurse -ErrorAction Ignore | ForEach-Object {
    [pscustomobject]@{ Path = $_.FullName; Target = $shell.CreateShortcut($_.FullName).TargetPath }
  })
}

# One Start menu entry and one desktop shortcut, FastRSC.lnk, both to the installed FastRSC.exe, and no other FastRSC.lnk;
# the one installed product, its uninstall entry naming the installed folder.
function Assert-Installed([string] $what) {
  $ours = @(Shortcuts | Where-Object { (Split-Path $_.Path -Leaf) -eq 'FastRSC.lnk' })
  $want = @((Join-Path $programs 'FastRSC\FastRSC.lnk'), (Join-Path $desktop 'FastRSC.lnk'))
  $listed = ($ours | ForEach-Object { "$($_.Path) -> $($_.Target)" }) -join '; '
  if ($ours.Count -ne 2 -or @($ours | Where-Object { $want -contains $_.Path -and $_.Target -eq $app }).Count -ne 2) {
    throw "${what}: the shortcuts are not one Start menu entry and one desktop shortcut to ${app}: $listed"
  }
  $products = Installed
  if ($products.Count -ne 1 -or $products[0].Folder -ne $dir) {
    throw "${what}: the installed products are '$(($products | ForEach-Object { "$($_.Code) in $($_.Folder)" }) -join ', ')', not one in $dir"
  }
  if (PathEntries) { throw "${what}: the user's PATH names $dir" }
  Write-Host "${what}: shortcuts $listed; installed in $($products[0].Folder)"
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

function Stop-Launchers {
  Launchers | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
  $deadline = (Get-Date).AddSeconds(30)
  while (Launchers) {
    if ((Get-Date) -gt $deadline) { throw 'FastRSC did not stop' }
    Start-Sleep -Seconds 1
  }
}

function Uninstall([string] $what) {
  Stop-Launchers
  Run $Installer $what @('/uninstall')
  Start-Sleep -Seconds 20
  if (Get-Process -Name FastRSC -ErrorAction SilentlyContinue) { throw "${what}: FastRSC started" }
  if (Test-Path $dir) { throw "${what}: $dir is still there" }
  if (PathEntries) { throw "${what}: the user's PATH names $dir" }
  $left = @(Shortcuts | Where-Object { (Split-Path $_.Path -Leaf) -eq 'FastRSC.lnk' -or $_.Target -eq $app })
  if ($left) { throw "${what}: shortcuts are left: $(($left | ForEach-Object { $_.Path }) -join ', ')" }
  if (Installed) { throw "${what}: Windows Installer still lists FastRSC" }
  if ($null -ne (StartAtLogin) -or $null -ne (StartAtLogin $approvedKey)) { throw "${what}: Start at login is left in the registry" }
  Assert-DataKept $what
}

function Test-Installer {
  if ($dir -eq $data) { throw "the install folder $dir is the launcher's data folder" }
  foreach ($f in $kept) {
    New-Item -ItemType Directory -Force (Split-Path $f) | Out-Null
    Set-Content -NoNewline -LiteralPath $f -Value "kept`n"
  }

  Run $Installer 'install'
  Assert-ThisBuild 'install'
  Assert-Started 'install'
  Assert-Installed 'install'
  Assert-DataKept 'install'

  Set-StartAtLogin
  $before = @((Launchers).ProcessId)
  # The same version again: WiX's installer program repairs it only when asked, as its Repair button does.
  Run $Installer 'reinstall' @('/repair')
  Assert-Ended 'reinstall' $before
  Assert-Started 'reinstall' $before
  Assert-Installed 'reinstall'
  Assert-DataKept 'reinstall'
  Assert-StartAtLoginKept 'reinstall'

  Uninstall 'uninstall'

  $latest = gh api "repos/$env:REPO/releases/latest" --jq .tag_name
  if ($LASTEXITCODE -ne 0) { throw 'the latest release cannot be read' }
  if ([version]$latest.TrimStart('v') -ge [version]$Version) {
    Write-Host "::notice::the latest release, $latest, is not older than ${Version}: no upgrade tested"
    return
  }
  $previous = Join-Path ([IO.Path]::GetTempPath()) 'fastrsc-previous-installer'
  gh release download $latest -R $env:REPO -p fastrsc-launcher-windows-x64.exe -D $previous --clobber
  if ($LASTEXITCODE -ne 0) { throw "$latest's installer cannot be downloaded" }
  # WiX's installer program has a PE section of its own, .wixburn; jpackage's has none.
  $bytes = [IO.File]::ReadAllBytes((Join-Path $previous 'fastrsc-launcher-windows-x64.exe'))
  $previousOption = if ([Text.Encoding]::ASCII.GetString($bytes, 0, [Math]::Min($bytes.Length, 4096)).Contains('.wixburn')) { '/log' } else { '/L*v' }
  Run (Join-Path $previous 'fastrsc-launcher-windows-x64.exe') "previous-$latest" @() $previousOption
  $products = Installed
  if ($products.Count -ne 1) { throw "previous-${latest}: $($products.Count) installed products, not 1" }
  if ($products[0].Folder -ne $dir) { throw "previous-${latest}: installed in $($products[0].Folder), not $dir" }
  if (-not (Launchers)) { Start-Process $app }
  Assert-Started "previous-$latest"

  Set-StartAtLogin
  $before = @((Launchers).ProcessId)
  Run $Installer 'upgrade'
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
  # The install's own actions, as Windows Installer logged them.
  Get-ChildItem $Logs -Filter '*.log' | ForEach-Object {
    Write-Host "--- $($_.Name)"
    Select-String -Path $_.FullName -Pattern 'Error|error 0x|StopRunningApp|LaunchApp|RemoveStartAtLogin|WriteEnvironmentStrings|RemoveEnvironmentStrings|WixQuietExec|WixShellExec|WixRemoveFoldersEx|Recursing path|RemoveExistingProducts|Return value 3|in use|Product: FastRSC' |
      ForEach-Object { $_.Line }
  }
  throw
}
