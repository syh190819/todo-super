param([string]$Exe, [int]$WaitSec = 4)
$p = Start-Process -FilePath $Exe -PassThru
Start-Sleep -Seconds $WaitSec
$q = Get-Process -Id $p.Id -ErrorAction SilentlyContinue
if ($q) {
    "alive pid=$($q.Id) title=[$($q.MainWindowTitle)] responding=$($q.Responding)"
    Stop-Process -Id $p.Id -Force
} else {
    "exited early code=$($p.ExitCode)"
}
