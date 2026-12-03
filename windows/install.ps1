# Install Fresnel for this user: %LOCALAPPDATA%\Programs\Fresnel and a Start menu entry,
# then print the line that connects it to Claude.
# Run from the unzipped folder: powershell -ExecutionPolicy Bypass -File install.ps1
$ErrorActionPreference = "Stop"

$dest = Join-Path $env:LOCALAPPDATA "Programs\Fresnel"
New-Item -ItemType Directory -Force $dest | Out-Null
Copy-Item (Join-Path $PSScriptRoot "Fresnel.exe") $dest -Force
$exe = Join-Path $dest "Fresnel.exe"
Unblock-File $exe

# Start menu shortcut, opened minimized so the console closes without a flash
$lnk = Join-Path ([Environment]::GetFolderPath("Programs")) "Fresnel.lnk"
$s = (New-Object -ComObject WScript.Shell).CreateShortcut($lnk)
$s.TargetPath = $exe
$s.WorkingDirectory = $dest
$s.IconLocation = "$exe,0"
$s.WindowStyle = 7
$s.Save()

Write-Host "Installed $exe"
if (-not (Get-Command ffmpeg -ErrorAction SilentlyContinue)) {
    Write-Host "Fresnel needs ffmpeg for video:  winget install Gyan.FFmpeg"
}
Write-Host ""
Write-Host "Connect it to Claude Code:"
Write-Host "  claude mcp add --scope user fresnel -- `"$exe`" mcp"
Write-Host "or to Claude Desktop (claude_desktop_config.json):"
Write-Host ("  `"fresnel`": { `"command`": `"" + $exe.Replace('\', '\\') + "`", `"args`": [`"mcp`"] }")
