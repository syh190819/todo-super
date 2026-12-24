param(
  [Parameter(Mandatory = $true)][string]$ExePath,
  [string]$DesktopDir = [Environment]::GetFolderPath('Desktop'),
  [string]$ProgramsDir = [Environment]::GetFolderPath('Programs'),
  [switch]$Quiet
)
# Create or retarget only TodoSuper's own Desktop / Start Menu shortcuts.
# This script never starts, stops or restarts any process.
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'shortcut-aumid.ps1')
$AppUserModelId = 'TodoSuper.Desktop'
$exe = [IO.Path]::GetFullPath($ExePath)
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) { throw "Executable not found: $exe" }
$workDir = Split-Path -Parent $exe
if (-not (Test-Path -LiteralPath (Join-Path $workDir 'WebView2Loader.dll'))) { throw "WebView2Loader.dll is missing next to $exe" }
$ws = New-Object -ComObject WScript.Shell
$links = @()
foreach ($dir in @($DesktopDir, $ProgramsDir)) {
  if ([string]::IsNullOrWhiteSpace($dir)) { continue }
  if (-not (Test-Path -LiteralPath $dir)) { New-Item -ItemType Directory -Force -Path $dir | Out-Null }
  $lnk = Join-Path $dir 'TodoSuper.lnk'
  $sc = $ws.CreateShortcut($lnk)
  $sc.TargetPath = $exe
  $sc.WorkingDirectory = $workDir
  $sc.IconLocation = "$exe,0"
  $sc.Description = 'TodoSuper desktop to-do app'
  $sc.Arguments = ''
  $sc.WindowStyle = 1
  $sc.Save()
  Set-ShortcutAppUserModelId -Lnk $lnk -AppUserModelId $AppUserModelId
  $rb = $ws.CreateShortcut($lnk)
  if (-not [string]::Equals($rb.TargetPath, $exe, [StringComparison]::OrdinalIgnoreCase)) { throw "Shortcut target read-back mismatch: $lnk" }
  if (-not [string]::Equals($rb.WorkingDirectory.TrimEnd('\'), $workDir.TrimEnd('\'), [StringComparison]::OrdinalIgnoreCase)) { throw "Shortcut working-directory read-back mismatch: $lnk" }
  if (-not $rb.IconLocation.StartsWith("$exe,", [StringComparison]::OrdinalIgnoreCase)) { throw "Shortcut icon read-back mismatch: $lnk" }
  $rbAumid = Get-ShortcutAppUserModelId -Lnk $lnk
  if (-not [string]::Equals($rbAumid, $AppUserModelId, [StringComparison]::Ordinal)) { throw "Shortcut AppUserModelID read-back mismatch: $lnk (got '$rbAumid')" }
  $links += $lnk
  if (-not $Quiet) { Write-Host "Shortcut ready: $lnk -> $exe (AppUserModelID=$rbAumid)" }
}
if (-not $Quiet) { Write-Host ("Target: {0}; working dir: {1}; icon: {2},0; AppUserModelID: {3}" -f $exe, $workDir, $exe, $AppUserModelId) }
