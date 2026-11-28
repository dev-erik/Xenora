#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Validate the bounded TRIG model against native LLVM, and write Metal test data.

No upstream implementation is copied. Machin's identity generates 2/pi here;
LLVM is invoked as an independent executable oracle targeting gfx1030.
"""
from decimal import Decimal, localcontext
from fractions import Fraction
from math import factorial, isqrt
from pathlib import Path
import json
import os
import re
import struct
import subprocess

ROOT = Path(__file__).resolve().parents[2]
LLVM = Path(os.environ.get('LLVM_BIN', '/opt/homebrew/opt/llvm/bin'))


def digits():
    with localcontext() as context:
        context.prec = 500

        def atan_inverse(k):
            x = Decimal(1) / k
            term = total = x
            n = 1
            while True:
                term *= -x*x
                previous = total
                total += term / (2*n+1)
                if previous == total:
                    return total
                n += 1

        pi = 16*atan_inverse(5) - 4*atan_inverse(239)
        return int(Decimal(2)**1153/pi)


def certified_digits():
    # Independent Chudnovsky derivation: consecutive alternating partial sums
    # bracket S; adjacent integer square roots bracket sqrt(10005).
    def term(k):
        return Fraction((-1)**k * factorial(6*k) * (13591409+545140134*k),
                        factorial(3*k) * factorial(k)**3 * 640320**(3*k))

    partial = sum((term(k) for k in range(40)), Fraction(0))
    lower_sum, upper_sum = sorted((partial, partial+term(40)))
    precision = 2048
    root = isqrt(10005 << (2*precision))
    lower = 2*lower_sum*2**precision / (426880*(root+1))
    upper = 2*upper_sum*2**precision / (426880*root)
    lower_bits = (lower*2**1152).__floor__()
    upper_bits = (upper*2**1152).__floor__()
    assert lower_bits == upper_bits, 'insufficient precision to certify 2/pi'
    return lower_bits


def model(table, exponent, segment):
    start = max(0, exponent-1077) + 53*segment
    integer = (table >> (1152-start-53)) & ((1 << 53)-1)
    if not integer:
        return 0
    power = integer.bit_length()-1
    scale = -53-start+(128 if exponent >= 1968 else 0)
    assert power+scale >= -1022  # no subnormal rounding in the admitted domain
    return ((power+scale+1023) << 52) | ((integer << (52-power)) & ((1 << 52)-1))


def main():
    table = digits()
    assert table == certified_digits(), 'independent pi derivations disagree'
    source = (ROOT/'crates/shader/src/wide_math.rs').read_text()
    array = source.split('constant uint xenora_two_over_pi[36] = {', 1)[1].split('};', 1)[0]
    words = [int(x, 16) for x in re.findall(r'0x([0-9a-f]{8})u', array)]
    expected_words = [(table >> (32*i)) & 0xffffffff for i in reversed(range(36))]
    assert words == expected_words, 'MSL constant differs from generated 2/pi'
    reference = (ROOT/'crates/ref/src/trig_preop.rs').read_text()
    assert f'b"{table:01152b}"' in reference, 'reference constant differs from generated 2/pi'
    ir = ['declare double @llvm.amdgcn.trig.preop.f64(double, i32)']
    cases = []
    # All exponent fields, masked-selector aliases and sign/mantissa variations.
    for exponent in range(2048):
        for segment in range(3):
            for variation in range(4):
                bits = (exponent << 52) | [0, 0x8000000000000000, 0x0000000000000001, 0x800fffffffffffff][variation]
                selector = segment + 32*variation
                name = len(cases)
                cases.append((exponent, segment, variation, bits, selector))
                ir.append(f'define i64 @r{name}() {{ %x=call double @llvm.amdgcn.trig.preop.f64(double 0x{bits:016X}, i32 {selector})\n %r=bitcast double %x to i64\n ret i64 %r }}')
    result = subprocess.run([str(LLVM/'opt'), '-passes=instcombine', '-S', '-mtriple=amdgcn-amd-amdhsa', '-mcpu=gfx1030', '-o', '-'], input='\n'.join(ir), text=True, capture_output=True, check=True)
    outputs = {int(i): int(v) & ((1 << 64)-1) for i, v in re.findall(r'define i64 @r(\d+)\(\).*?ret i64 (-?\d+)', result.stdout, re.S)}
    assert len(outputs) == len(cases), 'LLVM left calls unevaluated'
    binary = bytearray()
    for i, (exponent, segment, variation, bits, selector) in enumerate(cases):
        expected = model(table, exponent, segment)
        assert outputs[i] == expected, (hex(bits), selector, hex(outputs[i]), hex(expected))
        if variation == 0:
            binary.extend(struct.pack('<Q', outputs[i]))
    artifacts = ROOT/'artifacts'
    artifacts.mkdir(exist_ok=True)
    (artifacts/'trig-preop-oracle.bin').write_bytes(binary)
    version = subprocess.check_output([str(LLVM/'opt'), '--version'], text=True).splitlines()[0]
    (artifacts/'trig-preop-oracle.json').write_text(json.dumps({'oracle': version, 'target': 'gfx1030', 'comparisons': len(cases), 'rows': len(binary)//8, 'order': 'raw exponent 0..2047, then segment 0..2', 'evidence': 'compiler agreement, not RDNA2 or Xbox hardware capture'}, indent=2)+'\n')
    print(f'{len(cases)} exact compiler comparisons passed; {len(binary)//8} native-test rows generated.')


if __name__ == '__main__':
    main()
