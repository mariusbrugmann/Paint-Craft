#!/usr/bin/env bash
# Builds build/paintcraft with Rattle, and the plugin host if .NET is here.
#   RATTLE=/path/to/rattle scripts/build.sh
#   scripts/build.sh --rustc        Build with rustc instead, to try the app without building Rattle
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p build

if [ "${1:-}" = --rustc ]; then
  rustc --edition 2021 -C opt-level=3 -C codegen-units=1 -C panic=abort --crate-name paintcraft -o build/paintcraft src/main.rs
else
  : "${RATTLE:?Set RATTLE to the rattle folder of your clone of anthropics/rattle, or pass --rustc. See docs/SETUP.md.}"
  scripts/rattle-build.sh "$RATTLE"
fi
echo "Built build/paintcraft"

if command -v dotnet > /dev/null; then
  export DOTNET_CLI_TELEMETRY_OPTOUT=1 DOTNET_NOLOGO=1
  dotnet build plugin-host/PaintCraft.PluginHost.csproj -c Release -o build/plugin-host \
    --property:BaseIntermediateOutputPath="$PWD/build/obj/" --verbosity quiet
  echo "Built build/plugin-host"
else
  echo "There is no .NET SDK, so .dll plugins won't work. Everything else will."
fi
