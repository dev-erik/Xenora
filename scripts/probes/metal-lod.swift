// SPDX-License-Identifier: GPL-3.0-or-later
// Original Metal research probe; does not establish guest IMAGE_GET_LOD support.
import Metal
import Foundation
import Darwin

func fail(_ message: String) -> Never {
    FileHandle.standardError.write(Data("metal-lod: \(message)\n".utf8))
    exit(1)
}
func require<T>(_ value: T?, _ description: String) -> T {
    guard let value else { fail(description) }
    return value
}
let arguments = Array(CommandLine.arguments.dropFirst())
if arguments == ["--help"] {
    print("Usage: swift scripts/probes/metal-lod.swift [--help | --anisotropy16]\nRuns 21 native Metal draws; coordinate GPU ownership before running.\n--anisotropy16 selects maximum anisotropy16 for the isotropic-footprint experiment.")
    exit(0)
}
guard arguments.isEmpty || arguments == ["--anisotropy16"] else { fail("unknown arguments; use --help") }
let maximumAnisotropy = arguments.isEmpty ? 1 : 16
#if !arch(arm64)
fail("native ARM64 execution is required; Intel/Rosetta execution is unsupported")
#endif
var translated: Int32 = 0
var translatedSize = MemoryLayout<Int32>.size
if sysctlbyname("sysctl.proc_translated", &translated, &translatedSize, nil, 0) == 0 && translated != 0 {
    fail("Rosetta execution is unsupported; run native ARM64 Swift")
}
guard #available(macOS 11.0, *) else { fail("macOS 11 or later is required") }
let d = require(MTLCreateSystemDefaultDevice(), "no Metal device available")
guard d.supportsQueryTextureLOD else {
    fail("device \(d.name) does not support texture LOD queries (supportsQueryTextureLOD=false); no draws submitted")
}
print("device=\(d.name) queryLOD=true maximumAnisotropy=\(maximumAnisotropy)")
let source = """
#include <metal_stdlib>
using namespace metal;
struct V { float4 position [[position]]; float2 uv; };
vertex V vs(uint id [[vertex_id]], constant float &scale [[buffer(0)]]) {
 float2 p = id==0 ? float2(-1,-1) : (id==1 ? float2(3,-1) : float2(-1,3));
 V o; o.position=float4(p,0,1); o.uv=(p+1)*0.5*scale; return o;
}
fragment float4 fs(V v [[stage_in]], texture2d<float> t [[texture(0)]], sampler s [[sampler(0)]]) {
 return float4(t.calculate_clamped_lod(s,v.uv), t.calculate_unclamped_lod(s,v.uv), length(dfdx(v.uv))*64, length(dfdy(v.uv))*64);
}
"""
let opt = MTLCompileOptions(); opt.languageVersion = .version2_3; opt.fastMathEnabled = false
let lib = try d.makeLibrary(source: source, options: opt)
let pd = MTLRenderPipelineDescriptor(); pd.vertexFunction=lib.makeFunction(name:"vs"); pd.fragmentFunction=lib.makeFunction(name:"fs"); pd.colorAttachments[0].pixelFormat = .rgba32Float
let pipeline = try d.makeRenderPipelineState(descriptor: pd)
let td = MTLTextureDescriptor.texture2DDescriptor(pixelFormat:.r32Float,width:64,height:64,mipmapped:true); td.storageMode = .shared; td.usage = .shaderRead
let tex = require(d.makeTexture(descriptor:td), "cannot allocate mipmapped R32Float texture")
for level in 0..<tex.mipmapLevelCount { let n=max(1,64>>level); let values=[Float](repeating:Float(level+1),count:n*n); values.withUnsafeBytes { tex.replace(region:MTLRegionMake2D(0,0,n,n),mipmapLevel:level,withBytes:$0.baseAddress!,bytesPerRow:n*4) } }
let od = MTLTextureDescriptor.texture2DDescriptor(pixelFormat:.rgba32Float,width:16,height:16,mipmapped:false); od.storageMode = .shared; od.usage = .renderTarget
let out = require(d.makeTexture(descriptor:od), "cannot allocate RGBA32Float render target")
let q=require(d.makeCommandQueue(), "cannot create command queue")
var count=0
for clamp: (Float,Float) in [(0,6),(0,2),(1,3)] {
 let sd=MTLSamplerDescriptor(); sd.normalizedCoordinates=true; sd.minFilter = .linear; sd.magFilter = .linear; sd.mipFilter = .linear; sd.maxAnisotropy=maximumAnisotropy; sd.lodMinClamp=clamp.0; sd.lodMaxClamp=clamp.1; sd.sAddressMode = .clampToEdge; sd.tAddressMode = .clampToEdge
 let sampler=require(d.makeSamplerState(descriptor:sd), "cannot create sampler")
 for exponent in -2...4 {
  var scale=Float(pow(2.0,Double(exponent)))/4
  let rp=MTLRenderPassDescriptor(); rp.colorAttachments[0].texture=out; rp.colorAttachments[0].loadAction = .clear; rp.colorAttachments[0].storeAction = .store
  let cb=require(q.makeCommandBuffer(), "cannot create command buffer"); let e=require(cb.makeRenderCommandEncoder(descriptor:rp), "cannot create render encoder")
  e.setRenderPipelineState(pipeline); e.setVertexBytes(&scale,length:4,index:0); e.setFragmentTexture(tex,index:0); e.setFragmentSamplerState(sampler,index:0); e.drawPrimitives(type:.triangle,vertexStart:0,vertexCount:3); e.endEncoding(); cb.commit(); cb.waitUntilCompleted()
  guard cb.status == .completed else { fail("GPU: \(String(describing:cb.error))") }
  var data=[Float](repeating:0,count:16*16*4); data.withUnsafeMutableBytes { out.getBytes($0.baseAddress!,bytesPerRow:16*16,from:MTLRegionMake2D(0,0,16,16),mipmapLevel:0) }
  let expected=[min(max(Float(exponent),clamp.0),clamp.1),Float(exponent),Float(pow(2.0,Double(exponent))),Float(pow(2.0,Double(exponent)))]
  var exact=true
  for pixel in 0..<256 { for component in 0..<4 { if data[pixel*4+component] != expected[component] { exact=false } } }
  print("clamp=\(clamp) raw=\(exponent) first=\(Array(data.prefix(4))) expected=\(expected) all256exact=\(exact)")
  if !exact { fail("mismatch") }; count += 1
 }
}
print("PASS \(count) draws / \(count*256) pixels; exact Float comparisons")
