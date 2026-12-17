function Get-StrideMaxPid {
    # Only a successful guest response can establish that no process exists.
    for($attempt=0; $attempt -lt 3; $attempt++){
        try {
            $value=Invoke-StrideAdb shell 'pidof com.dts.freefiremax || echo absent' 2>$null
            if($value -eq 'absent'){return $null}
            if($value -match '^\d+$'){return $value}
        } catch {
            # ADB can briefly be unavailable while the game keeps running.
        }
        if($attempt -lt 2){Start-Sleep -Milliseconds 250}
    }
    throw 'ADB observation unavailable. Game process state unknown.'
}

# Match the actual crashed PID, not the crash reporter PID in the logcat header.
# Only emit exit metadata and recognized categories, never raw log lines.
function Get-StrideMaxExits {
    param([string[]]$Crash,[string[]]$Info)
    $reporters=@{}
    $signatures=@{}
    foreach($line in $Crash){
        if($line -notmatch '^\S+\s+\S+\s+(\d+)\s+\d+\s+F\s+DEBUG\s*:\s*(.*)$'){continue}
        $reporter=$Matches[1]; $message=$Matches[2]
        if($message -match '^(Cmdline:|pid: |\*\*\*)'){ $reporters.Remove($reporter) }
        if($message -match '^pid: (\d+),.*>>> com\.dts\.freefiremax <<<'){
            $number=$Matches[1]
            $reporters[$reporter]=$number
            $signatures[$number]=@{}
        }
        if(!$reporters.ContainsKey($reporter)){continue}
        $flags=$signatures[$reporters[$reporter]]
        if($message -match 'Unsupported guest syscall number in PR_SET_SECCOMP'){$flags.unsupported=$true}
        if($message -match 'libndk_translation\.so'){$flags.bridge=$true}
        if($message -match 'binary_translation/base/mmap_posix\.cc:\d+: CHECK failed'){$flags.mmap=$true}
        if($message -match 'berberis::CodePool<.*>::Add\('){$flags.codePool=$true}
        if($message -match 'libunity\.so'){$flags.unity=$true}
        if($message -match 'SIGSEGV'){$flags.segv=$true}
    }
    $stamp=$null
    foreach($line in $Info){
        if($line -match 'timestamp=(\d{4}-\d\d-\d\d \d\d:\d\d:\d\d(?:\.\d+)?) pid=(\d+) '){
            $stamp=$Matches[1]; $number=$Matches[2]
        }elseif($stamp -and $line -match 'process=com\.dts\.freefiremax (reason=\d+ \([A-Z_ ()]+\)(?: subreason=\d+ \([A-Z_ ()]+\))? status=(\d+))\b'){
            $reason=$Matches[1]; $status=$Matches[2]
            $flags=$signatures[$number]
            $kind='No matching signature in retained crash log'
            $native=$reason -match '^reason=(2|5) '
            if($native -and $status -eq '6' -and $flags.bridge -and $flags.mmap -and $flags.codePool){
                $kind='ARM translator abort while mapping translated code. Memory allocation failure reason unavailable.'
            }elseif($native -and $status -eq '6' -and $flags.unsupported -and $flags.bridge){
                $kind='ARM translator abort: unsupported guest syscall in PR_SET_SECCOMP'
            }elseif($native -and $status -eq '11' -and $flags.segv -and $flags.bridge -and $flags.unity){
                $kind='Native fault involving ARM translator and Unity'
            }
            "$stamp  PID $number  $reason  $kind"
            $stamp=$null
        }
    }
}

function ConvertTo-StrideMemoryRow {
    param([int]$GamePid,[long]$Epoch,[string[]]$Lines)
    $rss=$virtual=$available=$swap=$null
    foreach($line in $Lines){
        if($line -match "^\s*$GamePid\s+(\d+)\s+(\d+)\s+com\.dts\.freefiremax\s*$"){
            $rss=$Matches[1]; $virtual=$Matches[2]
        }elseif($line -match '^MemAvailable:\s+(\d+) kB'){$available=$Matches[1]}
        elseif($line -match '^SwapFree:\s+(\d+) kB'){$swap=$Matches[1]}
    }
    if($rss -and $available -and $swap){"$Epoch,$GamePid,$rss,$virtual,$available,$swap"}
}
