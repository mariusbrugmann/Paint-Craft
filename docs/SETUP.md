# Setup guide

## Windows

1. Open [Releases](https://github.com/mariusbrugmann/Paint-Craft/releases/latest) and download `Paint-Craft-0.4.0-setup.exe`.
2. Start it. It isn't signed, so Windows may say that it protected your PC: choose **More info**, then **Run anyway**. `SHA256SUMS.txt` in the release has the files' checksums.
3. Choose what you want, and it's in the Start menu. **Support for .dll plugins** is for paint.net effects, and takes most of the space.

It needs 64-bit Windows 10 or 11, and installs for you only, without an administrator. To update, run a newer installer over it. To remove it, use **Settings > Apps**. Your brushes and plugins stay in `%APPDATA%\Paint-Craft` until you delete that folder.

`Paint-Craft-0.4.0-setup.exe /S` installs without asking anything.

The rest of this guide builds Paint-Craft yourself.

## Building it on Windows

Install [Rust](https://rustup.rs), which also offers to install the Visual Studio build tools that it needs. Then, in a terminal:

```powershell
git clone https://github.com/mariusbrugmann/Paint-Craft.git
```

```powershell
cd Paint-Craft
```

```powershell
cargo run --release
```

The app is then `target\release\paintcraft.exe`. This way hasn't been tried on a real PC yet: the releases are [built on Linux](#build-the-windows-release).

## Building it on Linux, or in WSL

| | Needed for |
|---|---|
| Any x86-64 Linux with X11 or XWayland | Running the Linux build |
| [rustup](https://rustup.rs) | Building it |
| .NET 8 SDK | paint.net `.dll` plugins only |

On Windows, WSL 2 shows the Linux build's window among your others. Most people want the `.exe` instead.

### 1. On Windows: turn on WSL

In PowerShell as an administrator:

```powershell
wsl --install -d Ubuntu
```

Restart if it asks you to, and open **Ubuntu** from the Start menu. If you already have WSL, run `wsl --update` so that it can show windows. Run everything below in Ubuntu.

### 2. Get the code

```bash
sudo apt update && sudo apt install -y git build-essential curl
```

```bash
git clone https://github.com/mariusbrugmann/Paint-Craft.git
```

```bash
cd Paint-Craft
```

For paint.net `.dll` plugins, also install .NET. Skip this if you don't need them:

```bash
sudo apt install -y dotnet-sdk-8.0
```

### 3. Build it

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

```bash
source ~/.cargo/env
```

```bash
scripts/build.sh
```

#### Build the Windows release

On Linux or in WSL, with what this installs:

```bash
sudo apt install -y gcc-mingw-w64-x86-64 nsis zip dotnet-sdk-8.0
```

```bash
rustup target add x86_64-pc-windows-gnu
```

```bash
scripts/build-windows.sh
```

The installer, the `.zip` and the `.exe` are then in `build/windows`.

### 4. Check it and start it

```bash
target/release/paintcraft --self-test
```

```bash
scripts/paintcraft
```

Always start the Linux build with `scripts/paintcraft`. That's what keeps the colours in step with Windows and runs the plugin host. You can name pictures to open, and Windows paths work too.

### 5. Add the Linux build to the Start menu

From Ubuntu, in the Paint-Craft folder. If your distribution has another name, change `Ubuntu`:

```bash
powershell.exe -ExecutionPolicy Bypass -File "$(wslpath -w scripts/install-shortcut.ps1)" -Folder "$PWD" -Distro Ubuntu -Color blue
```

`-Color` is the icon's: `blue`, `gold`, `red`, `green`, `purple` or `steel`.

## Colours

The app follows Windows: **Settings > Personalization > Colors**, both the mode and the accent. The `.exe` picks up a change in about two seconds, and the Linux build in six. On GNOME it follows the desktop's mode and accent in the same way.

The app has no colour settings of its own. In the `.exe`, buttons and sliders have the same shade of the accent that Windows' own have.

## Language

The app speaks Windows' language if it's one of its 36, or else English. **View > Language** picks another.

On Linux, Chinese, Japanese and Korean need a font that has them:

```bash
sudo apt install -y fonts-wqy-microhei fonts-ipafont-gothic fonts-nanum
```

To correct a translation, change its file in [`src/lang`](../src/lang). Each line matches the same line of `en.txt`, with a bar between texts. `--self-test languages` checks it.

## Pen

A pen works with the `.exe` through Windows' own pen support, without a driver setting. Under **Dynamics** in the brush panel, **Pen pressure changes** picks what it does. The pen's other end erases.

## If something goes wrong

| What you see | What to do |
|---|---|
| "DISPLAY isn't set", or no window in WSL | Run `wsl --update` and then `wsl --shutdown` in PowerShell, and open Ubuntu again |
| The colours don't follow Windows in WSL | Start it with `scripts/paintcraft`. In Ubuntu, `reg.exe /?` has to print help. If not, WSL's interop is off in `/etc/wsl.conf` |
| Small text on a high-resolution screen, in the Linux build | Start it with `--scale 150`, or another percentage from 100 to 400. The `.exe` follows Windows' setting by itself |
| A HEIC file doesn't open | Install **HEIF Image Extensions** and **HEVC Video Extensions** from the Microsoft Store |
| A `.dll` plugin isn't in the menu | **Plugins > About plugins** says why. See [PLUGINS.md](PLUGINS.md) |

The Linux build's files:

| | |
|---|---|
| Plugins, and your last brush and shape | `~/.config/paintcraft` |
| Plugins, from Explorer | `\\wsl.localhost\Ubuntu\home\YOU\.config\paintcraft\plugins` |
| The plugin host's log | `~/.config/paintcraft/plugin-host.log` |
