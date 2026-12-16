param([string]$Directory)
$ErrorActionPreference='Stop'
Set-Location "$PSScriptRoot\.."
if(!$Directory){
    $Directory=(Get-ChildItem sessions -Directory | Where-Object {Test-Path (Join-Path $_.FullName 'report.html')} | Sort-Object LastWriteTime -Descending|Select-Object -First 1).FullName
}
if(!$Directory){throw 'No finalized report available'}
$dir=Get-Item -LiteralPath $Directory
$files=Get-ChildItem $dir.FullName -File | Where-Object {$_.Name -match '^(report\.html|marker-\d+\.csv|context\.csv|clock\.csv|guest-events\.csv|resources\.csv|(evidence|summary|frames|session)\.json)$'}
$dest=Join-Path $PWD ("sessions\"+$dir.Name+"-"+(Get-Date -Format yyyyMMdd-HHmmss)+".zip")
Compress-Archive -LiteralPath $files.FullName -DestinationPath $dest
Write-Output $dest
