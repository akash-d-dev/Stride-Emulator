$ErrorActionPreference='Stop'
$base='E:\Stride'
$env:JAVA_HOME=(Get-ChildItem "$base\jdk-*" -Directory | Select-Object -First 1).FullName
$env:ANDROID_HOME="$base\sdk"
$env:ANDROID_AVD_HOME="$base\avd"
$env:ANDROID_USER_HOME="$base\android-user"
$env:GRADLE_USER_HOME="$base\gradle-home"
$env:ANDROID_ADB_SERVER_PORT='5041'
$env:ADB_SERVER_SOCKET='tcp:localhost:5041'
$env:Path="$env:USERPROFILE\.cargo\bin;$env:JAVA_HOME\bin;$env:ANDROID_HOME\platform-tools;$env:Path"
$adb="$env:ANDROID_HOME\platform-tools\adb.exe"
$emu="$env:ANDROID_HOME\emulator\emulator.exe"
$serial='emulator-5580'
function Invoke-StrideAdb {
    & $adb -P 5041 -s $serial @args
    if ($LASTEXITCODE) {throw "Stride ADB exited with $LASTEXITCODE"}
}
