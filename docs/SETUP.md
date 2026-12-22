# Setup guide

Rattle compiles only to Linux on x86-64. So Paint-Craft is a Linux program, and on Windows it runs in WSL 2, which shows its window among your others. There is no native `.exe`.

| | Needed for |
|---|---|
| Windows 11, or Windows 10 22H2, with WSL 2 | Running it on Windows |
| Any x86-64 Linux with X11 or XWayland | Running it on Linux |
| [Rattle](https://github.com/anthropics/rattle), built from source | The Rattle build |
| [rustup](https://rustup.rs) | Building Rattle, or the quick build below |
| .NET 8 SDK | paint.net `.dll` plugins only |

## 1. Windows: turn on WSL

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

Rattle has no download yet, so its compiler has to build itself first. Its README asks for **32 GB of memory and four to six hours on 12 cores**. You do this once.

```bash
git clone https://github.com/anthropics/rattle.git ~/rattle
```

```bash
(cd ~/rattle/antt && rustup target add x86_64-unknown-linux-musl)
```

```bash
(cd ~/rattle/rattle && ./bootstrap.sh)
```

WSL gets half of your PC's memory by default. To give it more, put this in `%UserProfile%\.wslconfig` and run `wsl --shutdown`:

```ini
[wsl2]
memory=32GB
```

Then build Paint-Craft, which doesn't need Bazel:

```bash
RATTLE=~/rattle/rattle scripts/build.sh
```

This is an `--unproved` build, which means that Rattle compiles the code and proves nothing about it.

## 4. Check it and start it

```bash
build/paintcraft --self-test
```

```bash
scripts/paintcraft
```

Always start it with `scripts/paintcraft`. That's what keeps the colours in step with Windows and runs the plugin host. You can name pictures to open, and Windows paths work too.

## 5. Add it to the Start menu

From Ubuntu, in the Paint-Craft folder. If your distribution has another name, change `Ubuntu`:

```bash
powershell.exe -ExecutionPolicy Bypass -File "$(wslpath -w scripts/install-shortcut.ps1)" -Folder "$PWD" -Distro Ubuntu -Color blue
```

`-Color` is the icon's: `blue`, `gold`, `red`, `green`, `purple` or `steel`.

## Colours

The app follows Windows: **Settings > Personalization > Colors**, both the mode and the accent. It picks up a change in about six seconds. On GNOME it follows the desktop's mode and accent in the same way.

To choose your own, use the sliders button at the top right, or start it with `--theme light --accent 10893E`.

## If something goes wrong

| What you see | What to do |
|---|---|
| "DISPLAY isn't set", or no window on Windows | Run `wsl --update` and then `wsl --shutdown` in PowerShell, and open Ubuntu again |
| The colours don't follow Windows | Start it with `scripts/paintcraft`. In Ubuntu, `reg.exe /?` has to print help. If not, WSL's interop is off in `/etc/wsl.conf` |
| Small or blurry text on a high-resolution screen | The app has no scaling of its own, and WSL's is whole steps only |
| A `.dll` plugin isn't in the menu | **Plugins > About plugins** says why. See [PLUGINS.md](PLUGINS.md) |
| Rattle's bootstrap stops with an error | It is most often memory. Try `JOBS=1 ./bootstrap.sh`, which goes on from where it stopped in the first stage |

Your files:

| | |
|---|---|
| Settings and plugins | `~/.config/paintcraft` |
| Plugins, from Explorer | `\\wsl.localhost\Ubuntu\home\YOU\.config\paintcraft\plugins` |
| The plugin host's log | `~/.config/paintcraft/plugin-host.log` |
