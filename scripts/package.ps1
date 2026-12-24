# Build and package the desktop app and the uTools plugin backend.
#
# Usage:
#   powershell -ExecutionPolicy Bypass -File scripts\package.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\package.ps1 -Cargo C:\path\to\cargo.exe
param(
  [string]$Cargo = "cargo",
  [string]$OutputDir = "",
  [switch]$NoShortcuts
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
if (-not $OutputDir) { $OutputDir = Join-Path $root "dist" }
elseif (-not [IO.Path]::IsPathRooted($OutputDir)) { $OutputDir = Join-Path (Get-Location).Path $OutputDir }

Push-Location $root
try {
  foreach ($pkg in @("todo-super", "todosuper-server", "todosuper-mcp")) {
    Write-Host "[build] cargo build --release -p $pkg"
    & $Cargo build --release -p $pkg --quiet
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed for $pkg (exit code $LASTEXITCODE)" }
  }

  $desktopToml = Get-Content -Raw -Encoding UTF8 (Join-Path $root "apps\desktop\Cargo.toml")
  $m = [regex]::Match($desktopToml, '(?m)^version\s*=\s*"([^"]+)"')
  $version = if ($m.Success) { $m.Groups[1].Value } else { "0.1.0" }
  $name = "TodoSuper-$version-win-x64"
  if (-not (Test-Path $OutputDir)) { New-Item -ItemType Directory -Force $OutputDir | Out-Null }
  # Never delete an existing payload directory: it may contain TodoSuperData and
  # a todo-super.exe still running from it. Publish into the plain name only when
  # it does not exist; otherwise use a fresh timestamped sibling. Runtime data
  # directories are never copied into packages.
  $plainDir = Join-Path $OutputDir $name
  $publishDir = $plainDir
  if (Test-Path -LiteralPath $plainDir) {
    $stamp = Get-Date -Format "yyyyMMdd-HHmmss"
    $base = "$name-build-$stamp"
    $publishDir = Join-Path $OutputDir $base
    $n = 2
    while (Test-Path -LiteralPath $publishDir) {
      $publishDir = Join-Path $OutputDir ("$base-$n")
      $n++
    }
  }

  $stageRoot = Join-Path $OutputDir ("_TodoSuper-stage-" + [Guid]::NewGuid().ToString("N"))
  $desktopDir = Join-Path $stageRoot $name
  try {
    New-Item -ItemType Directory -Force $desktopDir | Out-Null
    Copy-Item -Force (Join-Path $root "target\release\todo-super.exe") $desktopDir
    Copy-Item -Force (Join-Path $root "target\release\WebView2Loader.dll") $desktopDir
    Copy-Item -Force (Join-Path $root "target\release\todosuper-mcp.exe") $desktopDir
    Copy-Item -Force (Join-Path $root "packaging\update.ps1") (Join-Path $desktopDir "update.ps1")
    Set-Content -Path (Join-Path $desktopDir "version.txt") -Value $version -Encoding ASCII
    New-Item -ItemType Directory -Force (Join-Path $desktopDir "skills\todosuper"), (Join-Path $desktopDir "docs") | Out-Null
    Copy-Item -Force (Join-Path $root "skills\todosuper\SKILL.md") (Join-Path $desktopDir "skills\todosuper\SKILL.md")
    Copy-Item -Force (Join-Path $root "docs\MCP.md") (Join-Path $desktopDir "docs\MCP.md")
    Copy-Item -Force (Join-Path $root "packaging\desktop-readme.txt") (Join-Path $desktopDir "README.txt")

    $zip = Join-Path $OutputDir "$name.zip"
    if (Test-Path -LiteralPath $zip) { Remove-Item -Force -LiteralPath $zip }
    Compress-Archive -Path $desktopDir -DestinationPath $zip -Force
    Move-Item -LiteralPath $desktopDir -Destination $publishDir
  } finally {
    # The payload was moved out, so the stage root is empty; remove it without recursion.
    if (Test-Path -LiteralPath $stageRoot) { Remove-Item -LiteralPath $stageRoot -Force -ErrorAction SilentlyContinue }
  }
  if (-not (Test-Path -LiteralPath (Join-Path $publishDir "todo-super.exe"))) { throw "Published payload is missing todo-super.exe: $publishDir" }
  Write-Host "Desktop package: $zip"
  Write-Host "Published payload: $publishDir"

  & (Join-Path $PSScriptRoot "build-utools-plugin.ps1") -OutputDir $OutputDir
  & (Join-Path $PSScriptRoot "build-installer.ps1") -OutputDir $OutputDir -PayloadDir $publishDir
  if (-not $NoShortcuts) {
    # Shortcuts must not launch the exe straight from a possibly low-integrity
    # workspace or a build archive carrying Mark of the Web. Deploy the whitelist
    # to the fixed per-user install directory, clear Zone.Identifier, and point
    # both shortcuts at that stable location. Older dist/runtime folders and
    # the user's %APPDATA%\TodoSuper data are deliberately left untouched.
    $runtimeDir = & (Join-Path $root "packaging\deploy-runtime.ps1") -PayloadDir $publishDir | Select-Object -Last 1
    $expectedRuntime = [IO.Path]::GetFullPath((Join-Path $env:LOCALAPPDATA "Programs\TodoSuper"))
    if (-not $runtimeDir -or -not [string]::Equals([IO.Path]::GetFullPath($runtimeDir), $expectedRuntime, [StringComparison]::OrdinalIgnoreCase)) {
      throw "Deployment did not target the fixed install directory: $expectedRuntime"
    }
    if (-not (Test-Path -LiteralPath (Join-Path $runtimeDir "todo-super.exe"))) {
      throw "Deployment failed for $publishDir"
    }
    & (Join-Path $root "packaging\update-shortcut.ps1") -ExePath (Join-Path $runtimeDir "todo-super.exe")
  }
} finally {
  Pop-Location
}
