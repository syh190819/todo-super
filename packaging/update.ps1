param(
  [ValidateSet('check','apply')][string]$Mode = 'check',
  [string]$InstallDir = $PSScriptRoot,
  [int]$WaitPid = 0,
  [switch]$NoRestart,
  [switch]$Force,
  [string]$ReleaseJson = '',
  [string]$AssetFile = '',
  [string]$ChecksumFile = '',
  [string]$ApiUrl = $env:TODOSUPER_UPDATE_URL
)
# TodoSuper updater. Stable releases are GitHub Releases of the public repo.
# All progress/errors are emitted as one JSON object on stdout for the desktop API.
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false)
if (-not $ApiUrl) { $ApiUrl = 'https://api.github.com/repos/syh190819/todo-super/releases/latest' }
function Emit($obj) { Write-Output ($obj | ConvertTo-Json -Compress -Depth 6) }
function Fail([string]$msg) { Emit @{ ok = $false; error = $msg }; exit 1 }

$tmp = $null; $backup = $null; $swapped = $false
$copied = New-Object System.Collections.Generic.List[string]
try {
  if (-not (Test-Path (Join-Path $InstallDir 'todo-super.exe'))) { Fail "InstallDir has no todo-super.exe: $InstallDir" }
  $verFile = Join-Path $InstallDir 'version.txt'
  if (-not (Test-Path $verFile)) { Fail 'version.txt is missing; reinstall TodoSuper with the installer' }
  $current = [version]((Get-Content $verFile -Raw).Trim())

  if ($ReleaseJson) {
    if (Test-Path -LiteralPath $ReleaseJson) { $rel = Get-Content -LiteralPath $ReleaseJson -Raw -Encoding UTF8 | ConvertFrom-Json }
    else { $rel = $ReleaseJson | ConvertFrom-Json }
  } else {
    $rel = Invoke-RestMethod -Uri $ApiUrl -Headers @{ 'User-Agent' = 'TodoSuper-Updater' } -TimeoutSec 20
  }
  $tag = [string]$rel.tag_name
  try { $latest = [version]($tag -replace '^v', '') } catch { Fail "Release tag is not a semantic version: $tag" }
  $asset = @($rel.assets) | Where-Object { $_.name -match '^TodoSuper-.*-win-x64\.zip$' } | Select-Object -First 1
  $sumAsset = @($rel.assets) | Where-Object { $_.name -match '(?i)^(sha256sums?\.txt|checksums?\.txt|TodoSuper-.*\.zip\.sha256)$' } | Select-Object -First 1
  $available = ($latest -gt $current)
  $info = [ordered]@{
    ok = $true; current = $current.ToString(); latest = $latest.ToString(); tag = $tag
    available = $available; url = [string]$rel.html_url; asset_name = if ($asset) { [string]$asset.name } else { '' }
    download_url = if ($asset) { [string]$asset.browser_download_url } else { '' }
    checksum_url = if ($sumAsset) { [string]$sumAsset.browser_download_url } else { '' }
    size = if ($asset) { $asset.size } else { 0 }; notes = [string]$rel.body; published_at = [string]$rel.published_at
    can_apply = [bool]($available -and $asset -and $sumAsset)
  }
  if ($Mode -eq 'check') { Emit $info; exit 0 }
  if (-not $available -and -not $Force) { Emit @{ ok = $true; updated = $false; version = $current.ToString(); message = 'Already on the latest stable version' }; exit 0 }
  if (-not $asset -and -not $AssetFile) { Fail 'The release has no TodoSuper-*-win-x64.zip asset yet; no release has been published with build files.' }

  $tmp = Join-Path ([IO.Path]::GetTempPath()) ('TodoSuper-update-' + [guid]::NewGuid().ToString('N'))
  $stage = Join-Path $tmp 'stage'; New-Item -ItemType Directory -Force $stage | Out-Null
  $zip = Join-Path $tmp ([string]$asset.name)
  if ($AssetFile) { Copy-Item -LiteralPath $AssetFile -Destination $zip }
  else { Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $zip -UseBasicParsing -Headers @{ 'User-Agent' = 'TodoSuper-Updater' } -TimeoutSec 180 }

  # Integrity is mandatory. A release without a checksum file cannot be installed.
  $sumText = $null
  if ($ChecksumFile) { $sumText = Get-Content -LiteralPath $ChecksumFile -Raw -Encoding UTF8 }
  elseif ($sumAsset) { $sumText = (Invoke-WebRequest -Uri $sumAsset.browser_download_url -UseBasicParsing -Headers @{ 'User-Agent' = 'TodoSuper-Updater' } -TimeoutSec 30).Content }
  if (-not $sumText) { throw 'Release has no SHA-256 checksum asset; refusing to install an unverified update.' }
  $expected = $null
  foreach ($line in ($sumText -split "`r?`n")) {
    $m = [regex]::Match($line.Trim(), '^([0-9a-fA-F]{64})\s+\*?(.+)$')
    if ($m.Success -and ($m.Groups[2].Value.Trim() -eq [string]$asset.name)) { $expected = $m.Groups[1].Value.ToLower(); break }
  }
  if (-not $expected -and ($sumText.Trim() -match '^[0-9a-fA-F]{64}$')) { $expected = $sumText.Trim().ToLower() }
  if (-not $expected) { throw "No SHA-256 entry found for $($asset.name)" }
  $actual = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLower()
  if ($actual -ne $expected) { throw "SHA-256 mismatch for $($asset.name): expected $expected, got $actual" }

  # Reject archive entries that could escape the staging directory.
  Add-Type -AssemblyName System.IO.Compression.FileSystem
  $zipHandle = [IO.Compression.ZipFile]::OpenRead($zip)
  try {
    foreach ($entry in $zipHandle.Entries) {
      $entryName = $entry.FullName.Replace('\', '/')
      if ($entryName.StartsWith('/') -or $entryName -match '^[A-Za-z]:' -or ($entryName -split '/') -contains '..') { throw "Unsafe path in update archive: $($entry.FullName)" }
    }
  } finally { $zipHandle.Dispose() }
  Expand-Archive -LiteralPath $zip -DestinationPath $stage -Force
  $exe = @(Get-ChildItem -LiteralPath $stage -Recurse -Filter 'todo-super.exe' -File) | Select-Object -First 1
  if (-not $exe) { throw 'The update archive does not contain todo-super.exe' }
  $src = $exe.DirectoryName
  if (-not (Test-Path (Join-Path $src 'todosuper-mcp.exe'))) { throw 'The update archive is incomplete: todosuper-mcp.exe is missing' }
  if (-not (Test-Path (Join-Path $src 'update.ps1'))) { throw 'The update archive is incomplete: update.ps1 is missing' }

  if ($WaitPid -gt 0) {
    $proc = Get-Process -Id $WaitPid -ErrorAction SilentlyContinue
    if ($proc) { try { $proc.WaitForExit(15000) | Out-Null } catch {} }
    $proc = Get-Process -Id $WaitPid -ErrorAction SilentlyContinue
    if ($proc) { Stop-Process -Id $WaitPid -Force -ErrorAction SilentlyContinue; Start-Sleep -Milliseconds 800 }
  }
  $backup = Join-Path $tmp 'backup'
  Copy-Item -LiteralPath $InstallDir -Destination $backup -Recurse -Force

  # Copy into the install directory only after download, extraction and hash checks succeed.
  $swapped = $true
  foreach ($f in @(Get-ChildItem -LiteralPath $src -Recurse -File)) {
    $rel = $f.FullName.Substring($src.Length).TrimStart('\')
    $dest = Join-Path $InstallDir $rel
    $parent = Split-Path -Parent $dest
    if (-not (Test-Path $parent)) { New-Item -ItemType Directory -Force $parent | Out-Null }
    Copy-Item -LiteralPath $f.FullName -Destination $dest -Force
    # The archive is downloaded; extraction or browser-originated files may
    # carry Mark of the Web. Deployed programs must not keep Zone.Identifier.
    Unblock-File -LiteralPath $dest -ErrorAction Stop
    if (@(Get-Item -LiteralPath $dest -Stream * | ForEach-Object { $_.Stream }) -contains 'Zone.Identifier') {
      throw "Zone.Identifier is still present after update: $dest"
    }
    $copied.Add($dest)
  }
  if (-not $NoRestart) {
    Start-Process -FilePath (Join-Path $InstallDir 'todo-super.exe') -WorkingDirectory $InstallDir | Out-Null
  }
  Emit @{ ok = $true; updated = $true; version = $latest.ToString(); sha256 = $actual; restarted = (-not [bool]$NoRestart) }
  exit 0
} catch {
  $err = $_.Exception.Message
  if ($_.Exception.Response -and $_.Exception.Response.StatusCode) {
    $code = [int]$_.Exception.Response.StatusCode
    if ($code -eq 404) { $err = 'No published GitHub Release was found (404). Try again later or open the releases page manually.' }
  }
  if ($swapped -and $backup -and (Test-Path -LiteralPath $backup)) {
    try {
      # Undo only the files actually touched so a locked, untouched file cannot break rollback.
      for ($i = $copied.Count - 1; $i -ge 0; $i--) {
        $p = $copied[$i]
        $oldRel = $p.Substring($InstallDir.Length).TrimStart('\')
        $oldFile = Join-Path $backup $oldRel
        if (Test-Path -LiteralPath $oldFile -PathType Leaf) {
          Copy-Item -LiteralPath $oldFile -Destination $p -Force
        } elseif (Test-Path -LiteralPath $p -PathType Leaf) {
          Remove-Item -LiteralPath $p -Force
        }
      }
      $err = "$err (previous version restored)"
    } catch { $err = "$err (rollback also failed: $($_.Exception.Message))" }
  }
  Emit @{ ok = $false; updated = $false; error = $err }
  exit 1
} finally {
  if ($tmp -and (Test-Path -LiteralPath $tmp)) { Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue }
}
