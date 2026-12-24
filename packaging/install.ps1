param(
  [string]$InstallDir = (Join-Path $env:LOCALAPPDATA 'Programs\TodoSuper'),
  [switch]$StartWithWindows,
  [switch]$NoShortcuts,
  [switch]$NoUninstallRegistry,
  [switch]$NoLaunch,
  [switch]$NoPause,
  [switch]$Quiet
)
# TodoSuper per-user installer. No administrator privileges, no network access, no telemetry.
$ErrorActionPreference = 'Stop'
function Say([string]$m) { if (-not $Quiet) { Write-Host $m } }
try {
  $src = $PSScriptRoot
  foreach ($need in @('todo-super.exe','WebView2Loader.dll','todosuper-mcp.exe','version.txt','update.ps1','uninstall.ps1','shortcut-aumid.ps1')) {
    if (-not (Test-Path (Join-Path $src $need))) { throw "Installer payload is missing $need" }
  }
  . (Join-Path $src 'shortcut-aumid.ps1')
  $AppUserModelId = 'TodoSuper.Desktop'
  $version = (Get-Content (Join-Path $src 'version.txt') -Raw).Trim()
  $InstallDir = [IO.Path]::GetFullPath($InstallDir)
  if (-not $NoLaunch) {
    $installPrefix = $InstallDir.TrimEnd('\') + '\'
    Get-Process -Name todo-super -ErrorAction SilentlyContinue | Where-Object { $_.Path -and $_.Path.StartsWith($installPrefix, [StringComparison]::OrdinalIgnoreCase) } | ForEach-Object { try { $_.Kill() } catch {} }
    Start-Sleep -Milliseconds 500
  }
  New-Item -ItemType Directory -Force $InstallDir | Out-Null
  $releaseFiles = @('todo-super.exe','WebView2Loader.dll','todosuper-mcp.exe','update.ps1','version.txt','README.txt','uninstall.ps1','shortcut-aumid.ps1')
  $installed = New-Object System.Collections.Generic.List[string]
  foreach ($name in $releaseFiles) {
    $from = Join-Path $src $name
    if (-not (Test-Path -LiteralPath $from -PathType Leaf)) { continue }
    $to = Join-Path $InstallDir $name
    Copy-Item -LiteralPath $from -Destination $to -Force
    $installed.Add($to)
  }
  foreach ($dirName in @('skills','docs')) {
    $from = Join-Path $src $dirName
    if (-not (Test-Path -LiteralPath $from -PathType Container)) { continue }
    foreach ($file in @(Get-ChildItem -LiteralPath $from -Recurse -File -Force)) {
      $rel = $file.FullName.Substring($src.TrimEnd('\').Length).TrimStart('\')
      $to = Join-Path $InstallDir $rel
      New-Item -ItemType Directory -Force -Path (Split-Path -Parent $to) | Out-Null
      Copy-Item -LiteralPath $file.FullName -Destination $to -Force
      $installed.Add($to)
    }
  }
  # Installer files may come from a browser-downloaded Setup zip. Never leave
  # Mark of the Web on executables/libraries in the installed directory.
  foreach ($file in $installed) {
    Unblock-File -LiteralPath $file -ErrorAction Stop
    if (@(Get-Item -LiteralPath $file -Stream * | ForEach-Object { $_.Stream }) -contains 'Zone.Identifier') {
      throw "Zone.Identifier is still present after installation: $file"
    }
  }
  Say "Copied TodoSuper $version to $InstallDir"

  $exe = Join-Path $InstallDir 'todo-super.exe'
  if (-not $NoShortcuts) {
    $ws = New-Object -ComObject WScript.Shell
    $targets = @((Join-Path ([Environment]::GetFolderPath('Desktop')) 'TodoSuper.lnk'), (Join-Path ([Environment]::GetFolderPath('Programs')) 'TodoSuper.lnk'))
    foreach ($lnk in $targets) {
      $sc = $ws.CreateShortcut($lnk); $sc.TargetPath = $exe; $sc.WorkingDirectory = $InstallDir; $sc.IconLocation = "$exe,0"; $sc.Description = 'TodoSuper desktop to-do app'; $sc.Save()
      Set-ShortcutAppUserModelId -Lnk $lnk -AppUserModelId $AppUserModelId
      if (-not [string]::Equals((Get-ShortcutAppUserModelId -Lnk $lnk), $AppUserModelId, [StringComparison]::Ordinal)) { throw "Shortcut AppUserModelID read-back mismatch: $lnk" }
    }
    Say 'Created Desktop and Start Menu shortcuts'
  }
  if ($StartWithWindows) {
    $run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
    if (-not (Test-Path $run)) { New-Item -Path $run -Force | Out-Null }
    Set-ItemProperty -Path $run -Name TodoSuper -Value ('"' + $exe + '" --hidden')
    Say 'Enabled start with Windows (tray mode)'
  }
  if (-not $NoUninstallRegistry) {
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\TodoSuper'
    New-Item -Path $key -Force | Out-Null
    $size = [int](((Get-ChildItem -LiteralPath $InstallDir -Recurse -File | Measure-Object Length -Sum).Sum) / 1024)
    Set-ItemProperty -Path $key -Name DisplayName -Value 'TodoSuper'
    Set-ItemProperty -Path $key -Name DisplayVersion -Value $version
    Set-ItemProperty -Path $key -Name Publisher -Value 'Shiyh'
    Set-ItemProperty -Path $key -Name DisplayIcon -Value "$exe,0"
    Set-ItemProperty -Path $key -Name InstallLocation -Value $InstallDir
    Set-ItemProperty -Path $key -Name UninstallString -Value ('"powershell.exe" -NoProfile -ExecutionPolicy Bypass -File "' + (Join-Path $InstallDir 'uninstall.ps1') + '"')
    Set-ItemProperty -Path $key -Name QuietUninstallString -Value ('"powershell.exe" -NoProfile -ExecutionPolicy Bypass -File "' + (Join-Path $InstallDir 'uninstall.ps1') + '" -NoPause')
    Set-ItemProperty -Path $key -Name EstimatedSize -Value $size -Type DWord
    Set-ItemProperty -Path $key -Name NoModify -Value 1 -Type DWord
    Set-ItemProperty -Path $key -Name NoRepair -Value 1 -Type DWord
    Say 'Registered TodoSuper in Apps & Features (current user)'
  }
  if (-not $NoLaunch) { Start-Process -FilePath $exe -WorkingDirectory $InstallDir | Out-Null; Say 'TodoSuper started' }
  if (-not $Quiet -and -not $NoPause) { Read-Host 'Installed. Press Enter to close' | Out-Null }
} catch {
  if (-not $Quiet) { Write-Host "Install failed: $($_.Exception.Message)" -ForegroundColor Red }
  if (-not $NoPause) { Read-Host 'Press Enter to close' | Out-Null }
  exit 1
}
