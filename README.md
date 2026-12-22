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

- **Layers** with opacity and 30 blend modes, and a full history that you can click through.
- **20 tools:** brush, pencil, eraser, clone stamp, fill, gradient, text, lines and shapes, four kinds of selection, move, and more.
- **Brushes your way:** 18 ready-made ones, from ink and chalk to watercolour, and 8 tips. Size goes from 1 to 1000 px, and you can set hardness, opacity, flow, spacing, angle, scatter, paper grain, smoothing and more.
- **Pen pressure** changes the size, the opacity or both. Without a pen, the speed of the mouse can stand in for it.
- **32 shapes** with square, rounded or cut-off corners, dashed and dotted outlines, and rotation. After you draw one, it keeps its handles: move it, size it, turn it, recolour it, or pick another shape, until you press Enter.
- **Curved lines:** drag the points of a line to bend it, and `Ctrl`+click to add more. Arrowheads follow the curve.
- **114 adjustments and effects** with live previews, from curves, colour balance and shadows to bokeh, stained glass, kaleidoscopes and fractals.
- **26 file formats,** among them Photoshop and paint.net files, WebP, AVIF, JPEG XL, HEIC, TIFF and OpenEXR. [The list](#file-formats) says which it saves.
- **Colour profiles:** pictures keep their ICC profile, look right on an sRGB screen, and can be converted between sRGB, Display P3, Adobe RGB, ProPhoto RGB, BT.2020, DCI-P3 and any profile in a file.
- **HDR:** opens and saves HDR pictures with their full range of light, and lets you set how it's mapped to the screen. [How that works](#hdr).
- **36 languages.** It speaks Windows' language, or the one you pick under **View > Language**.
- **Plugins:** Filter Factory filters, `.cube` LUTs, Photoshop curves and brushes, GIMP brushes, five kinds of palette, and [many classic paint.net effects](docs/PLUGINS.md#paintnet-effects).
- **Windows' colours:** the mode and accent always come from Windows, and change with it while the app runs. There is nothing to set.
- **At home on Windows:** sharp at any display scaling, with Windows' own file dialogs, and you can drop pictures on it.
- **Nothing to install with it:** everything is in one program. It draws every pixel of its window itself.

## Start

**On Windows,** get one of these from [Releases](https://github.com/mariusbrugmann/Paint-Craft/releases/latest). Most people want the first:

| | |
|---|---|
| `Paint-Craft-0.4.0-setup.exe` | The installer. It adds the app to the Start menu and to **Open with**, and needs no administrator |
| `Paint-Craft-0.4.0-windows-x64.zip` | The same without installing: extract it and start the app |
| `Paint-Craft.exe` | Only the app, in one file of 14 MB. It can't run `.dll` plugins |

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

paint.net has had twenty years of use and polish, and Paint-Craft is young: it has more on its lists, and far less proof behind it. This compares Paint-Craft 0.4 with paint.net 5.2.1, by paint.net's own documentation in December 2026.

### Features

| | Paint-Craft | paint.net |
|---|---|---|
| Price | Free | [Free from its site, paid in the Microsoft Store](https://paint.net/download.html) |
| Source code | In this repository | [Closed](https://en.wikipedia.org/wiki/Paint.NET) |
| Runs on | 64-bit Windows 10 and 11, and Linux | [Windows 10 21H2 and later, and Windows 11](https://paint.net/doc/latest/SystemRequirements.html). [Linux and Mac through Wine, as an experiment](https://blog.paint.net/2026/11/10/paint-net-5-2-is-now-available/) |
| Graphics card | Not needed | [Needs Direct3D 11](https://paint.net/doc/latest/SystemRequirements.html) |
| Layers | Yes, with 30 blend modes | [Yes, with 14 blend modes](https://paint.net/doc/latest/BlendModes.html) |
| Brush settings | Size, hardness, opacity, flow, spacing, angle, roundness, scatter, variation, paper grain and smoothing | [Size, hardness and spacing](https://paint.net/doc/latest/Paintbrush.html) |
| Brush tips | 8 shapes, 18 ready-made brushes, and Photoshop and GIMP brush files | Round. Plugins add more |
| Pen pressure | Size, opacity or both, on Windows. Not tried with a real pen yet | [Yes](https://paint.net/doc/latest/Paintbrush.html) |
| Shapes | 32 | [29](https://paint.net/doc/latest/ShapeTools.html) |
| Corners of shapes | Square, rounded or cut off, on every shape with corners | [Rounded rectangle, with a corner size](https://paint.net/doc/latest/ShapeTools.html) |
| Changing a shape after drawing it | Yes, until you finish it | [Yes, until you finish it](https://paint.net/doc/latest/ShapeTools.html) |
| Curved lines | Yes, with as many points as you like | [Yes](https://paint.net/doc/latest/LineCurveTool.html) |
| Adjustments and effects | 114, on the processor. 17 of them distort and 10 blur | [On the graphics card](https://blog.paint.net/2024/11/). [9 distort](https://paint.net/doc/latest/EffectsDistortMenu.html) and [10 blur](https://paint.net/doc/latest/EffectsBlursMenu.html). We haven't counted them all |
| Files | [26 formats](#file-formats), and it saves 20 of them. It opens `.pdn` but can't save it | [PDN, PNG, JPEG, JPEG XL, BMP, GIF, TIFF, WebP, AVIF, HEIC, TGA, DDS and more](https://paint.net/doc/latest/FileMenu.html) |
| Colour profiles | Keeps, assigns and converts them. Shows sRGB, not your monitor's own profile | [Yes](https://blog.paint.net/2024/11/), your monitor's too |
| HDR | Opens and saves it. Painting is in 8 bits, and an HDR screen shows it as a normal picture | [Yes](https://blog.paint.net/2024/11/) |
| Plugins | [Some classic paint.net effects](docs/PLUGINS.md#paintnet-effects), `.cube` LUTs, Photoshop curves, Filter Factory filters | A very large collection made for it |
| Dark and light mode | Follows Windows | [Follows Windows, or your choice](https://blog.getpaint.net/2017/12/11/coming-in-4-0-20-dark-theme/) |
| Languages | 36. Effect names and long messages are partly in English | [More than 30](https://paint.net/download.html) |

**In short:** choose Paint-Craft for detailed brushes, more shapes, effects and file formats without plugins, for Linux, or for a PC with a weak graphics card. Choose paint.net for a well-proven editor, for its plugins, and for work on an HDR or calibrated screen.

### Speed

Both were timed on the same Windows PC, starting with a 24-megapixel PNG, five times each in turns. This is the middle result:

| | Paint-Craft | paint.net |
|---|---|---|
| Starting and opening the picture | **478 ms** | 834 ms |
| Memory with it open | **197 MB** | 451 MB |
| Processor time used | **0.6 s** | 2.9 s |

So Paint-Craft opened it in a bit over half the time, with less than half the memory. This is one PC and one picture, and the clock stops when the picture's name is in the window's title, which may be a moment before you see it. **Brushes and effects haven't been compared.** paint.net runs its effects on the graphics card, so it may well be faster at blurs and other heavy ones.

To compare them on your own PC, install both, close both, and run this in PowerShell in a copy of this repository:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\compare.ps1
```

These are Paint-Craft's own times for the rest, on a 3840 × 2160 picture with three layers:

| | Paint-Craft |
|---|---|
| One step of a 12 px brush stroke | 1.1 ms |
| One step of a 200 px brush stroke | 4.0 ms |
| Redrawing the whole window | 10 ms |
| Undoing a stroke | 38 ms |
| Hue and saturation, 8.3 megapixels | 60 ms |
| Gaussian blur of 20 px, 8.3 megapixels | 465 ms |

They are from the Linux build on a four-core cloud machine with a virtual screen. A frame at 60 Hz lasts 16.7 ms. `target/release/paintcraft --bench` measures them.

## File formats

| | Opens | Saves |
|---|---|---|
| PNG (also animated), JPEG, WebP, GIF, TIFF, BMP, TGA, ICO, QOI, PPM, Farbfeld | Yes | Yes |
| AVIF, JPEG XL, DDS | Yes | Yes |
| OpenRaster (`.ora`), Photoshop (`.psd`) | Yes, with layers | Yes, with layers |
| Radiance (`.hdr`), OpenEXR (`.exr`), float maps (`.pfm`) | Yes, in HDR | Yes, in HDR |
| JPEG XR (`.jxr`) | On Windows | On Windows. Not tested |
| paint.net (`.pdn`) | Yes, with layers | No |
| HEIC | On Windows, with Microsoft's HEIF and HEVC extensions. Not tested | No |
| SVG, JPEG 2000, PCX, Krita (`.kra`) | Yes, as one layer | No |

Animated GIF, PNG and WebP files open with a layer for each frame. GIF and PNG can be saved like that too.

In Photoshop files, text, effects and adjustments open as pixels or are left out. Four of our blend modes don't exist there, and become the nearest that does.

### HDR

An HDR picture keeps its full light beside its layers, and the layers show it mapped to a normal screen. **Image > HDR tone mapping** sets the exposure and how much detail the brightest parts keep.

When you save it as `.exr`, `.hdr`, `.pfm`, or as an HDR `.png` or `.jxl`, every pixel you didn't change gets its full light back. Pixels that you painted or changed with an effect have the range of a normal picture. Turning, flipping and cropping keep the light. Resizing doesn't: the picture is a normal one from then on, unless you undo it.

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

This is version 0.4. Here is what has been tested, and what hasn't:

| | |
|---|---|
| The Linux build | Its self-test passes all 22,960 checks. The new tools, menus and dialogs were tried with simulated mouse and keyboard input on a virtual X display |
| The Windows `.exe` | It installs, passes the same checks, draws and uninstalls in Wine. The clipboard, file dialogs and display scaling were last tried there in version 0.2. On a real PC, it has started and opened a picture in the speed test. **The rest hasn't been checked there yet** |
| Pen pressure | The brush was tested with made-up pressure. **No real pen has been tried.** The Linux build doesn't read pens |
| File formats | Compared with ImageMagick where that knows them, and with five real `.pdn` files. About 6,000 damaged files didn't crash it |
| Languages | The translations were written by an AI. **No native speaker has checked them,** so corrections are welcome: they're in [`src/lang`](src/lang) |
| The Linux build in WSL | **Not tried on a real PC.** Following Windows' colours was tested with stand-ins for its registry |
| paint.net `.dll` plugins | Two sample plugins run. [No ready-made one from the forum has been tried](docs/PLUGINS.md#what-was-tested) |

- Text is edited only until you click elsewhere, as in paint.net.
- Arabic, Hebrew, Hindi and Thai aren't among the languages, as the app can't yet shape their letters.

## Logo

![The logo in six accents, with a white shaft for dark mode and a black one for light mode](docs/images/logos.png)

The brush takes the accent, and its shaft is white in dark mode and black in light mode. The app draws it in any accent. [`assets/logo`](assets/logo) has these six as SVG, PNG and ICO.

## In the repository

| | |
|---|---|
| [`src`](src) | The app. `main.rs` starts it, `app.rs` has its state and tools, and `view.rs` draws it. `brush.rs`, `shapes.rs` and `live.rs` are what those tools do, and `panels.rs` has their options. `formats.rs` leads to the file formats, `color.rs` and `hdr.rs` to profiles and light, and `lang` has the languages. `x11.rs` and `win32.rs` are its windows |
| [`plugin-host`](plugin-host) | The .NET process that runs paint.net effects |
| [`plugins/examples`](plugins/examples) | A filter, a LUT, brushes and palettes to try |
| [`installer`](installer) | The Windows installer |
| [`scripts`](scripts) | Building, starting, the Start menu shortcut, and timing against paint.net |
| [`assets`](assets), [`docs`](docs) | The logo, and the guides |

After a change, `target/release/paintcraft --self-test` checks the file formats, painting, history, effects, languages and plugins. After one to `Cargo.lock`, `scripts/licenses.py` updates [THIRD-PARTY.txt](THIRD-PARTY.txt), the licences of the libraries.

Paint-Craft isn't connected with paint.net or Microsoft. See [NOTICE](NOTICE).
