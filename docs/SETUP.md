# Setup guide

## Windows

1. Open [Releases](https://github.com/mariusbrugmann/Paint-Craft/releases/latest) and download `Paint-Craft-0.2.0-setup.exe`.
2. Start it. It isn't signed, so Windows may say that it protected your PC: choose **More info**, then **Run anyway**. `SHA256SUMS.txt` in the release has the files' checksums.
3. Choose what you want, and it's in the Start menu. **Support for .dll plugins** is for paint.net effects, and takes most of the space.

It needs 64-bit Windows 10 or 11, and installs for you only, without an administrator. To update, run a newer installer over it. To remove it, use **Settings > Apps**. Your settings and plugins stay in `%APPDATA%\Paint-Craft` until you delete that folder.

`Paint-Craft-0.2.0-setup.exe /S` installs without asking anything.

The rest of this guide builds Paint-Craft yourself.

## Building it: what you need

Rattle compiles only to Linux on x86-64. So its build runs on Linux, or on Windows in WSL 2, which shows its window among your others. The `.exe` comes from the same source with `rustc`: see [below](#build-the-exe).

| | Needed for |
|---|---|
| Any x86-64 Linux with X11 or XWayland | Running the Linux build |
| Windows 11, or Windows 10 22H2, with WSL 2 | Running the Linux build on Windows |
| [Rattle](https://github.com/anthropics/rattle), built from source | The Rattle build |
| [rustup](https://rustup.rs) | Building Rattle, or the quick build below |
| .NET 8 SDK | paint.net `.dll` plugins only |

## 1. On Windows: turn on WSL

In PowerShell as an administrator:

```powershell
wsl --install -d Ubuntu
```

Restart if it asks you to, and open **Ubuntu** from the Start menu. If you already have WSL, run `wsl --update` so that it can show windows. Run everything below in Ubuntu.

## 2. Get the code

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

## 3. Build it

### Quick build

`.rs` files are Rattle's [Rust dialect](https://github.com/anthropics/rattle/blob/main/rattle/tests/dialect/README.md), and Paint-Craft keeps to what Rust shares with it. So `rustc` can compile the same source in under a minute. It's the easy way to try the app.

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

```bash
source ~/.cargo/env
```

```bash
scripts/build.sh --rustc
```

### Rattle build

Rattle has no download yet, so its compiler has to build itself first. Paint-Craft needs only the first two of its five stages. Those took **about five hours on a machine with 4 cores and 16 GB of memory**. You do this once.

```bash
git clone https://github.com/anthropics/rattle.git ~/rattle
```

```bash
(cd ~/rattle/antt && rustup target add x86_64-unknown-linux-musl)
```

```bash
scripts/rattle-compiler.sh ~/rattle/rattle
```

If it stops, run it again: it goes on from the work that it saved. This was tried with Rattle's commit `3237c1496b`. Rattle's own `./bootstrap.sh` does all five stages, but its README asks for 32 GB of memory, and it wasn't tried here.

WSL gets half of your PC's memory by default. To give it more, put this in `%UserProfile%\.wslconfig` and run `wsl --shutdown`:

```ini
[wsl2]
memory=16GB
```

Then build Paint-Craft, which doesn't need Bazel:

```bash
RATTLE=~/rattle/rattle scripts/build.sh
```

That takes about a minute. It's an `--unproved` build, which means that Rattle compiles the code and proves nothing about it.

### Build the `.exe`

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

## 4. Check it and start it

```bash
build/paintcraft --self-test
```

```bash
scripts/paintcraft
```

Always start the Linux build with `scripts/paintcraft`. That's what keeps the colours in step with Windows and runs the plugin host. You can name pictures to open, and Windows paths work too.

## 5. Add the Linux build to the Start menu

From Ubuntu, in the Paint-Craft folder. If your distribution has another name, change `Ubuntu`:

```bash
powershell.exe -ExecutionPolicy Bypass -File "$(wslpath -w scripts/install-shortcut.ps1)" -Folder "$PWD" -Distro Ubuntu -Color blue
```

`-Color` is the icon's: `blue`, `gold`, `red`, `green`, `purple` or `steel`.

## Colours

The app follows Windows: **Settings > Personalization > Colors**, both the mode and the accent. The `.exe` picks up a change in about two seconds, and the Linux build in six. On GNOME it follows the desktop's mode and accent in the same way.

To choose your own, use the sliders button at the top right, or start it with `--theme light --accent 10893E`.

## If something goes wrong

| What you see | What to do |
|---|---|
| "DISPLAY isn't set", or no window in WSL | Run `wsl --update` and then `wsl --shutdown` in PowerShell, and open Ubuntu again |
| The colours don't follow Windows in WSL | Start it with `scripts/paintcraft`. In Ubuntu, `reg.exe /?` has to print help. If not, WSL's interop is off in `/etc/wsl.conf` |
| Small text on a high-resolution screen, in the Linux build | Start it with `--scale 150`, or another percentage from 100 to 400. The `.exe` follows Windows' setting by itself |
| A `.dll` plugin isn't in the menu | **Plugins > About plugins** says why. See [PLUGINS.md](PLUGINS.md) |
| Rattle's bootstrap stops with an error | It is most often memory. Try `JOBS=1 scripts/rattle-compiler.sh ~/rattle/rattle`, which goes on from where it stopped in the first stage |

The Linux build's files:

| | |
|---|---|
| Settings and plugins | `~/.config/paintcraft` |
| Plugins, from Explorer | `\\wsl.localhost\Ubuntu\home\YOU\.config\paintcraft\plugins` |
| The plugin host's log | `~/.config/paintcraft/plugin-host.log` |
