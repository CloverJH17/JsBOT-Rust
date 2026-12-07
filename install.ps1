#Requires -Version 5.1
<#
===============================================================================
INSTALADOR EXPRESS ONE-LINE — JsBOT Rust v6.1.0 (Microsoft Windows 64 / 32 bits)
===============================================================================
Uso en PowerShell (1 sola línea):
irm https://raw.githubusercontent.com/CloverJH17/JsBOT-Rust/main/install.ps1 | iex
===============================================================================
#>

[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$ErrorActionPreference = "Stop"

Write-Host "========================================================" -ForegroundColor Cyan
Write-Host "   JsBOT Rust v6.1.0 — Instalador Express Autónomo" -ForegroundColor Cyan
Write-Host "========================================================" -ForegroundColor Cyan
Write-Host ""

$RepoOwner   = "CloverJH17"
$RepoName    = "JsBOT-Rust"
$InstallDir  = "$env:LOCALAPPDATA\JsBOT-Rust"
$Is64Bit     = [Environment]::Is64BitOperatingSystem
$AssetName   = if ($Is64Bit) { "jsbot-windows-x64.exe" } else { "jsbot-windows-x86.exe" }
$ReleaseUrl  = "https://github.com/$RepoOwner/$RepoName/releases/latest/download/$AssetName"
$LogoRawUrl  = "https://raw.githubusercontent.com/$RepoOwner/$RepoName/main/web/robot_logo.png"
$SourceZip   = "https://github.com/$RepoOwner/$RepoName/archive/refs/heads/main.zip"

# 1. Preparar directorio e interrumpir instancias previas si existen
Write-Host "[1/5] Preparando directorio de instalación..." -ForegroundColor Yellow
Get-Process -Name "jsbot" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300
if (-not (Test-Path $InstallDir)) {
    New-Item -Path $InstallDir -ItemType Directory -Force | Out-Null
}

# 2. Descargar binario nativo portátil (sin Python ni Playwright)
Write-Host "[2/5] Descargando binario nativo ($AssetName)..." -ForegroundColor Yellow
$ExePath = "$InstallDir\jsbot.exe"
$Downloaded = $false
try {
    Invoke-WebRequest -Uri $ReleaseUrl -OutFile $ExePath -UseBasicParsing
    if ((Test-Path $ExePath) -and ((Get-Item $ExePath).Length -gt 100000)) {
        $Downloaded = $true
        Write-Host "       Binario descargado correctamente (cero dependencias)." -ForegroundColor Green
    }
} catch {
    $Downloaded = $false
}

if (-not $Downloaded) {
    if (Get-Command cargo -ErrorAction SilentlyContinue) {
        Write-Host "       Release aún no disponible; compilando desde código fuente con Cargo..." -ForegroundColor Yellow
        $tempZip = "$env:TEMP\JsBOT_Rust_Src.zip"
        $tempDir = "$env:TEMP\JsBOT_Rust_Src"
        Invoke-WebRequest -Uri $SourceZip -OutFile $tempZip -UseBasicParsing
        if (Test-Path $tempDir) { Remove-Item $tempDir -Recurse -Force }
        Expand-Archive -Path $tempZip -DestinationPath $tempDir -Force
        $srcRoot = (Get-ChildItem -Path $tempDir -Directory | Select-Object -First 1).FullName
        Push-Location $srcRoot
        cargo build --release
        Pop-Location
        Copy-Item -Path "$srcRoot\target\release\jsbot.exe" -Destination $ExePath -Force
        Remove-Item $tempZip -Force -ErrorAction SilentlyContinue
        Remove-Item $tempDir -Recurse -Force -ErrorAction SilentlyContinue
    } else {
        throw "No se pudo descargar $ReleaseUrl y no se encontró Cargo instalado para compilar localmente."
    }
}

# 3. Descargar logotipo y generar icono oficial (.ico)
Write-Host "[3/5] Generando icono oficial y accesos directos..." -ForegroundColor Yellow
$LogoPng = "$InstallDir\robot_logo.png"
$LogoIco = "$InstallDir\robot_logo.ico"
try {
    Invoke-WebRequest -Uri $LogoRawUrl -OutFile $LogoPng -UseBasicParsing
    if (Test-Path $LogoPng) {
        $pngBytes = [System.IO.File]::ReadAllBytes($LogoPng)
        $icoStream = New-Object System.IO.MemoryStream
        $bw = New-Object System.IO.BinaryWriter($icoStream)
        $bw.Write([uint16]0)                  # Reserved
        $bw.Write([uint16]1)                  # Type = ICO
        $bw.Write([uint16]1)                  # Image count
        $bw.Write([byte]0)                    # Width (0 = PNG native)
        $bw.Write([byte]0)                    # Height (0 = PNG native)
        $bw.Write([byte]0)                    # Color palette
        $bw.Write([byte]0)                    # Reserved
        $bw.Write([uint16]1)                  # Color planes
        $bw.Write([uint16]32)                 # Bits per pixel
        $bw.Write([uint32]$pngBytes.Length)   # Size of PNG data
        $bw.Write([uint32]22)                 # Offset (6 + 16)
        $bw.Write($pngBytes)
        $bw.Flush()
        [System.IO.File]::WriteAllBytes($LogoIco, $icoStream.ToArray())
        $bw.Dispose()
        $icoStream.Dispose()
    }
} catch {}

$WshShell = New-Object -ComObject WScript.Shell
$DesktopPath = [System.Environment]::GetFolderPath("Desktop")
$DesktopShortcut = $WshShell.CreateShortcut("$DesktopPath\JsBOT.lnk")
$DesktopShortcut.TargetPath = $ExePath
$DesktopShortcut.WorkingDirectory = $InstallDir
$DesktopShortcut.Description = "JsBOT v6.1.0 - Asistente Nativo InfoApp"
if (Test-Path $LogoIco) { $DesktopShortcut.IconLocation = $LogoIco }
$DesktopShortcut.Save()

$StartMenuPath = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs"
$StartShortcut = $WshShell.CreateShortcut("$StartMenuPath\JsBOT.lnk")
$StartShortcut.TargetPath = $ExePath
$StartShortcut.WorkingDirectory = $InstallDir
$StartShortcut.Description = "JsBOT v6.1.0 - Asistente Nativo InfoApp"
if (Test-Path $LogoIco) { $StartShortcut.IconLocation = $LogoIco }
$StartShortcut.Save()

# 4. Registrar comando global 'jsbot' en PATH de usuario
Write-Host "[4/5] Registrando comando global 'jsbot' en la terminal..." -ForegroundColor Yellow
$CmdWrapper = @"
@echo off
cd /d "$InstallDir"
start "" "$ExePath" %*
"@
Set-Content -Path "$InstallDir\jsbot.cmd" -Value $CmdWrapper -Encoding ASCII

$userPath = [System.Environment]::GetEnvironmentVariable("Path", "User")
if ($userPath -notlike "*$InstallDir*") {
    $newPath = if ([string]::IsNullOrWhiteSpace($userPath)) { $InstallDir } else { "$userPath;$InstallDir" }
    [System.Environment]::SetEnvironmentVariable("Path", $newPath, "User")
    $env:Path = "$env:Path;$InstallDir"
}

# 5. Lanzar JsBOT
Write-Host "[5/5] Finalizando configuración y abriendo JsBOT..." -ForegroundColor Yellow
Write-Host ""
Write-Host "========================================================" -ForegroundColor Green
Write-Host "   ¡JsBOT v6.1.0 instalado y configurado con éxito!" -ForegroundColor Green
Write-Host "   • Acceso directo creado en Escritorio y Menú Inicio" -ForegroundColor Gray
Write-Host "   • Comando 'jsbot' disponible en PowerShell / CMD" -ForegroundColor Gray
Write-Host "   • Ubicación: $InstallDir" -ForegroundColor Gray
Write-Host "========================================================" -ForegroundColor Green
Write-Host ""

Start-Process -FilePath $ExePath -WorkingDirectory $InstallDir
