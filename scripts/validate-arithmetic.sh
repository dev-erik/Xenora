#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
if [[ ${1:-} == --help ]]; then
    echo 'Usage: scripts/validate-arithmetic.sh'
    echo 'Runs CPU, LLVM and native Metal checks for relative and extended arithmetic.'
    echo 'Requires native arm64 macOS, the repository Rust toolchain and LLVM.'
    echo 'Logs are saved under artifacts/arithmetic-*. No rendering window opens.'
    exit 0
fi
if [[ $# != 0 ]]; then echo 'Use --help for usage.' >&2; exit 2; fi
cd "$(dirname "$0")/.."
if [[ $(uname -s) != Darwin || $(uname -m) != arm64 ]]; then
    echo 'Native arm64 macOS is required.' >&2; exit 2
fi
export CARGO_BUILD_TARGET=aarch64-apple-darwin
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-2}
case "$CARGO_BUILD_JOBS" in 1|2|3|4) ;; *) echo 'CARGO_BUILD_JOBS must be 1..4.' >&2; exit 2;; esac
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
logs=$(mktemp -d "$PWD/artifacts/arithmetic-XXXXXX")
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
tests cpu cargo test --locked -p xenora-decoder -p xenora-isa -p xenora-shader -p xenora-ref -p xenora-semantic-review --no-fail-fast
tests llvm cargo test --locked -p xenora-decoder --test gfx1030 --test final_packed --test relative_moves --test multiword_llvm --test fp64_arithmetic --test division_arithmetic --test trig_preop --test unresolved_arithmetic --no-fail-fast -- --include-ignored
tests compute cargo test --locked -p xenora-semantic-review --test final_packed --test fp64_unary --test relative_moves --test multiword_sad --test mad64 native_ -- --include-ignored --test-threads=1
run trig-oracle python3 scripts/qa/trig_preop_oracle.py
tests trig-ref cargo test --locked -p xenora-ref --test trig_preop -- --include-ignored
tests final-two cargo test --locked -p xenora-metal --features gpu-tests --test final_two -- --include-ignored --test-threads=1
tests trig cargo test --locked -p xenora-metal --features gpu-tests --test trig_preop -- --include-ignored --test-threads=1
tests fp64 cargo test --locked -p xenora-metal --features gpu-tests --test fp64_arithmetic --test division_arithmetic -- --include-ignored --test-threads=1
tests graphics-packed cargo test --locked -p xenora-metal --features gpu-tests --test native_compute final_packed_graphics -- --test-threads=1
tests graphics-fp64 cargo test --locked -p xenora-metal --features gpu-tests --test native_compute final_fp64_graphics -- --test-threads=1
run fixtures scripts/assemble-fixture.sh --check
run status python3 scripts/audit/status.py --check
run semantics python3 scripts/audit/semantic_coverage.py --check
run checklist python3 scripts/audit/shader_checklist.py --check
echo "Arithmetic validation passed. Logs: $logs"
