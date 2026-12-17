param([Parameter(Mandatory)][int]$TargetId,[Parameter(Mandatory)][string]$Directory,[int]$Seconds=180,[switch]$Lab,[switch]$NoFrames,[int]$ControllerId,[switch]$Surface)
. "$PSScriptRoot\env.ps1"
$dir=(Resolve-Path $Directory).Path
$player=Get-Process -Id $TargetId
$gamePid=$null
$pm=Join-Path $PSScriptRoot '..\local\PresentMon.exe'
if($Lab){
    if((Invoke-StrideAdb emu avd name|Select-Object -First 1) -ne 'Stride'){throw 'Wrong virtual device'}
    $log=Start-Process $adb -WindowStyle Hidden -ArgumentList "-P 5041 -s $serial logcat -b main -T 1 -v threadtime StrideLab:I *:S" -RedirectStandardOutput "$dir\lab.txt" -RedirectStandardError "$dir\lab-errors.txt" -PassThru
}
function Read-ClockAnchor {
    $start=[DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
    $uptime=(& $adb -P 5041 -s $serial shell cat /proc/uptime) -split ' ' | Select-Object -First 1
    $end=[DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
    if($uptime -match '^\d+(\.\d+)?$'){"$(($start+$end)/2),$uptime,$(($end-$start)/2+10)" | Add-Content "$dir\clock.csv"}
}
try{
    if($Surface){
        $device=Invoke-StrideAdb emu avd name | Select-Object -First 1
        if($device -notin @('Stride','Stride37')){throw 'Unsupported observation target'}
        if($device -eq 'Stride37'){
            . "$PSScriptRoot\max-exits.ps1"
            try {
                $gamePid=Get-StrideMaxPid
                if($gamePid){
                    $prior=@(Get-StrideMaxExits -Info (Invoke-StrideAdb shell dumpsys activity exit-info com.dts.freefiremax) |
                        ForEach-Object {($_ -split '  PID ')[0]})
                    'epoch_ms,pid,rss_kib,virtual_kib,available_kib,swapfree_kib' | Set-Content "$dir\guest-memory.csv"
                }
            } catch { $gamePid=$null }
        }
        $surfaceReader=Start-Process python -WindowStyle Hidden -PassThru -ArgumentList "-B `"$PSScriptRoot\presentation.py`" `"$dir`" $device $Seconds" -RedirectStandardError "$dir\surface-errors.txt"
    }
    if($Lab -and $player.ProcessName -like '*headless*'){$NoFrames=$true}
    if(!$NoFrames -and (Test-Path $pm) -and (Get-AuthenticodeSignature $pm).Status -eq 'Valid' -and (Get-AuthenticodeSignature $pm).SignerCertificate.Subject -match 'Intel Corporation'){
        $name='Stride'+[Guid]::NewGuid().ToString('N')
        $argsPm="--process_id $TargetId --timed $Seconds --terminate_after_timed --v1_metrics --qpc_time --no_console_stats --session_name $name --output_file `"$dir\frames.csv`""
        $frequency=[Diagnostics.Stopwatch]::Frequency
        $before=[Diagnostics.Stopwatch]::GetTimestamp()
        $epoch=[DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
        $after=[Diagnostics.Stopwatch]::GetTimestamp()
        @{epoch_ms=$epoch;ticks=($after+$before)/2;frequency=$frequency;uncertainty_ms=1+500*($after-$before)/$frequency} | ConvertTo-Json | Set-Content "$dir\present-clock.json"
        [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()|Set-Content "$dir\presentmon-launch-ms.txt"
        $trace=Start-Process $pm -WindowStyle Hidden -ArgumentList $argsPm -PassThru -RedirectStandardError "$dir\frame-errors.txt"
    }else{'Host capture unavailable or disabled'|Set-Content "$dir\frame-errors.txt"}
    $until=(Get-Date).AddSeconds($Seconds)
    'epoch_ms,cpu_total_ms,working_bytes,private_bytes,gpu_3d_pct'|Set-Content "$dir\resources.csv"
    if($ControllerId){
        $controller=Get-Process -Id $ControllerId -ErrorAction SilentlyContinue
        'epoch_ms,cpu_total_ms,working_bytes,private_bytes,gpu_3d_pct'|Set-Content "$dir\controller.csv"
    }
    $tick=0
    while(!$player.HasExited -and (Get-Date) -lt $until -and !(Test-Path "$dir\stop")){
        if($ControllerId){
            if(!$controller -or $controller.HasExited){break}
            $controller.Refresh()
            "$([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()),$($controller.TotalProcessorTime.TotalMilliseconds),$($controller.WorkingSet64),$($controller.PrivateMemorySize64)," | Add-Content "$dir\controller.csv"
        }
        if($Lab -and $tick%15 -eq 0){Read-ClockAnchor}
        if($gamePid -and $tick%5 -eq 0){
            try {
                $timestamp=[DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
                $sample=Invoke-StrideAdb shell "ps -p $gamePid -o PID,RSS,VSZ,NAME; grep -E '^(MemAvailable|SwapFree):' /proc/meminfo"
                ConvertTo-StrideMemoryRow $gamePid $timestamp $sample | Add-Content "$dir\guest-memory.csv"
            } catch { } # Optional sampling must not interrupt frame collection.
        }
        $gpu=$null
        if($tick%3 -eq 0){
            $engines=Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine -Filter "Name like 'pid_$($TargetId)_%engtype_3D%'" -ErrorAction SilentlyContinue
            if($engines){$gpu=($engines|Measure-Object UtilizationPercentage -Sum).Sum}
        }
        $player.Refresh()
        "$([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()),$($player.TotalProcessorTime.TotalMilliseconds),$($player.WorkingSet64),$($player.PrivateMemorySize64),$gpu" | Add-Content "$dir\resources.csv"
        $tick++
        Start-Sleep -Milliseconds 1000
    }
}finally{
    if($surfaceReader -and !$surfaceReader.HasExited){
        if(!(Test-Path "$dir\stop")){Set-Content "$dir\stop" ''}
        if(!$surfaceReader.WaitForExit(7500)){ $surfaceReader.Kill() }
    }
    if($log -and !$log.HasExited){$log.Kill()}
    if($trace -and !$trace.HasExited){
        & $pm --terminate_existing_session --session_name $name 2>>"$dir\frame-stop.txt" | Out-Null
        $null=$trace.WaitForExit(4000)
    }
    if((Test-Path "$dir\frames.csv") -and (Get-Item "$dir\frames.csv").Length -gt 0){
        & "$PSScriptRoot\..\target\release\stride.exe" analyze "$dir\frames.csv" | Set-Content "$dir\frames.json"
        if($LASTEXITCODE){ 'No usable host presentation stream'|Add-Content "$dir\frame-errors.txt"; '{}' |Set-Content "$dir\frames.json" }
    }
    if(Test-Path "$dir\profile.toml"){for($retry=0;$retry -lt 50 -and !(Test-Path "$dir\summary.json");$retry++){Start-Sleep -Milliseconds 100}}
    if($gamePid){
        try {
            if((Get-StrideMaxPid) -ne $gamePid){
                # Android can finish publishing the exit after foreground loss.
                for($attempt=0;$attempt -lt 3;$attempt++){
                    if($attempt){Start-Sleep -Milliseconds 750}
                    $info=Invoke-StrideAdb shell dumpsys activity exit-info com.dts.freefiremax
                    $crash=Invoke-StrideAdb shell logcat -d -b crash -v threadtime -t 600
                    $recent=Get-StrideMaxExits -Info $info -Crash $crash | Where-Object {
                        $_ -match " PID $gamePid " -and ($_ -split '  PID ')[0] -notin $prior
                    }
                    if($recent){$recent | Set-Content "$dir\game-exit.txt"; break}
                }
            }
        } catch { } # No raw logs, even when observation fails.
    }
    python -B "$PSScriptRoot\report.py" $dir
}
