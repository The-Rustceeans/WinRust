<p align="center"><img src="assets/logo.svg" alt="WinRust" width="120"></p>

<h1 align="center">WinRust</h1>

<p align="center"><b>Tu Windows, sin el software sobrante.</b><br>La barra de tareas, el Explorador de archivos, la búsqueda de archivos y el Administrador de tareas reconstruidos en Rust: nativos, diminutos y rápidos.</p>

<p align="center">
  <a href="https://github.com/HuhDept/WinRust/releases/latest"><img src="https://img.shields.io/github/v/release/HuhDept/WinRust?style=for-the-badge&logo=github&label=release&color=B7410E" alt="Última versión"></a>
  <a href="https://github.com/HuhDept/WinRust/releases"><img src="https://img.shields.io/github/downloads/HuhDept/WinRust/total?style=for-the-badge&label=downloads&color=0078D4" alt="Descargas"></a>
  <a href="https://trendshift.io/repositories/364300?utm_source=trendshift-badge&amp;utm_medium=badge&amp;utm_campaign=badge-trendshift-364300"><picture><source media="(prefers-color-scheme: dark)" srcset="https://trendshift.io/api/badge/trendshift/repositories/364300/daily?language=Rust&amp;theme=dark"><img src="https://trendshift.io/api/badge/trendshift/repositories/364300/daily?language=Rust" alt="WinRust | Trendshift" width="127" height="28"></picture></a>
  <a href="https://github.com/HuhDept/WinRust/actions/workflows/build.yml"><img src="https://img.shields.io/github/actions/workflow/status/HuhDept/WinRust/build.yml?branch=main&style=for-the-badge&logo=githubactions&logoColor=white&label=build" alt="Compilación"></a>
  <a href="https://discord.gg/5H4r7kBsxP"><img src="https://img.shields.io/badge/Discord-join-5865F2?style=for-the-badge&logo=discord&logoColor=white" alt="Discord"></a>
</p>
<p align="center">
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-0078D4?style=flat-square" alt="Windows 10 | 11 x64">
  <img src="https://img.shields.io/badge/made%20with-Rust-B7410E?style=flat-square&logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/no-.NET%20%C2%B7%20Electron-6E5494?style=flat-square" alt="Sin .NET ni Electron">
  <img src="https://img.shields.io/badge/license-MIT%20%7C%20Apache--2.0-555?style=flat-square" alt="Licencia">
  <a href="https://github.com/HuhDept/WinRust/stargazers"><img src="https://img.shields.io/github/stars/HuhDept/WinRust?style=flat-square&logo=github&color=E3B341" alt="Estrellas"></a>
</p>

<p align="center">
  <a href="https://github.com/HuhDept/WinRust/releases/latest"><b>Descargar WinRust.exe</b></a> ·
  <a href="#instalación">Instalación</a> ·
  <a href="#qué-se-instala">Qué incluye</a> ·
  <a href="#mediciones">Mediciones</a> ·
  <a href="#comunidad">Comunidad</a> ·
  <a href="https://discord.gg/5H4r7kBsxP">Discord</a> ·
  <a href="CODE_SIGNING.md">Política de firma de código</a>
</p>

<p align="center"><a href="README.md">English</a> · <a href="README.ru.md">Русский</a> · <a href="README.uk.md">Українська</a> · <a href="README.ja.md">日本語</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.zh.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文（台灣）</a> · <a href="README.ko.md">한국어</a> · <a href="README.fr.md">Français</a> · <a href="README.tr.md">Türkçe</a> · <b>Español</b></p>

<p align="center"><img src="docs/screenshots/taskbar.webp" alt="Escritorio de WinRust con el estilo Normal: Rust Explorer y Configuración sobre un fondo azul y naranja, con la barra en la parte inferior mostrando iconos de aplicaciones, CPU y memoria" width="100%"></p>

