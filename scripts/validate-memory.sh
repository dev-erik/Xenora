#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
if [[ ${1:-} == --help ]]; then
    echo 'Usage: scripts/validate-memory.sh'
    echo 'Validates bounded S3.5 memory forms, shared/ordered synchronization, parameter interpolation, bounded BVH boxes, fragment LOD and realtime continuations: CPU/reference, LLVM encodings and native Metal execution.'
    echo 'Requires native arm64 macOS, the repository Rust toolchain and LLVM.'
    echo 'Logs are saved under artifacts/memory-*. No rendering window opens.'
    exit 0
fi
if [[ $# != 0 ]]; then echo 'Use --help for usage.' >&2; exit 2; fi
cd "$(dirname "$0")/.."
if [[ $(uname -s) != Darwin || $(uname -m) != arm64 ]]; then
    echo 'Native arm64 macOS is required.' >&2; exit 2
fi
export CARGO_BUILD_TARGET=aarch64-apple-darwin
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-2}
case "$CARGO_BUILD_JOBS" in 1|2) ;; *) echo 'CARGO_BUILD_JOBS must be 1..2.' >&2; exit 2;; esac
export LLVM_BIN=${LLVM_BIN:-$(brew --prefix llvm)/bin}
export MTL_DEBUG_LAYER=1 MTL_SHADER_VALIDATION=1
export MTL_SHADER_VALIDATION_REPORT_TO_STDERR=1 MTL_SHADER_VALIDATION_ABORT_ON_FAULT=1
mkdir -p artifacts
lock=artifacts/graphics-validation.lock
if ! mkdir "$lock" 2>/dev/null; then
    echo "Another graphics validation may be active: $lock" >&2; exit 2
fi
trap 'rmdir "$lock"' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
logs=$(mktemp -d "$PWD/artifacts/memory-XXXXXX")
run() {
    local label=$1
    shift
    echo "Running $label"
    "$@" 2>&1 | tee "$logs/$label.log"
}
tests() {
    local label=$1
    run "$@"
    if ! grep -Eq 'test result: ok\. [1-9][0-9]* passed;' "$logs/$label.log"; then
        echo "No passing tests selected: $label" >&2; exit 1
    fi
}
echo "Logs: $logs"
tests cpu cargo test --locked -p xenora-decoder -p xenora-shader -p xenora-ref --test memory_batch --test memory_batch2 --test memory_batch3 --test memory_batch4 --test memory_batch5 --test memory_batch6 --test memory_batch7 --test memory_batch8 --test memory_batch9 --test memory_batch9_extra --no-fail-fast
tests llvm cargo test --locked -p xenora-decoder --test memory_batch --test memory_batch2 --test memory_batch3 --test memory_batch4 --test memory_batch5 --test memory_batch6 --test memory_batch7 --test memory_batch8 --test memory_batch9 --test memory_batch9_extra --test gfx1030 -- --include-ignored
tests metal cargo test --locked -p xenora-metal --features gpu-tests --test memory_batch --test memory_batch2 --test memory_batch3 --test memory_batch4 --test memory_batch5 --test memory_batch6 --test memory_batch7 --test memory_batch8 --test memory_batch9 --test memory_batch9_extra --test memory_batch9_fixed -- --include-ignored --test-threads=1
tests interpolation-cpu cargo test --locked -p xenora-decoder -p xenora-shader --test interpolation_e64
tests interpolation-llvm cargo test --locked -p xenora-decoder --test interpolation_e64 -- --ignored
tests interpolation-metal cargo test --locked -p xenora-metal --features gpu-tests --test interpolation_e64 -- --ignored --test-threads=1
tests shared-adapter-cpu cargo test --locked -p xenora-decoder -p xenora-shader --test shared_adapter
tests shared-cpu cargo test --locked -p xenora-shader --test shared_memory
tests shared-reference cargo test --locked -p xenora-ref --test shared_memory
tests shared-llvm cargo test --locked -p xenora-decoder --test shared_adapter -- --ignored
tests shared-metal cargo test --locked -p xenora-metal --features gpu-tests --test shared_adapter --test shared_memory -- --ignored --test-threads=1
tests gws-cpu cargo test --locked -p xenora-decoder -p xenora-shader -p xenora-ref --test gws
tests gws-llvm cargo test --locked -p xenora-decoder --test gws -- --ignored
tests gws-metal cargo test --locked -p xenora-metal --features gpu-tests --test gws -- --ignored --test-threads=1
tests global-addtid-cpu cargo test --locked -p xenora-decoder -p xenora-shader -p xenora-ref --test global_addtid
tests global-addtid-llvm cargo test --locked -p xenora-decoder --test global_addtid -- --ignored
tests global-addtid-metal cargo test --locked -p xenora-metal --features gpu-tests --test global_addtid -- --ignored --test-threads=1
tests parameter-cpu cargo test --locked -p xenora-decoder -p xenora-shader -p xenora-ref --test parameter_interpolation
tests parameter-llvm cargo test --locked -p xenora-decoder --test parameter_interpolation -- --ignored
tests parameter-metal cargo test --locked -p xenora-metal --features gpu-tests --test parameter_interpolation -- --ignored --test-threads=1
tests ordered-cpu cargo test --locked -p xenora-decoder -p xenora-shader -p xenora-ref --test ordered_count
tests adapter-fixture-oracles cargo test --locked -p xenora-metal --test global_addtid_cpu --test ordered_count_cpu
tests ordered-llvm cargo test --locked -p xenora-decoder --test ordered_count -- --ignored
tests ordered-metal cargo test --locked -p xenora-metal --features gpu-tests --test ordered_count -- --ignored --test-threads=1
tests bvh-cpu cargo test --locked -p xenora-decoder -p xenora-shader -p xenora-ref --test bvh
tests bvh-llvm cargo test --locked -p xenora-decoder --test bvh -- --ignored
tests bvh-metal cargo test --locked -p xenora-metal --features gpu-tests --test bvh -- --ignored --test-threads=1
tests lod-clock-cpu cargo test --locked -p xenora-decoder -p xenora-shader -p xenora-ref --test image_lod --test clock
tests clock-progression-cpu cargo test --locked -p xenora-metal --lib compute::clock::tests
tests lod-clock-llvm cargo test --locked -p xenora-decoder --test image_lod --test clock -- --ignored
tests lod-clock-metal cargo test --locked -p xenora-metal --features gpu-tests --test image_lod --test clock -- --ignored --test-threads=1
run fixtures scripts/assemble-fixture.sh --check
run status python3 scripts/audit/status.py --check
run semantics python3 scripts/audit/semantic_coverage.py --check
run checklist python3 scripts/audit/shader_checklist.py --check
echo "Memory validation passed. Logs: $logs"
