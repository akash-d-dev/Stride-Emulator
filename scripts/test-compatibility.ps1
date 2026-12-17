$ErrorActionPreference='Stop'
. "$PSScriptRoot\max-exits.ps1"
. "$PSScriptRoot\play-set.ps1"

$memory=@(' 124 100 200 com.dts.freefiremax','MemAvailable:    201 kB','SwapFree: 0 kB')
if((ConvertTo-StrideMemoryRow 124 10 $memory) -ne '10,124,100,200,201,0' -or
    (ConvertTo-StrideMemoryRow 12 10 $memory) -or
    (ConvertTo-StrideMemoryRow 124 10 ($memory -replace 'freefiremax','other'))){throw 'Invalid memory sample filtering'}

# Two different reporters, including an unrelated package and a missing trace.
$trace=@(
    '12-16 12:00:00.000 999 12 F DEBUG : pid: 21, tid: 12 >>> com.dts.freefiremax <<<'
    '12-16 12:00:00.001 999 12 F DEBUG : signal 11 (SIGSEGV)'
    '12-16 12:00:00.002 999 12 F DEBUG : libndk_translation.so'
    '12-16 12:00:00.003 999 12 F DEBUG : libunity.so'
    '12-16 12:00:00.004 22 32 F DEBUG : pid: 22, tid: 32 >>> com.dts.freefiremax <<<'
    '12-16 12:00:00.005 22 32 F DEBUG : Unsupported guest syscall number in PR_SET_SECCOMP'
    '12-16 12:00:00.006 22 32 F DEBUG : libndk_translation.so'
    '12-16 12:00:00.007 23 33 F DEBUG : pid: 23, tid: 33 >>> other.app <<<'
    '12-16 12:00:00.008 23 33 F DEBUG : private text'
    '12-16 12:00:00.009 22 32 F DEBUG : pid: 24, tid: 34 >>> com.dts.freefiremax <<<'
    '12-16 12:00:00.010 22 32 F DEBUG : pid: 25, tid: 35 >>> other.app <<<'
    '12-16 12:00:00.011 22 32 F DEBUG : Unsupported guest syscall number in PR_SET_SECCOMP libndk_translation.so'
)
$info=foreach($n in 21,22,23,24){
    "timestamp=2026-12-16 12:00:00 pid=$n user=0"
    "process=com.dts.freefiremax reason=2 (SIGNALED) status=$(if($n -eq 21){11}else{6})"
}
$results=@(Get-StrideMaxExits $trace $info)
if($results.Count -ne 4 -or $results[0] -notmatch 'Unity' -or $results[1] -notmatch 'ARM translator abort' -or
    $results[2] -notmatch 'No matching signature' -or $results[3] -notmatch 'No matching signature' -or
    $results -match 'private text'){throw 'Exit classification failed'}

$trace37=@(
    '12-17 18:41:37.359 13946 13946 F DEBUG   : pid: 3360, tid: 3894, name: UnityMain  >>> com.dts.freefiremax <<<'
    '12-17 18:41:37.359 13946 13946 F DEBUG   : Abort message: frameworks/libs/binary_translation/base/mmap_posix.cc:128: CHECK failed'
    '12-17 18:41:37.359 13946 13946 F DEBUG   : #06 pc 00000000003a9091 /system/lib64/libndk_translation.so (berberis::CodePool<berberis::ExecRegionAnonymousFactory>::Add(berberis::MachineCode*)+145)'
)
$info37=@('timestamp=2026-12-17 18:41:37.400 pid=3360 user=0','process=com.dts.freefiremax reason=5 (APP CRASH(NATIVE)) subreason=0 (UNKNOWN) status=6')
if((Get-StrideMaxExits $trace37 $info37) -notmatch 'mapping translated code'){throw 'Android 17 native abort not classified'}
if((Get-StrideMaxExits @() $info37) -notmatch 'No matching signature'){throw 'Missing signature attributed to translator'}

# A transport outage must not be reported as an app exit.
function Invoke-StrideAdb {
    $next=$responses.Dequeue()
    if($next -eq 'offline'){throw 'ADB unavailable'}
    $next
}
$responses=[Collections.Queue]::new()
foreach($reply in 'offline','5059','absent','offline','offline','offline'){$responses.Enqueue($reply)}
if((Get-StrideMaxPid) -ne '5059'){throw 'Transient connection failure mistaken for exit'}
if($null -ne (Get-StrideMaxPid)){throw 'Missing game PID was not detected'}
try {Get-StrideMaxPid; throw 'Transport failure ignored'}
catch {if($_.Exception.Message -notmatch 'state unknown'){throw}}

# Exercise split rejection without requiring a game, device, or account.
function Invoke-StrideAdb {
    if($args[1] -eq 'pm'){
        foreach($name in $stridePlayHashes.Keys){"package:/data/app/abc/$name"}
    }else{
        $name=($args[-1] -split '/')[-1]
        if($name -eq $badName){return '00000000'}
        $stridePlayHashes[$name]
    }
}
$badName=$null
Assert-StrideGuestSet
$badName='base.apk'
try {Assert-StrideGuestSet; throw 'Mismatched APK was accepted'}
catch {if($_.Exception.Message -notmatch 'differs from the original'){throw}}
try {Get-StridePlaySet -Directory $PSScriptRoot; throw 'Missing APK was accepted'}
catch {if($_.Exception.Message -notmatch 'Missing or mismatched'){throw}}

# Simulate Android 17 retaining the cutout after the first overlay change.
& {
    . "$PSScriptRoot\display.ps1"
    function Start-Sleep {param([int]$Seconds)}
    function Invoke-StrideAdb {
        if($args[1] -eq 'dumpsys'){
            "mDisplayCutout=DisplayCutout{insets=Rect(0, $($screen.inset) - 0, 0)"
        }elseif($args[3] -eq 'list'){
            "[$($screen.state)] com.android.internal.emulation.pixel_6"
        }elseif($args[-1] -ne 'com.android.internal.emulation.pixel_6'){throw 'Unexpected overlay'}
        elseif($args[3] -eq 'enable'){$screen.state='x'; $screen.refresh++}
        elseif($args[3] -eq 'disable'){
            $screen.state=' '
            if($screen.refresh){$screen.inset=0}
        }else{throw 'Unexpected display command'}
    }
    $screen=@{inset=128; state='x'; refresh=0}
    Set-StrideDisplay Stride37
    if($screen.inset -or $screen.refresh -ne 1 -or $screen.state -ne ' '){throw 'Stale insets'}
    Set-StrideDisplay Stride37
    if($screen.refresh -ne 1){throw 'Changed an already corrected display'}
}
'Compatibility checks passed.'
