# Package the per-user Windows installer (no admin, no network required to install).
param([string]$OutputDir = "", [string]$PayloadDir = "")
$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
if (-not $OutputDir) { $OutputDir = Join-Path $root "dist" }
elseif (-not [IO.Path]::IsPathRooted($OutputDir)) { $OutputDir = Join-Path (Get-Location).Path $OutputDir }
$desktopToml = Get-Content -Raw -Encoding UTF8 (Join-Path $root "apps\desktop\Cargo.toml")
$m = [regex]::Match($desktopToml, '(?m)^version\s*=\s*"([^"]+)"')
$version = if ($m.Success) { $m.Groups[1].Value } else { "0.1.0" }
$payload = Join-Path $OutputDir "TodoSuper-$version-win-x64"
if ($PayloadDir) {
  $payload = if ([IO.Path]::IsPathRooted($PayloadDir)) { $PayloadDir } else { Join-Path (Get-Location).Path $PayloadDir }
}
if (-not (Test-Path (Join-Path $payload "todo-super.exe"))) { throw "Build the desktop package first: $payload is missing" }
$stage = Join-Path $OutputDir "_TodoSuper-installer-stage"
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force $stage | Out-Null
try {
  # Copy only distribution inputs. Never sweep runtime state (TodoSuperData,
  # databases, logs) that may sit next to an in-use or earlier payload.
  foreach ($item in @("todo-super.exe", "WebView2Loader.dll", "todosuper-mcp.exe", "update.ps1", "version.txt", "README.txt", "docs", "skills")) {
    $src = Join-Path $payload $item
    if (-not (Test-Path -LiteralPath $src)) { throw "Installer payload is missing $item in $payload" }
    Copy-Item -LiteralPath $src -Destination (Join-Path $stage $item) -Recurse -Force
  }
  Copy-Item -Force (Join-Path $root "packaging\install.ps1") $stage
  Copy-Item -Force (Join-Path $root "packaging\uninstall.ps1") $stage
  Copy-Item -Force (Join-Path $root "packaging\Install.cmd") $stage
  Copy-Item -Force (Join-Path $root "packaging\shortcut-aumid.ps1") $stage
  $zip = Join-Path $OutputDir "TodoSuper-$version-Setup.zip"
  if (Test-Path $zip) { Remove-Item -Force $zip }
  Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $zip -Force
  Write-Host "Installer package: $zip"
} finally {
  if (Test-Path $stage) { Remove-Item -Recurse -Force $stage -ErrorAction SilentlyContinue }
}
