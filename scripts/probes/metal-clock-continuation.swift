// SPDX-License-Identifier: GPL-3.0-or-later
// Original research: GPU-produced timestamp consumed by a later GPU continuation.
// This does not implement either AMD clock instruction or establish clock units.
import Metal
import Foundation
import Darwin
func fail(_ s: String) -> Never { FileHandle.standardError.write(Data((s + "\n").utf8)); exit(1) }
func need<T>(_ x: T?, _ s: String) -> T { guard let x else { fail(s) }; return x }
let args = Array(CommandLine.arguments.dropFirst())
if args == ["--help"] { print("Usage: swift scripts/probes/metal-clock-continuation.swift [--help | --same-buffer]\nResearch only: eight GPU stages, timestamp resolves and continuations.\nDefault waits for sampling completion before encoding the GPU resolve.\n--same-buffer tests the original ordering and may fail on affected drivers.\nCoordinate exclusive GPU ownership. No AMD clock implementation is claimed."); exit(0) }
guard args.isEmpty || args == ["--same-buffer"] else { fail("unknown arguments; use --help") }
let completionGated = args.isEmpty
#if !arch(arm64)
fail("native ARM64 is required")
#endif
var translated: Int32 = 0
var size = MemoryLayout<Int32>.size
if sysctlbyname("sysctl.proc_translated", &translated, &size, nil, 0) == 0 && translated != 0 { fail("Rosetta is unsupported") }
guard #available(macOS 11.0, *) else { fail("requires macOS 11 or later") }
let device = need(MTLCreateSystemDefaultDevice(), "no Metal device")
guard device.supportsCounterSampling(.atStageBoundary) else { fail("stage-boundary counters unsupported; no GPU evidence") }
let set = need(device.counterSets?.first { $0.name == MTLCommonCounterSet.timestamp.rawValue }, "timestamp counter set unavailable")
guard set.counters.contains(where: { $0.name == MTLCommonCounter.timestamp.rawValue }) else { fail("timestamp counter missing") }
print("device=\(device.name) os=\(ProcessInfo.processInfo.operatingSystemVersionString) completionGated=\(completionGated)")
let rounds = 8, lanes = 64
let source = """
#include <metal_stdlib>
using namespace metal;
kernel void advance(device uint *state [[buffer(0)]], constant uint &round [[buffer(1)]], uint id [[thread_position_in_grid]]) {
 uint v = state[id];
 for (uint j = 0; j < 257u + round; ++j) v = v * 1664525u + 1013904223u;
 state[id] = v;
}
kernel void resume_state(device uint *state [[buffer(0)]], const device ulong *clocks [[buffer(1)]], device uint *out [[buffer(2)]], constant uint &round [[buffer(3)]], uint id [[thread_position_in_grid]]) {
 ulong start = clocks[2u*round], end = clocks[2u*round+1u];
 uint at = (round*64u+id)*5u;
 out[at] = uint(start); out[at+1] = uint(start >> 32);
 out[at+2] = uint(end); out[at+3] = uint(end >> 32);
 // The next stage depends on the real captured time, not an uploaded clock value.
 uint v = state[id] ^ uint(end) ^ uint(end >> 32);
 state[id] = v; out[at+4] = v;
}
"""
do {
 let options = MTLCompileOptions(); options.languageVersion = .version2_3; options.fastMathEnabled = false
 let library = try device.makeLibrary(source: source, options: options)
 let advance = try device.makeComputePipelineState(function: need(library.makeFunction(name: "advance"), "advance function"))
 let resume = try device.makeComputePipelineState(function: need(library.makeFunction(name: "resume_state"), "resume function"))
 let descriptor = MTLCounterSampleBufferDescriptor(); descriptor.counterSet = set; descriptor.sampleCount = rounds*2; descriptor.storageMode = .private
 let samples = try device.makeCounterSampleBuffer(descriptor: descriptor)
 let clocks = need(device.makeBuffer(length: rounds*16, options: .storageModePrivate), "clock buffer")
 let mirror = need(device.makeBuffer(length: rounds*16, options: .storageModeShared), "clock mirror")
 let state = need(device.makeBuffer(length: lanes*4, options: .storageModeShared), "state buffer")
 let output = need(device.makeBuffer(length: rounds*lanes*5*4, options: .storageModeShared), "output buffer")
 var expected = (0..<lanes).map { UInt32($0 + 1) }
 _ = expected.withUnsafeBytes { memcpy(state.contents(), $0.baseAddress!, lanes*4) }
 memset(output.contents(), 0xff, output.length); memset(mirror.contents(), 0xff, mirror.length)
 let queue = need(device.makeCommandQueue(), "queue")
 var command = need(queue.makeCommandBuffer(), "command")
 let initialize = need(command.makeBlitCommandEncoder(), "initialize")
 initialize.fill(buffer: clocks, range: 0..<clocks.length, value: 0xff); initialize.endEncoding()
 for r in 0..<rounds {
  var round = UInt32(r)
  let pass = MTLComputePassDescriptor()
  let attachment = pass.sampleBufferAttachments[0]!
  attachment.sampleBuffer = samples; attachment.startOfEncoderSampleIndex = 2*r; attachment.endOfEncoderSampleIndex = 2*r+1
  let first = need(command.makeComputeCommandEncoder(descriptor: pass), "advance encoder")
  first.setComputePipelineState(advance); first.setBuffer(state, offset: 0, index: 0); first.setBytes(&round, length: 4, index: 1)
  first.dispatchThreads(MTLSize(width: lanes,height: 1,depth: 1), threadsPerThreadgroup: MTLSize(width: min(lanes,advance.maxTotalThreadsPerThreadgroup),height: 1,depth: 1)); first.endEncoding()
  if completionGated {
   // Encode and submit the resolve only after host-observed sampling completion.
   // The continuation reads the GPU-private resolved buffer directly; the CPU
   // neither reads nor uploads timestamp values between stages.
   command.commit(); command.waitUntilCompleted()
   guard command.status == .completed else { fail("sampling command failed: \(String(describing:command.error))") }
   command = need(queue.makeCommandBuffer(), "continuation command")
  }
  let resolve = need(command.makeBlitCommandEncoder(), "resolve encoder")
  resolve.resolveCounters(samples, range: (2*r)..<(2*r+2), destinationBuffer: clocks, destinationOffset: r*16); resolve.endEncoding()
  let second = need(command.makeComputeCommandEncoder(), "resume encoder")
  second.setComputePipelineState(resume); second.setBuffer(state, offset: 0,index: 0); second.setBuffer(clocks,offset: 0,index: 1); second.setBuffer(output,offset: 0,index: 2); second.setBytes(&round,length: 4,index: 3)
  second.dispatchThreads(MTLSize(width: lanes,height: 1,depth: 1),threadsPerThreadgroup: MTLSize(width: min(lanes,resume.maxTotalThreadsPerThreadgroup),height: 1,depth: 1)); second.endEncoding()
 }
 let copy = need(command.makeBlitCommandEncoder(), "mirror encoder")
 copy.copy(from: clocks,sourceOffset: 0,to: mirror,destinationOffset: 0,size: clocks.length); copy.endEncoding()
 command.commit(); command.waitUntilCompleted()
 guard command.status == .completed else { fail("GPU failed: \(String(describing:command.error))") }
 let raw = mirror.contents().bindMemory(to: UInt64.self,capacity: rounds*2)
 let result = output.contents().bindMemory(to: UInt32.self,capacity: rounds*lanes*5)
 for r in 0..<rounds {
  let start = raw[r*2], end = raw[r*2+1]
  guard start != 0 && end != 0 && start != MTLCounterErrorValue && end != MTLCounterErrorValue && end >= start else { fail("invalid or reversed timestamp round=\(r) start=\(start) end=\(end)") }
  if r > 0 && start < raw[(r-1)*2+1] { fail("nonmonotonic stage timestamps") }
  for lane in 0..<lanes {
   let at = (r*lanes+lane)*5
   for _ in 0..<(257+r) { expected[lane] = expected[lane] &* 1664525 &+ 1013904223 }
   expected[lane] ^= UInt32(truncatingIfNeeded:end) ^ UInt32(end >> 32)
   let words = [UInt32(truncatingIfNeeded:start),UInt32(start >> 32),UInt32(truncatingIfNeeded:end),UInt32(end >> 32),expected[lane]]
   for k in 0..<5 { guard result[at+k] == words[k] else { fail("readback mismatch round=\(r) lane=\(lane) word=\(k)") } }
  }
  print("round=\(r) rawStart=\(start) rawEnd=\(end) all64ContinuationsExact=true")
 }
 let finalState = state.contents().bindMemory(to: UInt32.self,capacity: lanes)
 for lane in 0..<lanes { guard finalState[lane] == expected[lane] else { fail("final state mismatch") } }
 print("PASS device=\(device.name) stages=8 continuations=512 checkedWords=2560 timestamps=16; raw GPU timestamp counter, units unassigned; no AMD clock support claim")
} catch { fail("Metal setup failed: \(error)") }
