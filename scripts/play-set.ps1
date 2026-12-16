# Original Google Play install on Stride36. Build 2019118644 has three signed APKs.
# Pin the complete set for reproducible cross-image tests. No account or app data.
$stridePlayHashes=[ordered]@{
    'base.apk'='F45A990211B82B09C76CA6AB086C8AFCB93580AD768A19C75A7CC907F0C16AAB'
    'split_asset_pack_install_time.apk'='81F46B24785FE3069FEA3EFAB81160A42BAA657B4D0BB62D8C996824567ED393'
    'split_config.arm64_v8a.apk'='02E9B74A78F373A3D2F2518B2AD8B22187C8397F3B0A6BE26F635DB9166087D8'
}
function Get-StridePlaySet {
    param([string]$Directory="$PSScriptRoot\..\local\play-max-2019118644")
    $files=foreach($name in $stridePlayHashes.Keys){
        $file=Join-Path $Directory $name
        if(!(Test-Path -LiteralPath $file -PathType Leaf) -or
            (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ne $stridePlayHashes[$name]){
            throw "Missing or mismatched Play file: $name. Use the Store instead."
        }
        $file
    }
    $files
}
function Assert-StrideGuestSet {
    $paths=@(Invoke-StrideAdb shell pm path com.dts.freefiremax)
    if($paths.Count -ne $stridePlayHashes.Count){throw 'Unexpected APK count.'}
    $seen=@{}
    foreach($entry in $paths){
        if($entry -notmatch '^package:(/data/app/[a-zA-Z0-9_./~=+-]+\.apk)$'){throw 'Unexpected APK path.'}
        $path=$Matches[1]
        $name=($path -split '/')[-1]
        if(!$stridePlayHashes.Contains($name) -or $seen[$name]){throw 'Unexpected APK split.'}
        $seen[$name]=$true
        $digest=((Invoke-StrideAdb shell sha256sum $path) -split '\s+')[0]
        if($digest -ne $stridePlayHashes[$name]){throw "Installed file differs from the original Play split: $name"}
    }
}
