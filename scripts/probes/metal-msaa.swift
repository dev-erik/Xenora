// SPDX-License-Identifier: GPL-3.0-or-later
// Original target-side Metal research probe; no AMD mapping or guest support claim.
// Public API facts: https://developer.apple.com/metal/Metal-Shading-Language-Specification.pdf
// https://developer.apple.com/documentation/metal/mtldevice/supportstexturesamplecount(_:)
import Metal
import Foundation
import Darwin

func fail(_ message: String) -> Never {
    FileHandle.standardError.write(Data("metal-msaa: \(message)\n".utf8))
    exit(1)
}
func require<T>(_ value: T?, _ description: String) -> T {
    guard let value else { fail(description) }
    return value
}
let arguments = Array(CommandLine.arguments.dropFirst())
if arguments == ["--help"] {
    print("""
    Usage: swift scripts/probes/metal-msaa.swift [--help]
    Tests R32Float multisample render-and-read at supported counts 2, 4, 8.
    Each supported count submits one draw and one compute dispatch, checking
    all 13x7 pixels and samples exactly. Unsupported counts are reported, not passed.
    Coordinate GPU ownership before running. --help performs no Metal work.
    Target-side research only; establishes no AMD mapping or guest instruction support.
    """)
    exit(0)
}
guard arguments.isEmpty else { fail("unknown arguments; use --help") }
#if !arch(arm64)
fail("native ARM64 execution is required; Intel/Rosetta execution is unsupported")
#endif
var translated: Int32 = 0
var translatedSize = MemoryLayout<Int32>.size
if sysctlbyname("sysctl.proc_translated", &translated, &translatedSize, nil, 0) == 0 && translated != 0 {
    fail("Rosetta execution is unsupported; run native ARM64 Swift")
}
guard #available(macOS 11.0, *) else { fail("macOS 11 or later is required") }
let device = require(MTLCreateSystemDefaultDevice(), "no Metal device available")
let counts = [2, 4, 8]
let supported = counts.filter { device.supportsTextureSampleCount($0) }
print("device=\(device.name) format=R32Float pixels=13x7")
for count in counts where !supported.contains(count) {
    print("UNSUPPORTED samples=\(count) supportsTextureSampleCount=false; no work submitted for this count")
}
guard !supported.isEmpty else { fail("none of 2/4/8 samples supported; no GPU evidence") }

let source = """
#include <metal_stdlib>
using namespace metal;
vertex float4 msaa_vertex(uint id [[vertex_id]]) {
    float2 p = id == 0 ? float2(-1, -1) : (id == 1 ? float2(3, -1) : float2(-1, 3));
    return float4(p, 0, 1);
}
fragment float msaa_fragment(float4 position [[position]], uint sample [[sample_id]]) {
    // Integer pixel coordinates remain identical for every sample within a pixel.
    // All values are small positive integers, exactly representable in FP32.
    uint2 pixel = uint2(position.xy);
    return float(1u + pixel.x + 32u * pixel.y + 1024u * sample);
}
kernel void msaa_read(texture2d_ms<float, access::read> image [[texture(0)]],
                      device uint *output [[buffer(0)]], uint index [[thread_position_in_grid]]) {
    uint samples = image.get_num_samples();
    uint width = image.get_width();
    if (index >= width * image.get_height() * samples) return;
    uint pixel = index / samples;
    uint sample = index % samples;
    output[index] = as_type<uint>(image.read(uint2(pixel % width, pixel / width), sample).x);
}
"""
let width = 13, height = 7
let options = MTLCompileOptions()
options.languageVersion = .version2_3
options.fastMathEnabled = false

