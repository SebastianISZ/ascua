<div align="center">

<img src="../marca/ascua-256.png" alt="Ascua" width="112">

# Ascua

Customize the taskbar, control your sound and microphone, and see how your computer is doing. One small program for Windows, with no ads, no accounts and no tracking.

<a href="../README.md">Español</a> · <b>English</b> · <a href="README.pt.md">Português</a>

<a href="https://github.com/SebastianISZ/ascua/releases/latest/download/Ascua-Setup.exe"><img src="imagenes/en/descargar.png" alt="Download for Windows" height="52"></a>

[Portable version (ZIP)](https://github.com/SebastianISZ/ascua/releases/latest/download/Ascua-portable.zip) · [All versions](https://github.com/SebastianISZ/ascua/releases)

</div>

![Desktop with Ascua: monitoring panel, islands taskbar and sound mixer](imagenes/en/escritorio.webp)

<p align="center"><sub>Real Ascua windows on a sample desktop, with made-up data.</sub></p>

## What is Ascua?

Ascua is a free Windows app that brings together what usually takes three programs: changing how the taskbar looks, setting the volume of each app and seeing on the desktop how the computer is running. You control it from the fox next to the clock.

## What is it for?

- **Taskbar.** Eight styles: normal, transparent, glass, solid, islands, pills, floating and tabs. The ones that cut it out have a fine border. It has three transparency levels, can hide while you are not using it and, if your Windows allows it, goes at the bottom, top or side.
- **Dynamic island.** A pill with the time that opens when the mouse gets close: volume, music, microphone, calendar, weather, timer, reminders, computer status, a shelf for files and screenshots, a clipboard and a translator that works as you type and fixes typos first. It also shows the volume when it changes.
- **Dashboard.** A desktop panel with the time, processor, memory, graphics, every disk, network, battery and the heaviest programs. Put it anywhere, in three sizes, and it can graph the last minute.
- **Sound and microphone.** Two icons next to the clock. One opens the volume of each app; the other tells you who is using your microphone and mutes it for all of them or just one.
- **Appearance.** Light, dark or the Windows theme, and the color of your wallpaper or one you choose.
- **Profiles.** Save up to three ways of having Ascua, such as Work and Gaming, and switch with one click.
- **Alerts and shortcuts.** A notification if the computer gets hot or a disk fills up, and keyboard shortcuts. They are off by default.
- **Saving.** It pauses by itself when something covers it or a game runs in full screen.

## The windows

<table>
<tr><td width="50%" align="center"><img src="imagenes/en/isla.webp" alt="The dynamic island: controls, translator, shelf and weather" width="100%"><br><sub>The dynamic island: controls, translator, shelf and weather</sub></td><td width="50%" align="center"><img src="imagenes/en/barra.webp" alt="The taskbar: eight styles, position and transparency" width="100%"><br><sub>The taskbar: eight styles, position and transparency</sub></td></tr>
<tr><td width="50%" align="center"><img src="imagenes/en/piezas.webp" alt="Panel, mixer and fox menu" width="100%"><br><sub>Panel, mixer and fox menu</sub></td><td width="50%" align="center"><img src="imagenes/en/temas.webp" alt="Light and dark theme" width="100%"><br><sub>Light and dark theme</sub></td></tr>
<tr><td align="center"><img src="imagenes/en/perfiles.webp" alt="Profiles" width="100%"><br><sub>Profiles</sub></td><td align="center"><img src="imagenes/en/avisos.webp" alt="Alerts and shortcuts" width="100%"><br><sub>Alerts and shortcuts</sub></td></tr>
<tr><td align="center"><img src="imagenes/en/general.webp" alt="Language, startup and privacy" width="100%"><br><sub>Language, startup and privacy</sub></td><td align="center"><img src="imagenes/en/instalador.webp" alt="The installer" width="100%"><br><sub>The installer</sub></td></tr>
</table>

## Languages

Spanish, English and Portuguese. It follows the Windows language, and you can change it in **General**.

## Downloads

| File | What it is for |
| :--- | :--- |
| [`Ascua-Setup.exe`](https://github.com/SebastianISZ/ascua/releases/latest/download/Ascua-Setup.exe) | **Windows installer. The one almost everyone needs.** |
| [`Ascua-portable.zip`](https://github.com/SebastianISZ/ascua/releases/latest/download/Ascua-portable.zip) | The program files without installing: unzip and open `ascua.exe`. |
| [`SHA256SUMS.txt`](https://github.com/SebastianISZ/ascua/releases/latest/download/SHA256SUMS.txt) | Hashes to check that the download is intact. |

## Install

1. Download [**Ascua-Setup.exe**](https://github.com/SebastianISZ/ascua/releases/latest/download/Ascua-Setup.exe) and open it.
2. Accept the license, press **Install** and grant the permission Windows asks for.
3. Look for the fox next to the clock. If it is not there, check the hidden icons arrow. Can't see the sound or microphone icon? In the settings, under **Sound and microphone**, press **Keep on the taskbar**.

> [!NOTE]
> **Windows may show "Windows protected your PC" or "Unknown publisher".** This happens with new programs that do not have a paid commercial certificate. If you downloaded it from this page, press **More info** and then **Run anyway**. You can check the file against the hashes in `SHA256SUMS.txt`:
>
> `Get-FileHash .\Ascua-Setup.exe`

The same file updates Ascua and keeps your settings. To remove it: Settings, Apps, Ascua, Uninstall. Prefer not to install anything? Use the [portable version](https://github.com/SebastianISZ/ascua/releases/latest/download/Ascua-portable.zip).

## Requirements

- 64-bit Windows 11. It also installs on Windows 10 (version 2004 or later), but it has not been tested there.
- It has been tested on a single desktop computer, with an AMD processor and one monitor. Battery and second monitor support are in place, but untested.
- Temperature and fan readings from the motherboard are only offered on ASUS boards with the NCT6798D chip. You turn them on in **Performance** and Windows asks for permission.

## Privacy and security

- No account and no tracking. Your settings and reminders stay on your computer.
- It only uses the internet for the weather and the translator, both off by default. The weather sends Open-Meteo the city you type and its location. The translator sends what you type or paste in it to MyMemory (mymemory.translated.net), which keeps the texts it receives.
- It installs no drivers, does not modify other programs and only reads the sensors: it never writes to them.
- Written in Rust with no third-party libraries. The code is here for anyone to review.

## Built with

| Part | Technology |
| :--- | :--- |
| Program, panel and installer | **Rust** (2021 edition), no external libraries |
| Windows and drawing | Windows API: Win32, GDI and DWM |
| Sound and system readings | Core Audio, PDH and WMI, from Windows |
| Weather | Data from [Open-Meteo](https://open-meteo.com) (CC BY 4.0) |
| Translator | [MyMemory](https://mymemory.translated.net), free service with a daily quota |
| Building and packaging | PowerShell |

## Build the code

You need Windows and Rust for `x86_64-pc-windows-gnu`. If Rust is in its own folder, set `ASCUA_RUST` to it. The code comments are in Spanish.

```powershell
powershell -ExecutionPolicy Bypass -File codigo\construir.ps1         # builds and leaves the programs in app\
powershell -ExecutionPolicy Bypass -File distribucion\empaquetar.ps1  # creates the installer in distribucion\build\
cargo test --release                                                  # tests (inside codigo\)
```

| Folder | Contents |
| :--- | :--- |
| [`codigo`](../codigo) | Rust code, icons and build scripts |
| [`distribucion`](../distribucion) | Installer, signature, user guide and third-party licenses |
| [`docs`](../docs) | Images and this page in other languages |
| [`marca`](../marca) | Logo |

## License

Created by **Ryu**. © 2026 Ryu. All rights reserved. You can use it for free and read the code; you cannot sell it or publish copies. See [LICENSE](../LICENSE) and the [third-party licenses](../distribucion/LICENCIAS-DE-TERCEROS.txt).

Windows is a trademark of Microsoft. Ascua is not affiliated with Microsoft, ASUS or AMD.
