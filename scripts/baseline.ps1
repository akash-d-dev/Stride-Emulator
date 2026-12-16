param([Parameter(Mandatory)][int]$TargetId,[ValidateSet('Training','ClassicClashSquad','Lab')][string]$Scene='Training',[int]$Seconds=180,[Parameter(Mandatory)][string]$Settings)
$ErrorActionPreference='Stop'
Set-Location "$PSScriptRoot\.."
$p=Get-Process -Id $TargetId
$dir=New-Item -ItemType Directory -Path ("sessions\"+(Get-Date -Format yyyyMMdd-HHmmss)+"-$Scene")
@{scene=$Scene;settings=$Settings;process=$p.ProcessName;target=$TargetId;seconds=$Seconds;start=(Get-Date -Format o)}|ConvertTo-Json|Set-Content "$dir\session.json"
& "$PSScriptRoot\monitor.ps1" -TargetId $TargetId -Directory $dir -Seconds $Seconds
& "$PSScriptRoot\compare.ps1" -Session $dir

