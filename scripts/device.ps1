param([switch]$Headless,[switch]$PrepareOnly,[int]$Width=1920,[int]$Height=1080,[int]$Cores=4,[int]$MemoryMB=4096,[int]$Fps=60)
. "$PSScriptRoot\env.ps1"
Set-Location "$PSScriptRoot\.."
New-Item -Force -ItemType Directory local,$env:ANDROID_AVD_HOME | Out-Null
if (!(Test-Path "$env:ANDROID_AVD_HOME\Stride.ini")) {
    $manager="$env:ANDROID_HOME\cmdline-tools\latest\bin\avdmanager.bat"
    if(!(Test-Path $manager)){
        New-Item -Force -ItemType Directory "$env:ANDROID_HOME\cmdline-tools" | Out-Null
        Copy-Item "$base\cmdline-tools" "$env:ANDROID_HOME\cmdline-tools\latest" -Recurse
    }
    'no' | & $manager create avd -n Stride -k 'system-images;android-35;google_apis_playstore;x86_64' -d pixel_6
    if($LASTEXITCODE){throw 'AVD creation failed'}
}
if($PrepareOnly){return}
if(Get-NetTCPConnection -LocalPort 5580,5581,8559 -State Listen -ErrorAction SilentlyContinue){throw 'Stride port already in use'}
if (Get-NetTCPConnection -LocalPort 5041 -State Listen -ErrorAction SilentlyContinue){throw 'Private ADB port already in use'}
$cfg="$env:ANDROID_AVD_HOME\Stride.avd\config.ini"
$options=@{'hw.lcd.width'=$Width;'hw.lcd.height'=$Height;'hw.lcd.density'=320;'hw.initialOrientation'='landscape';'skin.name'="$($Width)x$Height";'skin.path'='_no_skin';'showDeviceFrame'='no';'hw.keyboard'='yes';'hw.gpu.enabled'='yes';'hw.gpu.mode'='host';'hw.ramSize'=$MemoryMB;'hw.cpu.ncore'=$Cores;'hw.camera.front'='none';'hw.camera.back'='none'}
$lines=@(Get-Content $cfg | Where-Object { !$options.ContainsKey(($_ -split '=')[0].Trim()) })
$options.GetEnumerator() | ForEach-Object {$lines+=($_.Key+'='+$_.Value)}
[IO.File]::WriteAllLines($cfg,$lines)
& $emu -accel-check
if ($LASTEXITCODE){throw 'Hardware acceleration unavailable'}
& $adb -P 5041 start-server
if($LASTEXITCODE){throw 'Private ADB start failed'}
$server=Get-NetTCPConnection -LocalPort 5041 -State Listen | Select-Object -First 1
$server.OwningProcess | Set-Content local\adb.pid
try {
$arguments=@('-avd','Stride','-port','5580','-accel','on','-gpu','host','-cores',$Cores,'-memory',$MemoryMB,'-no-snapshot','-no-boot-anim','-vsync-rate',$Fps,'-grpc','8559','-grpc-use-token','-no-metrics')
if($Headless){$arguments+=@('-no-window','-no-audio')}
$log=Join-Path $PWD 'local'
$style=if($Headless){'Hidden'}else{'Normal'}
$vm=Start-Process -FilePath $emu -WindowStyle $style -ArgumentList $arguments -RedirectStandardOutput "$log\emulator.log" -RedirectStandardError "$log\emulator-error.log" -PassThru
$vm.Id |Set-Content "$log\launcher.pid"
$limit=(Get-Date).AddSeconds(210)
do {
    Start-Sleep -Seconds 2
    $boot=& $adb -P 5041 -s $serial shell getprop sys.boot_completed 2>$null
    if((Get-Date) -gt $limit -or ($vm.HasExited -and $vm.ExitCode -ne 0)){throw 'Boot failed. Inspect local/emulator logs.'}
}while($boot -ne '1')
if((Invoke-StrideAdb emu avd name | Select-Object -First 1) -ne 'Stride'){throw 'Unexpected device'}
Invoke-StrideAdb shell getprop ro.product.cpu.abilist
Invoke-StrideAdb shell getprop ro.dalvik.vm.native.bridge
Invoke-StrideAdb shell wm size
Invoke-StrideAdb shell dumpsys SurfaceFlinger | Select-String 'GLES:'
$apk=Get-ChildItem lab\build\outputs\apk\debug\*.apk | Select-Object -First 1
Invoke-StrideAdb install -r $apk.FullName
Invoke-StrideAdb shell settings put secure immersive_mode_confirmations confirmed
Invoke-StrideAdb shell am start -W -n dev.stride.lab/.Lab
if(!(Get-NetTCPConnection -LocalPort 8559 -LocalAddress 127.0.0.1 -State Listen -ErrorAction SilentlyContinue)){throw 'No local touch service'}
} catch {
    & "$PSScriptRoot\stop.ps1"
    throw
}


