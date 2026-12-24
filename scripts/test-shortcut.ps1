# Isolated regression for packaging\update-shortcut.ps1. Uses temp folders and stub binaries only.
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
. (Join-Path $root 'packaging\shortcut-aumid.ps1')
$testRoot = Join-Path $root '.tmp\shortcut-tests'
if (Test-Path -LiteralPath $testRoot) { Remove-Item -Recurse -Force -LiteralPath $testRoot }
$desktop = Join-Path $testRoot 'Desktop'
$programs = Join-Path $testRoot 'Programs'
$oldDir = Join-Path $testRoot 'old-app'
$newDir = Join-Path $testRoot 'new-app'
foreach ($d in @($desktop, $programs, $oldDir, $newDir)) { New-Item -ItemType Directory -Force -Path $d | Out-Null }
foreach ($d in @($oldDir, $newDir)) {
  Set-Content -Path (Join-Path $d 'todo-super.exe') -Value 'stub' -Encoding ASCII
  Set-Content -Path (Join-Path $d 'WebView2Loader.dll') -Value 'stub' -Encoding ASCII
}
$oldExe = Join-Path $oldDir 'todo-super.exe'
$newExe = Join-Path $newDir 'todo-super.exe'
$script = Join-Path $root 'packaging\update-shortcut.ps1'
$ws = New-Object -ComObject WScript.Shell
$oldLink = Join-Path $desktop 'TodoSuper.lnk'
$sc = $ws.CreateShortcut($oldLink); $sc.TargetPath = $oldExe; $sc.WorkingDirectory = $oldDir; $sc.IconLocation = "$oldExe,0"; $sc.Save()
$other = Join-Path $desktop 'OtherApp.lnk'
Set-Content -Path $other -Value 'do not touch' -Encoding ASCII
$before = (Get-FileHash -Algorithm SHA256 -LiteralPath $other).Hash
$pass = 0
function Check([bool]$ok, [string]$name) {
  if (-not $ok) { throw "FAILED: $name" }
  $script:pass++
  Write-Host "PASS $name"
}
function Invoke-Updater([string]$exe) {
  & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $script -ExePath $exe -DesktopDir $desktop -ProgramsDir $programs -Quiet
  return $LASTEXITCODE
}
$code = Invoke-Updater $newExe
Check ($code -eq 0) 'first run exits 0'
foreach ($dir in @($desktop, $programs)) {
  $rb = $ws.CreateShortcut((Join-Path $dir 'TodoSuper.lnk'))
  Check ([string]::Equals($rb.TargetPath, $newExe, [StringComparison]::OrdinalIgnoreCase)) "target points to new exe in $([IO.Path]::GetFileName($dir))"
  Check ([string]::Equals($rb.WorkingDirectory, $newDir, [StringComparison]::OrdinalIgnoreCase)) "working directory set in $([IO.Path]::GetFileName($dir))"
  Check ($rb.IconLocation.StartsWith("$newExe,", [StringComparison]::OrdinalIgnoreCase)) "icon comes from new exe in $([IO.Path]::GetFileName($dir))"
  Check ((Get-ShortcutAppUserModelId -Lnk (Join-Path $dir 'TodoSuper.lnk')) -eq 'TodoSuper.Desktop') "AppUserModelID set in $([IO.Path]::GetFileName($dir))"
}
Check ((Get-FileHash -Algorithm SHA256 -LiteralPath $other).Hash -eq $before) 'unrelated shortcut/file untouched'
$code = Invoke-Updater $oldExe
Check ($code -eq 0) 'update existing shortcut exits 0'
$rb = $ws.CreateShortcut((Join-Path $desktop 'TodoSuper.lnk'))
Check ([string]::Equals($rb.TargetPath, $oldExe, [StringComparison]::OrdinalIgnoreCase)) 'existing shortcut retargeted'
Check ((Get-ShortcutAppUserModelId -Lnk (Join-Path $desktop 'TodoSuper.lnk')) -eq 'TodoSuper.Desktop') 'AppUserModelID preserved after retarget'
$code = Invoke-Updater (Join-Path $testRoot 'missing\todo-super.exe')
Check ($code -ne 0) 'missing executable rejected'
$rb = $ws.CreateShortcut((Join-Path $desktop 'TodoSuper.lnk'))
Check ([string]::Equals($rb.TargetPath, $oldExe, [StringComparison]::OrdinalIgnoreCase)) 'failed update preserved previous target'
Remove-Item -Recurse -Force -LiteralPath $testRoot
Write-Host "Shortcut tests: $pass assertions passed; temp folder removed."
