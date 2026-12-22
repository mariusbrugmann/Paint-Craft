#!/usr/bin/env bash
# rattle-compiler.sh RATTLE: builds a compiler that can build Paint-Craft, in the folder RATTLE, which is
# `rattle` in a clone of anthropics/rattle. It does the first two of the five stages of RATTLE/bootstrap.sh.
# The others make the compiler itself faster and check that it reproduces itself, so run bootstrap.sh for those.
# Run it again if it stops: it goes on from the work that the first stage saved.
set -euo pipefail
cd "$1"
source bootstrap/steps.sh
mkdir -p build/stage{1,2}
export ANTT_CACHE_DIR=$PWD/build/stage1/antt-cache

if [ ! -x build/stage1/bootstrap ]; then
  echo "Stage 0"
  build_antt
  generate_sources
  bootstrap/mounts/generate.sh
  echo "Stage 1. This takes hours, and can be silent for long."
  compile_with_antt build/stage1/bootstrap
fi

echo "Stage 2"
compile_with_prover build/stage1/bootstrap build/stage2
build_image
link build/stage1/bootstrap build/stage2 rattle --image "$image"
echo "The compiler is $PWD/build/stage2/rattle"
