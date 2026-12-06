# installer-smoke.ps1 -Installer <exe> -Jar <launcher jar> -Version <x.y.z> -Logs <dir>: the Windows installer
# (windows-installer) as a player runs it, with no arguments, on this desktop, which must be this user's interactive
# one. A first install; a reinstall over the running FastRSC; an uninstall; then, when the latest published release is
# older, an upgrade from its installer while it runs, and an uninstall. Each install exits 0 (no reboot asked for), ends
# the FastRSC that ran before it, has this build's jar in place and leaves exactly one FastRSC running from the
# installed folder, as this user, its window on this desktop. Each install puts the installed folder on the user's PATH
# once, where a new console finds fastrsc-cli, the console command: typed by its name and by its full path, its output
# and exit status reach the console. An uninstall starts nothing, removes the folder and takes it off the PATH.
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
$cli = Join-Path $dir 'fastrsc-cli.exe'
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

# The user's PATH entries naming the installed folder, as the registry holds them for a new console.
function PathEntries {
  @(([Environment]::GetEnvironmentVariable('Path', 'User') -split ';') | Where-Object { $_ -and $_.TrimEnd('\') -eq $dir })
}

# fastrsc-cli run as a new console runs it, with PATH as a new console gets it (the system's, then the user's): by its
# name, through cmd as typed there, and by its full path. Sets a port in a --home of its own, prints it, and exits 2 on a
# wrong command.
function Assert-Cli([string] $what) {
  $n = (PathEntries).Count
  if ($n -ne 1) { throw "${what}: the user's PATH names $dir $n times, not once" }
  $cliHome = Join-Path ([IO.Path]::GetTempPath()) "fastrsc-cli-$what"
  Remove-Item -Recurse -Force $cliHome -ErrorAction Ignore
  $saved = $env:Path
  try {
    $env:Path = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [Environment]::GetEnvironmentVariable('Path', 'User')
    $found = (Get-Command fastrsc-cli -CommandType Application -ErrorAction Ignore | Select-Object -First 1).Source
    if (-not $found -or [IO.Path]::GetFullPath($found) -ne $cli) { throw "${what}: fastrsc-cli on the PATH is '$found', not $cli" }
    $out = & cmd.exe /d /c "fastrsc-cli ports smoke 43594 --home `"$cliHome`""
    if ($LASTEXITCODE -ne 0) { throw "${what}: fastrsc-cli ports smoke 43594 exited $LASTEXITCODE" }
    if (($out -join ' | ') -ne 'smoke 43594 (from the next start)') { throw "${what}: fastrsc-cli ports smoke 43594 printed '$out'" }
    $out = @(& $cli ports --home $cliHome)
    if ($LASTEXITCODE -ne 0) { throw "${what}: $cli ports exited $LASTEXITCODE" }
    if ($out -notcontains 'smoke 43594') { throw "${what}: $cli ports printed no 'smoke 43594': '$($out -join ' | ')'" }
    & cmd.exe /d /c "fastrsc-cli ports smoke --home `"$cliHome`" 2>nul"
    if ($LASTEXITCODE -ne 2) { throw "${what}: fastrsc-cli ports smoke exited $LASTEXITCODE, not 2" }
    # The runner's shell ends the script with the last program's exit status.
    $global:LASTEXITCODE = 0
  } finally {
    $env:Path = $saved
    Remove-Item -Recurse -Force $cliHome -ErrorAction Ignore
  }
  Write-Host "${what}: fastrsc-cli runs from the PATH and from $cli; ports: $($out -join ', ')"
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
  if (PathEntries) { throw "${what}: the user's PATH still names $dir" }
}

function Test-Installer {
  Run $Installer 'install'
  Assert-ThisBuild 'install'
  Assert-Started 'install'
  Assert-Cli 'install'

  $before = @((Launchers).ProcessId)
  Run $Installer 'reinstall'
  Assert-Ended 'reinstall' $before
  Assert-Started 'reinstall' $before
  Assert-Cli 'reinstall'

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
  Assert-Cli 'upgrade'

  Uninstall 'uninstall-after-upgrade'
  Write-Host "FastRSC $Version's installer: install, reinstall, uninstall and the upgrade from $latest pass"
}

try {
  Test-Installer
} catch {
  # The install's own actions, as Windows Installer logged them.
  Get-ChildItem $Logs -Filter '*.log' | ForEach-Object {
    Write-Host "--- $($_.Name)"
    Select-String -Path $_.FullName -Pattern 'StopRunningApp|LaunchApp|WriteEnvironmentStrings|RemoveEnvironmentStrings|WixQuietExec|WixShellExec|RemoveExistingProducts|Return value 3|in use|Product: FastRSC' |
      ForEach-Object { $_.Line }
  }
  throw
}
