. "$PSScriptRoot\env.ps1"
$port=Get-NetTCPConnection -LocalPort 5041 -State Listen -ErrorAction SilentlyContinue|Select-Object -First 1
if(!$port){return}
$ownerFile="$PSScriptRoot\..\local\adb.pid"
$owner=(Get-Process -Id $port.OwningProcess -ErrorAction Stop)
if(!(Test-Path $ownerFile) -or ([int](Get-Content $ownerFile -First 1)) -ne $owner.Id -or $owner.Path -ne $adb){
    throw 'The server on port 5041 is not owned by Stride.'
}
if((Get-NetTCPConnection -LocalPort 5580 -State Listen -ErrorAction SilentlyContinue)){
    if((Invoke-StrideAdb emu avd name | Select-Object -First 1) -notin @('Stride','Stride36','Stride37')){throw 'Not Stride'}
    Invoke-StrideAdb emu kill
    Start-Sleep -Seconds 2
}
& $adb -P 5041 kill-server

