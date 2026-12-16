# Only operates on the foreground dev.stride.lab activity. This never opens another app.
. "$PSScriptRoot\env.ps1"
Set-Location "$PSScriptRoot\.."
$dir= & .\target\release\stride.exe verify-lab
if($LASTEXITCODE){throw 'Input lab is not ready'}
$end=(Get-Date).AddSeconds(30)
while(!(Test-Path "$dir\report.html") -and (Get-Date) -lt $end){Start-Sleep -Milliseconds 300}
if(!(Test-Path "$dir\report.html")){throw "Report not finalized in $dir"}
$summary=Get-Content "$dir\summary.json" -Raw|ConvertFrom-Json
if($summary.recorder_drops -or $summary.observed_errors -or $summary.mouse_packets -ne 480 -or $summary.markers_us.Count -ne 1){throw 'Host packet check failed'}
$hostRows=Import-Csv "$dir\context.csv"
$guest=Import-Csv "$dir\guest-events.csv"
$downs=@($hostRows|Where-Object kind -eq down)
$ups=@($hostRows|Where-Object kind -eq up)
if(!$downs.Count -or $ups.Count -ne $downs.Count -or (Compare-Object $downs.life $ups.life)){throw 'Unbalanced host lifetimes'}
$first=@($guest|Where-Object action -eq '0')
$last=@($guest|Where-Object action -eq '1')
if($first.Count -ne 4 -or $last.Count -ne 4 -or @($guest|Where-Object action -eq '3').Count){throw "Check Android releases or cancels in $dir"}
# Only the bundled default calibration has this known unbounded round trip.
$motions=@($guest | Where-Object action -eq '2')
if(!$motions.Count){throw 'No motion seen by the guest'}
$dx=[math]::Abs([double]$last[-1].camera_x-[double]$first[0].camera_x)
$dy=[math]::Abs([double]$last[-1].camera_y-[double]$first[0].camera_y)
$result=[ordered]@{run=$dir;host_contacts=$downs.Count;guest_lifetimes=@($guest.life|Sort-Object -Unique).Count;guest_final_ups=$last.Count;camera_roundtrip_error_px=@($dx,$dy);mapper_p99_us=$summary.p99_mapper_us_capped_at_5000}
$result|ConvertTo-Json|Tee-Object "$dir\verification.json"
if($result.guest_lifetimes -ne $downs.Count -or $dx -gt 1 -or $dy -gt 1){throw 'Guest movement mismatch. Review logs and custom calibration.'}
