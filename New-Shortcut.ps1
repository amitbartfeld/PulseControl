param([Parameter(Mandatory=$true)][string]$Name,[Parameter(Mandatory=$true)][ValidateSet('power','charge','thermal','brightness','usb','refresh_rate')][string]$Control,[Parameter(Mandatory=$true)][ValidatePattern('^[a-z0-9_-]+$')][string]$Value,[string]$Hotkey='',[string]$Executable=(Join-Path $PSScriptRoot 'pulsecontrol.exe'))
$ErrorActionPreference='Stop'
if ($Name -match '[\\/:*?"<>|]') { throw 'Invalid shortcut name' }
$exe=(Resolve-Path -LiteralPath $Executable).Path
$desktop=[Environment]::GetFolderPath('Desktop')
$path=Join-Path $desktop "$Name.lnk"
if (Test-Path -LiteralPath $path) { throw 'A shortcut with this name already exists' }
$w=New-Object -ComObject WScript.Shell
$s=$w.CreateShortcut($path)
$s.TargetPath=$exe
$s.Arguments="set $Control $Value"
$s.WorkingDirectory=Split-Path $exe
$s.WindowStyle=7
if ($Hotkey) { $s.Hotkey=$Hotkey }
$s.Save()
Write-Host "Created $path"
