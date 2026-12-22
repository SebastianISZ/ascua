<div align="center">

<img src="marca/ascua-256.png" alt="Ascua" width="112">

# Ascua

Personaliza la barra de tareas, controla el sonido y el micrófono, y mira cómo va tu equipo. Un solo programa pequeño para Windows, sin anuncios, sin cuentas y sin rastreo.

<b>Español</b> · <a href="docs/README.en.md">English</a> · <a href="docs/README.pt.md">Português</a>

<a href="https://github.com/SebastianISZ/ascua/releases/latest/download/Ascua-Setup.exe"><img src="docs/imagenes/es/descargar.png" alt="Descargar para Windows" height="52"></a>

[Versión portátil (ZIP)](https://github.com/SebastianISZ/ascua/releases/latest/download/Ascua-portable.zip) · [Todas las versiones](https://github.com/SebastianISZ/ascua/releases)

</div>

![Escritorio con Ascua: panel de monitoreo, barra de tareas en islas y mezclador de sonido](docs/imagenes/es/escritorio.webp)

<p align="center"><sub>Ventanas reales de Ascua sobre un escritorio de muestra, con datos inventados.</sub></p>

## ¿Qué es Ascua?

Ascua es una aplicación gratuita para Windows que reúne en un solo lugar lo que normalmente pide tres programas: cambiar el aspecto de la barra de tareas, ajustar el volumen de cada aplicación y ver en el escritorio cómo está funcionando el equipo. Se controla desde el zorro que queda junto al reloj.

## ¿Para qué sirve?

- **Barra de tareas.** Ocho estilos: normal, transparente, vidrio, sólido, islas, píldoras, flotante y pestañas. Los que la recortan llevan un borde fino. Tiene tres niveles de transparencia, puede ocultarse mientras no la usas y, si tu Windows lo permite, va abajo, arriba o a un lado.
- **Isla dinámica.** Una píldora con la hora que se abre al acercar el ratón: volumen, música, micrófono, calendario, clima, temporizador, recordatorios, estado del equipo, un estante para archivos y capturas, un portapapeles y un traductor que traduce mientras escribes y corrige las erratas antes. También enseña el volumen cuando cambia.
- **Mirador.** Panel en el escritorio con hora, procesador, memoria, gráfica, todos los discos, red, batería y los programas que más gastan. Lo pones donde quieras, en tres tamaños, y puede dibujar el último minuto.
- **Sonido y micrófono.** Dos iconos junto al reloj. Uno abre el volumen de cada aplicación; el otro dice quién usa tu micrófono y lo silencia para todas o para una.
- **Apariencia.** Tema claro, oscuro o el de Windows, y el color de tu fondo de pantalla o el que elijas.
- **Perfiles.** Guarda hasta tres formas de tener Ascua, por ejemplo Trabajo y Juego, y cambia con un clic.
- **Avisos y atajos.** Una notificación si el equipo se calienta o un disco se llena, y atajos de teclado. Vienen apagados.
- **Ahorro.** Se detiene sola cuando algo la tapa o hay un juego a pantalla completa.

## Las ventanas

<table>
<tr><td width="50%" align="center"><img src="docs/imagenes/es/isla.webp" alt="La isla dinámica: controles, traductor, estante y clima" width="100%"><br><sub>La isla dinámica: controles, traductor, estante y clima</sub></td><td width="50%" align="center"><img src="docs/imagenes/es/barra.webp" alt="La barra de tareas: ocho estilos, posición y transparencia" width="100%"><br><sub>La barra de tareas: ocho estilos, posición y transparencia</sub></td></tr>
<tr><td width="50%" align="center"><img src="docs/imagenes/es/piezas.webp" alt="Panel, mezclador y menú del zorro" width="100%"><br><sub>Panel, mezclador y menú del zorro</sub></td><td width="50%" align="center"><img src="docs/imagenes/es/temas.webp" alt="Tema claro y oscuro" width="100%"><br><sub>Tema claro y oscuro</sub></td></tr>
<tr><td align="center"><img src="docs/imagenes/es/perfiles.webp" alt="Perfiles" width="100%"><br><sub>Perfiles</sub></td><td align="center"><img src="docs/imagenes/es/avisos.webp" alt="Avisos y atajos" width="100%"><br><sub>Avisos y atajos</sub></td></tr>
<tr><td align="center"><img src="docs/imagenes/es/general.webp" alt="Idioma, arranque y privacidad" width="100%"><br><sub>Idioma, arranque y privacidad</sub></td><td align="center"><img src="docs/imagenes/es/instalador.webp" alt="El instalador" width="100%"><br><sub>El instalador</sub></td></tr>
</table>

## Idiomas

Español, inglés y portugués. Usa el idioma de Windows, y puedes cambiarlo en **General**.

## Descargas

| Archivo | Para qué sirve |
| :--- | :--- |
| [`Ascua-Setup.exe`](https://github.com/SebastianISZ/ascua/releases/latest/download/Ascua-Setup.exe) | **Instalador para Windows. Es el que necesita casi todo el mundo.** |
| [`Ascua-portable.zip`](https://github.com/SebastianISZ/ascua/releases/latest/download/Ascua-portable.zip) | Los archivos del programa sin instalar: descomprime y abre `ascua.exe`. |
| [`SHA256SUMS.txt`](https://github.com/SebastianISZ/ascua/releases/latest/download/SHA256SUMS.txt) | Huellas para comprobar que la descarga está intacta. |

## Instalar

1. Descarga [**Ascua-Setup.exe**](https://github.com/SebastianISZ/ascua/releases/latest/download/Ascua-Setup.exe) y ábrelo.
2. Acepta la licencia, pulsa **Instalar** y da el permiso que pide Windows.
3. Busca el zorro junto al reloj. Si no aparece, está en la flecha de iconos ocultos. ¿No ves el del sonido o el del micrófono? En los ajustes, **Sonido y micrófono**, pulsa **Dejarlos en la barra**.

> [!NOTE]
> **Windows puede mostrar «Windows protegió su PC» o «Editor desconocido».** Pasa con los programas nuevos que no tienen un certificado comercial de pago. Si lo descargaste de esta página, pulsa **Más información** y luego **Ejecutar de todas formas**. Puedes comprobar el archivo con las huellas de `SHA256SUMS.txt`:
>
> `Get-FileHash .\Ascua-Setup.exe`

El mismo archivo sirve para actualizar y conserva tus ajustes. Para quitarla: Configuración, Aplicaciones, Ascua, Desinstalar. ¿Prefieres no instalar nada? Usa la [versión portátil](https://github.com/SebastianISZ/ascua/releases/latest/download/Ascua-portable.zip).

## Requisitos

- Windows 11 de 64 bits. También se instala en Windows 10 (versión 2004 o posterior), pero ahí no se ha probado.
- Se ha probado en un solo equipo de escritorio, con procesador AMD y un monitor. La batería y el segundo monitor están programados, pero sin probar.
- La temperatura y el ventilador leídos de la placa solo se ofrecen en placas ASUS con el chip NCT6798D. Se activan en **Rendimiento** y Windows pide permiso.

## Privacidad y seguridad

- No necesita cuenta y no te rastrea. Tus ajustes y recordatorios se quedan en tu equipo.
- Solo usa internet para el clima y el traductor, que vienen apagados. El clima envía a Open-Meteo la ciudad que escribes y su ubicación. El traductor envía a MyMemory (mymemory.translated.net), que guarda los textos que recibe, lo que escribas o pegues en él.
- No instala controladores, no modifica otros programas y solo lee los sensores: nunca escribe en ellos.
- Escrita en Rust sin bibliotecas de terceros. El código está aquí para que cualquiera lo revise.

## Hecho con

| Parte | Tecnología |
| :--- | :--- |
| Programa, panel e instalador | **Rust** (edición 2021), sin bibliotecas externas |
| Ventanas y dibujo | API de Windows: Win32, GDI y DWM |
| Sonido y lecturas del equipo | Core Audio, PDH y WMI, de Windows |
| Clima | Datos de [Open-Meteo](https://open-meteo.com) (CC BY 4.0) |
| Traductor | [MyMemory](https://mymemory.translated.net), servicio gratuito con cupo diario |
| Compilar y empaquetar | PowerShell |

## Compilar el código

Hace falta Windows y Rust para `x86_64-pc-windows-gnu`. Si Rust está en una carpeta propia, indícala en `ASCUA_RUST`.

```powershell
powershell -ExecutionPolicy Bypass -File codigo\construir.ps1         # compila y deja los programas en app\
powershell -ExecutionPolicy Bypass -File distribucion\empaquetar.ps1  # arma el instalador en distribucion\build\
cargo test --release                                                  # pruebas (dentro de codigo\)
```

| Carpeta | Contenido |
| :--- | :--- |
| [`codigo`](codigo) | Código en Rust, iconos y guiones para compilar |
| [`distribucion`](distribucion) | Instalador, firma, guía de uso y licencias de terceros |
| [`docs`](docs) | Imágenes y esta página en otros idiomas |
| [`marca`](marca) | Logotipo |

## Licencia

Creada por **Ryu**. © 2026 Ryu. Todos los derechos reservados. Puedes usarla gratis y leer el código; no puedes venderla ni publicar copias. Ver [LICENSE](LICENSE) y las [licencias de terceros](distribucion/LICENCIAS-DE-TERCEROS.txt).

Windows es una marca de Microsoft. Ascua no está afiliada a Microsoft, ASUS ni AMD.
