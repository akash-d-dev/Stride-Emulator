# Only operates on the foreground dev.stride.lab activity. This never opens another app.
param([switch]$Core,[switch]$Trail,[switch]$Drag,[switch]$Rotation)
. "$PSScriptRoot\env.ps1"
Set-Location "$PSScriptRoot\.."
if($PSBoundParameters.Count -gt 1){throw 'Select one exercise per run'}
$command=if($Rotation){'verify-rotation'}elseif($Drag){'verify-drag'}elseif($Trail){'verify-trail'}elseif($Core){'verify-core'}else{'verify-lab'}
$packets=if($Rotation){1200}elseif($Trail){1440}else{480}
$passes=if($Trail -or $Rotation){1}else{4}
$dir= & .\target\release\stride.exe $command
if($LASTEXITCODE){throw 'Input lab is not ready'}
$end=(Get-Date).AddSeconds(30)
while(!(Test-Path "$dir\report.html") -and (Get-Date) -lt $end){Start-Sleep -Milliseconds 300}
if(!(Test-Path "$dir\report.html")){throw "Report not finalized in $dir"}
$summary=Get-Content "$dir\summary.json" -Raw|ConvertFrom-Json
if($summary.recorder_drops -or $summary.observed_errors -or $summary.mouse_packets -ne $packets -or $summary.markers_us.Count -ne 1){throw 'Host packet check failed'}
$hostRows=Import-Csv "$dir\context.csv"
$guest=Import-Csv "$dir\guest-events.csv"
if($summary.stream_dequeues -ne $summary.mapped_changes){throw "Stream lost changes in $dir"}
if($Core -or $Trail -or $Drag -or $Rotation){
    $dragTest=$Drag -or $Rotation
    if($summary.left_aim_samples -ne 0){throw "LOOK or MAIN crossed into joystick territory in $dir"}
    if($dragTest -and (!$summary.drag_fire -or !$summary.main_drag_moves -or !$summary.overflow_look_starts)){throw 'Missing MAIN or overflow motion'}
    if($dragTest -and $summary.main_moves_from_handoff -ne 0){throw "MAIN moved during LOOK ownership in $dir"}
    if(!$Trail -and $summary.camera_rebases -lt 4){throw 'No boundary coverage'}
    if($Trail -and $summary.camera_rebases -ne 0){throw 'Unexpected camera rebase'}
    $evidence=Get-Content "$dir\evidence.json" -Raw|ConvertFrom-Json
    if($dragTest -and ($summary.overflow_look_starts - $evidence.contacts.mapped_handoffs.main_held) -gt $passes){throw "Repeated LOOK starts within fire holds in $dir"}
    if($evidence.guest.missing_rows -ne 0){throw "Guest trace incomplete in $dir"}
    if(!$Trail -and ($evidence.contacts.checked_handoffs -ne $summary.camera_rebases -or $evidence.contacts.max_handoff_jump_px -ne 0)){
        throw "Camera handoff changed displacement or lacks paired evidence in $dir"
    }
    if($evidence.contacts.unpaired_host -or $evidence.contacts.button_drift_rows -or $evidence.contacts.endpoint_errors_over_2px -or $evidence.incidents[0].mismatch -or $evidence.incidents[0].compared -ne $packets){
        throw "Check Android contact comparison and F8 movement trace in $dir"
    }
    foreach($slot in 1,2,3){
        if(@($hostRows | Where-Object {$_.kind -eq 'down' -and $_.slot -eq "$slot"}).Count -ne $passes){
            throw "Unexpected contact restart in slot $slot"
        }
    }
}
$downs=@($hostRows|Where-Object kind -eq down)
$ups=@($hostRows|Where-Object kind -eq up)
if(!$downs.Count -or $ups.Count -ne $downs.Count -or (Compare-Object $downs.life $ups.life)){throw 'Unbalanced host lifetimes'}
$first=@($guest|Where-Object action -eq '0')
$last=@($guest|Where-Object action -eq '1')
if($first.Count -ne $passes -or $last.Count -ne $passes -or @($guest|Where-Object action -eq '3').Count){throw "Check Android releases or cancels in $dir"}
if($Rotation){
    # The first three lifetimes are joystick, MAIN and LOOK. The primary
    # must stay stationary after the first camera handoff, even on reversal.
    $presses=@($guest | Where-Object action -eq '5')
    $mainLife=$presses[0].life
    $handoff=[long]$presses[1].sequence
    $held=$null
    $peakX=$peakY=$travelX=$travelY=0.0
    $prev=$guest[0]
    foreach($row in $guest){
        if($row.life -eq $mainLife -and [long]$row.sequence -ge $handoff){
            if(!$held){$held=$row}
            if($row.x -ne $held.x -or $row.y -ne $held.y){throw "Android MAIN drift after LOOK handoff in $dir"}
        }
        $travelX+=[math]::Abs([double]$row.camera_x-[double]$prev.camera_x)
        $travelY+=[math]::Abs([double]$row.camera_y-[double]$prev.camera_y)
        $peakX=[math]::Max($peakX,[double]$row.camera_x-[double]$guest[0].camera_x)
        $peakY=[math]::Max($peakY,[double]$row.camera_y-[double]$guest[0].camera_y)
        $prev=$row
    }
    if(!$held -or $evidence.contacts.mapped_handoffs.main_held -lt 60 -or
        [math]::Abs($peakX-21600) -gt 2 -or [math]::Abs($peakY-54) -gt 1 -or
        [math]::Abs($travelX-43200) -gt 5 -or [math]::Abs($travelY-1080) -gt 5){
        throw "Android rotation mismatch in $dir. Peaks $peakX/$peakY, travel $travelX/$travelY"
    }
}
if($Trail){
    # The joystick is first. Match the second DOWN by its guest lifetime,
    # which can start at any serial number after earlier lab exercises.
    $camera=$guest | Where-Object action -eq '5' | Select-Object -First 1
    $previous=$camera
    $segments=0
    foreach($row in $guest){
        if($row.life -ne $camera.life){continue}
        if($row.x -ne $previous.x -or $row.y -ne $previous.y){$segments++}
        $previous=$row
    }
    if($downs.Count -ne 4 -or $segments -le 1024){throw "Expected a continuous long camera trace in $dir"}
}
# Only the bundled default calibration has this known unbounded round trip.
$motions=@($guest | Where-Object action -eq '2')
if(!$motions.Count){throw 'No motion seen by the guest'}
$dx=[math]::Abs([double]$last[-1].camera_x-[double]$first[0].camera_x)
$dy=[math]::Abs([double]$last[-1].camera_y-[double]$first[0].camera_y)
$result=[ordered]@{run=$dir;host_contacts=$downs.Count;guest_lifetimes=@($guest.life|Sort-Object -Unique).Count;guest_final_ups=$last.Count;camera_roundtrip_error_px=@($dx,$dy);mapper_p99_us=$summary.p99_mapper_us_capped_at_5000}
if($Rotation){$result.travel_px=@($travelX,$travelY);$result.peak_px=@($peakX,$peakY)}
$result|ConvertTo-Json|Tee-Object "$dir\verification.json"
if($result.guest_lifetimes -ne $downs.Count -or $dx -gt 1 -or $dy -gt 1){throw 'Guest movement mismatch. Review logs and custom calibration.'}
