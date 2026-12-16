param([Parameter(Mandatory)][int]$TargetId,[Parameter(Mandatory)][string]$Directory,[int]$Seconds=180,[switch]$Lab,[switch]$NoFrames)
. "$PSScriptRoot\env.ps1"
$dir=(Resolve-Path $Directory).Path
$player=Get-Process -Id $TargetId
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
    if($Lab -and $player.ProcessName -like '*headless*'){$NoFrames=$true}
    if(!$NoFrames -and (Test-Path $pm) -and (Get-AuthenticodeSignature $pm).Status -eq 'Valid' -and (Get-AuthenticodeSignature $pm).SignerCertificate.Subject -match 'Intel Corporation'){
        $name='Stride'+[Guid]::NewGuid().ToString('N')
        $argsPm="--process_id $TargetId --timed $Seconds --terminate_after_timed --v1_metrics --no_console_stats --session_name $name --output_file `"$dir\frames.csv`""
        [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()|Set-Content "$dir\presentmon-launch-ms.txt"
        $trace=Start-Process $pm -WindowStyle Hidden -ArgumentList $argsPm -PassThru -RedirectStandardError "$dir\frame-errors.txt"
    }else{'Host capture unavailable or disabled'|Set-Content "$dir\frame-errors.txt"}
    $until=(Get-Date).AddSeconds($Seconds)
    'epoch_ms,cpu_total_ms,working_bytes,private_bytes,gpu_3d_pct'|Set-Content "$dir\resources.csv"
    $tick=0
    while(!$player.HasExited -and (Get-Date) -lt $until -and !(Test-Path "$dir\stop")){
        if($Lab -and $tick%15 -eq 0){Read-ClockAnchor}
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
    if($log -and !$log.HasExited){$log.Kill()}
    if($trace -and !$trace.HasExited){
        & $pm --terminate_existing_session --session_name $name 2>>"$dir\frame-stop.txt" | Out-Null
        $null=$trace.WaitForExit(4000)
    }
    if((Test-Path "$dir\frames.csv") -and (Get-Item "$dir\frames.csv").Length -gt 0){
        & "$PSScriptRoot\..\target\release\stride.exe" analyze "$dir\frames.csv" | Set-Content "$dir\frames.json"
        if($LASTEXITCODE){ 'No usable host presentation stream'|Add-Content "$dir\frame-errors.txt"; '{}' |Set-Content "$dir\frames.json" }
    }
    if($Lab -and (Test-Path "$dir\profile.toml")){for($retry=0;$retry -lt 50 -and !(Test-Path "$dir\summary.json");$retry++){Start-Sleep -Milliseconds 100}}
    python -B "$PSScriptRoot\report.py" $dir
}
