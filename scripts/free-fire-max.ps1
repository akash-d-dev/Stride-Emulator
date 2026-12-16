# Store compatibility check only. No keymapper, input replay or account access.
param([ValidateSet('Status','Store','Launch','Observe','Import','Exits')][string]$Action='Status',
      [ValidateRange(1,300)][int]$ObserveSeconds=120)
. "$PSScriptRoot\env.ps1"
$package='com.dts.freefiremax'
if(!(Get-NetTCPConnection -LocalPort 5041 -State Listen -ErrorAction SilentlyContinue)){
    throw 'Start the Stride Android device first.'
}
$device=Invoke-StrideAdb emu avd name | Select-Object -First 1
if($device -notin @('Stride','Stride36','Stride37')){
    throw 'Unexpected Android device.'
}
"Android device: $device"
if((Invoke-StrideAdb shell getprop sys.boot_completed) -ne '1'){
    throw 'Wait for Android startup to finish.'
}
function Get-MaxInstall {
    Invoke-StrideAdb shell pm list packages -i $package |
        Where-Object {$_ -match '^package:com\.dts\.freefiremax\s'}
}
. "$PSScriptRoot\max-exits.ps1"
function Show-MaxExits {
    $crash=Invoke-StrideAdb shell logcat -d -b crash -v threadtime -t 600
    $info=Invoke-StrideAdb shell dumpsys activity exit-info $package
    Get-StrideMaxExits -Crash $crash -Info $info
}
$installed=Get-MaxInstall
$fromPlay=$installed -match '\binstaller=com\.android\.vending\s*$'
if($Action -eq 'Exits'){
    Show-MaxExits
    return
}elseif($Action -eq 'Import'){
    if($installed){throw 'An installation already exists. Refusing to replace it.'}
    if($device -ne 'Stride37'){throw 'Local import is limited to the isolated compatibility guest.'}
    . "$PSScriptRoot\play-set.ps1"
    $paths=Get-StridePlaySet
    Invoke-StrideAdb install-multiple @paths
    $installed=Get-MaxInstall
    if(!$installed){throw 'Package manager did not confirm installation.'}
}elseif($Action -eq 'Store'){
    Invoke-StrideAdb shell am start -W -a android.intent.action.VIEW -d "market://details?id=$package" -p com.android.vending
}elseif($Action -eq 'Launch'){
    if(!$fromPlay){
        if(!$installed -or $device -ne 'Stride37'){throw 'No Play Store installation on Stride.'}
        . "$PSScriptRoot\play-set.ps1"
        Assert-StrideGuestSet
        'Verified original Play split hashes. Installed locally, not by the Play Store.'
    }
    $component=Invoke-StrideAdb shell cmd package resolve-activity --brief -a android.intent.action.MAIN -c android.intent.category.LAUNCHER $package |
        Where-Object { $_ -match '^com\.dts\.freefiremax/[\w.]+$' } | Select-Object -First 1
    if(!$component){throw 'Google Play installation has no resolved launcher activity.'}
    Invoke-StrideAdb shell am start -W -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -n $component
}
if($Action -in @('Launch','Observe')){
    # Android reports a successful activity start even if the game then dies during loading.
    $watch=[Diagnostics.Stopwatch]::StartNew()
    $gameProcess=Get-StrideMaxPid
    if(!$gameProcess){throw 'No game process to observe. Check -Action Exits.'}
    "Observing PID $gameProcess"
    do {
        Start-Sleep -Seconds 1
        $current=Get-StrideMaxPid
        if($current -ne $gameProcess){
            Show-MaxExits | Where-Object {$_ -match " PID $gameProcess "} | Select-Object -First 1
            throw "Game process ended or restarted after $([math]::Ceiling($watch.Elapsed.TotalSeconds)) seconds of observation."
        }
    } while($watch.Elapsed.TotalSeconds -lt $ObserveSeconds)
    "Same process alive for $ObserveSeconds seconds. Verify the displayed game screen manually."
}
if($installed){
    $installed
    Invoke-StrideAdb shell dumpsys package $package |
        Select-String '^\s*(versionName|versionCode|primaryCpuAbi)=' | ForEach-Object { $_.Line.Trim() }
    $active=Invoke-StrideAdb shell dumpsys window |
        Select-String 'mCurrentFocus=.*\bcom\.dts\.freefiremax/'
    "Game window focused: $([bool]$active)"
}else{
    'Free Fire MAX is not installed on Stride.'
}
Invoke-StrideAdb shell df -h /data
