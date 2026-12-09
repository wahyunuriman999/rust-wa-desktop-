$ErrorActionPreference = "Stop"

$InstallDir = Join-Path $env:LOCALAPPDATA "Programs\WaDesktopRust"
$SourceDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$ExePath = Join-Path $InstallDir "wa-desktop-rust.exe"
$RunKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"

Write-Host "=== Installing WhatsApp Desktop (Rust) ===" -ForegroundColor Green

$wv2Key = "HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
if (-not (Test-Path $wv2Key)) {
    Write-Warning "Microsoft Edge WebView2 Runtime tidak terdeteksi."
    Write-Host "Silakan unduh WebView2 Runtime dari: https://go.microsoft.com/fwlink/p/?LinkId=2124703"
}

# A running copy locks the exe, so close it before overwriting.
Get-Process -Name "wa-desktop-rust" -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 500

New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
foreach ($file in "wa-desktop-rust.exe", "WebView2Loader.dll", "Uninstall.bat", "Uninstall.ps1") {
    $srcFile = Join-Path $SourceDir $file
    if (Test-Path $srcFile) {
        Copy-Item $srcFile $InstallDir -Force
    }
}

$WshShell = New-Object -ComObject WScript.Shell
$Shortcuts = @(
    (Join-Path ([Environment]::GetFolderPath("Desktop")) "WhatsApp Desktop.lnk"),
    (Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\WhatsApp Desktop.lnk")
)
foreach ($path in $Shortcuts) {
    $shortcut = $WshShell.CreateShortcut($path)
    $shortcut.TargetPath = $ExePath
    $shortcut.WorkingDirectory = $InstallDir
    $shortcut.IconLocation = "$ExePath,0"
    $shortcut.Description = "WhatsApp Desktop (Rust + WebView2)"
    $shortcut.Save()
}

# Notify Windows Explorer so Desktop & Start Menu shortcuts immediately display the embedded icon.
try {
    Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; public class ShellNotify { [DllImport("shell32.dll")] public static extern void SHChangeNotify(int wEventId, int uFlags, IntPtr dwItem1, IntPtr dwItem2); }' -ErrorAction SilentlyContinue
    [ShellNotify]::SHChangeNotify(0x08000000, 0x0000, [IntPtr]::Zero, [IntPtr]::Zero)
} catch {}

# Start with Windows, minimized to the tray. Toggle later from the tray menu.
Set-ItemProperty -Path $RunKey -Name "WaDesktopRust" -Value "`"$ExePath`" --minimized"

# Register per-user whatsapp:// protocol handler so clicking wa links opens this Rust app.
$ProtoRoot = "HKCU:\Software\Classes\whatsapp"
New-Item -Path "$ProtoRoot\shell\open\command" -Force | Out-Null
Set-ItemProperty -Path $ProtoRoot -Name "(Default)" -Value "URL:WhatsApp Protocol"
Set-ItemProperty -Path $ProtoRoot -Name "URL Protocol" -Value ""
New-Item -Path "$ProtoRoot\DefaultIcon" -Force | Out-Null
Set-ItemProperty -Path "$ProtoRoot\DefaultIcon" -Name "(Default)" -Value "`"$ExePath`",0"
Set-ItemProperty -Path "$ProtoRoot\shell\open\command" -Name "(Default)" -Value "`"$ExePath`" `"%1`""

Write-Host "Berhasil dipasang ke: $InstallDir" -ForegroundColor Cyan
Write-Host "Shortcut dibuat di Desktop & Start Menu, protokol whatsapp:// terdaftar." -ForegroundColor Cyan
Write-Host "Aplikasi akan terbuka otomatis (di system tray) setiap Windows menyala." -ForegroundColor Cyan

Start-Process -FilePath $ExePath -WorkingDirectory $InstallDir
