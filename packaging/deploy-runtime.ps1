param(
  [Parameter(Mandatory = $true)][string]$PayloadDir,
  [string]$InstallDir = (Join-Path $env:LOCALAPPDATA 'Programs\TodoSuper'),
  [switch]$NoRestart,
  [switch]$Quiet
)
# Deploy the release payload into the fixed per-user installation directory.
#
# Why a fixed directory: a build directory can inherit a Low mandatory integrity
# label from a sandboxed workspace. Processes under it are denied WinRT Toast
# (0x80073D54), and browser-downloaded archives can carry Mark of the Web onto
# extracted executables, which makes SmartScreen warn on every launch. This
# script deploys only release files to a normal Medium-integrity directory and
# removes Zone.Identifier from the deployed files. It never touches %APPDATA%
# data, an old dist\ directory, or legacy files/subdirectories in InstallDir.
$ErrorActionPreference = 'Stop'

function Test-ZoneIdentifier([string]$Path) {
  $streams = @(Get-Item -LiteralPath $Path -Stream * -ErrorAction Stop | ForEach-Object { $_.Stream })
  return ($streams -contains 'Zone.Identifier')
}

function Clear-PublishedMark([string]$Root, $RelativeFiles) {
  foreach ($rel in $RelativeFiles) {
    Unblock-File -LiteralPath (Join-Path $Root $rel) -ErrorAction Stop
  }
  $left = @($RelativeFiles | ForEach-Object { Join-Path $Root $_ } | Where-Object { Test-ZoneIdentifier $_ })
  if ($left.Count -gt 0) {
    throw "Zone.Identifier is still present after deployment: $($left[0].FullName)"
  }
}

