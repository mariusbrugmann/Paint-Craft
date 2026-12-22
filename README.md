<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo/paintcraft-blue-dark.svg">
    <img alt="" src="assets/logo/paintcraft-blue-light.svg" width="128">
  </picture>
  <br>
  Paint-Craft
</h1>

<p align="center">
  A fast, layered image editor in the spirit of paint.net, written in <a href="https://github.com/anthropics/rattle">Rattle</a>.<br>
  It takes on your Windows accent colour and dark or light mode, and runs many common paint plugins.
</p>

<p align="center">
  <a href="https://github.com/mariusbrugmann/Paint-Craft/releases/latest"><b>Download for Windows</b></a> ·
  <a href="docs/SETUP.md"><b>Setup guide</b></a> ·
  <a href="docs/PLUGINS.md"><b>Plugins</b></a> ·
  <a href="#status"><b>Status</b></a>
</p>

![Paint-Craft in dark mode with a blue accent, editing a picture of mountains at dusk that has six layers](docs/images/dark.png)

<table>
  <tr>
    <td><img src="docs/images/light.png" alt="The same picture in light mode with a magenta accent"></td>
    <td><img src="docs/images/plugins.png" alt="The dialog of a paint.net-style effect plugin, with its result shown live on the picture"></td>
  </tr>
  <tr>
    <td align="center">Light mode with a magenta accent</td>
    <td align="center">A paint.net-style plugin with a live preview</td>
  </tr>
</table>

## What it does

- **Layers** with opacity and paint.net's 14 blend modes, and a full history that you can click through.
- **20 tools:** brush, pencil, eraser, clone stamp, fill, gradient, text, shapes, four kinds of selection, move, and more.
- **32 adjustments and effects** with live previews, from levels and hue to blurs, oil painting and drop shadows.
- **Files:** opens and saves PNG, JPEG and BMP, and keeps layers in OpenRaster (`.ora`), which GIMP and Krita also open.
- **Plugins:** Filter Factory filters, `.cube` LUTs, Photoshop curves and brushes, GIMP brushes, five kinds of palette, and [many classic paint.net effects](docs/PLUGINS.md#paintnet-effects).
- **Your colours:** it follows Windows' mode and accent while it runs, or you can choose your own.
- **At home on Windows:** sharp at any display scaling, with Windows' own file dialogs, and you can drop pictures on it.
- **Nothing to install with it:** one program with no libraries. It draws every pixel of its window itself.

## Start

**On Windows,** get one of these from [Releases](https://github.com/mariusbrugmann/Paint-Craft/releases/latest). Most people want the first:

| | |
|---|---|
| `Paint-Craft-0.2.0-setup.exe` | The installer. It adds the app to the Start menu and to **Open with**, and needs no administrator |
| `Paint-Craft-0.2.0-windows-x64.zip` | The same without installing: extract it and start the app |
| `Paint-Craft.exe` | Only the app, in one small file. It can't run `.dll` plugins |

None of them is signed, so Windows may say that it protected your PC. **More info > Run anyway** starts it. Rattle can't compile to Windows, so the `.exe` is built from the same source with `rustc`.

**On Linux,** with Rust installed:

```bash
git clone https://github.com/mariusbrugmann/Paint-Craft.git && cd Paint-Craft
```

```bash
scripts/build.sh --rustc && scripts/paintcraft
```

That's the quick build with `rustc`, which accepts the same source. The [setup guide](docs/SETUP.md) has the Rattle build too.

## Speed

A stroke redraws only what it touched, and only the parts of the window that changed are sent to the screen. `build/paintcraft --bench` measures it on your machine, on a 3840 × 2160 picture with three layers:

| | |
|---|---|
| One step of a 12 px brush stroke | 0.6 ms |
| One step of a 200 px brush stroke | 1.8 ms |
| Redrawing the whole window | 13 ms |
| Undoing a stroke | 33 ms |
| Hue and saturation, 8.3 megapixels | 54 ms |
| Gaussian blur of 20 px, 8.3 megapixels | 408 ms |

These are from the quick build on a busy four-core cloud machine with a virtual screen. A frame at 60 Hz lasts 16.7 ms.

## Shortcuts

| | | | |
|---|---|---|---|
| `B` brush | `E` eraser | `F` fill | `G` gradient |
| `S` select | `W` wand | `M` move | `T` text |
| `K` pick a colour | `X` swap colours | `[` `]` brush size | `O` shapes |
| `Ctrl+Z` undo | `Ctrl+Y` redo | `Ctrl+D` deselect | `Ctrl+R` resize |
| Wheel scrolls | `Ctrl`+wheel zooms | `Space`+drag pans | Right button paints the second colour |

## Status

This is version 0.2. Here is what has been tested, and what hasn't:

| | |
|---|---|
| Quick build with `rustc` | Works. Its self-test passes all 709 checks, and the tools, menus and saving were tried with simulated mouse and keyboard input on a virtual X display |
| The Windows `.exe` | Its self-test passes the same 709 checks, and painting, menus, saving, the clipboard, resizing, display scaling, theme changes, a `.dll` plugin, and installing, updating and uninstalling were tried in Wine. **Not tried on a real PC yet** |
| Build with Rattle | Works with the first stage of its compiler. That build passes the same 709 checks, and its window matched the quick build's pixel for pixel after a brush stroke. This stage doesn't optimize, so the app runs 10 to 25 times slower than the speeds above. **The finished compiler, which `scripts/build.sh` uses and which optimizes, hasn't been tried yet** |
| The Linux build in WSL | **Not tried on a real PC.** Following Windows' colours was tested with stand-ins for its registry |
| paint.net `.dll` plugins | Two sample plugins run. [No ready-made one from the forum has been tried](docs/PLUGINS.md#what-was-tested) |

- Rattle is a research preview, and its authors say not to rely on it for security. A Rattle build of Paint-Craft is `--unproved`: nothing about it is verified.
- It doesn't read paint.net's own `.pdn` files, or `.psd`, WebP and GIF.
- Text is edited only until you click elsewhere, as in paint.net. There is no pen pressure.

## Logo

![The logo in six accents, with a white shaft for dark mode and a black one for light mode](docs/images/logos.png)

The brush takes the accent, and its shaft is white in dark mode and black in light mode. The app draws it in any accent. [`assets/logo`](assets/logo) has these six as SVG, PNG and ICO.

## In the repository

| | |
|---|---|
| [`src`](src) | The app. `main.rs` starts it, `app.rs` has its state and tools, and `view.rs` draws it. `x11.rs` and `win32.rs` are its windows |
| [`plugin-host`](plugin-host) | The .NET process that runs paint.net effects |
| [`plugins/examples`](plugins/examples) | A filter, a LUT, brushes and palettes to try |
| [`installer`](installer) | The Windows installer |
| [`scripts`](scripts) | Building, starting, and the Start menu shortcut |
| [`assets`](assets), [`docs`](docs) | The logo, and the guides |

After a change, `build/paintcraft --self-test` checks the file formats, painting, history, effects and plugins.

Paint-Craft isn't connected with paint.net, Microsoft or Anthropic. See [NOTICE](NOTICE).
