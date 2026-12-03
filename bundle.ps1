# Build Fresnel for Windows into target\Fresnel-windows-x64.zip (pass -Install to install it for this user).
param([switch]$Install)
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot

cargo build --release
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$dir = "target\Fresnel"
Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue
New-Item -ItemType Directory $dir | Out-Null
Copy-Item target\release\fresnel.exe "$dir\Fresnel.exe"
Copy-Item windows\install.ps1, README.md, GUIDE.md $dir
Compress-Archive -Force -Path "$dir\*" -DestinationPath target\Fresnel-windows-x64.zip

if ($Install) { & "$dir\install.ps1" }
Write-Host "target\Fresnel-windows-x64.zip"
