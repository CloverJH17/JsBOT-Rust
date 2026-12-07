#!/usr/bin/env bash
# ===============================================================================
# DESINSTALADOR LIMPIO â€” JsBOT Rust v6.1.0 (Canaima / Debian / Ubuntu / Mint)
# ===============================================================================
# Uso en Terminal:
# curl -fsSL https://raw.githubusercontent.com/CloverJH17/JsBOT-Rust/main/uninstall.sh | bash
# ===============================================================================

echo -e "\033[1;31m========================================================\033[0m"
echo -e "\033[1;31m   Desinstalador de JsBOT Rust (Linux)                  \033[0m"
echo -e "\033[1;31m========================================================\033[0m"
echo ""

INSTALL_DIR="$HOME/.local/share/JsBOT-Rust"

if [ ! -d "$INSTALL_DIR" ]; then
    echo "No se encontrÃ³ una instalaciÃ³n de JsBOT en $INSTALL_DIR."
    exit 0
fi

read -r -p "Â¿EstÃ¡ seguro de que desea desinstalar JsBOT de este equipo? (s/N): " confirm
if [[ ! "$confirm" =~ ^[sSyY]$ ]]; then
    echo "DesinstalaciÃ³n cancelada por el usuario."
    exit 0
fi

read -r -p "Â¿Desea conservar una copia de seguridad de sus Planillas y Reportes? (s/N): " backup_confirm
if [[ "$backup_confirm" =~ ^[sSyY]$ ]]; then
    BACKUP_DIR="$HOME/JsBOT_Respaldo"
    echo "Creando respaldo en $BACKUP_DIR..."
    mkdir -p "$BACKUP_DIR"
    [ -d "$INSTALL_DIR/Planillas" ] && cp -r "$INSTALL_DIR/Planillas" "$BACKUP_DIR/"
    [ -d "$INSTALL_DIR/Reportes_Auditoria" ] && cp -r "$INSTALL_DIR/Reportes_Auditoria" "$BACKUP_DIR/"
    echo "Respaldo completado en $BACKUP_DIR."
fi

echo "Cerrando procesos y eliminando accesos directos..."
pkill -f "$INSTALL_DIR/jsbot" 2>/dev/null || true
rm -f "$HOME/.local/share/applications/jsbot.desktop"
rm -f "$HOME/Escritorio/jsbot.desktop"
rm -f "$HOME/Desktop/jsbot.desktop"
rm -f "$HOME/.local/bin/jsbot"

echo "Eliminando archivos del programa..."
rm -rf "$INSTALL_DIR"

echo ""
echo -e "\033[1;32m========================================================\033[0m"
echo -e "\033[1;32m   Â¡JsBOT ha sido desinstalado correctamente!           \033[0m"
echo -e "\033[1;32m========================================================\033[0m"
