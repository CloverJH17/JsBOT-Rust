# JsBOT — Asistente Nativo InfoApp, Normalización ETL y Auditoría (v6.1.0)

[![Rust](https://img.shields.io/badge/Rust-1.85%2B%20Nativo-orange.svg)](https://www.rust-lang.org/)
[![UI](https://img.shields.io/badge/UI-Web%20Local%20(Claro%20%2F%20Oscuro)-2563EB.svg)](#interfaz-y-modulos)
[![Automation](https://img.shields.io/badge/Engine-CDP%20Directo%20%2B%20CSV%20Nativo-10B981.svg)](#caracteristicas-principales)
[![Tests](https://img.shields.io/badge/Tests-10%20passed-success.svg)](#calidad-y-compilacion)
[![OS](https://img.shields.io/badge/Platform-Windows%2064%2F32%20%7C%20Linux%20Canaima%2064%2F32%20(musl)-lightgrey.svg)](#instalacion-y-despliegue-express-one-line)

> **JsBOT v6.1.0** es la evolución nativa en **Rust** del sistema RPA institucional para InfoApp (Fundación Infocentro). Empaquetado en un **único ejecutable portátil de ~1.9 MB** sin Python, sin `pip` ni descargas de navegadores embebidos, ofrece una interfaz web local moderna (modo claro/oscuro), motor ETL de saneamiento documental, generación de actas oficiales `.ods`/`.xlsx` con cintillo embebido y auditoría ultra rápida de gestión.

---

## Caracteristicas Principales

- **Binario Único Portátil (Cero Dependencias):**
  - No requiere instalar Python, Playwright ni librerías externas.
  - Se ejecuta directamente en **Windows (64 y 32 bits)** y **Linux estático `musl` (64 y 32 bits)**, ideal para equipos institucionales **Canaima, Debian, Ubuntu y Linux Mint**.
  - Control directo por WebSocket vía **Chrome DevTools Protocol (CDP)** sobre el navegador ya instalado en tu equipo (`Edge`, `Chrome`, `Brave`, `Opera`, `Vivaldi`, `Chromium`).
- **Ecosistema de Auditoría y Reportes (`v6.1.0`):**
  - **Motor Dual (CSV Nativo + HTML Crawler):** Consulta acelerada mediante exportación directa (`csv_pdo.php` para `reports` y `services_users`) en modo rápido, con respaldo automático HTML (`view=report` y `view=services`).
  - **Regla Estricta de Participantes Reales:** Clasifica cada actividad en *Formación*, *Producto* u *Otras Actividades*, sumando al indicador **Formados reales** exclusivamente los participantes de la **línea de Formación** (excluyendo actividades no formativas o individuales del total de alumnos).
  - **Auditorías Multi-criterio y Rol Auditor:** Consulta por Facilitador (`UID`), Infocentro (`InfoID`) o Estado (selector de las 26 entidades federales), con soporte para cuenta independiente de **Rol Auditor**.
  - **4 KPIs Analíticos y Cuadre Antagónico:** Verificación matemática de 7 puntos (`CUADRADO 100%`), diagnóstico preventivo de borradores sin participantes, caché local restaurable y buscador reactivo por pestañas (*Actividades*, *Servicios*, *Facilitadores*).
  - **Exportación Oficial en 4 Hojas:** Genera libros completos `.ods` y `.xlsx` (*Resumen por Facilitador* con subtotales por sede, *Actividades*, *Servicios* y *Resumen Ejecutivo*), además de `.csv` UTF-8 con BOM.
- **Carga Automatizada de Formación y Servicios:**
  - **Formación:** Búsqueda previa (`document_id`, `cedula_escolar`, `parent_ref`), detección de participantes preexistentes, rechazo ante avisos de servidor (`¡AVISO!:`, `ATENCIÓN`), verificación post-envío en la tabla DOM, checkpoints JSON ante cortes y acta `.ods` generada solo con los registros exitosos.
  - **Servicios:** Catálogo oficial de los **19 tipos de servicio** de InfoApp, previsualización ETL filtrada y **alta automática de perfiles nuevos** en `view=userform_new&new=1` cuando la persona no existe previamente en la plataforma.
- **Generador de Planillas Oficiales (`.ods` / `.xlsx`):**
  - Plantilla oficial `config/plantilla_base.ods` embebida en el ejecutable (cintillo institucional PNG, estilos ODF y nota legal intactos).
  - **Ficha Formativa editable** (9 metadatos del acta) persistida localmente y compatibilidad automática con el límite de 1.048.576 filas en Excel.
- **Motor ETL de Normalización Inteligente:**
  - Lee `.xlsx`, `.xls`, `.ods`, `.xlsb`, `.csv` y `.txt` (incluyendo listados de solo cédulas), lectura multi-hoja y detección híbrida con o sin cabeceras numeradas (`"3.Nombres"`, `"C.I."`, `"CI Representante"`).
  - Preserva cédulas extranjeras `E-`, calcula cédulas escolares MPPE, rescata teléfonos escritos en cédula, protege a hermanos gemelos en la deduplicación y valida coherencia `cédula ↔ año de nacimiento`.

---

## Interfaz y Modulos

| Sección | Función Operativa |
| :--- | :--- |
| **Credenciales** | Almacenamiento local seguro de cuenta institucional (sin exponer claves guardadas) y guía de 3 pasos. |
| **Diagnóstico** | Detección de navegadores instalados, suite ofimática (LibreOffice / Excel / OnlyOffice) y prueba CDP en vivo. |
| **Formación** | Pre-vuelo ETL interactivo, tabla de validación y carga masiva de participantes en actividades InfoApp. |
| **Servicios** | Selector oficial de los 19 servicios InfoApp, atajo `Hoy`, revisión ETL y registro con creación de perfil. |
| **Planillas ODS** | Conversión directa de listados a actas oficiales `.ods` / `.xlsx` con Ficha Formativa editable. |
| **Reportes** | Auditoría dual de Actividades y Servicios, 4 KPIs, cuadre 100%, caché y exportación de 4 hojas. |
| **Acerca de JsBOT** | Información del proyecto y panel técnico + terminal de eventos colapsable para desarrolladores. |

---

## Instalacion y Despliegue Express (One-Line)

JsBOT `v6.1.0` incluye instaladores autónomos que descargan el binario nativo correcto para tu equipo y arquitectura, configuran el acceso directo en el **Escritorio y Menú Inicio/Aplicaciones** y registran el comando global `jsbot`.

### En Windows (64 y 32 bits — PowerShell)

Abre PowerShell y ejecuta:
```powershell
irm https://raw.githubusercontent.com/CloverJH17/JsBOT-Rust/main/install.ps1 | iex
```

> [!TIP]
> **¿Qué hace el instalador en Windows?**
> - Detecta automáticamente si tu Windows es de 64 o 32 bits y descarga el ejecutable portátil (`~1.9 MB`).
> - Instala en `%LocalAppData%\JsBOT-Rust` **sin instalar Python ni dependencias**.
> - Genera el icono oficial `.ico` y crea los accesos directos en tu **Escritorio** y **Menú de Inicio**.
> - Registra el comando global `jsbot` en tu `PATH` y abre la aplicación de inmediato.

---

### En Linux (Canaima / Debian / Ubuntu / Linux Mint — 64 y 32 bits)

Abre tu terminal y ejecuta:
```bash
curl -fsSL https://raw.githubusercontent.com/CloverJH17/JsBOT-Rust/main/install.sh | bash
```

> [!TIP]
> **¿Qué hace el instalador en Linux / Canaima?**
> - Detecta automáticamente `x86_64` (`jsbot-linux-x64`) o `i386`/`i686` para **Canaima 32 bits** (`jsbot-linux-i686`).
> - Descarga el binario estático `musl` en `~/.local/share/JsBOT-Rust` (**no requiere permisos `root` ni Python**).
> - Crea el lanzador `jsbot.desktop` en el **Menú de Aplicaciones** y en tu **Escritorio**.
> - Registra el comando global `~/.local/bin/jsbot` y verifica que tengas un navegador Chromium instalado (`chromium`, `chrome`, `brave` o `edge`).

---

## Formas de Uso Diario

1. **Desde el Escritorio o Menú:** Haz clic en el acceso directo **JsBOT**; se iniciará el servidor local y se abrirá automáticamente tu navegador en la interfaz de JsBOT (en Windows sin ninguna ventana negra de consola).
2. **Desde cualquier Terminal:**
   ```bash
   jsbot
   ```
3. **Modo Portable USB:** Puedes copiar únicamente el archivo `jsbot.exe` (Windows) o `jsbot` (Linux) a cualquier carpeta o pendrive y ejecutarlo directamente sin instalar nada.

---

## Desinstalacion Limpia

* **En Windows (PowerShell):**
  ```powershell
  irm https://raw.githubusercontent.com/CloverJH17/JsBOT-Rust/main/uninstall.ps1 | iex
  ```
* **En Linux (Terminal):**
  ```bash
  curl -fsSL https://raw.githubusercontent.com/CloverJH17/JsBOT-Rust/main/uninstall.sh | bash
  ```

*(Ambos desinstaladores permiten conservar una copia de seguridad de tus carpetas `Planillas` y `Reportes_Auditoria` antes de retirar el programa).*

---

## Estructura del Proyecto

```plaintext
JsBOT-Rust/
├── .github/workflows/
│   └── build-release.yml   # CI multi-plataforma (Win x64/x86 + Linux musl x64/i686) y Releases
├── config/
│   └── plantilla_base.ods  # Plantilla institucional oficial embebida en el binario
├── src/
│   ├── main.rs             # Servidor HTTP local multihilo, instancia única y API REST
│   ├── config.rs           # URLs bloqueadas, catálogo de 19 servicios, 26 estados y AppConfig
│   ├── browsers.rs         # Detección multiplataforma de navegadores y suites ofimáticas + CDP test
│   ├── etl.rs              # Motor ETL (.xlsx/.xls/.ods/.csv/.txt), saneamiento y coherencia
│   ├── planillas.rs        # Generador oficial ODS (plantilla embebida), XLSX y libros multi-hoja
│   ├── rpa.rs              # Cliente WebSocket CDP RFC 6455 + flujos Formación y Servicios
│   └── auditoria.rs        # Motor dual CSV/HTML, clasificación, conciliación y exportación 4 hojas
├── web/
│   ├── index.html          # Interfaz web responsive (embebida en binario)
│   ├── style.css           # Diseño institucional claro + modo oscuro
│   ├── app.js              # Control reactivo en tiempo real sin frameworks externos
│   └── robot_logo.png      # Logotipo oficial
├── Cargo.toml              # Manifiesto Rust v6.1.0 (serde, serde_json, calamine, zip)
├── install.ps1             # Instalador Express One-Line para Windows
├── install.sh              # Instalador Express One-Line para Linux / Canaima
├── uninstall.ps1           # Desinstalador limpio para Windows
└── uninstall.sh            # Desinstalador limpio para Linux / Canaima
```

---

## Calidad y Compilacion

El proyecto compila sin dependencias C/OpenSSL externas y cuenta con pruebas unitarias integradas para ETL, planillas oficiales ODS/XLSX, parseo CSV y reglas de auditoría:

```bash
cargo test
cargo build --release
```

El flujo automático en `.github/workflows/build-release.yml` compila y publica en cada tag `v*` los 4 binarios oficiales (`jsbot-windows-x64.exe`, `jsbot-windows-x86.exe`, `jsbot-linux-x64` y `jsbot-linux-i686`).

---

## Autor

- **Desarrollador:** Jair Alejandro Hernández González
- **Ubicación:** San Felipe, Estado Yaracuy, República Bolivariana de Venezuela
- **GitHub:** [@CloverJH17](https://github.com/CloverJH17)
