. "$PSScriptRoot\env.ps1"
Set-Location "$PSScriptRoot\.."
cargo test --locked --release
if($LASTEXITCODE){throw 'Rust tests failed'}
cargo build --locked --release
if($LASTEXITCODE){throw 'Rust build failed'}
& "$base\gradle-8.10.2\bin\gradle.bat" --no-daemon -p lab assembleDebug
if($LASTEXITCODE){throw 'Android build failed'}

