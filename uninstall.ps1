#Requires -Version 5.1
<#
===============================================================================
DESINSTALADOR LIMPIO — JsBOT Rust v6.1.0 (Microsoft Windows)
===============================================================================
Uso en PowerShell:
irm https://raw.githubusercontent.com/CloverJH17/JsBOT-Rust/main/uninstall.ps1 | iex
===============================================================================
#>

[Console]::OutputEncoding = [System.Text.Encoding]::UTF8

Write-Host "========================================================" -ForegroundColor Red
Write-Host "   Desinstalador de JsBOT Rust" -ForegroundColor Red
Write-Host "========================================================" -ForegroundColor Red
Write-Host ""

$InstallDir = "$env:LOCALAPPDATA\JsBOT-Rust"

if (-not (Test-Path $InstallDir)) {
    Write-Host "[INFO] No se encontró una instalación de JsBOT en $InstallDir." -ForegroundColor Yellow
    exit 0
}

$confirm = Read-Host "¿Está seguro de que desea desinstalar JsBOT de este equipo? (S/N)"
if ($confirm -notmatch "^[sSyY]$") {
    Write-Host "Desinstalación cancelada por el usuario." -ForegroundColor Gray
    exit 0
}

$backupConfirm = Read-Host "¿Desea conservar una copia de seguridad de sus Planillas y Reportes? (S/N)"
if ($backupConfirm -match "^[sSyY]$") {
    $backupDir = "$HOME\Documents\JsBOT_Respaldo"
    Write-Host "Creando respaldo en $backupDir..." -ForegroundColor Yellow
    New-Item -Path $backupDir -ItemType Directory -Force | Out-Null

    if (Test-Path "$InstallDir\Planillas") {
        Copy-Item -Path "$InstallDir\Planillas" -Destination "$backupDir\Planillas" -Recurse -Force -ErrorAction SilentlyContinue
    }
    if (Test-Path "$InstallDir\Reportes_Auditoria") {
        Copy-Item -Path "$InstallDir\Reportes_Auditoria" -Destination "$backupDir\Reportes_Auditoria" -Recurse -Force -ErrorAction SilentlyContinue
    }
    Write-Host "Respaldo completado en: $backupDir" -ForegroundColor Green
}

Write-Host "Cerrando instancias activas y eliminando accesos directos..." -ForegroundColor Yellow
Get-Process -Name "jsbot" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300

$desktopShortcut = "$([System.Environment]::GetFolderPath('Desktop'))\JsBOT.lnk"
$startShortcut   = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\JsBOT.lnk"
if (Test-Path $desktopShortcut) { Remove-Item $desktopShortcut -Force -ErrorAction SilentlyContinue }
if (Test-Path $startShortcut)   { Remove-Item $startShortcut -Force -ErrorAction SilentlyContinue }

Write-Host "Retirando comando global del PATH..." -ForegroundColor Yellow
$userPath = [System.Environment]::GetEnvironmentVariable("Path", "User")
if ($userPath -like "*$InstallDir*") {
    $newPath = ($userPath -split ';' | Where-Object { $_ -ne $InstallDir -and $_ -ne "" }) -join ';'
    [System.Environment]::SetEnvironmentVariable("Path", $newPath, "User")
}

Write-Host "Eliminando archivos del programa..." -ForegroundColor Yellow
Set-Location $HOME
Remove-Item -Path $InstallDir -Recurse -Force -ErrorAction SilentlyContinue

Write-Host ""
Write-Host "========================================================" -ForegroundColor Green
Write-Host "   ¡JsBOT ha sido desinstalado correctamente!" -ForegroundColor Green
Write-Host "========================================================" -ForegroundColor Green