> [!WARNING]
> **Léelo antes.** WinRust desactiva la Búsqueda de Windows, oculta la barra de tareas y puede desactivar el Explorador como shell. El exe no está firmado digitalmente, así que SmartScreen te avisará. El instalador intenta crear antes un punto de restauración (Windows solo lo crea si la Protección del sistema está activada, y como máximo una vez cada 24 horas), así que pruébalo primero en un equipo de repuesto o en una máquina virtual.
>
> Descárgalo solo desde [GitHub Releases](https://github.com/HuhDept/WinRust/releases); `winrust.com` no es nuestro.

> [!IMPORTANT]
> **Aviso sobre entrenamiento de IA.** No permitimos que Anthropic entrene con WinRust ni con nada de lo que producimos. Esto abarca el código, la documentación, las incidencias, las solicitudes de incorporación de cambios y los comentarios. Lee la declaración completa en [ANTHROPIC-AI-TRAINING-REFUSAL.md](ANTHROPIC-AI-TRAINING-REFUSAL.md).

<details>
<summary><b>Índice</b></summary>

- [Por qué WinRust](#por-qué-winrust)
- [Capturas de pantalla](#capturas-de-pantalla)
- [Instalación](#instalación)
- [Avisos de los antivirus](#avisos-de-los-antivirus)
- [Desinstalación](#desinstalación)
- [Qué se instala](#qué-se-instala)
- [Estilos](#estilos)
- [Mediciones](#mediciones)
- [Comunidad](#comunidad)
- [Historial de estrellas](#historial-de-estrellas)
- [Colaboradores](#colaboradores)
- [Para desarrolladores](#para-desarrolladores)
- [WinRust Store](#winrust-store)
- [Licencia](#licencia)

</details>

## Por qué WinRust

<p align="center">Búsqueda <b>185×</b> más rápida · <b>46 MB</b> de memoria del shell · <b>13</b> estilos · <b>14</b> idiomas</p>

<table>
<tr>
<td width="33%" valign="top"><b>Rápido</b><br>Una ventana de carpeta se abre en 60 ms en lugar de 420 ms; una búsqueda en toda la unidad C: tarda 45 ms (<a href="#mediciones">mediciones</a>).</td>
<td width="33%" valign="top"><b>Ligero</b><br>Todo el shell ocupa 46 MB de memoria; explorer.exe ocupaba 366 MB.</td>
<td width="33%" valign="top"><b>Nativo</b><br>Pequeños programas Win32: sin .NET ni Electron.</td>
</tr>
<tr>
<td width="33%" valign="top"><b>Reversible</b><br>Cada valor se guarda antes de cambiarlo y se restaura al desinstalar. Un solo botón lo quita todo.</td>
<td width="33%" valign="top"><b>A tu gusto</b><br>Trece estilos más los aspectos guardados, incluido el dock Liquid Glass Oxid (BETA), cualquier color, la barra en cualquier borde, 14 idiomas.</td>
<td width="33%" valign="top"><b>En compañía</b><br>Ayuda, ideas y configuraciones en inglés y ruso en <a href="https://discord.gg/5H4r7kBsxP">Discord</a>.</td>
</tr>
</table>

## Capturas de pantalla

<table>
<tr>
<td width="50%" valign="top"><img src="docs/screenshots/explorer.webp" alt="Rust Explorer con el tema Normal mostrando pestañas, Acceso rápido, unidades y la carpeta WinRustDemo"><br><sub><b>Rust Explorer</b> · Pestañas, Acceso rápido y una carpeta de proyecto ordenada</sub></td>
<td width="50%" valign="top"><img src="docs/screenshots/task-manager.webp" alt="Página Rendimiento del Administrador de tareas de WinRust con gráfica de CPU, memoria, discos, Ethernet y GPU con el tema Normal"><br><sub><b>Administrador de tareas</b> · Página Rendimiento con CPU, memoria, discos, Ethernet y GPU</sub></td>
</tr>
<tr>
<td width="50%" valign="top"><img src="docs/screenshots/settings.webp" alt="Vista general Pantalla y sistema de Configuración de WinRust, con navegación lateral y tarjetas de Pantalla, Sonido, Energía y almacenamiento, Red, Windows Update y Seguridad"><br><sub><b>Configuración</b> · Navegación lateral y vista general Pantalla y sistema</sub></td>
<td width="50%" valign="top"><img src="docs/screenshots/personalization.webp" alt="La página Personalización de Configuración de WinRust con vistas previas de los 13 estilos"><br><sub><b>Personalización</b> · Los 13 estilos, tus propios colores, el idioma</sub></td>
</tr>
</table>

## Instalación

1. Descarga `WinRust.exe` de la [última versión](https://github.com/HuhDept/WinRust/releases/latest) (Windows 10/11, x64).
2. Ejecútalo como administrador.
3. La ventana es un pequeño escritorio: cada ventana que hay en él, y también la barra de tareas, es un componente. Haz clic en los que quieras y pulsa **Instalar**. En un sistema sin WinRust, el análisis de disco, el visor de fotos y Configuración ya vienen marcados: no sustituyen ni quitan nada de Windows. Haz clic en un componente instalado para quitarlo. Antes de sustituir o quitar algo de Windows, el instalador indica qué va a cambiar y pregunta. Los componentes se instalan en el orden correcto; si uno falla o se omite, los demás continúan, y cada ventana muestra su propio resultado al final.

**Prueba antes:** si no hay nada instalado, la ventana ofrece **Probar 15 minutos sin instalar**: la barra, Inicio y la configuración rápida se ejecutan desde una carpeta temporal, después se cierran y vuelve la barra de tareas de Windows. No se instala nada.

<details>
<summary><b>Actualizaciones, idioma y más notas sobre la instalación</b></summary>

La Búsqueda de Windows es opcional: en un Windows recortado (por ejemplo, una imagen LTSC depurada sin el servicio Búsqueda de Windows) ese paso se omite con un aviso en lugar de hacer fallar la instalación.

Si UAC pide la contraseña de **otro administrador**, los ajustes por usuario (entradas de inicio, tareas programadas, perfil de PowerShell, permisos de búsqueda) se siguen aplicando al usuario que ha iniciado sesión, no al administrador que has escrito. Si el instalador no puede saber quién es, se detiene antes de cambiar nada.

**Actualizaciones automáticas:** tras la primera instalación, una tarea programada `WinRust-update` (se ejecuta como SYSTEM, sin aviso de UAC) comprueba la última versión al arrancar y cada hora si hay conexión (y lanza en segundo plano la purga de la cuarentena de 30 días de `rs-du`). Descarga el nuevo `WinRust.exe` (y cualquier programa que una versión publique por separado) y comprueba cada archivo con un manifiesto firmado con la clave del proyecto (una versión manipulada o sin firmar se rechaza); después, el nuevo `WinRust.exe` sustituye los programas instalados que difieran de los que lleva dentro. Solo se sustituyen archivos que ya estén instalados. Un programa en ejecución pasa a la versión nueva la próxima vez que se inicia (al iniciar sesión o reiniciar). Registro: `%ProgramData%\plugin-launcher\install.log` (líneas `autoupdate:`). Para desactivarlo, deshabilita la tarea `WinRust-update` en el Programador de tareas; **Quitar WinRust** la elimina.

**Últimas compilaciones integradas:** cada push a `main` sube los artefactos **`WinRust`** (x64) y **`WinRust-arm64`** en **Actions → `build`**, por si quieres las correcciones antes de la siguiente versión.

**Actualización manual:** descarga el nuevo `WinRust.exe` de la página de versiones, ejecútalo como administrador y pulsa **Actualizar…** en la primera página (aparece cuando al menos un componente instalado difiere del que trae el instalador): los componentes que difieren salen marcados; desmarca lo que deba quedarse como está y pulsa **Actualizar**. Tus ajustes y los valores originales de Windows guardados se conservan.

El instalador está en inglés. En su esquina hay un desplegable de idioma — English, Русский, 日本語, Português (Brasil), 简体中文, Čeština, Español, Deutsch, Français, Türkçe, 繁體中文（台灣）, 한국어, Українська, العربية (un texto sin traducción se muestra en inglés) —; la misma lista está tras el engranaje de la barra (**Configuración de la barra → Idioma**), y rust-settings la tiene en su página Personalización (**Idioma de la interfaz**). La elección se guarda en `%ProgramData%\WinRust\lang.txt` (`en`, `ru`, `ja`, `pt`, `zh`, `cs`, `es`, `de`, `fr`, `tr`, `zh-TW`, `ko`, `uk`, `ar`); todos los programas de WinRust en ejecución cambian en menos de un segundo, sin necesidad de reiniciar (una ventana que genera algunos textos al abrirse, como menús o encabezados de columna, los muestra en el nuevo idioma la próxima vez que se abre).

</details>

## Avisos de los antivirus

Algunos antivirus (Kaspersky, ESET, unos pocos motores de VirusTotal) marcan `WinRust.exe` o eliminan alguno de los programas que desempaqueta. Son conjeturas heurísticas, no una firma de malware conocido. WinRust les parece sospechoso porque:

- el exe todavía no está firmado digitalmente;
- lleva sus programas dentro de un único archivo y los desempaqueta durante la instalación;
- hace lo que tiene que hacer un sustituto del shell: inicia sus programas al iniciar sesión mediante tareas programadas, escucha los atajos con la tecla Win y detiene el Explorador y la Búsqueda de Windows.

Para comprobar lo que has descargado:

- `Get-FileHash WinRust.exe` debe coincidir con el hash del `manifest.txt` de la misma versión (firmado con la clave del proyecto; el actualizador automático comprueba el mismo archivo);
- todo el código fuente está en este repositorio, y la CI compila y prueba cada push.

Si el instalador dice que se ha eliminado un archivo, se lo ha llevado tu antivirus: restáuralo desde la cuarentena y, por favor, notifícalo al fabricante como falso positivo (la mayoría tiene un formulario web para eso).

## Desinstalación

- **Quitar WinRust**, en la primera página del instalador, lo deshace todo: la Búsqueda de Windows, la barra de tareas, el Explorador y los servicios vuelven.
- Sin el instalador (por ejemplo, si el antivirus lo ha eliminado): **Configuración → Aplicaciones → Aplicaciones instaladas → WinRust → Desinstalar** hace lo mismo que Quitar WinRust.
- Un plugin cada vez: `plugin-launcher uninstall <plugin>` (consulta [Línea de comandos](#línea-de-comandos)).
- **Si la pantalla se queda sin barra de tareas ni escritorio:** pulsa Ctrl+Alt+Supr → Administrador de tareas → Ejecutar nueva tarea → `explorer.exe`; después ejecuta el instalador y pulsa Quitar WinRust.

Al desinstalar, `rust-explorer` restaura los valores de inicio de los servicios y el umbral de agrupación de svchost guardados antes de la instalación. Los servicios cuyos ajustes de inicio se cambiaron también vuelven al estado (en ejecución o detenido) registrado antes del cambio. Las instalaciones antiguas solo pueden restaurar los valores que guardaron.

## Qué se instala

<details>
<summary><b>rust-search</b> · Búsqueda de archivos en todas las unidades NTFS, Alt+Espacio</summary>
<br>

Con topbar, Win+R abre su modo Ejecutar: historial, autocompletado de carpetas (Tab), Ctrl+Shift+Enter ejecuta como administrador. Win+S y Win+Q también abren la búsqueda. Filas instantáneas por encima de los archivos: una calculadora (`2+2*2`, Enter copia), herramientas y ajustes de Windows por su nombre, `kill <name>` cierra un programa, los comandos de tus mods. La **tienda de mods** está anclada en la parte superior de Inicio (o escribe `mods`): mods de la comunidad en el lenguaje de mods de WinRust (atajos de teclado, comandos de búsqueda, temporizadores, reacciones a ventanas / batería / portapapeles, widgets en la barra, expansión de texto; aislados en un entorno restringido, con los permisos a la vista antes de instalar), marcados como **✓ Revisado por un moderador de WinRust** cuando se han revisado y firmado ([crea el tuyo](mods/README.md)). Para dejar carpetas fuera de los resultados, anótalas en `%APPDATA%\WinRust\search-exclude.txt`, una por línea: `D:\Builds` (esa carpeta y todo su contenido), `W:` (la unidad entera) o `node_modules` (archivos o carpetas con ese nombre en cualquier parte); la siguiente búsqueda usa el archivo. Para dejar de indexar una unidad, deshabilita su tarea `rs-search-<letter>` en el Programador de tareas (como administrador): reinstalar y actualizar la mantienen deshabilitada. Busca dentro de los archivos con `text:phrase *.rs C:\folder` (las extensiones y la carpeta son opcionales; por defecto, tu perfil de usuario): lee texto sin formato, PDF y documentos de Office, empezando por los modificados más recientemente. No hay indexación en segundo plano: la primera búsqueda lee los archivos y puede tardar minutos (el antivirus analiza cada uno al abrirlo); las siguientes tardan segundos. Lo aprendido se guarda en `%LOCALAPPDATA%\rs-search\content.bin` (unos cientos de MB para cientos de miles de archivos).

**Qué cambia en Windows:** desactiva el servicio Búsqueda de Windows, bloquea SearchHost.exe y oculta el cuadro de búsqueda de la barra de tareas

</details>

<details>
<summary><b>rtaskmgr-win32</b> · Administrador de tareas (se abre con Ctrl+Shift+Esc)</summary>
<br>

**Qué cambia en Windows:** `taskmgr.exe` se redirige a él (el archivo del sistema no se toca). También instala el limpiador de disco **rs-du** (su cuarentena de 30 días la purga en segundo plano la tarea de actualización que se ejecuta cada hora, y `--restore` / `--purge` sin letra de unidad abarcan todas las unidades). La configuración también permite desactivar la confirmación antes de finalizar varios procesos o un árbol de procesos. La página **Velocidad** tiene interruptores opcionales y reversibles: perfiles Juego / Trabajo (detener servicios en segundo plano, cerrar lanzadores o aplicaciones de sincronización y volver a iniciarlos; mientras Juego está activado, los programas en segundo plano que mantienen ocupado un núcleo de la CPU pasan al modo de eficiencia), vaciar la memoria caché en espera (al momento, o automáticamente mientras se ejecuta topbar), mantener discretos los programas minimizados (modo de eficiencia y menor prioridad de memoria mientras se ejecuta topbar, a plena velocidad en cuanto se restaura una ventana), bloquear los procesos del menú Inicio de Windows, widgets y Enlace Móvil, un `winget upgrade` semanal en lugar de actualizadores de terceros, exclusiones de Defender para cachés de compilación y bibliotecas de juegos, NTFS más rápido (sin fecha de último acceso ni nombres 8.3), un archivo hosts que bloquea anuncios, menos trabajo en segundo plano (las aplicaciones de la Store no se ejecutan en segundo plano, sin compartir actualizaciones entre equipos, sin retraso de inicio, los análisis programados de Defender con prioridad baja) y desactivar la seguridad basada en virtualización / integridad de memoria (juegos más rápidos, protección del kernel más débil; pregunta antes). **Inicio** muestra también las tareas de inicio de sesión y de arranque y los servicios de terceros de inicio automático, con cuánto ha retrasado cada uno los últimos arranques (según el propio registro de arranque de Windows). **Qué va lento** muestra el tiempo de los controladores (DPC/interrupciones), las ventanas que no responden, el disco lento y los tiempos de arranque. Al desinstalar, todo vuelve a como estaba

</details>

<details>
<summary><b>topbar</b> · Una barra al estilo de Windows 11: ventanas, reloj, volumen, menús</summary>
<br>

Notificaciones emergentes sin el Explorador; Buscar, Vista de tareas y el engranaje se pueden ocultar; un campo de búsqueda ancho, tamaño del texto y un botón de teclado táctil. Opciones nuevas: la fila de aplicaciones centrada; cada barra muestra solo las ventanas de su monitor; vistas previas al hacer clic cuando hay varias ventanas; PrtSc captura una región; sin selección al pasar el ratón en Alt+Tab ni banner de la tienda. Al hacer clic en una notificación se ve su texto completo, y la lista de redes tiene un botón de VPN. Desde la v0.8.7: vista previa de acoplamiento al arrastrar, Win+flechas sin el Explorador, escritorios virtuales desde el botón Vista de tareas, listas de accesos directos (jump lists) de las aplicaciones, los archivos soltados sobre el botón de una aplicación se abren en ella, icono de VPN y mezclador de volumen en la configuración rápida, un calendario bajo la fecha de la isla, una pregunta antes de bloquear, suspender o apagar, botón de la Papelera de reciclaje y widget de GPU opcionales, tamaño y separación de los iconos de la bandeja. Win+Shift+S abre una barra de herramientas: captura un área, una ventana o la pantalla completa, como imagen o como vídeo; Win+Shift+R inicia y detiene una grabación (MP4 con el sonido del equipo y, si lo activas, el micrófono, en `Videos\Screen Recordings`).

**Qué cambia en Windows:** oculta la barra de tareas original. También instala **reshell** (atajos: Win+Ctrl+1/2/3 y Win+\` cambian de escritorio (Win+1..9 abren los botones de aplicaciones de la barra), Win+D muestra el escritorio, Win+I abre Configuración, Win+E el administrador de archivos; recupera la barra de tareas si la barra falla), **rs-du** y un bloque en tu perfil de PowerShell (`zoxide`, `grep`=rg, `ll`=eza, `cat`=bat; no hace nada si no están). Cuando también está instalado **rust-settings**, **Configuración de la barra** abre la página **Barra superior** dentro de Configuración de WinRust (diseño de 8 tarjetas, vistas previas en directo, editor nativo del Menú de la barra e interruptores para mostrar u ocultar el reloj y el icono de sonido). Sin **rust-settings**, el engranaje (o **Configuración de la barra** en el menú del botón derecho de la barra) abre la ventana de configuración independiente con las secciones a la izquierda: Tema y colores (el estilo, cualquier color de la barra y de las ventanas de WinRust, la opacidad de la barra), Aspectos guardados (guarda tus propios aspectos y alterna entre ellos), posición y tamaño (borde inferior / superior / izquierdo / derecho, ocultación automática, tamaño de la barra, de los iconos y del texto), botones de la barra (centrados o en el extremo izquierdo como en Windows 10, Inicio en la esquina del extremo izquierdo, qué botones se muestran), ventanas y notificaciones (acoplamiento, mosaico, una barra en cada monitor, Alt+Tab), Idioma y Restablecer; los cambios se aplican al momento y el teclado también funciona (flechas, Enter, Tab, Esc). Los botones de aplicaciones se reordenan arrastrándolos. Además: Inicio agrupa las aplicaciones según su carpeta del menú Inicio (las ancladas quedan arriba y el resto sigue en la lista); con el campo de búsqueda ancho activado, escribes directamente en él y los resultados se abren encima; widgets integrados de CPU y memoria; la barra de cada monitor adicional puede mostrar sus propios iconos de la bandeja; un clic central mientras arrastras una ventana la envía al monitor siguiente. También instala [View Bar Spotify](plugins/view-bar-spotify/README.md), un widget en la barra con lo que se está reproduciendo (`viewbar` lo abre, `viewbar off` lo cierra).

</details>

<details>
<summary><b>rust-explorer</b> · Un administrador de archivos con pestañas, y el escritorio</summary>
<br>

Papelera de reciclaje, WSL y OneDrive en el panel izquierdo; Abrir en Terminal / VS Code; opcionalmente, todas las carpetas en una sola ventana; los archivos se copian hacia y desde teléfonos. Pantalla completa con F11, rehacer con Ctrl+Y, eliminación a la Papelera de reciclaje en segundo plano, listas de recursos compartidos `\\server`, anclado de carpetas de red, guardado y restauración de la disposición de los iconos del escritorio, menús al arrastrar con el botón derecho (con confirmación para la Papelera de reciclaje y los ejecutables) y avisos para desbloquear con BitLocker las unidades bloqueadas.

**Qué cambia en Windows:** las carpetas y unidades se abren en él; **el Explorador deja de ser el shell** (vuelve por sí solo si topbar falla). En instalaciones nuevas, ajusta la configuración de inicio de InventorySvc y DoSvc y el umbral de agrupación de svchost, cuando es posible hacer copia de sus valores. Su propio sistema de copia (varios archivos a la vez en SSD, sin búfer para los archivos grandes, progreso en la línea de estado) y, en el menú del botón derecho, **Comprimir en ZIP** (todos los núcleos) / **Extraer aquí** (ZIP y 7z), con nuestro propio motor ZIP; un `.zip` se abre como una carpeta (explorar, copiar fuera, abrir archivos desde él). «Mostrar en la carpeta» desde otros programas selecciona el archivo (en las carpetas habituales: Descargas, Documentos, Escritorio, Imágenes, Música, Vídeos y las ancladas, también cuando no hay ninguna ventana abierta); los botones atrás / adelante del ratón funcionan; haz clic derecho en el escritorio para ocultar o redimensionar sus iconos y textos, o para Configuración de pantalla y Personalizar; los menús del escritorio y de las carpetas también abren cmd o PowerShell como administrador en esa carpeta; los teléfonos y las cámaras aparecen en Portable devices (explorar, abrir archivos). Requiere topbar

</details>

<details>
<summary><b>rust-explorer-app</b> · Solo el administrador de archivos rust-explorer, junto a la barra de tareas normal de Windows («WinRust Explorer» en Inicio); no necesita topbar</summary>
<br>

**Qué cambia en Windows:** nada, aparte del archivo y un acceso directo

</details>

<details>
<summary><b>wiztree</b> · Un mapa del uso del disco («WinRust Disk» en Inicio)</summary>
<br>

**Qué cambia en Windows:** nada, aparte del archivo y un acceso directo

</details>

<details>
<summary><b>photoview</b> · Un visor de fotos rápido</summary>
<br>

**Qué cambia en Windows:** se añade a «Abrir con» (no pasa a ser el predeterminado)

</details>

<details>
<summary><b>wintools</b> · Bloc de notas, Calculadora, Editor del Registro, Visor de eventos, Administrador de dispositivos, Administración de discos, reproductor multimedia y ventanas de notificación propios</summary>
<br>

La Administración de discos formatea, cambia el tamaño, crea y elimina solo volúmenes que no sean del sistema; las notificaciones muestran solo las suyas

**Qué cambia en Windows:** siguen el estilo de WinRust elegido. Sustituye el Bloc de notas, la Calculadora, regedit, el Visor de eventos, el Administrador de dispositivos, la Administración de discos y el Reproductor de Windows Media mediante IFEO; al desinstalar vuelven

</details>

<details>
<summary><b>rust-settings</b> · Configuración en Rust</summary>
<br>

Configuración en Rust: pantalla (resolución, frecuencia de actualización), sonido (volumen), plan de energía y espacio en las unidades, volumen y elección de dispositivo por aplicación, luz nocturna, ajustes de **Barra superior** (cuando `topbar` está instalado), disposición de las pantallas arrastrándolas, adaptadores de red, Wi-Fi en cada adaptador (contraseña o 802.1X), VPN y proxy, punto de acceso móvil (nombre, contraseña), Bluetooth, aplicaciones, Windows Update, limpieza de disco, tema, resumen de atajos, acerca de. La página **Menú contextual** desactiva lo que los programas añaden a ese menú (reversible; se aplica al reiniciar el administrador de archivos). Transferencia de archivos por Bluetooth, datos recibidos y enviados por adaptador, y programas con tamaño y fecha de instalación. La página **Seguridad** muestra el estado del antivirus y del firewall, ejecuta un análisis rápido, completo o de una carpeta, actualiza las definiciones de virus y lista las detecciones recientes y el estado de SmartScreen, la integridad de memoria, el arranque seguro y el TPM; para desactivar la protección se abre la propia ventana de Windows. **Fondos animados:** la página Personalización muestra tus suscripciones de vídeo de Wallpaper Engine y reproduce una detrás de los iconos del escritorio (por pantalla, con volumen, velocidad, rellenar o ajustar, y pausa en juegos y pantalla completa); las escenas y los fondos web no se reproducen. También tus propios vídeos (**Añadir un vídeo…**).

**Terminal con el aspecto de WinRust:** un interruptor en Personalización da a cmd y PowerShell en Windows Terminal los colores de tu estilo y hace que cmd se abra con el logotipo y un resumen del sistema (mediante su valor AutoRun; al apagar el interruptor se quita).

**Qué cambia en Windows:** nada, aparte del archivo y un acceso directo. Win+I y los menús de la barra abren esta ventana en lugar de la Configuración de Windows (solo unas pocas páginas poco habituales siguen abriendo las del sistema)

</details>

<details>
<summary><b>rust-shortcuts</b> · Configuración de atajos de teclado (<code>WinRust Shortcuts</code> en el menú Inicio)</summary>
<br>

Configuración de atajos de teclado (`WinRust Shortcuts` en el menú Inicio): consulta y personaliza en el registro los atajos globales y de ventana de las 6 herramientas de WinRust (`rust-search`, `topbar`, `rust-explorer`, `rtaskmgr-win32`, `photoview`, `wiztree`), con grabación de teclas, comprobación de conflictos, recarga en caliente y restablecimiento de los valores predeterminados. Quedan excluidas a propósito de `%APPDATA%\WinRust\shortcuts.txt`: las teclas estándar de Windows, de los cuadros de diálogo y del shell del sistema (`Ctrl+C`/`X`/`V`/`A`, `Esc`, `Shift+Delete`, `Alt+Tab`, `Win+1..9`, etc.), `wintools`, `rust-settings` y los atajos de los mods de `rust-search`.

**Qué cambia en Windows:** nada, aparte del archivo, un acceso directo y `%APPDATA%\WinRust\shortcuts.txt`.

</details>

<details>
<summary><b>debloat</b> · Desactiva: telemetría (también sus tareas programadas), diagnósticos, Copilot, Recall, anuncios de Inicio, Edge en segundo plano</summary>
<br>

**Qué cambia en Windows:** servicios, tareas programadas y directivas del registro; los valores anteriores se guardan y se restauran al desinstalar. **Solo desde la línea de comandos:** `install debloat --yes`

</details>

<details>
<summary><b>purge</b> · Quita la basura preinstalada como hace Tiny11 · <b>IRREVERSIBLE, no se puede deshacer</b></summary>
<br>

Quita la basura preinstalada como hace Tiny11: Clipchamp, Noticias, El tiempo, superposiciones de Xbox, Cortana, Widgets, Skype y más, además de tareas de telemetría

**Qué cambia en Windows:** **IRREVERSIBLE, no se puede deshacer.** Las aplicaciones se quitan para todos los usuarios y de la imagen; la Store, Configuración, Inicio y los runtimes se conservan. Ejecuta primero `purge.exe`: solo muestra la lista. **Solo desde la línea de comandos:** `install purge --yes` (OneDrive, Edge y aplicaciones de uso diario como Outlook y Teams: `purge.exe --apply --onedrive --edge --all`)

</details>

En el escritorio de WinRust, haz clic derecho en un espacio vacío y activa **Usar el tema de WinRust para los menús de iconos** para que el primer nivel de los menús contextuales de los iconos coincida con el aspecto activo. Está desactivado de forma predeterminada y se aplica la próxima vez que abras un menú. Los comandos del shell y los submenús de extensiones conservan su comportamiento nativo; las extensiones que dibujan sus propios elementos los siguen dibujando.

Todos los cambios, salvo `purge`, son reversibles: al desinstalar se restauran los valores que había antes.

## Estilos

El engranaje del extremo izquierdo de la barra abre **Configuración de la barra**; un estilo elegido en su página **Tema** se aplica al momento a la barra, al administrador de archivos (rust-explorer) y a la ventana de búsqueda (Alt+Espacio):

<table>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/normal.webp" alt="Normal"><br><b>Normal</b><br><sub>Azul de Windows 11, con la barra abajo</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/terminal.webp" alt="Terminal"><br><b>Terminal</b><br><sub>Verde sobre negro, Consolas, esquinas rectas</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/dock.webp" alt="Dock flotante"><br><b>Dock flotante</b><br><sub>Una barra en forma de píldora en el centro; las ventanas maximizadas ocupan toda la pantalla, el dock se desliza para apartarse de ellas y vuelve en el borde inferior</sub></td>
</tr>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/tiling.webp" alt="Mosaico"><br><b>Mosaico</b><br><sub>Una barra fina arriba, acento ámbar, redondeada como Normal; «Organizar en mosaico las ventanas abiertas» coloca las ventanas abiertas una al lado de otra</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/road.webp" alt="Camino blanco"><br><b>Camino blanco</b><br><sub>Marfil claro con oro: tenues triángulos low-poly, algunos perfilados en oro, detrás de la barra, sus paneles y rust-settings</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/ruby.webp" alt="Rubí"><br><b>Rubí</b><br><sub>Granate profundo con un acento rubí vivo: un degradado suave de arriba abajo con un brillo tenue, detrás de la barra y sus paneles</sub></td>
</tr>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/win98.webp" alt="Windows 98"><br><b>Windows 98</b> (BETA)<br><sub>Gris clásico con acento azul marino, esquinas rectas, Tahoma. Biseles 3D en la barra y el Explorador</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/win7.webp" alt="Windows 7"><br><b>Windows 7</b><br><sub>Azul cristal al estilo Aero con texto blanco</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/win11-light.webp" alt="Windows 11 claro"><br><b>Windows 11 claro</b><br><sub>Los grises claros de Windows 11 con acento azul</sub></td>
</tr>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/win11-dark.webp" alt="Windows 11 oscuro"><br><b>Windows 11 oscuro</b><br><sub>Los grises oscuros de Windows 11 con acento azul claro</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/oxid.webp" alt="Oxid"><br><b>Oxid</b> (BETA; por <a href="https://github.com/bloodyhill">@bloodyhill</a>)<br><sub>Dock y paneles Liquid Glass renderizados en la GPU; el cristal se puede desactivar</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/sakura.webp" alt="Sakura"><br><b>Sakura</b><br><sub>Rosa pálido con un degradado suave de rosa a lila</sub></td>
</tr>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/lagoon.webp" alt="Laguna"><br><b>Laguna</b><br><sub>Verde azulado profundo con un degradado de verde a azul</sub></td>
</tr>
</table>

<details>
<summary><b>Aspectos guardados, archivos de temas y transparencia de las vistas previas</b></summary>

La ventana de configuración también establece la posición de la barra (abajo, arriba, izquierda o derecha: una barra lateral muestra solo iconos y los paneles se abren junto a ella), el tamaño de los iconos y la ocultación automática. Win+Alt+T organiza en mosaico las ventanas abiertas.

Para que el aspecto cambie junto con Windows, abre **Aspectos guardados → Seguir a Windows** y elige un aspecto guardado tanto para **Claro** como para **Oscuro**. WinRust usa el modo de **aplicación** de Windows, incluso cuando Windows usa modos distintos para las aplicaciones y el sistema. **Usar el aspecto fijo** restaura tus ajustes manuales anteriores. Elegir un tema o aplicar un aspecto directamente también sale del cambio automático.

El archivo opcional `%ProgramData%\WinRust\windows-looks.txt` contiene `light=<saved look name>` y `dark=<saved look name>`, uno por línea. Si la pareja está incompleta o se ha borrado un aspecto, se sigue usando la apariencia fija. Cambiar de modo en Windows no escribe en los aspectos guardados ni en los archivos de apariencia manual.

La elección se guarda en `%ProgramData%\WinRust\style.txt`.

Para tener un dock flotante verde azulado, añade las dos líneas de [Mist Teal](assets/themes/mist-teal.txt) a `%ProgramData%\WinRust\themes.txt` (un archivo de texto UTF-8). Abre **Configuración de la barra → Aspectos guardados** y elige **Mist Teal Light** o **Mist Teal Dark**.

[Resource colors](assets/themes/resource-colors.txt) añade diez más de la misma forma: **Resource Blue**, **Purple**, **Green**, **Amber** y **Red**, cada uno en Light y Dark. Hay un color para cada recurso de un PC: CPU, memoria, disco, red y GPU. Dan color a la barra, el administrador de archivos, la búsqueda y herramientas como el Bloc de notas y la Calculadora; el Administrador de tareas conserva sus propios colores. Para crear un aspecto propio, copia una línea y cambia su nombre y los valores `RRGGBB`.

Activa **Fondo transparente de la vista previa** en la configuración de la barra (sección de transparencia) para que los bordes de las vistas previas de ventanas de Alt+Tab y de la barra de tareas sean translúcidos. Las tarjetas de ventana, los títulos y las miniaturas en directo siguen siendo opacos. Esta opción está desactivada de forma predeterminada y es independiente de **Opacidad de la barra**.

</details>

## Mediciones

Mediciones puntuales en un solo equipo (Windows 11 IoT Enterprise 10.0.26300, RTX 4060 Laptop, NTFS). Tómalas como órdenes de magnitud, no como cifras de laboratorio.

<p align="center"><img src="docs/screenshots/benchmark.webp" alt="Gráfico de mediciones de WinRust: búsqueda de archivos 185× más rápida, compresión ZIP 64× más rápida, 8× menos memoria del shell y ventanas de carpeta 7× más rápidas que Windows" width="100%"></p>

| Qué | Windows | WinRust | Diferencia |
|---|---:|---:|---:|
| Búsqueda de archivos en todo C: (`dir /s` frente a rust-search) | 8340 ms | 45 ms | **185×** |
| Abrir una ventana de carpeta | 420 ms | 60 ms | **7×** |
| Memoria del shell (cuatro procesos del shell frente a explorer.exe) | 366 MB | 46 MB | **8×** |
| Comprimir 5000 archivos en un ZIP | 48.4 s | 0.75 s | **64×** |

En resumen: **entre un 61 y un 99% más rápido o más pequeño en las pruebas de tamaño y velocidad; igual en CPU en reposo y al copiar un archivo grande.**

<details>
<summary><b>Todas las filas de las mediciones, salvedades y carga en segundo plano</b></summary>

| Qué | Windows | WinRust | Diferencia |
|---|---|---|---|
| Búsqueda de archivos (rust-search en todo C: frente a `dir /s` en una carpeta) | 8340 ms | 45 ms | **185×** · 99.5% más rápido |
| Lo mismo frente a `Get-ChildItem -Recurse` | 16200 – 28600 ms | 45 ms | **360–636×** · 99.7–99.8% más rápido |
| Abrir una ventana de carpeta (rust-explorer, mediana de 5 ejecuciones) | 420 ms | 60 ms | **7×** · 86% más rápido |
| Memoria del shell (topbar + rust-explorer + rs-shell + reshell frente a explorer.exe) | 366 MB | 46 MB | **8×** · 87% menos |
| Lo mismo, más el índice de búsqueda (53 MB) | 366 MB | 99 MB | **3.7×** · 73% menos |
| Tamaño del binario del administrador de archivos (ahora con ZIP y 7z dentro) | 3280 KB | 1284 KB | **2.6×** · 61% más pequeño |
| Tamaño del binario del administrador de tareas | 5791 KB | 1186 KB | **4.9×** · 80% más pequeño |
| CPU en reposo de la barra (topbar tras la optimización, % de un núcleo) | 0.00–0.10% (explorer) | 0.05–0.10% | a la par del Explorador |
| Copiar 5000 archivos pequeños, ~160 MB (rust-explorer: IFileOperation, el motor del Explorador, frente a su propio sistema de copia) | 16.3 s | 2.3 s | **7×** · 86% más rápido |
| Copiar un archivo de 1 GB (lo mismo) | 0.58 s | 0.60 s | igual |
| Comprimir esos mismos 5000 archivos en ZIP (`Compress-Archive` frente a Comprimir en ZIP de rust-explorer) | 48.4 s | 0.75 s | **64×** · 98% más rápido |

En resumen: **entre un 61 y un 99% más rápido o más pequeño en las pruebas de tamaño y velocidad; igual en CPU en reposo y al copiar un archivo grande.** Salvedades: rs busca en un índice MFT ya construido (a cambio paga 53 MB de memoria), mientras que `dir` y PowerShell recorren el disco desde cero; explorer.exe seguía en ejecución con sus ventanas durante la prueba, así que el ahorro de memoria está algo sobrestimado; no se compararon la Búsqueda de Windows ni el Administrador de tareas original. Las pruebas de copia y ZIP (`cargo test -p rust-explorer --release bench -- --ignored`) fueron ejecuciones únicas sobre datos recién escritos, por lo que ambas partes leyeron de la caché en memoria; nuestro ZIP fue algo mayor (0.9 MB frente a 0.7 MB) porque cada archivo se comprime en su propio núcleo.

### Carga en segundo plano

Los programas que se quedan en ejecución, antes y después de la reescritura basada en eventos de la v0.5.7, en el mismo equipo: tiempo de CPU usado durante 60 s con el escritorio inactivo (el `TotalProcessorTime` del proceso), memoria privada e identificadores abiertos. «Antes» es la compilación que estaba instalada justo antes de la reescritura.

| Programa | CPU en reposo antes | CPU en reposo después | Memoria privada antes | después | Identificadores antes | después |
|---|---|---|---|---|---|---|
| topbar | 6.3 ms/s (0.63% de un núcleo) | 0.5 ms/s (0.05%) | 9.2 MB | 7.7 MB | 459 | 426 |
| rs-launcher (Alt+Espacio, oculto) | 6.3 ms/s (0.63%) | 0 | 12.7 MB | 1.4 MB | 800 | 110 |
| rs-shell | 2.1 ms/s (0.21%) | 0 | 1.2 MB | 1.3 MB | 95 | 102 |
| rs (servicio de índice de búsqueda) | 0 | 0.26 ms/s | 59.6 MB | 56.7 MB | 70 | 70 |

Qué cambió: la barra sigue los eventos de las ventanas en lugar de enumerarlas todas dos veces por segundo, y dibuja su fondo una sola vez en lugar de en cada fotograma; rs-launcher ya no actualiza toda la lista de procesos cada 2 s; rs-shell dejó de iniciar reg.exe y de tomar instantáneas de los procesos. La fila de CPU en reposo de la tabla anterior se midió de otra manera, antes de este trabajo.

</details>

## Comunidad

<p align="center">
  <a href="https://discord.gg/5H4r7kBsxP"><img src="https://img.shields.io/badge/Discord-WinRust%20community-5865F2?style=for-the-badge&logo=discord&logoColor=white" alt="Discord" height="42"></a>
</p>
<p align="center">Preguntas, ayuda, ideas y configuraciones propias: conversa con otros usuarios y con el desarrollador, en inglés y en ruso.</p>

- **¿Has encontrado un error o quieres una función?** [Abre una incidencia](https://github.com/HuhDept/WinRust/issues/new). Indica tu versión de Windows y qué plugins tienes instalados; si interviene el instalador, adjunta el final de `%ProgramData%\plugin-launcher\install.log`. Sirve tanto en inglés como en ruso.
- **Las solicitudes de incorporación de cambios (pull requests) son bienvenidas.** Una corrección o una función por PR, compilada y probada (`cargo test --workspace`). Los PR grandes que mezclan muchos cambios son difíciles de revisar y se cierran.
- **Las traducciones** viven en el código: las macros `t!` / `tf!` en `common/`. Un idioma nuevo implica añadirlo allí y en todos los textos.

## Historial de estrellas

<p align="center">
  <a href="https://star-history.com/#HuhDept/WinRust&amp;Date">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=HuhDept/WinRust&amp;type=Date&amp;theme=dark">
      <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=HuhDept/WinRust&amp;type=Date">
      <img alt="Gráfico del historial de estrellas de HuhDept/WinRust" src="https://api.star-history.com/svg?repos=HuhDept/WinRust&amp;type=Date" width="100%">
    </picture>
  </a>
</p>

## Colaboradores

<p align="center">Gracias a todas las personas que ayudan a construir WinRust.</p>
<p align="center">
  <a href="https://github.com/HuhDept/WinRust/graphs/contributors">
    <img src="https://contrib.rocks/image?repo=HuhDept/WinRust" alt="Colaboradores de WinRust">
  </a>
</p>

## Para desarrolladores

### Cómo encajan las piezas

```mermaid
flowchart LR
  installer["WinRust.exe<br/>plugin-launcher"]

  subgraph shell["Shell"]
    topbar["topbar"]
    reshell["ReShell"]
    explorer["rust-explorer"]
    rsshell["rs-shell"]
    search["rust-search"]
    launcher["rs-launcher"]
    oxid["oxid-settings"]
    spotify["view-bar-spotify"]
  end

  subgraph tools["Apps and tools"]
    taskmgr["rtaskmgr-win32"]
    rsdu["rs-du"]
    wiztree["wiztree"]
    photoview["photoview"]
    wintools["wintools"]
    settings["rust-settings"]
    wallpaper["rs-wallpaper"]
    shortcuts["rust-shortcuts"]
  end

  installer --> topbar
  installer --> explorer
  installer --> search
  installer --> taskmgr
  installer --> wintools
  installer --> settings
  installer --> shortcuts
  installer --> wiztree
  installer --> photoview

  topbar --> reshell
  topbar --> rsdu
  topbar --> oxid
  topbar --> spotify
  explorer --> rsshell
  search --> launcher
  taskmgr --> rsdu
  settings --> wallpaper
```

Todos los componentes van incrustados en el único instalador y se instalan en orden de dependencias. Cada plugin guarda los valores de Windows que cambia, para que al desinstalar se puedan restaurar.

### Estructura

```
src/            the installer (plugin-launcher.exe)
  main.rs         the plugin table PLUGINS: name, texts, install/uninstall pair, icon
  install/        what each plugin changes and how it is undone (one file per plugin)
  cli.rs, ui.rs   the command line and the window; both call the same install functions
common/         winrust-common: language switch (t!/tf!: 14 languages), UI styles and palettes, reg.exe output parser, NTFS MFT reader
plugins/        sources of every plugin, each its own crate
ReShell/        reshell (desktop hotkeys, topbar safety net), ships with topbar
payload.txt     the exes embedded into the installer, and where the build puts them
payload/        those exes once built (not in git)
scripts/        build, update, release
```
Todo es un único espacio de trabajo de cargo (un solo `Cargo.lock`, todos los exe en `target\release`). `plugins/rust-search` se compila por separado porque necesita `panic = "unwind"` (consulta `Cargo.toml`).

### Añadir un idioma

`t!("русский", "english", ja: "日本語", pt: "português", zh: "中文", ko: "한국어", uk: "українська")` y `tf!(…)` devuelven cada texto en el idioma actual. El ruso y el inglés son obligatorios; los demás son opcionales (`ja:`, `pt:`, `zh:`, `cs:`, `es:`, `de:`, `fr:`, `tr:`, `tw:`, `ko:`, `uk:`, `ar:`) y, si faltan, se muestra el texto en inglés. Los idiomas son el enum `Lang` de `common/src/i18n.rs`.

### Compilación

Necesita Windows x64 y Rust estable (1.95+) con la cadena de herramientas MSVC.
```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-all.ps1
```
Resultado: `target\release\plugin-launcher.exe`, con todos los plugins dentro. Cierra antes cualquier instalador en ejecución. Pruebas: `cargo test --workspace` (y `cargo test` en `plugins\rust-search`). La CI ejecuta lo mismo en cada push, tanto para x64 como para ARM64 (`.github/workflows/build.yml`).

| Script | Qué hace |
|---|---|
| `build-all.ps1` | todo: plugins → `payload\` → instalador |
| `build-plugins.ps1` | solo los plugins → `payload\` (sin recompilar el instalador) |
| `update-plugin.ps1 <plugin>` | recompila y reinstala un plugin instalado sin recompilar el instalador (pide permisos de administrador mediante UAC) |
| `user-mode.ps1`, `dev-update.ps1` | modo desarrollador: ejecuta topbar, rust-explorer, rs-shell y reshell desde `%LOCALAPPDATA%` por encima del Explorador y sustitúyelos sin permisos de administrador |
| `check.ps1` | clippy y pruebas de los tres proyectos; las notas para agentes de programación están en [AGENTS.md](AGENTS.md) |
| `bench.ps1` | las mediciones de la búsqueda y del Administrador de tareas |
| `publish.ps1`, `release.ps1` | commit y push; versión de GitHub con `WinRust.exe` |

### Línea de comandos

Desde un terminal **con permisos de administrador**:
```
plugin-launcher list
plugin-launcher install <plugin>... --yes (one or more names, or `all` for the default components; without --yes it only prints warnings)
plugin-launcher install <plugin>...|all --dry-run --json
plugin-launcher update <plugin>|all        (reinstall from payload\ in a cargo target\release build)
plugin-launcher uninstall <plugin>
plugin-launcher rollback --yes           (remove everything)
plugin-launcher try [minutes]            (the bar for 15 min from a temporary folder, then everything as it was)
plugin-launcher autoupdate               (one update check now: what the WinRust-update task runs)
```

Antes de instalar, ejecuta `plugin-launcher install rust-explorer topbar --dry-run --json`. Imprime en stdout un objeto JSON con una matriz `components`. Cada entrada tiene un `order` que empieza en uno, un `name` y un `warning`. Por ejemplo, `topbar` aparece antes que `rust-explorer` aunque lo nombres en segundo lugar. Este es el orden en el que `install` considera los componentes seleccionados. Una instalación real omite los componentes ya instalados. La vista previa no toca ni la configuración ni los archivos, incluido el idioma del instalador. Usa ambos indicadores sin `--yes` ni `--lang`.

Para incluir `rust-explorer` en una instalación en bloque desde cero, ejecuta `plugin-launcher install all rust-explorer --yes`. Si `topbar` ya está instalado, puedes instalar `rust-explorer` por sí solo.
Varios plugins en un mismo comando se instalan en el orden de la tabla (topbar antes que rust-explorer); si uno falla, no detiene al resto. Códigos de salida: 0 éxito, 1 error (ha fallado al menos un plugin), 2 argumentos incorrectos o falta `--yes`. Sin argumentos se abre la ventana. Registro de instalación: `%ProgramData%\plugin-launcher\install.log`.

### Compatibilidad con el escritorio nativo

Para motores de fondos de pantalla y organizadores del escritorio que necesitan el escritorio del Explorador de Windows,
la superposición admite un [modo de escritorio nativo](docs/native-desktop.md) opcional.
Conserva la barra de tareas y las herramientas de WinRust mientras Windows se encarga de los iconos y menús del escritorio.

### Añadir un plugin

1. Un crate en `plugins/<name>`, añadido a `members` en el `Cargo.toml` raíz.
2. Una línea en `payload.txt`.
3. `src/install/<name>.rs` con un par de funciones de instalación y desinstalación (y una línea `mod` en `src/install/mod.rs`). Guarda los valores originales antes de cambiar nada, para que al desinstalar se puedan restaurar.
4. Una entrada en `PLUGINS` (`src/main.rs`). La ventana, su altura y la línea de comandos la recogen por sí solas.

## WinRust Store

WinRust no guarda datos de los proyectos: cada proyecto distribuye su propio `winrust.toml`, sus contenidos multimedia y sus descargas, y WinRust solo mantiene un índice de proyectos aprobados y hashes de archivos. Las aprobaciones quedan fijadas a un commit más un hash SHA-256 (incluidas las imágenes). La instalación se hace por usuario, nunca como administrador. Consulta `docs/store.md` para la especificación completa y `docs/examples/winrust.toml` para un manifiesto de ejemplo.

## Licencia

Con licencia [MIT](LICENSE-MIT) o [Apache-2.0](LICENSE-APACHE), a tu elección.

---

<p align="center">
  <img src="assets/logo.svg" alt="" width="42"><br>
  <sub>Hecho con Rust · <a href="https://discord.gg/5H4r7kBsxP">Discord</a> · <a href="https://github.com/HuhDept/WinRust/issues/new">Informar de un error</a> · Dale una estrella al repositorio si WinRust te resulta útil</sub>
</p>
