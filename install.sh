#!/usr/bin/env bash
# ===============================================================================
# INSTALADOR EXPRESS ONE-LINE â€” JsBOT Rust v6.1.0 (Canaima / Debian / Ubuntu / Mint)
# ===============================================================================
# Uso en Terminal (1 sola lÃ­nea):
# curl -fsSL https://raw.githubusercontent.com/CloverJH17/JsBOT-Rust/main/install.sh | bash
# ===============================================================================

set -e

echo -e "\033[1;36m========================================================\033[0m"
echo -e "\033[1;36m   JsBOT Rust v6.1.0 â€” Instalador Express AutÃ³nomo      \033[0m"
echo -e "\033[1;36m========================================================\033[0m"
echo ""

REPO_OWNER="CloverJH17"
REPO_NAME="JsBOT-Rust"
INSTALL_DIR="$HOME/.local/share/JsBOT-Rust"

# 1. Detectar arquitectura Linux (64 bits vs Canaima 32 bits)
ARCH="$(uname -m)"
case "$ARCH" in
    x86_64|amd64)
        ASSET="jsbot-linux-x64"
        ;;
    i386|i486|i586|i686)
        ASSET="jsbot-linux-i686"
        ;;
    *)
        echo -e "\033[1;31m[ERROR] Arquitectura no soportada directamente: $ARCH\033[0m"
        echo "Si tienes Cargo/Rust instalado, compila localmente con: cargo build --release"
        exit 1
        ;;
esac

RELEASE_URL="https://github.com/${REPO_OWNER}/${REPO_NAME}/releases/latest/download/${ASSET}"
LOGO_URL="https://raw.githubusercontent.com/${REPO_OWNER}/${REPO_NAME}/main/web/robot_logo.png"

echo -e "\033[1;33m[1/5] Preparando directorio en ~/.local/share/JsBOT-Rust ($ARCH)...\033[0m"
pkill -f "$INSTALL_DIR/jsbot" 2>/dev/null || true
mkdir -p "$INSTALL_DIR"

# 2. Descargar binario estÃ¡tico musl (sin Python, sin pip, sin dependencias)
echo -e "\033[1;33m[2/5] Descargando binario estÃ¡tico portÃ¡til ($ASSET)...\033[0m"
BIN_PATH="$INSTALL_DIR/jsbot"
DOWNLOADED=0
if command -v curl >/dev/null 2>&1; then
    if curl -fsSL "$RELEASE_URL" -o "$BIN_PATH" 2>/dev/null && [ -s "$BIN_PATH" ]; then
        DOWNLOADED=1
    fi
elif command -v wget >/dev/null 2>&1; then
    if wget -qO "$BIN_PATH" "$RELEASE_URL" 2>/dev/null && [ -s "$BIN_PATH" ]; then
        DOWNLOADED=1
    fi
else
    echo -e "\033[1;31m[ERROR] Se requiere curl o wget para descargar JsBOT.\033[0m"
    exit 1
fi

if [ "$DOWNLOADED" -ne 1 ]; then
    rm -f "$BIN_PATH"
    if command -v cargo >/dev/null 2>&1; then
        echo -e "\033[1;33m       Release no publicado aÃºn; compilando desde fuentes con Cargo...\033[0m"
        TMP_DIR="$(mktemp -d)"
        curl -fsSL "https://github.com/${REPO_OWNER}/${REPO_NAME}/archive/refs/heads/main.tar.gz" | tar -xz -C "$TMP_DIR"
        SRC_DIR="$(find "$TMP_DIR" -maxdepth 1 -mindepth 1 -type d | head -n 1)"
        (cd "$SRC_DIR" && cargo build --release)
        cp "$SRC_DIR/target/release/jsbot" "$BIN_PATH"
        rm -rf "$TMP_DIR"
    else
        echo -e "\033[1;31m[ERROR] No se pudo descargar $RELEASE_URL\033[0m"
        exit 1
    fi
fi

chmod +x "$BIN_PATH"

