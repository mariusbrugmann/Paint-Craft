#!/usr/bin/env bash
# Builds target/release/paintcraft, and the host for .dll plugins if .NET is here.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release

if command -v dotnet > /dev/null; then
  export DOTNET_CLI_TELEMETRY_OPTOUT=1 DOTNET_NOLOGO=1
  dotnet build plugin-host/PaintCraft.PluginHost.csproj -c Release -o build/plugin-host \
    --property:BaseIntermediateOutputPath="$PWD/build/obj/" --verbosity quiet
  echo "Built build/plugin-host"
else
  echo "There is no .NET SDK, so .dll plugins won't work. Everything else will."
fi
