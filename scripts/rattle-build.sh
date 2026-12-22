#!/usr/bin/env bash
# rattle-build.sh RATTLE [OPTION..]: compiles build/paintcraft with the compiler in the folder RATTLE,
# which is `rattle` in a clone of anthropics/rattle, once rattle-compiler.sh or its bootstrap.sh has run. Bazel isn't needed.
# The options go to `rattle build`, and are -O3 by default. COMPILER names another compiler.
set -euo pipefail
cd "$(dirname "$0")/.."
rattle=$(cd "$1" && pwd)
shift
compiler=${COMPILER:-$rattle/build/rattle}
[ -n "${COMPILER:-}" ] || [ -x "$compiler" ] || compiler=$rattle/build/stage2/rattle
[ -x "$compiler" ] || { echo "$compiler is missing. Run scripts/rattle-compiler.sh $rattle first: see docs/SETUP.md." >&2; exit 1; }
[ $# -gt 0 ] || set -- -O3

library=core,os,access,heap,global,alloc,std
crates=()
for name in ${library//,/ }; do
  uses=$([ "$name" = core ] || echo core
    sed -En 's|^ *(deps = \[)?"//library/([^":]*).*|\2|p' "$rattle/library/$name/BUILD.bazel")
  crates+=("$name=$rattle/library/$name/src/lib.rt$(for u in $uses; do printf ',%s' "$u"; done)")
done
mkdir -p build
"$compiler" build --unproved "$@" --crate-name paintcraft --output build/paintcraft \
  --library-crates "$library" "${crates[@]}" paintcraft=src/main.rs,core,std
chmod +x build/paintcraft
