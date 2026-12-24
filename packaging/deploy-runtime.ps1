param(
  [Parameter(Mandatory = $true)][string]$PayloadDir,
  [string]$VersionsDir = (Join-Path $env:LOCALAPPDATA 'Programs\TodoSuper\versions'),
  [switch]$Quiet
)
# Stage a runnable copy under the per-user Programs directory.
#
# A build directory can inherit a Low mandatory integrity label from its parent
# (for example a sandboxed workspace). Windows then starts TodoSuper at Low
# integrity and WinRT refuses toast notifications. A newly created child under
# the normal per-user Programs directory gets the normal Medium label, so the
# desktop/Start Menu shortcuts must target this staged copy, not dist\.
$ErrorActionPreference = 'Stop'
$src = (Resolve-Path -LiteralPath $PayloadDir).Path
foreach ($need in @('todo-super.exe', 'WebView2Loader.dll', 'todosuper-mcp.exe', 'update.ps1', 'version.txt')) {
  if (-not (Test-Path -LiteralPath (Join-Path $src $need) -PathType Leaf)) {
    throw "Published payload is missing $need : $src"
  }
}
$versions = [IO.Path]::GetFullPath($VersionsDir)
if (-not (Test-Path -LiteralPath $versions)) { New-Item -ItemType Directory -Force -Path $versions | Out-Null }
$base = Join-Path $versions (Split-Path -Leaf $src)
$dest = $base
$n = 2
while (Test-Path -LiteralPath $dest) {
  $dest = "$base-$n"
  $n++
}
New-Item -ItemType Directory -Force -Path $dest | Out-Null

# Copy only release files. Never copy TodoSuperData, databases, logs or
# backups that a previous run may have left beside a development exe.
foreach ($name in @('todo-super.exe', 'WebView2Loader.dll', 'todosuper-mcp.exe', 'update.ps1', 'version.txt', 'README.txt')) {
  $from = Join-Path $src $name
  if (Test-Path -LiteralPath $from -PathType Leaf) {
    Copy-Item -LiteralPath $from -Destination (Join-Path $dest $name) -Force
  }
}
foreach ($dirName in @('skills', 'docs')) {
  $from = Join-Path $src $dirName
  if (Test-Path -LiteralPath $from -PathType Container) {
    Copy-Item -LiteralPath $from -Destination (Join-Path $dest $dirName) -Recurse -Force
  }
}
$exe = Join-Path $dest 'todo-super.exe'
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) { throw "Staged runtime is missing todo-super.exe: $dest" }
if (-not $Quiet) { Write-Host "Runtime staged: $dest" }
Write-Output $dest
