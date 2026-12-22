#!/usr/bin/env bash
# Builds the Windows release on Linux: an installer, a .zip, and the bare
# Paint-Craft.exe, all in build/windows. Rattle can't compile to Windows, so this uses rustc. It needs:
#   rustup target add x86_64-pc-windows-gnu
#   apt install gcc-mingw-w64-x86-64 nsis zip dotnet-sdk-8.0
set -euo pipefail
cd "$(dirname "$0")/.."
version=${VERSION:-0.2.0}
out=build/windows
rm -rf "$out"
mkdir -p "$out/Paint-Craft" build/obj

numbers=${version//./,},0
cat > build/obj/paintcraft.rc <<RC
1 ICON "installer/paintcraft.ico"
1 24 "installer/paintcraft.manifest"
1 VERSIONINFO FILEVERSION $numbers PRODUCTVERSION $numbers
{
  BLOCK "StringFileInfo" { BLOCK "040904b0" {
    VALUE "FileDescription", "Paint-Craft"
    VALUE "ProductName", "Paint-Craft"
    VALUE "FileVersion", "$version"
    VALUE "ProductVersion", "$version"
    VALUE "OriginalFilename", "Paint-Craft.exe"
  } }
  BLOCK "VarFileInfo" { VALUE "Translation", 0x409, 1200 }
}
RC
x86_64-w64-mingw32-windres build/obj/paintcraft.rc -O coff -o build/obj/paintcraft.res.o
rustc --edition 2021 --target x86_64-pc-windows-gnu -C opt-level=3 -C lto=fat -C codegen-units=1 -C panic=abort -C strip=symbols \
  -C link-arg=build/obj/paintcraft.res.o -C link-arg=-Wl,--subsystem,windows \
  --crate-name paintcraft -o "$out/Paint-Craft.exe" src/main.rs

# The host brings its own .NET, so that nobody has to install it.
export DOTNET_CLI_TELEMETRY_OPTOUT=1 DOTNET_NOLOGO=1
dotnet publish plugin-host/PaintCraft.PluginHost.csproj -c Release -r win-x64 --self-contained true \
  -o "$out/Paint-Craft/plugin-host" --property:BaseIntermediateOutputPath="$PWD/build/obj/win/" --property:DebugType=none --verbosity quiet
cp "$out/Paint-Craft.exe" "$out/Paint-Craft/"
cp NOTICE "$out/Paint-Craft/NOTICE.txt"
cp assets/fonts/LICENSE.txt "$out/Paint-Craft/Open Sans license.txt"
# .NET's license asks for these beside it.
net=$(ls -d ~/.nuget/packages/microsoft.netcore.app.runtime.win-x64/* | tail -1)
cp "$net/LICENSE.TXT" "$out/Paint-Craft/plugin-host/dotnet-license.txt"
cp "$net/THIRD-PARTY-NOTICES.TXT" "$out/Paint-Craft/plugin-host/dotnet-third-party-notices.txt"
cp -r plugins/examples "$out/Paint-Craft/example-plugins"
makensis -V2 -WX "-DVERSION=$version" "-DOUT=$PWD/$out" installer/paintcraft.nsi
(cd "$out" && zip -qr -9 "Paint-Craft-$version-windows-x64.zip" Paint-Craft && sha256sum ./*.exe ./*.zip > SHA256SUMS.txt)
rm -r "$out/Paint-Craft"
ls -l "$out"