$src = (Resolve-Path -LiteralPath $PayloadDir).Path
foreach ($need in @('todo-super.exe', 'WebView2Loader.dll', 'todosuper-mcp.exe', 'update.ps1', 'version.txt')) {
  if (-not (Test-Path -LiteralPath (Join-Path $src $need) -PathType Leaf)) {
    throw "Published payload is missing $need : $src"
  }
}
$dest = [IO.Path]::GetFullPath($InstallDir)
$destTrim = $dest.TrimEnd('\')
if ($destTrim -eq [IO.Path]::GetPathRoot($dest).TrimEnd('\')) {
  throw "Refusing to deploy into a drive root: $dest"
}
if ([string]::Equals($destTrim, $src.TrimEnd('\'), [StringComparison]::OrdinalIgnoreCase)) {
  throw 'InstallDir must differ from PayloadDir'
}

# Build the release whitelist in an isolated staging directory first. A payload
# that accidentally contains a database, log or TodoSuperData is ignored.
$stageRoot = Join-Path ([IO.Path]::GetTempPath()) ('TodoSuper-deploy-' + [guid]::NewGuid().ToString('N'))
$stage = Join-Path $stageRoot 'payload'
$backup = Join-Path $stageRoot 'backup'
$relativeFiles = New-Object System.Collections.Generic.List[string]
$touched = New-Object System.Collections.Generic.List[string]
$swapped = $false
$wasRunning = $false
try {
  New-Item -ItemType Directory -Force -Path $stage, $backup | Out-Null
  foreach ($name in @('todo-super.exe', 'WebView2Loader.dll', 'todosuper-mcp.exe', 'update.ps1', 'version.txt', 'README.txt')) {
    $from = Join-Path $src $name
    if (Test-Path -LiteralPath $from -PathType Leaf) {
      Copy-Item -LiteralPath $from -Destination (Join-Path $stage $name) -Force
      $relativeFiles.Add($name)
    }
  }
  foreach ($dirName in @('skills', 'docs')) {
    $from = Join-Path $src $dirName
    if (Test-Path -LiteralPath $from -PathType Container) {
      $prefix = $from.TrimEnd('\') + '\'
      foreach ($file in @(Get-ChildItem -LiteralPath $from -Recurse -File -Force)) {
        $rel = $file.FullName.Substring($prefix.Length)
        if ($rel -match '(^|\\)Zone\.Identifier$') { continue }
        $staged = Join-Path (Join-Path $stage $dirName) $rel
        New-Item -ItemType Directory -Force -Path (Split-Path -Parent $staged) | Out-Null
        Copy-Item -LiteralPath $file.FullName -Destination $staged -Force
        $relativeFiles.Add((Join-Path $dirName $rel))
      }
    }
  }
  foreach ($need in @('todo-super.exe', 'WebView2Loader.dll', 'todosuper-mcp.exe', 'update.ps1', 'version.txt')) {
    if (-not $relativeFiles.Contains($need)) { throw "Staging is missing required release file: $need" }
  }
  # Remove MOTW from the staged copy and verify it before changing a live install.
  Clear-PublishedMark $stage $relativeFiles

  $prefix = $destTrim + '\'
  $related = @(Get-Process -Name todo-super, todosuper-mcp, todosuper-server -ErrorAction SilentlyContinue | Where-Object {
    try { $_.Path -and $_.Path.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase) } catch { $false }
  })
  $helpers = @($related | Where-Object { $_.ProcessName -ne 'todo-super' })
  if ($helpers.Count -gt 0) {
    $names = ($helpers | ForEach-Object { "$($_.ProcessName)($($_.Id))" }) -join ', '
    throw "Close processes using this installation before deploying: $names"
  }
  $apps = @($related | Where-Object { $_.ProcessName -eq 'todo-super' })
  $wasRunning = ($apps.Count -gt 0)
  if ($wasRunning) {
    if (-not ('TodoSuperDeployNative' -as [type])) {
      Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class TodoSuperDeployNative {
    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    public static extern IntPtr FindWindowW(string lpClassName, string lpWindowName);
    public static IntPtr FindTrayWindow(string lpClassName) { return FindWindowW(lpClassName, null); }
    [DllImport("user32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static extern bool PostMessageW(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll")]
    public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint lpdwProcessId);
}
'@
    }
    $ids = @($apps | ForEach-Object { [int]$_.Id })
    # desktop.json can exist before the tray thread has created its message
    # window, especially right after launch. Give a fresh process a short
    # startup window before deciding that no graceful-exit channel exists.
    $windowDeadline = (Get-Date).AddSeconds(5)
    do {
      $hwnd = [TodoSuperDeployNative]::FindTrayWindow('TodoSuperTrayWnd')
      if ($hwnd -ne [IntPtr]::Zero) { break }
      Start-Sleep -Milliseconds 150
    } while ((Get-Date) -lt $windowDeadline)
    if ($hwnd -eq [IntPtr]::Zero) {
      throw 'TodoSuper is running but has no tray window; exit it from the tray, then retry deployment.'
    }
    [uint32]$windowPid = 0
    [void][TodoSuperDeployNative]::GetWindowThreadProcessId($hwnd, [ref]$windowPid)
    if ($ids -notcontains [int]$windowPid) {
      throw 'TodoSuper is running in another instance context; exit it from the tray, then retry deployment.'
    }
    # WM_APP + 2 is handled by TodoSuper's tray window and uses the same
    # graceful Quit path as the tray menu (save sticky state, remove icon and
    # desktop.json). Builds predating this signal will not exit: fail safely.
    if (-not [TodoSuperDeployNative]::PostMessageW($hwnd, 0x8002, [IntPtr]::Zero, [IntPtr]::Zero)) {
      throw 'Could not request a graceful TodoSuper exit; exit it from the tray, then retry deployment.'
    }
    $deadline = (Get-Date).AddSeconds(10)
    do {
      Start-Sleep -Milliseconds 200
      $left = @(Get-Process -Name todo-super -ErrorAction SilentlyContinue | Where-Object {
        try { $_.Path -and $_.Path.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase) } catch { $false }
      })
    } while ($left.Count -gt 0 -and (Get-Date) -lt $deadline)
    if ($left.Count -gt 0) {
      throw 'TodoSuper did not exit gracefully; exit it from the tray, then retry deployment.'
    }
  }

  New-Item -ItemType Directory -Force -Path $dest | Out-Null
  # Backup only the files this release replaces, preserving everything else.
  foreach ($rel in $relativeFiles) {
    $old = Join-Path $dest $rel
    if (Test-Path -LiteralPath $old -PathType Leaf) {
      $b = Join-Path $backup $rel
      New-Item -ItemType Directory -Force -Path (Split-Path -Parent $b) | Out-Null
      Copy-Item -LiteralPath $old -Destination $b -Force
    }
  }
  $swapped = $true
  foreach ($rel in $relativeFiles) {
    $to = Join-Path $dest $rel
    $parent = Split-Path -Parent $to
    if (-not (Test-Path -LiteralPath $parent)) { New-Item -ItemType Directory -Force -Path $parent | Out-Null }
    Copy-Item -LiteralPath (Join-Path $stage $rel) -Destination $to -Force
    $touched.Add($to)
  }
  Clear-PublishedMark $dest $relativeFiles
  $exe = Join-Path $dest 'todo-super.exe'
  if ((Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash -ne (Get-FileHash -LiteralPath (Join-Path $src 'todo-super.exe') -Algorithm SHA256).Hash) {
    throw 'Deployed todo-super.exe does not match the published payload'
  }
  if ($wasRunning -and -not $NoRestart) {
    try {
      Start-Process -FilePath $exe -WorkingDirectory $dest | Out-Null
    } catch {
      Write-Warning "TodoSuper was deployed, but could not be restarted: $($_.Exception.Message)"
    }
  }
  if (-not $Quiet) { Write-Host "Runtime deployed: $dest" }
  Write-Output $dest
} catch {
  if ($swapped) {
    try {
      for ($i = $touched.Count - 1; $i -ge 0; $i--) {
        $p = $touched[$i]
        $rel = $p.Substring($destTrim.Length).TrimStart('\')
        $old = Join-Path $backup $rel
        if (Test-Path -LiteralPath $old -PathType Leaf) {
          Copy-Item -LiteralPath $old -Destination $p -Force
        } elseif (Test-Path -LiteralPath $p -PathType Leaf) {
          Remove-Item -LiteralPath $p -Force
        }
      }
      Write-Warning 'Deployment failed; replaced files were restored from the previous installation.'
    } catch {
      Write-Warning "Deployment failed and rollback also failed: $($_.Exception.Message)"
    }
  }
  throw
} finally {
  # Only the GUID staging directory created above is removed. InstallDir is
  # never deleted, and old version directories are never modified or removed.
  if (Test-Path -LiteralPath $stageRoot) { Remove-Item -LiteralPath $stageRoot -Recurse -Force -ErrorAction SilentlyContinue }
}
