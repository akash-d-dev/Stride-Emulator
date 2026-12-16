param([string]$Historical="$env:USERPROFILE\Documents\Codex\2026-11-17\so-the-pc-i-have-has\outputs\BlueStacks-Diagnostics\Sessions")
$ErrorActionPreference='Stop'
Set-Location "$PSScriptRoot\.."
foreach($cap in 120,240){
    $f=Get-Item "$Historical\*-cs-ram8-cap$cap-run1\frames.csv"
    $out=& .\target\release\stride.exe analyze $f.FullName | ConvertFrom-Json
    $row=$out.PSObject.Properties | Where-Object Name -like '* / 0x0000000000000000 / Other / msBetweenPresents' | Select-Object -ExpandProperty Value
    $expected=if($cap -eq 120){'21246 118.04 51.83 25.85 176,22,10,4,1'}else{'29408 163.39 44.41 18.31 403,45,22,12,2'}
    $actual="$($row.samples) $([math]::Round($row.avg_fps,2)) $([math]::Round($row.low1,2)) $([math]::Round($row.low01,2)) $($row.over_ms_16_67_25_33_33_50_100 -join ',')"
    if($expected -ne $actual){throw "Unexpected result for $cap FPS: $actual"}
    Write-Output "PASS $cap FPS — $actual"
}
