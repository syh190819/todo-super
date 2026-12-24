# End-to-end tests for packaging/update.ps1 using local fixtures (no network, no real app restart).
param([string]$DistDir = "")
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
if (-not $DistDir) { $DistDir = Join-Path $root 'dist' }
$toml = Get-Content -Raw -Encoding UTF8 (Join-Path $root 'apps\desktop\Cargo.toml')
$curVer = [regex]::Match($toml, '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value
# package.ps1 leaves an existing payload (and its live TodoSuperData) alone and
# publishes clean builds beside it. Prefer a clean build over a directory the
# user may already be running, otherwise copying the fixture can fail on locked
# WebView2 files.
$payloadCandidates = @(Get-ChildItem -LiteralPath $DistDir -Directory -ErrorAction SilentlyContinue |
  Where-Object {
    ($_.Name -eq "TodoSuper-$curVer-win-x64" -or $_.Name -like "TodoSuper-$curVer-win-x64-build-*") -and
    (Test-Path -LiteralPath (Join-Path $_.FullName 'todo-super.exe'))
  } | Sort-Object @{ Expression = { Test-Path -LiteralPath (Join-Path $_.FullName 'TodoSuperData') } }, @{ Expression = 'LastWriteTime'; Descending = $true })
$payload = if ($payloadCandidates.Count -gt 0) { $payloadCandidates[0].FullName } else { Join-Path $DistDir "TodoSuper-$curVer-win-x64" }
if (-not (Test-Path (Join-Path $payload 'todo-super.exe'))) { throw "Missing desktop payload: $payload. Run scripts/package.ps1 first." }
$updater = Join-Path $root 'packaging\update.ps1'
$work = Join-Path $root '.tmp\updater-tests'
if (Test-Path $work) { Remove-Item -Recurse -Force $work }
New-Item -ItemType Directory -Force $work | Out-Null
$target = Join-Path $work 'install dir'
$newVer = '9.9.9'
$assetName = "TodoSuper-$newVer-win-x64.zip"
$passed = 0
function Assert([bool]$cond, [string]$msg) {
  if (-not $cond) { throw "ASSERT FAILED: $msg" }
  $script:passed++
  Write-Host "[PASS] $msg"
}
function Has-Zone([string]$Path) {
  $streams = @(Get-Item -LiteralPath $Path -Stream * -ErrorAction Stop | ForEach-Object { $_.Stream })
  return ($streams -contains 'Zone.Identifier')
}
function Add-Zone([string]$Path) {
  Set-Content -LiteralPath $Path -Stream 'Zone.Identifier' -Value "[ZoneTransfer]`r`nZoneId=3" -Encoding ASCII
}
function Run-Update([string[]]$argList) {
  $raw = & powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File $updater @argList 2>$null
  $code = $LASTEXITCODE
  $line = (@($raw) -split "`r?`n" | Where-Object { $_.Trim().StartsWith('{') } | Select-Object -Last 1)
  if (-not $line) { throw "Updater produced no JSON. Exit=$code raw=$(@($raw) -join ' | ')" }
  return @{ code = $code; json = ($line | ConvertFrom-Json); raw = (@($raw) -join "`n") }
}
function Reset-Target {
  if (Test-Path -LiteralPath $target) { Remove-Item -Recurse -Force -LiteralPath $target }
  Copy-Item -LiteralPath $payload -Destination $target -Recurse
  Copy-Item -Force -LiteralPath $updater -Destination (Join-Path $target 'update.ps1')
  Set-Content -LiteralPath (Join-Path $target 'legacy-only.txt') -Value 'keep me' -Encoding ASCII
  Set-Content -LiteralPath (Join-Path $target 'README.txt') -Value 'OLD VERSION README' -Encoding ASCII
  Set-Content -LiteralPath (Join-Path $target 'version.txt') -Value $curVer -Encoding ASCII
  # Simulate an installed copy that acquired Mark of the Web before updating.
  foreach ($name in @('todo-super.exe', 'WebView2Loader.dll', 'README.txt')) { Add-Zone (Join-Path $target $name) }
}
try {
  # Fixture "new release" built from the real desktop payload.
  $newDir = Join-Path $work 'newpkg'
  $newRoot = Join-Path $newDir "TodoSuper-$newVer-win-x64"
  Copy-Item -LiteralPath $payload -Destination $newRoot -Recurse
  Copy-Item -Force -LiteralPath $updater -Destination (Join-Path $newRoot 'update.ps1')
  Set-Content -LiteralPath (Join-Path $newRoot 'version.txt') -Value $newVer -Encoding ASCII
  Set-Content -LiteralPath (Join-Path $newRoot 'README.txt') -Value 'NEW VERSION README' -Encoding ASCII
  Set-Content -LiteralPath (Join-Path $newRoot 'new-feature.txt') -Value 'new' -Encoding ASCII
  $zip = Join-Path $work $assetName
  Compress-Archive -Path $newRoot -DestinationPath $zip -Force
  $hash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLower()
  $sumFile = Join-Path $work 'SHA256SUMS.txt'
  Set-Content -LiteralPath $sumFile -Value ("$hash  $assetName") -Encoding ASCII
  function Make-Release([string]$name, [bool]$withSum, [string]$tag = "v$newVer") {
    $assets = @(@{ name = $assetName; browser_download_url = "https://example.invalid/$assetName"; size = (Get-Item -LiteralPath $zip).Length })
    if ($withSum) { $assets += @{ name = 'SHA256SUMS.txt'; browser_download_url = 'https://example.invalid/SHA256SUMS.txt'; size = 100 } }
    $rel = [ordered]@{ tag_name = $tag; name = "TodoSuper $tag"; body = "Test notes for $tag"; html_url = 'https://github.com/syh190819/todo-super/releases/tag/' + $tag; published_at = '2026-12-23T10:00:00Z'; assets = $assets }
    $path = Join-Path $work "$name.json"
    Set-Content -LiteralPath $path -Value ($rel | ConvertTo-Json -Depth 6) -Encoding UTF8
    return $path
  }
  $relNew = Make-Release 'release-new' $true
  $relOld = Make-Release 'release-old' $true "v$curVer"
  $relNoSum = Make-Release 'release-no-sum' $false

  Reset-Target
  $r = Run-Update @('-Mode','check','-InstallDir',$target,'-ReleaseJson',$relOld)
  Assert ($r.code -eq 0 -and $r.json.ok -eq $true) 'check on current version exits 0 with ok=true'
  Assert ($r.json.available -eq $false -and $r.json.can_apply -eq $false) 'same version is not offered as an update'
  Assert ($r.json.current -eq $curVer -and $r.json.latest -eq $curVer) 'check reports current and latest versions'

  $r = Run-Update @('-Mode','check','-InstallDir',$target,'-ReleaseJson',$relNew)
  Assert ($r.code -eq 0 -and $r.json.available -eq $true -and $r.json.can_apply -eq $true) 'newer release with asset and checksum is appliable'
  Assert ($r.json.latest -eq $newVer -and $r.json.download_url -like "https://example.invalid/$assetName") 'check reports latest version and asset URL'

  $r = Run-Update @('-Mode','check','-InstallDir',$target,'-ReleaseJson',$relNoSum)
  Assert ($r.code -eq 0 -and $r.json.available -eq $true -and $r.json.can_apply -eq $false) 'release without checksum asset is never marked appliable'

  Reset-Target
  $r = Run-Update @('-Mode','apply','-InstallDir',$target,'-ReleaseJson',$relNoSum,'-AssetFile',$zip,'-NoRestart')
  Assert ($r.code -ne 0 -and $r.json.ok -eq $false -and $r.json.error -match 'checksum') 'apply without checksum is refused'
  Assert ((Get-Content -LiteralPath (Join-Path $target 'version.txt') -Raw).Trim() -eq $curVer) 'refused apply leaves installed version unchanged'

  $badSum = Join-Path $work 'bad-sums.txt'
  Set-Content -LiteralPath $badSum -Value (('0' * 64) + "  $assetName") -Encoding ASCII
  $r = Run-Update @('-Mode','apply','-InstallDir',$target,'-ReleaseJson',$relNew,'-AssetFile',$zip,'-ChecksumFile',$badSum,'-NoRestart')
  Assert ($r.code -ne 0 -and $r.json.ok -eq $false -and $r.json.error -match 'SHA-256 mismatch') 'tampered archive is rejected by SHA-256 verification'
  Assert ((Get-Content -LiteralPath (Join-Path $target 'version.txt') -Raw).Trim() -eq $curVer) 'hash failure leaves installed version unchanged'

  $r = Run-Update @('-Mode','apply','-InstallDir',$target,'-ReleaseJson',$relNew,'-AssetFile',$zip,'-ChecksumFile',$sumFile,'-NoRestart')
  Assert ($r.code -eq 0 -and $r.json.ok -eq $true -and $r.json.updated -eq $true -and $r.json.version -eq $newVer) 'verified update applies and reports new version'
  Assert ((Get-Content -LiteralPath (Join-Path $target 'version.txt') -Raw).Trim() -eq $newVer) 'installed version.txt is updated'
  Assert ((Get-Content -LiteralPath (Join-Path $target 'README.txt') -Raw).Trim() -eq 'NEW VERSION README') 'payload files are replaced'
  Assert (Test-Path -LiteralPath (Join-Path $target 'new-feature.txt')) 'new files from update are installed'
  Assert (Test-Path -LiteralPath (Join-Path $target 'legacy-only.txt')) 'unrelated existing files are preserved'
  Assert (Test-Path -LiteralPath (Join-Path $target 'todosuper-mcp.exe')) 'MCP sidecar remains in install dir'
  foreach ($name in @('todo-super.exe', 'WebView2Loader.dll', 'todosuper-mcp.exe', 'README.txt', 'update.ps1')) {
    Assert (-not (Has-Zone (Join-Path $target $name))) "updated file has no Zone.Identifier: $name"
  }

  # Rollback: the new archive adds a directory where the old install has a file, so copying fails after backup succeeds.
  Reset-Target
  $oldReadme = Get-Content -LiteralPath (Join-Path $target 'README.txt') -Raw
  $blocker = Join-Path $target 'zzz-blocked'
  Set-Content -LiteralPath $blocker -Value 'old file at this path' -Encoding ASCII
  New-Item -ItemType Directory -Force (Join-Path $newRoot 'zzz-blocked') | Out-Null
  Set-Content -LiteralPath (Join-Path $newRoot 'zzz-blocked\child.txt') -Value 'new child file' -Encoding ASCII
  Set-Content -LiteralPath (Join-Path $newRoot 'aaa-new-file.txt') -Value 'new' -Encoding ASCII
  Compress-Archive -Path $newRoot -DestinationPath $zip -Force
  $hashBad = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLower()
  Set-Content -LiteralPath $sumFile -Value ("$hashBad  $assetName") -Encoding ASCII
  $r = Run-Update @('-Mode','apply','-InstallDir',$target,'-ReleaseJson',$relNew,'-AssetFile',$zip,'-ChecksumFile',$sumFile,'-NoRestart')
  Assert ($r.code -ne 0 -and $r.json.ok -eq $false) 'mid-copy failure returns ok=false'
  Assert ($r.json.error -match 'previous version restored') ("rollback success is reported: " + $r.json.error)
  Assert ((Get-Content -LiteralPath (Join-Path $target 'version.txt') -Raw).Trim() -eq $curVer) 'rollback restores previous version.txt'
  Assert ((Get-Content -LiteralPath (Join-Path $target 'README.txt') -Raw) -eq $oldReadme) 'rollback restores overwritten payload files'
  Assert (-not (Test-Path -LiteralPath (Join-Path $target 'aaa-new-file.txt'))) 'rollback removes files added by failed update'
  Assert ((Get-Content -LiteralPath $blocker -Raw).Trim() -eq 'old file at this path') 'conflicting pre-existing file is untouched'
  Assert (Test-Path -LiteralPath (Join-Path $target 'legacy-only.txt')) 'existing unrelated files survive rollback'

  # Zip-slip: archive entries escaping the staging root must be rejected before extraction.
  Add-Type -AssemblyName System.IO.Compression.FileSystem
  $evilZip = Join-Path $work 'evil.zip'
  $zs = [IO.File]::Open($evilZip, [IO.FileMode]::Create)
  $za = New-Object IO.Compression.ZipArchive($zs, [IO.Compression.ZipArchiveMode]::Create)
  $entry = $za.CreateEntry('../evil.txt')
  $w = New-Object IO.StreamWriter($entry.Open()); $w.Write('evil'); $w.Dispose(); $za.Dispose(); $zs.Dispose()
  $evilHash = (Get-FileHash -LiteralPath $evilZip -Algorithm SHA256).Hash.ToLower()
  Set-Content -LiteralPath $sumFile -Value ("$evilHash  $assetName") -Encoding ASCII
  Reset-Target
  $r = Run-Update @('-Mode','apply','-InstallDir',$target,'-ReleaseJson',$relNew,'-AssetFile',$evilZip,'-ChecksumFile',$sumFile,'-NoRestart')
  Assert ($r.code -ne 0 -and $r.json.ok -eq $false -and $r.json.error -match 'Unsafe path') 'archive traversal entry is rejected'
  Assert (-not (Test-Path -LiteralPath (Join-Path $work 'evil.txt'))) 'no file escapes staging directory'
  Assert ((Get-Content -LiteralPath (Join-Path $target 'version.txt') -Raw).Trim() -eq $curVer) 'rejected archive leaves install untouched'

  Write-Host "ALL UPDATER TESTS PASSED ($passed assertions)"
} finally {
  if (Test-Path -LiteralPath $work) { Remove-Item -Recurse -Force -LiteralPath $work -ErrorAction SilentlyContinue }
}