do {
    let library = try device.makeLibrary(source: source, options: options)
    let vertex = require(library.makeFunction(name: "msaa_vertex"), "missing vertex function")
    let fragment = require(library.makeFunction(name: "msaa_fragment"), "missing fragment function")
    let reader = require(library.makeFunction(name: "msaa_read"), "missing compute function")
    let compute = try device.makeComputePipelineState(function: reader)
    let queue = require(device.makeCommandQueue(), "cannot create command queue")
    var checked = 0
    for count in supported {
        print("TEST samples=\(count) supportsTextureSampleCount=true")
        let descriptor = MTLTextureDescriptor()
        descriptor.textureType = .type2DMultisample
        descriptor.pixelFormat = .r32Float
        descriptor.width = width
        descriptor.height = height
        descriptor.sampleCount = count
        descriptor.storageMode = .private
        descriptor.usage = [.renderTarget, .shaderRead]
        let texture = require(device.makeTexture(descriptor: descriptor), "cannot allocate R32Float texture samples=\(count)")
        let pipelineDescriptor = MTLRenderPipelineDescriptor()
        pipelineDescriptor.vertexFunction = vertex
        pipelineDescriptor.fragmentFunction = fragment
        pipelineDescriptor.rasterSampleCount = count
        pipelineDescriptor.colorAttachments[0].pixelFormat = .r32Float
        let render = try device.makeRenderPipelineState(descriptor: pipelineDescriptor)
        let words = width * height * count
        let output = require(device.makeBuffer(length: words * 4, options: .storageModeShared), "cannot allocate readback")
        // Unwritten words must fail even if a dispatch accidentally omits some samples.
        memset(output.contents(), 0xff, words * 4)
        let pass = MTLRenderPassDescriptor()
        pass.colorAttachments[0].texture = texture
        pass.colorAttachments[0].loadAction = .clear
        pass.colorAttachments[0].clearColor = MTLClearColorMake(-1, 0, 0, 0)
        pass.colorAttachments[0].storeAction = .store // Preserve individual samples; no resolve.
        let command = require(queue.makeCommandBuffer(), "cannot create command buffer")
        let draw = require(command.makeRenderCommandEncoder(descriptor: pass), "cannot create render encoder")
        draw.setRenderPipelineState(render)
        draw.setViewport(MTLViewport(originX: 0, originY: 0, width: Double(width), height: Double(height), znear: 0, zfar: 1))
        draw.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3)
        draw.endEncoding()
        // Default tracked resources order this read after the render encoder's writes.
        let read = require(command.makeComputeCommandEncoder(), "cannot create compute encoder")
        read.setComputePipelineState(compute)
        read.setTexture(texture, index: 0)
        read.setBuffer(output, offset: 0, index: 0)
        let group = min(64, compute.maxTotalThreadsPerThreadgroup)
        read.dispatchThreads(MTLSize(width: words, height: 1, depth: 1),
                             threadsPerThreadgroup: MTLSize(width: group, height: 1, depth: 1))
        read.endEncoding()
        command.commit()
        command.waitUntilCompleted()
        guard command.status == .completed else {
            fail("GPU samples=\(count): \(String(describing: command.error))")
        }
        let actual = output.contents().bindMemory(to: UInt32.self, capacity: words)
        for y in 0..<height {
            for x in 0..<width {
                for sample in 0..<count {
                    let index = (y * width + x) * count + sample
                    let expected = Float(1 + x + 32 * y + 1024 * sample).bitPattern
                    guard actual[index] == expected else {
                        fail("samples=\(count) pixel=(\(x),\(y)) sample=\(sample) actualBits=\(String(actual[index], radix: 16)) expectedBits=\(String(expected, radix: 16))")
                    }
                }
            }
        }
        checked += words
        print("PASS samples=\(count) exactValues=\(words) draws=1 computeDispatches=1")
    }
    print("PASS supportedCounts=\(supported) unsupportedCounts=\(counts.filter { !supported.contains($0) }) exactValues=\(checked)")
    print("Target-side Metal evidence only; no AMD mapping or guest support established.")
} catch {
    fail("Metal setup/compilation: \(error)")
}
