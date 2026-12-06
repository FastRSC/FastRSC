# installer-smoke.ps1 -Installer <exe> -Jar <launcher jar> -Version <x.y.z> -Logs <dir>: the Windows installer
# (windows-installer) as a player runs it, with no arguments, on this desktop, which must be this user's interactive
# one. A first install; a reinstall over the running FastRSC; an uninstall; then, when the latest published release is
# older, an upgrade from its installer while it runs, and an uninstall. Each install exits 0 (no reboot asked for), ends
# the FastRSC that ran before it, has this build's jar in place and leaves exactly one FastRSC running from the
# installed folder, as this user, its window on this desktop. An uninstall starts nothing and removes the folder.
# Windows Installer's logs go into -Logs, one per run; a failure prints their lines about the install's own actions.
# GH_TOKEN and REPO (owner/name) name the releases. release.yml runs it on each release's installer, checks.yml on a lab
# tree's (gh-check run --installer).
param(
  [Parameter(Mandatory)] [string] $Installer,
  [Parameter(Mandatory)] [string] $Jar,
  [Parameter(Mandatory)] [string] $Version,
  [Parameter(Mandatory)] [string] $Logs
)
$ErrorActionPreference = 'Stop'
$Installer = (Resolve-Path $Installer).Path
$Jar = (Resolve-Path $Jar).Path
$dir = Join-Path $env:LOCALAPPDATA 'FastRSC'
$app = Join-Path $dir 'FastRSC.exe'
New-Item -ItemType Directory -Force $Logs | Out-Null
$session = (Get-Process -Id $PID).SessionId

# FastRSC's processes from the installed folder. jpackage's program starts itself again as its child, which runs Java:
# an instance is a process whose parent is none of them.
function Launchers {
  @(Get-CimInstance Win32_Process -Filter "Name = 'FastRSC.exe'" | Where-Object { $_.ExecutablePath -eq $app })
}
function Instances {
  $all = Launchers
  $ids = @($all.ProcessId)
  @($all | Where-Object { $ids -notcontains $_.ParentProcessId })
}

function Run([string] $exe, [string] $what, [string[]] $more = @()) {
  $log = Join-Path $Logs "$what.log"
  $p = Start-Process -FilePath $exe -ArgumentList (@('/L*v', $log) + $more) -PassThru
  $null = $p.Handle
  if (-not $p.WaitForExit(300000)) { $p.Kill(); throw "${what}: the installer did not finish within 5 minutes" }
  if ($p.ExitCode -ne 0) { throw "${what}: the installer exited with $($p.ExitCode)" }
}

function Assert-Started([string] $what, [int[]] $before = @()) {
  $deadline = (Get-Date).AddSeconds(90)
  while (-not (Instances | Where-Object { $before -notcontains $_.ProcessId })) {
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
  $i = Instances
  if ($i.Count -ne 1) { throw "${what}: $($i.Count) FastRSC instances run 10 s after the start, not 1" }
  $owner = $i[0] | Invoke-CimMethod -MethodName GetOwner
  if ($owner.User -ne $env:USERNAME) { throw "${what}: FastRSC runs as $($owner.User), not $env:USERNAME" }
  Write-Host "${what}: FastRSC runs from $app as $($owner.User), its window on this desktop"
}

function Assert-Ended([string] $what, [int[]] $before) {
  $left = @(Launchers | Where-Object { $before -contains $_.ProcessId })
  if ($left) { throw "${what}: the FastRSC that ran before it still runs ($($left.ProcessId -join ', '))" }
}

function Assert-ThisBuild([string] $what) {
  if ((Get-FileHash (Join-Path $dir 'app\fastrsc-launcher.jar')).Hash -ne (Get-FileHash $Jar).Hash) {
    throw "${what}: the installed launcher jar is not this build's"
  }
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
  Run $Installer $what @('uninstall')
  Start-Sleep -Seconds 20
  if (Get-Process -Name FastRSC -ErrorAction SilentlyContinue) { throw "${what}: FastRSC started" }
  if (Test-Path $app) { throw "${what}: $app is still there" }
}

function Test-Installer {
  Run $Installer 'install'
  Assert-ThisBuild 'install'
  Assert-Started 'install'

  $before = @((Launchers).ProcessId)
  Run $Installer 'reinstall'
  Assert-Ended 'reinstall' $before
  Assert-Started 'reinstall' $before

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
  Run (Join-Path $previous 'fastrsc-launcher-windows-x64.exe') "previous-$latest"
  if (-not (Launchers)) { Start-Process $app }
  Assert-Started "previous-$latest"

  $before = @((Launchers).ProcessId)
  Run $Installer 'upgrade'
  Assert-Ended 'upgrade' $before
  Assert-ThisBuild 'upgrade'
  Assert-Started 'upgrade' $before

  Uninstall 'uninstall-after-upgrade'
  Write-Host "FastRSC $Version's installer: install, reinstall, uninstall and the upgrade from $latest pass"
}

try {
  Test-Installer
} catch {
  # The install's own actions, as Windows Installer logged them.
  Get-ChildItem $Logs -Filter '*.log' | ForEach-Object {
    Write-Host "--- $($_.Name)"
    Select-String -Path $_.FullName -Pattern 'StopRunningApp|LaunchApp|WixQuietExec|WixShellExec|RemoveExistingProducts|Return value 3|in use|Product: FastRSC' |
      ForEach-Object { $_.Line }
  }
  throw
}
