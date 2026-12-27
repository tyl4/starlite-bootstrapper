<p align="center">
  <img src="../docs/banner.svg" alt="Starlite, a launcher for Roblox on Windows 10 and 11" width="100%">
</p>

<h1 align="center">Starlite 0.3.0</h1>

<p align="center">
  <a href="https://github.com/tyl4/starlite-bootstrapper/raw/main/release/Starlite-Windows.zip"><img src="../docs/download-zip.svg" alt="Download the .zip file" height="50"></a>
</p>

<p align="center">
  Starlite-Windows.zip, 2 MB, for Windows 10 and 11. Released December 27, 2026.
</p>

## Install

1. Download the zip, right-click it and choose **Extract All**.
2. Open the extracted folder and run `Starlite.exe`. Keep the `.dll` next to it.
3. If Windows shows a SmartScreen warning, it's because the app isn't code signed yet. To continue, choose **More info**, then **Run anyway**.

If nothing opens on Windows 10, install Microsoft's [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/).

**Updating?** Close Starlite, then run the new version. Your settings carry over.

## What's in 0.3.0

- **Performance page:** graphics card choice, fullscreen optimizations, process priority and power plan
- **History page:** a 14-day playtime chart and time per game
- **Look page:** four constellations, five star colors and quick animations
- **Graphics presets** for all games or just one
- **Private server links** and desktop shortcuts
- **Update after you play,** so your next launch doesn't wait

Desktop shortcuts and the Performance options are new and lightly tested. If something goes wrong, please [open an issue](https://github.com/tyl4/starlite-bootstrapper/issues).

## Check your download

To confirm the file arrived intact, run this in PowerShell from the folder it's in:

```powershell
Get-FileHash Starlite-Windows.zip
```

The result should be:

```
E1CE51AAFDAD3599F97A11DB1510F1BD2F172C319D127CCBAC418312388F923F
```

[Back to the main page](../README.md)
