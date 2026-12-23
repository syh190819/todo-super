# Package the uTools plugin sources plus the headless backend into a source
# archive that can be imported into the official "uTools developer tools".
#
# Usage (after `cargo build --release -p todosuper-server`):
#   powershell -ExecutionPolicy Bypass -File scripts\build-utools-plugin.ps1
param(
  [string]$OutputDir = ""
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
if (-not $OutputDir) { $OutputDir = Join-Path $root "dist" }
elseif (-not [IO.Path]::IsPathRooted($OutputDir)) { $OutputDir = Join-Path (Get-Location).Path $OutputDir }

$plugin = Join-Path $root "apps\utools-plugin"
$server = Join-Path $root "target\release\todosuper-server.exe"
$manifestPath = Join-Path $plugin "plugin.json"
if (-not (Test-Path $server)) {
  throw "Missing $server. Build it first: cargo build --release -p todosuper-server"
}
if (-not (Test-Path $manifestPath)) { throw "Missing $manifestPath" }

$manifest = Get-Content -Raw -Encoding UTF8 $manifestPath | ConvertFrom-Json
$version = "0.1.0"
$headlessToml = Get-Content -Raw -Encoding UTF8 (Join-Path $root "apps\headless\Cargo.toml")
$m = [regex]::Match($headlessToml, '(?m)^version\s*=\s*"([^"]+)"')
if ($m.Success) { $version = $m.Groups[1].Value }
$toolCount = @($manifest.tools.PSObject.Properties).Count
if ($toolCount -ne 11) { throw "Expected 11 declared AI tools, found $toolCount" }

# Keep the binary next to the plugin for local tests / developer-tool runs.
$localBin = Join-Path $plugin "bin"
New-Item -ItemType Directory -Force $localBin | Out-Null
Copy-Item -Force $server (Join-Path $localBin "todosuper-server.exe")

if (-not (Test-Path $OutputDir)) { New-Item -ItemType Directory -Force $OutputDir | Out-Null }
$name = "TodoSuper-utools-plugin-$version"
$stage = Join-Path $OutputDir $name
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force (Join-Path $stage "lib"), (Join-Path $stage "bin") | Out-Null

foreach ($f in @("plugin.json", "index.html", "preload.js", "logo.png", "sticky-win.html", "sticky-preload.js", "README.md")) {
  $src = Join-Path $plugin $f
  if (-not (Test-Path $src)) { throw "Missing plugin file: $src" }
  Copy-Item -Force $src (Join-Path $stage $f)
}
Copy-Item -Force (Join-Path $plugin "lib\runtime.js"), (Join-Path $plugin "lib\tools.js") (Join-Path $stage "lib")
Copy-Item -Force $server (Join-Path $stage "bin\todosuper-server.exe")

$zip = Join-Path $OutputDir "$name.zip"
if (Test-Path $zip) { Remove-Item -Force $zip }
Compress-Archive -Path $stage -DestinationPath $zip -Force

$hash = (Get-FileHash -Algorithm SHA256 $zip).Hash
Write-Host "uTools source package: $zip"
Write-Host ("Tools declared: {0}; size: {1:N1} MB; sha256: {2}" -f $toolCount, ((Get-Item $zip).Length / 1MB), $hash)
