# Plugins

Put files in the plugin folder, which is `%APPDATA%\Paint-Craft\plugins` for the Windows `.exe` and `~/.config/paintcraft/plugins` for the Linux build, or a folder inside it for `.dll`s, and choose **Plugins > Reload plugins**. There are examples in [`plugins/examples`](../plugins/examples):

```bash
cp plugins/examples/* ~/.config/paintcraft/plugins/
```

| File | What it is | Where it comes up |
|---|---|---|
| `.dll` | A classic paint.net effect, [with limits](#paintnet-effects) | Plugins menu |
| `.afs`, `.txt` | A Filter Factory or Filter Foundry filter | Plugins menu |
| `.cube` | A 1D or 3D colour lookup table | Plugins > LUTs |
| `.acv` | A Photoshop curve | Plugins > Curves |
| `.abr` | Photoshop brushes with a picture tip | Brush list |
| `.gbr`, `.png` | A GIMP brush, or any picture as a brush | Brush list |
| `.txt` | A paint.net palette | Palette list |
| `.gpl`, `.aco`, `.act`, `.hex` | A GIMP, Photoshop or plain hex palette | Palette list |

Good places to look are the [paint.net plugin forum](https://forums.getpaint.net/forum/7-plugins-publishing-only/) for effects, [Lospec](https://lospec.com/palette-list) for palettes (take its GPL, HEX or paint.net file), and any site with free `.cube` files or GIMP brushes.

## paint.net effects

These are .NET programs written for paint.net on Windows. Paint-Craft runs them in a separate process, the plugin host, which gives them its own version of paint.net's classic effect interface. On Windows it comes with the installer and the `.zip`, with all that it needs, and the app starts it when it finds a `.dll`. On Linux it needs the .NET 8 SDK or runtime, and `scripts/paintcraft` starts it.

**Expect some plugins not to load.** The host covers a common part of the interface, not all of it:

| Kind of plugin | |
|---|---|
| Classic effects with generated dialogs (`PropertyBasedEffect`), as CodeLab makes | Supported |
| Classic effects with no dialog | Supported |
| Sliders, checkboxes, lists, angles and X/Y pairs | Supported |
| Text boxes and other controls | The effect runs with their defaults |
| Effects with a Windows Forms dialog of their own | Not supported |
| The new paint.net 5 effects: `BitmapEffect` and GPU effects | Not supported |
| Drawing with GDI+ | Only solid ellipses, rectangles and pictures |
| File type plugins, such as for `.psd` | Not supported |

A plugin that needs something else is left out, and **Plugins > About plugins** gives the reason.

**A `.dll` is a program.** It can do whatever you can: read your files, or use the network. Take plugins only from people you trust. The other kinds in the table above are only data.

### What was tested

- Two sample effects in [`plugin-host/sample`](../plugin-host/sample) load and run. They cover each supported control, blending, blurring and drawing.
- The published source of seven effects from [mccreery/pdn-plugins](https://github.com/mccreery/pdn-plugins) compiles against the host's interface with no changes. They were not run.
- No ready-made `.dll` from the forum has been tried.

## Filter Factory

`.afs` files hold a formula for each channel and up to eight sliders. The `.txt` form can also name them:

```
Category: Stylize
Title: Neon Edges
R: dif(src(x - 1, y, z), src(x + 1, y, z)) * ctl(0) / 32
G: dif(src(x - 1, y, z), src(x + 1, y, z)) * ctl(0) / 32
B: dif(src(x - 1, y, z), src(x + 1, y, z)) * ctl(0) / 32
A: a

ctl[0]: Brightness, 160
```

All of the language's operators, variables and functions work, among them `src`, `rad`, `cnv`, `ctl`, `val`, `map`, `mix`, `scl`, `rnd`, `put` and `get`. Compiled filters (`.8bf`) are Windows programs and don't.

## From the command line

```bash
target/release/paintcraft --list-plugins
```

```bash
target/release/paintcraft --apply "Golden Hour" photo.jpg out.png
```
