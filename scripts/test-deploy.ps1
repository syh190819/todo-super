# Isolated regression for packaging\deploy-runtime.ps1 and install.ps1.
# Uses .tmp fixtures and a unique data dir; destination is always under
# .tmp\deploy-tests, never the real %LOCALAPPDATA%\Programs\TodoSuper install.
param([string]$DistDir = "", [switch]$SkipLiveProcess, [switch]$KeepWork)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
if (-not $DistDir) { $DistDir = Join-Path $root 'dist' }
$toml = Get-Content -Raw -Encoding UTF8 (Join-Path $root 'apps\desktop\Cargo.toml')
$curVer = [regex]::Match($toml, '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value
$candidates = @(Get-ChildItem -LiteralPath $DistDir -Directory -ErrorAction SilentlyContinue |
  Where-Object {
    ($_.Name -eq "TodoSuper-$curVer-win-x64" -or $_.Name -like "TodoSuper-$curVer-win-x64-build-*") -and
    (Test-Path -LiteralPath (Join-Path $_.FullName 'todo-super.exe'))
  } | Sort-Object @{ Expression = { Test-Path -LiteralPath (Join-Path $_.FullName 'TodoSuperData') } }, @{ Expression = 'LastWriteTime'; Descending = $true })
$payload = if ($candidates.Count -gt 0) { $candidates[0].FullName } else { Join-Path $DistDir "TodoSuper-$curVer-win-x64" }
if (-not (Test-Path (Join-Path $payload 'todo-super.exe'))) { throw "Missing desktop payload: $payload. Run scripts/package.ps1 first." }
$deploy = Join-Path $root 'packaging\deploy-runtime.ps1'
$work = Join-Path $root '.tmp\deploy-tests'
if (Test-Path -LiteralPath $work) { Remove-Item -Recurse -Force -LiteralPath $work }
New-Item -ItemType Directory -Force -Path $work | Out-Null
$passed = 0
$liveProc = $null
$oldData = $env:TODO_SUPER_DATA_DIR
$oldInstance = $env:TODO_SUPER_INSTANCE_ID
function Assert([bool]$cond, [string]$msg) {
  if (-not $cond) { throw "ASSERT FAILED: $msg" }
  $script:passed++
  Write-Host "[PASS] $msg"
}
function Get-StreamNames([string]$Path) {
  return @(Get-Item -LiteralPath $Path -Stream * -ErrorAction Stop | ForEach-Object { $_.Stream })
}
function Has-Zone([string]$Path) { return ((Get-StreamNames $Path) -contains 'Zone.Identifier') }
function Add-Zone([string]$Path) {
  Set-Content -LiteralPath $Path -Stream 'Zone.Identifier' -Value "[ZoneTransfer]`r`nZoneId=3" -Encoding ASCII
}
function Run-Deploy([string]$fixture, [string]$dest, [string[]]$extra = @()) {
  $raw = & powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File $deploy -PayloadDir $fixture -InstallDir $dest @extra 2>$null
  $code = $LASTEXITCODE
  $last = @($raw | Where-Object { $_ -and $_.ToString().Trim() }) | Select-Object -Last 1
  return @{ code = $code; output = [string]$last; raw = (@($raw) -join "`n") }
}
try {
  $fixture = Join-Path $work 'payload'
  Copy-Item -LiteralPath $payload -Destination $fixture -Recurse
  $dest = Join-Path $work 'install dir'
  New-Item -ItemType Directory -Force -Path $dest | Out-Null

  # Mark release files in the payload like a browser-extracted archive. Also
  # leave forbidden runtime artefacts in the source and legacy files in dest.
  foreach ($name in @('todo-super.exe', 'WebView2Loader.dll', 'todosuper-mcp.exe', 'update.ps1', 'docs\MCP.md', 'skills\todosuper\SKILL.md')) {
    Add-Zone (Join-Path $fixture $name)
  }
  New-Item -ItemType Directory -Force -Path (Join-Path $fixture 'TodoSuperData') | Out-Null
  Set-Content -LiteralPath (Join-Path $fixture 'TodoSuperData\must-not-deploy.db') -Value 'fixture junk' -Encoding ASCII
  Set-Content -LiteralPath (Join-Path $fixture 'desktop.log') -Value 'fixture log' -Encoding ASCII

  Set-Content -LiteralPath (Join-Path $dest 'todo-super.exe') -Value 'old exe' -Encoding ASCII
  Set-Content -LiteralPath (Join-Path $dest 'version.txt') -Value '0.0.1' -Encoding ASCII
  Set-Content -LiteralPath (Join-Path $dest 'README.txt') -Value 'OLD README' -Encoding ASCII
  Set-Content -LiteralPath (Join-Path $dest 'legacy-only.txt') -Value 'keep root file' -Encoding ASCII
  Add-Zone (Join-Path $dest 'legacy-only.txt')
  New-Item -ItemType Directory -Force -Path (Join-Path $dest 'TodoSuperData'), (Join-Path $dest 'versions\old'), (Join-Path $dest 'docs') | Out-Null
  $userDb = Join-Path $dest 'TodoSuperData\user.db'
  Set-Content -LiteralPath $userDb -Value 'precious user data' -Encoding ASCII
  Add-Zone $userDb
  Set-Content -LiteralPath (Join-Path $dest 'versions\old\marker.txt') -Value 'old version preserved' -Encoding ASCII
  Set-Content -LiteralPath (Join-Path $dest 'docs\old-only.md') -Value 'old doc preserved' -Encoding ASCII
  $sourceHash = (Get-FileHash -LiteralPath (Join-Path $fixture 'todo-super.exe') -Algorithm SHA256).Hash

  $r = Run-Deploy $fixture $dest @('-NoRestart', '-Quiet')
  Assert ($r.code -eq 0) ("deployment exits 0: " + $r.raw)
  Assert ($r.output.Trim() -eq $dest) 'deployment prints the fixed destination path'
  $exe = Join-Path $dest 'todo-super.exe'
  Assert ((Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash -eq $sourceHash) 'deployed todo-super.exe matches payload bytes'
  Assert ((Get-Content -Raw -LiteralPath (Join-Path $dest 'version.txt')).Trim() -eq $curVer) 'version.txt is updated'
  Assert ((Get-Content -Raw -LiteralPath (Join-Path $dest 'README.txt')).Trim() -ne 'OLD README') 'README.txt is replaced'
  Assert ((Get-Content -Raw -LiteralPath (Join-Path $dest 'docs\old-only.md')).Trim() -eq 'old doc preserved') 'unrelated legacy docs are preserved'
  foreach ($name in @('todo-super.exe', 'WebView2Loader.dll', 'todosuper-mcp.exe', 'update.ps1', 'docs\MCP.md', 'skills\todosuper\SKILL.md')) {
    Assert (-not (Has-Zone (Join-Path $dest $name))) "deployed file has no Zone.Identifier: $name"
  }
  Assert (Has-Zone (Join-Path $fixture 'todo-super.exe')) 'payload source is not modified by deployment'
  Assert ((Get-Content -Raw -LiteralPath $userDb).Trim() -eq 'precious user data') 'legacy install-dir data content is untouched'
  Assert (Has-Zone $userDb) 'unrelated user data stream is not modified'
  Assert ((Get-Content -Raw -LiteralPath (Join-Path $dest 'versions\old\marker.txt')).Trim() -eq 'old version preserved') 'old runtime/version directory is preserved'
  Assert ((Get-Content -Raw -LiteralPath (Join-Path $dest 'legacy-only.txt')).Trim() -eq 'keep root file') 'unrelated root file is preserved'
  Assert (Has-Zone (Join-Path $dest 'legacy-only.txt')) 'unrelated root file stream is not modified'
  Assert (-not (Test-Path -LiteralPath (Join-Path $dest 'TodoSuperData\must-not-deploy.db'))) 'payload runtime data is never copied'
  Assert (-not (Test-Path -LiteralPath (Join-Path $dest 'desktop.log'))) 'payload log is never copied'

  $r = Run-Deploy $fixture $dest @('-NoRestart', '-Quiet')
  Assert ($r.code -eq 0 -and $r.output.Trim() -eq $dest) 'second deploy is idempotent in the fixed directory'
  Assert ((Get-Content -Raw -LiteralPath $userDb).Trim() -eq 'precious user data') 're-deploy still preserves user data'
  Assert ((Get-Content -Raw -LiteralPath (Join-Path $dest 'README.txt')).Trim() -ne 'OLD README') 're-deploy keeps the latest release files'

  # The interactive installer must use the same whitelist and clear MOTW too.
  $setup = Join-Path $work 'setup'
  Copy-Item -LiteralPath $fixture -Destination $setup -Recurse
  Copy-Item -Force -LiteralPath (Join-Path $root 'packaging\install.ps1') -Destination (Join-Path $setup 'install.ps1')
  Copy-Item -Force -LiteralPath (Join-Path $root 'packaging\uninstall.ps1') -Destination (Join-Path $setup 'uninstall.ps1')
  Copy-Item -Force -LiteralPath (Join-Path $root 'packaging\shortcut-aumid.ps1') -Destination (Join-Path $setup 'shortcut-aumid.ps1')
  Set-Content -LiteralPath (Join-Path $setup 'Install.cmd') -Value '@echo off' -Encoding ASCII
  $installDir = Join-Path $work 'installed by setup'
  New-Item -ItemType Directory -Force -Path (Join-Path $installDir 'TodoSuperData') | Out-Null
  Set-Content -LiteralPath (Join-Path $installDir 'TodoSuperData\keep.db') -Value 'keep installed data' -Encoding ASCII
  $rawInstall = & powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File (Join-Path $setup 'install.ps1') -InstallDir $installDir -NoShortcuts -NoUninstallRegistry -NoLaunch -NoPause -Quiet 2>&1
  $installCode = $LASTEXITCODE
  Assert ($installCode -eq 0) ("installer exits 0: " + (@($rawInstall) -join ' | '))
  Assert ((Get-FileHash -LiteralPath (Join-Path $installDir 'todo-super.exe') -Algorithm SHA256).Hash -eq $sourceHash) 'installer copies the release executable'
  Assert (Test-Path -LiteralPath (Join-Path $installDir 'uninstall.ps1')) 'installer retains its uninstall helper'
  Assert (-not (Has-Zone (Join-Path $installDir 'todo-super.exe'))) 'installer removes Zone.Identifier from todo-super.exe'
  Assert (-not (Has-Zone (Join-Path $installDir 'WebView2Loader.dll'))) 'installer removes Zone.Identifier from WebView2Loader.dll'
  Assert (-not (Test-Path -LiteralPath (Join-Path $installDir 'install.ps1'))) 'installer does not install install.ps1'
  Assert (-not (Test-Path -LiteralPath (Join-Path $installDir 'TodoSuperData\must-not-deploy.db'))) 'installer ignores fixture runtime data'
  Assert ((Get-Content -Raw -LiteralPath (Join-Path $installDir 'TodoSuperData\keep.db')).Trim() -eq 'keep installed data') 'installer preserves legacy user data'

  if (-not $SkipLiveProcess) {
    $liveData = Join-Path $work 'live-data'
    $env:TODO_SUPER_DATA_DIR = $liveData
    $env:TODO_SUPER_INSTANCE_ID = 'deploy-test-' + [guid]::NewGuid().ToString('N')
    try {
      # Use CreateProcess directly instead of Start-Process (ShellExecuteEx).
      # The latter may show an "Open File - Security Warning" dialog for an
      # unsigned copy under a Low-labeled test directory and block unattended
      # regression runs; normal installation via the Medium runtime shortcut
      # is the supported user path.
      $psi = New-Object System.Diagnostics.ProcessStartInfo
      $psi.FileName = $exe
      $psi.WorkingDirectory = $dest
      $psi.Arguments = '--hidden'
      $psi.UseShellExecute = $false
      $liveProc = [System.Diagnostics.Process]::Start($psi)
    } finally {
      if ($null -eq $oldData) { Remove-Item Env:\TODO_SUPER_DATA_DIR -ErrorAction SilentlyContinue } else { $env:TODO_SUPER_DATA_DIR = $oldData }
      if ($null -eq $oldInstance) { Remove-Item Env:\TODO_SUPER_INSTANCE_ID -ErrorAction SilentlyContinue } else { $env:TODO_SUPER_INSTANCE_ID = $oldInstance }
    }
    $ready = $false
    $until = (Get-Date).AddSeconds(15)
    do {
      Start-Sleep -Milliseconds 250
      if ($liveProc.HasExited) { throw 'Isolated TodoSuper exited before deployment test' }
      if (Test-Path -LiteralPath (Join-Path $liveData 'desktop.json')) { $ready = $true }
    } while (-not $ready -and (Get-Date) -lt $until)
    Assert $ready 'isolated deployed TodoSuper starts with its own temporary data dir'
    Add-Zone (Join-Path $fixture 'todo-super.exe')
    $r = Run-Deploy $fixture $dest @('-NoRestart', '-Quiet')
    Assert ($r.code -eq 0) ("deploy over a running app exits 0: " + $r.raw)
    Assert ((Get-Process -Id $liveProc.Id -ErrorAction SilentlyContinue) -eq $null) 'running TodoSuper is asked to exit gracefully before replacement'
    Assert (-not (Has-Zone $exe)) 'replacement executable remains free of Zone.Identifier'
    Assert ((Get-Content -Raw -LiteralPath (Join-Path $dest 'version.txt')).Trim() -eq $curVer) 'replacement completed after graceful exit'
  }
  if ($SkipLiveProcess) { Write-Host 'LIVE PROCESS TEST SKIPPED' }
  Write-Host "ALL DEPLOY TESTS PASSED ($passed assertions)"
} finally {
  if ($liveProc -and -not $liveProc.HasExited) { try { Stop-Process -Id $liveProc.Id -Force -ErrorAction SilentlyContinue } catch {} }
  if ($null -eq $oldData) { Remove-Item Env:\TODO_SUPER_DATA_DIR -ErrorAction SilentlyContinue } else { $env:TODO_SUPER_DATA_DIR = $oldData }
  if ($null -eq $oldInstance) { Remove-Item Env:\TODO_SUPER_INSTANCE_ID -ErrorAction SilentlyContinue } else { $env:TODO_SUPER_INSTANCE_ID = $oldInstance }
  Start-Sleep -Milliseconds 300
  if (-not $KeepWork -and (Test-Path -LiteralPath $work)) { Remove-Item -Recurse -Force -LiteralPath $work -ErrorAction SilentlyContinue }
}
