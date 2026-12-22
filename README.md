<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo/paintcraft-blue-dark.svg">
    <img alt="" src="assets/logo/paintcraft-blue-light.svg" width="128">
  </picture>
  <br>
  Paint-Craft
</h1>

<p align="center">
  A fast, layered image editor in the spirit of paint.net, written in <a href="https://www.rust-lang.org">Rust</a>.<br>
  It takes on your Windows accent colour and dark or light mode, and runs many common paint plugins.
</p>

<p align="center">
  <a href="https://github.com/mariusbrugmann/Paint-Craft/releases/latest"><b>Download for Windows</b></a> ·
  <a href="docs/SETUP.md"><b>Setup guide</b></a> ·
  <a href="docs/PLUGINS.md"><b>Plugins</b></a> ·
  <a href="#compared-with-paintnet"><b>Compared with paint.net</b></a> ·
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
- **20 tools:** brush, pencil, eraser, clone stamp, fill, gradient, text, lines and shapes, four kinds of selection, move, and more.
- **Brushes your way:** 14 ready-made ones, from ink and chalk to spray paint, and 8 tips. Size goes from 1 to 1000 px, and you can set hardness, opacity, flow, spacing, angle, scatter, paper grain, smoothing and more.
- **16 shapes** with square, rounded or cut corners, dashed and dotted outlines, rotation, and lines with arrowheads.
- **32 adjustments and effects** with live previews, from levels and hue to blurs, oil painting and drop shadows.
- **Files:** opens and saves PNG, JPEG and BMP, and keeps layers in OpenRaster (`.ora`), which GIMP and Krita also open.
- **Plugins:** Filter Factory filters, `.cube` LUTs, Photoshop curves and brushes, GIMP brushes, five kinds of palette, and [many classic paint.net effects](docs/PLUGINS.md#paintnet-effects).
- **Windows' colours:** the mode and accent always come from Windows, and change with it while the app runs. There is nothing to set.
- **At home on Windows:** sharp at any display scaling, with Windows' own file dialogs, and you can drop pictures on it.
- **Nothing to install with it:** one program with no libraries. It draws every pixel of its window itself.

## Start

**On Windows,** get one of these from [Releases](https://github.com/mariusbrugmann/Paint-Craft/releases/latest). Most people want the first:

| | |
|---|---|
| `Paint-Craft-0.3.0-setup.exe` | The installer. It adds the app to the Start menu and to **Open with**, and needs no administrator |
| `Paint-Craft-0.3.0-windows-x64.zip` | The same without installing: extract it and start the app |
| `Paint-Craft.exe` | Only the app, in one small file. It can't run `.dll` plugins |

None of them is signed, so Windows may say that it protected your PC. **More info > Run anyway** starts it.

**On Linux,** with Rust installed:

```bash
git clone https://github.com/mariusbrugmann/Paint-Craft.git && cd Paint-Craft
```

```bash
scripts/build.sh && scripts/paintcraft
```

The [setup guide](docs/SETUP.md) has more, and how to build it on Windows.

## Compared with paint.net

paint.net is the older and more complete editor, and Paint-Craft is young. This compares Paint-Craft 0.3 with paint.net 5.2.1, by paint.net's own documentation in December 2026.

### Features

| | Paint-Craft | paint.net |
|---|---|---|
| Price | Free | [Free from its site, paid in the Microsoft Store](https://paint.net/download.html) |
| Source code | In this repository | [Closed](https://en.wikipedia.org/wiki/Paint.NET) |
| Runs on | 64-bit Windows 10 and 11, and Linux | [Windows 10 21H2 and later, and Windows 11](https://paint.net/doc/latest/SystemRequirements.html). [Linux and Mac through Wine, as an experiment](https://blog.paint.net/2026/11/10/paint-net-5-2-is-now-available/) |
| Graphics card | Not needed | [Needs Direct3D 11](https://paint.net/doc/latest/SystemRequirements.html) |
| Layers | Yes, with 14 blend modes | [Yes, with 14 blend modes](https://paint.net/doc/latest/BlendModes.html) |
| Brush settings | Size, hardness, opacity, flow, spacing, angle, roundness, scatter, variation, paper grain and smoothing | [Size, hardness and spacing](https://paint.net/doc/latest/Paintbrush.html) |
| Brush tips | 8 shapes, 14 ready-made brushes, and Photoshop and GIMP brush files | Round. Plugins add more |
| Pen pressure | No | [Yes](https://paint.net/doc/latest/Paintbrush.html) |
| Shapes | 16 | [29](https://paint.net/doc/latest/ShapeTools.html) |
| Corners of shapes | Square, rounded or cut, on every shape with corners | [Rounded rectangle, with a corner size](https://paint.net/doc/latest/ShapeTools.html) |
| Changing a shape after drawing it | No, only undo | [Yes, until you finish it](https://paint.net/doc/latest/ShapeTools.html) |
| Curved lines | No | [Yes](https://paint.net/doc/latest/LineCurveTool.html) |
| Adjustments and effects | 32, on the processor | A larger set, [on the graphics card](https://blog.paint.net/2024/11/) |
| Opens and saves | PNG, JPEG, BMP and OpenRaster | [PDN, PNG, JPEG, JPEG XL, BMP, GIF, TIFF, WebP, AVIF, HEIC, TGA, DDS and more](https://paint.net/doc/latest/FileMenu.html) |
| Colour profiles and HDR | No | [Yes](https://blog.paint.net/2024/11/) |
| Plugins | [Some classic paint.net effects](docs/PLUGINS.md#paintnet-effects), `.cube` LUTs, Photoshop curves, Filter Factory filters | A very large collection made for it |
| Dark and light mode | Follows Windows | [Follows Windows, or your choice](https://blog.getpaint.net/2017/12/11/coming-in-4-0-20-dark-theme/) |
| Languages | English | [More than 30](https://paint.net/download.html) |

**In short:** choose paint.net for file formats, pen pressure, HDR and its plugins. Choose Paint-Craft for detailed brushes without plugins, for Linux, or for a PC with a weak graphics card.

### Speed

**The two haven't been timed side by side yet,** so nobody can say from this page which is faster. These are Paint-Craft's own times, on a 3840 × 2160 picture with three layers:

| | Paint-Craft | paint.net |
|---|---|---|
| Starting, with no picture | 50 to 90 ms | Not measured |
| Starting with a 24-megapixel PNG | 1.0 to 1.8 s | Not measured |
| Memory with that PNG open | 202 MB | Not measured |
| One step of a 12 px brush stroke | 1.1 ms | Not measured |
| One step of a 200 px brush stroke | 4.2 ms | Not measured |
| Redrawing the whole window | 11 ms | Not measured |
| Undoing a stroke | 41 ms | Not measured |
| Hue and saturation, 8.3 megapixels | 62 ms | Not measured |
| Gaussian blur of 20 px, 8.3 megapixels | 462 ms | Not measured |

They are from the Linux build on a four-core cloud machine with a virtual screen. A frame at 60 Hz lasts 16.7 ms. paint.net couldn't run there, since it needs Windows and a graphics card. It runs its effects on that card, so it may well be faster at blurs and other heavy effects.

To compare them on your own PC, install both, close both, and run this in PowerShell in a copy of this repository. It opens the same picture in each, in turns, and shows the time, memory and processor use:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\compare.ps1
```

The script is new and hasn't run on a real PC yet. `target/release/paintcraft --bench` measures the strokes and effects of Paint-Craft alone.

## Shortcuts

| | | | |
|---|---|---|---|
| `B` brush | `E` eraser | `F` fill | `G` gradient |
| `S` select | `W` wand | `M` move | `T` text |
| `K` pick a colour | `X` swap colours | `[` `]` brush size | `O` shapes |
| `Ctrl+Z` undo | `Ctrl+Y` redo | `Ctrl+D` deselect | `Ctrl+R` resize |
| `F5` brush and shape options | `F4` rename layer | `P` pencil | `L` clone stamp |
| Wheel scrolls | `Ctrl`+wheel zooms | `Space`+drag pans | Right button paints the second colour |

## Status

This is version 0.3. Here is what has been tested, and what hasn't:

| | |
|---|---|
| The Linux build | Its self-test passes all 1,390 checks, and the tools, menus and saving were tried with simulated mouse and keyboard input on a virtual X display |
| The Windows `.exe` | Its self-test passes the same checks. Drawing, following Windows' colours, and updating from 0.2 were tried in Wine. The clipboard, file dialogs, display scaling, `.dll` plugins and uninstalling were tried there in version 0.2. **Not tried on a real PC yet** |
| The Linux build in WSL | **Not tried on a real PC.** Following Windows' colours was tested with stand-ins for its registry |
| paint.net `.dll` plugins | Two sample plugins run. [No ready-made one from the forum has been tried](docs/PLUGINS.md#what-was-tested) |

- It doesn't read paint.net's own `.pdn` files, or `.psd`, WebP and GIF.
- Text is edited only until you click elsewhere, as in paint.net. There is no pen pressure.

## Logo

![The logo in six accents, with a white shaft for dark mode and a black one for light mode](docs/images/logos.png)

The brush takes the accent, and its shaft is white in dark mode and black in light mode. The app draws it in any accent. [`assets/logo`](assets/logo) has these six as SVG, PNG and ICO.

## In the repository

| | |
|---|---|
| [`src`](src) | The app. `main.rs` starts it, `app.rs` has its state and tools, and `view.rs` draws it. `brush.rs` and `shapes.rs` are what those tools do, and `panels.rs` has their options. `x11.rs` and `win32.rs` are its windows |
| [`plugin-host`](plugin-host) | The .NET process that runs paint.net effects |
| [`plugins/examples`](plugins/examples) | A filter, a LUT, brushes and palettes to try |
| [`installer`](installer) | The Windows installer |
| [`scripts`](scripts) | Building, starting, the Start menu shortcut, and timing against paint.net |
| [`assets`](assets), [`docs`](docs) | The logo, and the guides |

After a change, `target/release/paintcraft --self-test` checks the file formats, painting, history, effects and plugins.

Paint-Craft isn't connected with paint.net or Microsoft. See [NOTICE](NOTICE).
