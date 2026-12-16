param([int]$Seconds=60)
$ErrorActionPreference='Stop'
Set-Location "$PSScriptRoot\.."
$dir=New-Item -ItemType Directory -Path ("sessions\"+(Get-Date -Format yyyyMMdd-HHmmss)+'-launcher')
$test=Start-Process -FilePath '.\target\release\stride.exe' -WindowStyle Hidden -RedirectStandardError "$dir\app.log" -PassThru
try{
    Start-Sleep -Seconds 2
    $test.Refresh()
    if(!$test.MainWindowTitle -or !$test.Responding){throw 'Launcher unresponsive'}
    $cpu0=$test.TotalProcessorTime.TotalMilliseconds
    $timer=[Diagnostics.Stopwatch]::StartNew()
    $samples=@(for($i=0;$i -lt $Seconds;$i++){
        Start-Sleep -Seconds 1
        $test.Refresh()
        [pscustomobject]@{seconds=$timer.Elapsed.TotalSeconds;cpu_ms=$test.TotalProcessorTime.TotalMilliseconds;private=$test.PrivateMemorySize64;resident=$test.WorkingSet64}
    })
    $samples|Export-Csv "$dir\launcher.csv" -NoTypeInformation
    $last=$samples[-1]
    $result=[ordered]@{seconds=$last.seconds;cpu_percent=($last.cpu_ms-$cpu0)/10/$last.seconds/[Environment]::ProcessorCount;max_working_MiB=($samples.resident|Measure-Object -Maximum).Maximum/1MB;max_private_MiB=($samples.private|Measure-Object -Maximum).Maximum/1MB}
    $result|ConvertTo-Json|Tee-Object "$dir\idle.json"
    if($result.cpu_percent -ge 1 -or $result.max_working_MiB -ge 100){throw 'Idle budget exceeded'}
}finally{
    if(!$test.HasExited){$null=$test.CloseMainWindow();$null=$test.WaitForExit(5000)}
}
