param([Parameter(Mandatory)][string[]]$Session,[string]$Metric='msBetweenPresents')
$ErrorActionPreference='Stop'
$rows=foreach($s in $Session){
    $file=(Resolve-Path "$s\frames.csv").Path
    $result=& "$PSScriptRoot\..\target\release\stride.exe" analyze $file
    if($LASTEXITCODE){throw "Invalid capture: $s"}
    $result | Set-Content "$s\frames.json"
    foreach($item in ($result|ConvertFrom-Json).PSObject.Properties){
        if($item.Name -notlike "*/ $Metric"){continue}
        $v=$item.Value
        [pscustomobject]@{Run=Split-Path $s -Leaf;Stream=$item.Name;N=$v.samples;Avg=[Math]::Round($v.avg_fps,2);Low1=[Math]::Round($v.low1,2);Low01=[Math]::Round($v.low01,2);P99=[Math]::Round($v.p99_ms,2);P999=[Math]::Round($v.p999_ms,2);Max=[Math]::Round($v.max_ms,2);Over50=$v.over_ms_16_67_25_33_33_50_100[3]}
    }
}
$rows | Sort-Object Run,N -Descending
