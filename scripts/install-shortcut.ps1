# Adds Paint-Craft to the Windows Start menu. Run it in PowerShell from this folder inside WSL's files:
#   powershell -ExecutionPolicy Bypass -File install-shortcut.ps1 -Folder /home/you/Paint-Craft
param(
    [Parameter(Mandatory)] [string] $Folder,   # Where Paint-Craft is, as a path inside WSL
    [string] $Distro = "Ubuntu",
    [ValidateSet("blue", "gold", "red", "green", "purple", "steel")] [string] $Color = "blue"
)
$ErrorActionPreference = "Stop"

$data = Join-Path $env:LOCALAPPDATA "Paint-Craft"
New-Item -ItemType Directory -Force $data | Out-Null
$icon = Join-Path $data "paintcraft-$Color.ico"
Copy-Item "\\wsl.localhost\$Distro$($Folder.Replace('/', '\'))\assets\logo\paintcraft-$Color.ico" $icon

# wslg.exe starts a Linux app without a console window.
$wslg = Join-Path $env:ProgramFiles "WSL\wslg.exe"
if (-not (Test-Path $wslg)) { $wslg = Join-Path $env:WINDIR "System32\wslg.exe" }
if (-not (Test-Path $wslg)) { throw "wslg.exe is missing. Run 'wsl --update' and try again." }

$link = (New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path ([Environment]::GetFolderPath("Programs")) "Paint-Craft.lnk"))
$link.TargetPath = $wslg
$link.Arguments = "-d $Distro -- `"$Folder/scripts/paintcraft`""
$link.IconLocation = $icon
$link.Save()
Write-Host "Paint-Craft is in the Start menu."