# 3. Descargar icono y crear lanzador .desktop
echo -e "\033[1;33m[3/5] Integrando acceso directo al MenÃº y Escritorio...\033[0m"
mkdir -p "$HOME/.local/share/applications"
LOGO_PATH="$INSTALL_DIR/robot_logo.png"
curl -fsSL "$LOGO_URL" -o "$LOGO_PATH" 2>/dev/null || wget -qO "$LOGO_PATH" "$LOGO_URL" 2>/dev/null || true

DESKTOP_ENTRY="[Desktop Entry]
Version=1.0
Type=Application
Name=JsBOT RPA
GenericName=Asistente InfoApp y AuditorÃ­a
Comment=Robot de AutomatizaciÃ³n y Planillas Oficiales (Rust Nativo)
Exec=$BIN_PATH
Path=$INSTALL_DIR
Icon=$LOGO_PATH
Terminal=false
Categories=Office;Utility;
StartupNotify=true
"

echo "$DESKTOP_ENTRY" > "$HOME/.local/share/applications/jsbot.desktop"
chmod +x "$HOME/.local/share/applications/jsbot.desktop"

for desk in "$HOME/Escritorio" "$HOME/Desktop"; do
    if [ -d "$desk" ]; then
        cp "$HOME/.local/share/applications/jsbot.desktop" "$desk/jsbot.desktop"
        chmod +x "$desk/jsbot.desktop"
        command -v gio >/dev/null 2>&1 && gio set "$desk/jsbot.desktop" metadata::trusted true 2>/dev/null || true
    fi
done

# 4. Registrar comando global ~/.local/bin/jsbot
echo -e "\033[1;33m[4/5] Creando comando global 'jsbot' en ~/.local/bin...\033[0m"
mkdir -p "$HOME/.local/bin"
cat << EOF > "$HOME/.local/bin/jsbot"
#!/usr/bin/env bash
cd "$INSTALL_DIR"
exec "$BIN_PATH" "\$@"
EOF
chmod +x "$HOME/.local/bin/jsbot"

if [[ ":$PATH:" != *":$HOME/.local/bin:"* ]]; then
    for rc in "$HOME/.bashrc" "$HOME/.zshrc" "$HOME/.profile"; do
        if [ -f "$rc" ]; then
            echo 'export PATH="$HOME/.local/bin:$PATH"' >> "$rc"
            break
        fi
    done
fi

# 5. VerificaciÃ³n de navegador compatible y lanzamiento
echo -e "\033[1;33m[5/5] Verificando navegador compatible e iniciando JsBOT...\033[0m"
FOUND_BROWSER=0
for b in chromium chromium-browser google-chrome google-chrome-stable brave-browser microsoft-edge opera vivaldi; do
    if command -v "$b" >/dev/null 2>&1; then
        FOUND_BROWSER=1
        break
    fi
done

if [ "$FOUND_BROWSER" -ne 1 ]; then
    echo -e "\033[1;33m[AVISO] No se detectÃ³ un navegador Chromium en PATH (Chromium, Chrome, Edge o Brave).\033[0m"
    echo "        Para usar automatizaciÃ³n web, instala Chromium: sudo apt install chromium"
fi

echo ""
echo -e "\033[1;32m========================================================\033[0m"
echo -e "\033[1;32m   Â¡JsBOT v6.1.0 instalado y configurado con Ã©xito!     \033[0m"
echo -e "\033[1;37m   â€¢ Acceso creado en el MenÃº de Aplicaciones          \033[0m"
echo -e "\033[1;37m   â€¢ Acceso creado en el Escritorio                    \033[0m"
echo -e "\033[1;37m   â€¢ Comando 'jsbot' disponible en cualquier terminal  \033[0m"
echo -e "\033[1;32m========================================================\033[0m"
echo ""

if [ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]; then
    (cd "$INSTALL_DIR" && nohup "$BIN_PATH" >/dev/null 2>&1 &)
else
    echo "Entorno sin sesiÃ³n grÃ¡fica activa; abre 'jsbot' cuando estÃ©s en el escritorio."
fi
