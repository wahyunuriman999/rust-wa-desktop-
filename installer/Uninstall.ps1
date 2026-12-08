$ErrorActionPreference = "SilentlyContinue"

$InstallDir = Join-Path $env:LOCALAPPDATA "Programs\WaDesktopRust"
$DesktopShortcut = Join-Path ([Environment]::GetFolderPath("Desktop")) "WhatsApp Desktop.lnk"
$StartShortcut = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\WhatsApp Desktop.lnk"
$RunKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"

Get-Process -Name "wa-desktop-rust" -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 500

Remove-ItemProperty -Path $RunKey -Name "WaDesktopRust" -ErrorAction SilentlyContinue
Remove-Item -Path "HKCU:\Software\Classes\whatsapp" -Recurse -Force -ErrorAction SilentlyContinue
if (Test-Path $DesktopShortcut) { Remove-Item $DesktopShortcut -Force }
if (Test-Path $StartShortcut) { Remove-Item $StartShortcut -Force }
if (Test-Path $InstallDir) { Remove-Item $InstallDir -Recurse -Force }

Write-Host "WhatsApp Desktop (Rust) telah dihapus dari sistem." -ForegroundColor Yellow
Write-Host "Data login tetap disimpan di %LOCALAPPDATA%\WaDesktopRust (hapus manual jika ingin logout total)."
