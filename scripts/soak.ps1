param([ValidateRange(5,14400)][int]$Seconds=1802)
. "$PSScriptRoot\env.ps1"
Set-Location "$PSScriptRoot\.."
$pidVm=(Get-NetTCPConnection -LocalAddress 127.0.0.1 -State Listen -LocalPort 8559).OwningProcess
if(!((Invoke-StrideAdb shell dumpsys window) -match 'mCurrentFocus=.*dev\.stride\.lab/')){throw 'Input Lab must be open first'}
$dir=New-Item -ItemType Directory -Path ("sessions\"+(Get-Date -Format yyyyMMdd-HHmmss)+"-lab-soak")
@{scene='Stride Input Lab stability';settings="Requested $Seconds seconds. Target is the emulator process. Host presentation recording disabled."}|ConvertTo-Json|Set-Content "$dir\session.json"
& "$PSScriptRoot\monitor.ps1" -TargetId $pidVm -Directory $dir.FullName -Seconds $Seconds -Lab -NoFrames
Get-Content "$dir\evidence.json"

