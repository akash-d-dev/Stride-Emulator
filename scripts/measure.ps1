# Background observation only. Will never start a guest or send input.
param([ValidateRange(10,1800)][int]$Seconds=180,[switch]$NoSurface,[int]$ObserverId)
. "$PSScriptRoot\env.ps1"
Set-Location "$PSScriptRoot\.."
$server=Get-NetTCPConnection -LocalPort 5041 -State Listen | Select-Object -First 1
if($server.OwningProcess -ne [int](Get-Content local\adb.pid -First 1) -or (Get-Process -Id $server.OwningProcess).Path -ne $adb){throw 'Private ADB ownership mismatch'}
$device=Invoke-StrideAdb emu avd name | Select-Object -First 1
$package=switch($device){'Stride'{'dev.stride.lab'} 'Stride37'{'com.dts.freefiremax'} default {throw 'Unexpected guest'}}
$owner=Get-NetTCPConnection -LocalPort 5580 -State Listen | Select-Object -First 1
$vm=Get-Process -Id $owner.OwningProcess
if($vm.Name -notin @('qemu-system-x86_64','qemu-system-x86_64-headless')){throw 'Unknown emulator process'}
$focus=Invoke-StrideAdb shell dumpsys window displays | Select-String "mCurrentFocus=.*\b$([regex]::Escape($package))/"
if(!$focus){throw 'Open the expected app and warm it up first.'}
$display=Invoke-StrideAdb shell dumpsys display
$mode=$display | Select-String 'mActiveSfDisplayMode=.*vsyncRate=([\d.]+)' | Select-Object -First 1
$rate=$display | Select-String 'mActiveRenderFrameRate=([\d.]+)' | Select-Object -First 1
$render=if($rate){$rate.Matches[0].Groups[1].Value}else{'unavailable'}
$hz=if($mode){$mode.Matches[0].Groups[1].Value}else{'unavailable'}
$dir=New-Item -ItemType Directory -Path ("sessions\$device-"+(Get-Date -Format yyyyMMdd-HHmmss)+'-presentation')
@{scene="$package on $device";settings="Passive observation for $Seconds seconds. Android reported vsync $hz Hz and render rate $render Hz at start. Layer sampling enabled $(!$NoSurface)."} | ConvertTo-Json | Set-Content "$dir\session.json"
& "$PSScriptRoot\monitor.ps1" -TargetId $vm.Id -Directory $dir.FullName -Seconds $Seconds -Lab:($device -eq 'Stride') -Surface:(!$NoSurface) -ControllerId $ObserverId
if(Test-Path "$dir\guest-frames.json"){Get-Content "$dir\guest-frames.json"}
Write-Output "$dir\report.html"
