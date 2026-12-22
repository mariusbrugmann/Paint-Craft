#!/usr/bin/env bash
# Builds the Windows release on Linux: an installer, a .zip, and the bare
# Paint-Craft.exe, all in build/windows. It needs:
#   rustup target add x86_64-pc-windows-gnu
#   apt install gcc-mingw-w64-x86-64 nsis zip dotnet-sdk-8.0
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml)
out=build/windows
rm -rf "$out"
mkdir -p "$out/Paint-Craft" build/obj

cargo build --release --target x86_64-pc-windows-gnu
cp target/x86_64-pc-windows-gnu/release/paintcraft.exe "$out/Paint-Craft.exe"

# The host brings its own .NET, so that nobody has to install it.
export DOTNET_CLI_TELEMETRY_OPTOUT=1 DOTNET_NOLOGO=1
dotnet publish plugin-host/PaintCraft.PluginHost.csproj -c Release -r win-x64 --self-contained true \
  -o "$out/Paint-Craft/plugin-host" --property:BaseIntermediateOutputPath="$PWD/build/obj/win/" --property:DebugType=none --verbosity quiet
cp "$out/Paint-Craft.exe" "$out/Paint-Craft/"
cp NOTICE "$out/Paint-Craft/NOTICE.txt"
cp THIRD-PARTY.txt "$out/Paint-Craft/"
cp src/fonts/LICENSE.txt "$out/Paint-Craft/Open Sans license.txt"
# .NET's license asks for these beside it.
net=$(ls -d ~/.nuget/packages/microsoft.netcore.app.runtime.win-x64/* | tail -1)
cp "$net/LICENSE.TXT" "$out/Paint-Craft/plugin-host/dotnet-license.txt"
cp "$net/THIRD-PARTY-NOTICES.TXT" "$out/Paint-Craft/plugin-host/dotnet-third-party-notices.txt"
cp -r plugins/examples "$out/Paint-Craft/example-plugins"
makensis -V2 -WX "-DVERSION=$version" "-DOUT=$PWD/$out" installer/paintcraft.nsi
(cd "$out" && zip -qr -9 "Paint-Craft-$version-windows-x64.zip" Paint-Craft && sha256sum ./*.exe ./*.zip > SHA256SUMS.txt)
rm -r "$out/Paint-Craft"
ls -l "$out"
