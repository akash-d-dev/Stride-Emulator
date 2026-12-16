function Set-StrideDisplay {
    param([string]$Device)
    # The Pixel 6 framework overlay draws a simulated camera even with skin.path=_no_skin.
    # The guest may restore it at boot. Leave the other framework and System UI overlays intact.
    $cutout='com.android.internal.emulation.pixel_6'
    function Test-StrideDisplayInsets {
        [bool](Invoke-StrideAdb shell dumpsys window displays |
            Select-String 'mDisplayCutout=DisplayCutout\{insets=Rect\(0, 0 - 0, 0\)')
    }
    # sys.boot_completed can precede the emulator's profile overlay service.
    for($attempt=0; $attempt -lt 10; $attempt++){
        if((Invoke-StrideAdb shell cmd overlay list --user 0 android) -contains "[x] $cutout"){
            Invoke-StrideAdb shell cmd overlay disable --user 0 $cutout
        }
        Start-Sleep -Seconds 1
        if($attempt -ge 5 -and (Test-StrideDisplayInsets)){break}
    }
    # On API 37 the framework can retain the original 128 px inset after an early disable.
    # Reapply the same profile once after startup, then verify WindowManager's actual bounds.
    if($attempt -eq 10 -and $Device -eq 'Stride37' -and
        (Invoke-StrideAdb shell cmd overlay list --user 0 android) -contains "[ ] $cutout"){
        try {
            Invoke-StrideAdb shell cmd overlay enable --user 0 $cutout
            Start-Sleep -Seconds 2
        } finally {
            Invoke-StrideAdb shell cmd overlay disable --user 0 $cutout
        }
        Start-Sleep -Seconds 2
    }
    if(!(Test-StrideDisplayInsets)){Write-Warning 'Could not verify zero display cutout insets.'}
}
