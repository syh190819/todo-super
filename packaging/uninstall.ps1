param([string]$InstallDir = $PSScriptRoot, [switch]$PurgeData, [switch]$NoPause, [switch]$Quiet)
# Removes the per-user installation and its shortcuts. User to-do data is kept unless -PurgeData.
$ErrorActionPreference = 'SilentlyContinue'
function Say([string]$m) { if (-not $Quiet) { Write-Host $m } }
$InstallDir = [IO.Path]::GetFullPath($InstallDir).TrimEnd('\')
$installPrefix = $InstallDir + '\'
foreach ($p in @(Get-Process -Name todo-super,todosuper-server,todosuper-mcp -ErrorAction SilentlyContinue)) {
  if ($p.Path -and $p.Path.StartsWith($installPrefix, [StringComparison]::OrdinalIgnoreCase)) { try { $p.Kill() } catch {} }
}
Start-Sleep -Milliseconds 500
foreach ($name in @('TodoSuper.lnk')) {
  foreach ($dir in @([Environment]::GetFolderPath('Desktop'), [Environment]::GetFolderPath('Programs'))) {
    $f = Join-Path $dir $name; if (Test-Path $f) { Remove-Item -LiteralPath $f -Force }
  }
}
Remove-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name TodoSuper
Remove-Item -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\TodoSuper' -Recurse -Force
if ($PurgeData) { $data = Join-Path $env:APPDATA 'TodoSuper'; if (Test-Path $data) { Remove-Item -LiteralPath $data -Recurse -Force } }
if (Test-Path $InstallDir) { Remove-Item -LiteralPath $InstallDir -Recurse -Force }
Say 'TodoSuper uninstalled. User data was kept.' 
if (-not $NoPause -and -not $Quiet) { Read-Host 'Press Enter to close' | Out-Null }
