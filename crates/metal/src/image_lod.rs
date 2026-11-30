// SPDX-License-Identifier: GPL-3.0-or-later
//! Dedicated native fragment execution for the bounded GET_LOD policy.
use crate::{MetalError, NativeCompute};
use objc2::{rc::autoreleasepool, runtime::NSObjectProtocol, sel};
use objc2_foundation::NSString;
use objc2_metal::*;
use std::ptr::NonNull;
use xenora_shader::CompiledImageLod;

fn region(n: usize) -> MTLRegion {
    MTLRegion {
        origin: MTLOrigin { x: 0, y: 0, z: 0 },
        size: MTLSize {
            width: n,
            height: n,
            depth: 1,
        },
    }
}
impl NativeCompute {
    /// Execute a real affine fragment draw with a complete original R32Float mip chain.
    /// Returns four raw VGPR words per pixel, in top-left row-major 16x16 order.
    /// Capability, shape, allocation and compilation errors submit no draw.
    pub fn run_compiled_image_lod(
        &self,
        program: &CompiledImageLod,
        texels: &[u32],
    ) -> Result<Vec<[u32; 4]>, MetalError> {
        program
            .validate_texture(texels)
            .map_err(|e| MetalError::new("LOD texture", e.to_string()))?;
        let d = self.device();
        if !d.respondsToSelector(sel!(supportsQueryTextureLOD)) || !d.supportsQueryTextureLOD() {
            return Err(MetalError::new(
                "LOD capability",
                "supportsQueryTextureLOD required",
            ));
        }
        autoreleasepool(|_| {
            let options = crate::compute::compile_options()?;
            let library = d
                .newLibraryWithSource_options_error(
                    &NSString::from_str(program.msl()),
                    Some(&options),
                )
                .map_err(|e| {
                    MetalError::new("LOD library", e.localizedDescription().to_string())
                })?;
            let vertex = library
                .newFunctionWithName(&NSString::from_str("xenora_lod_vertex"))
                .ok_or_else(|| MetalError::new("LOD vertex", "entry missing"))?;
            let fragment = library
                .newFunctionWithName(&NSString::from_str("xenora_lod_fragment"))
                .ok_or_else(|| MetalError::new("LOD fragment", "entry missing"))?;
            let pd = MTLRenderPipelineDescriptor::new();
            pd.setVertexFunction(Some(&vertex));
            pd.setFragmentFunction(Some(&fragment));
            // SAFETY: attachment zero exists; unsigned output preserves all VGPR bits.
            unsafe { pd.colorAttachments().objectAtIndexedSubscript(0) }
                .setPixelFormat(MTLPixelFormat::RGBA32Uint);
            let pipeline = d
                .newRenderPipelineStateWithDescriptor_error(&pd)
                .map_err(|e| {
                    MetalError::new("LOD pipeline", e.localizedDescription().to_string())
                })?;
            if std::env::var("MTL_SHADER_VALIDATION").as_deref() == Ok("1") {
                if !pipeline.respondsToSelector(sel!(shaderValidation)) {
                    return Err(MetalError::new(
                        "LOD validation",
                        "pipeline validation query unavailable",
                    ));
                }
                // SAFETY: selector checked, private pipeline has no concurrent property access.
                if unsafe { pipeline.shaderValidation() } != MTLShaderValidation::Enabled {
                    return Err(MetalError::new(
                        "LOD validation",
                        "requested shader validation inactive",
                    ));
                }
            }
            // SAFETY: fixed supported texture dimensions; allocation is checked below.
            let td = unsafe {
                MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(
                    MTLPixelFormat::R32Float,
                    64,
                    64,
                    true,
                )
            };
            td.setStorageMode(MTLStorageMode::Shared);
            td.setUsage(MTLTextureUsage::ShaderRead);
            let texture = d
                .newTextureWithDescriptor(&td)
                .ok_or_else(|| MetalError::new("LOD texture", "allocation failed"))?;
            if texture.mipmapLevelCount() != 7 {
                return Err(MetalError::new(
                    "LOD texture",
                    "complete seven-mip chain required",
                ));
            }
            let mut offset = 0;
            for level in 0..7 {
                let n = 64usize >> level;
                // SAFETY: preflight checked all 5461 original words. Each fresh mip has
                // n*n words, a tight n*4 stride and no GPU users during upload.
                unsafe {
                    texture.replaceRegion_mipmapLevel_withBytes_bytesPerRow(
                        region(n),
                        level,
                        NonNull::from(&texels[offset..offset + n * n]).cast(),
                        n * 4,
                    );
                }
                offset += n * n;
            }
            let sd = MTLSamplerDescriptor::new();
            sd.setNormalizedCoordinates(true);
            sd.setMinFilter(MTLSamplerMinMagFilter::Linear);
            sd.setMagFilter(MTLSamplerMinMagFilter::Linear);
            sd.setMipFilter(MTLSamplerMipFilter::Linear);
            sd.setSAddressMode(MTLSamplerAddressMode::ClampToEdge);
            sd.setTAddressMode(MTLSamplerAddressMode::ClampToEdge);
            sd.setMaxAnisotropy(16);
            let [low, high] = program.config().clamp.bounds();
            sd.setLodMinClamp(f32::from(low));
            sd.setLodMaxClamp(f32::from(high));
            let sampler = d
                .newSamplerStateWithDescriptor(&sd)
                .ok_or_else(|| MetalError::new("LOD sampler", "allocation failed"))?;
            // SAFETY: fixed 16x16 integer render target, exactly 256 uint4 pixels.
            let od = unsafe {
                MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(
                    MTLPixelFormat::RGBA32Uint,
                    16,
                    16,
                    false,
                )
            };
            od.setStorageMode(MTLStorageMode::Shared);
            od.setUsage(MTLTextureUsage::RenderTarget);
            let output = d
                .newTextureWithDescriptor(&od)
                .ok_or_else(|| MetalError::new("LOD output", "allocation failed"))?;
            let pass = MTLRenderPassDescriptor::renderPassDescriptor();
            // SAFETY: color slot zero is present.
            let attachment = unsafe { pass.colorAttachments().objectAtIndexedSubscript(0) };
            attachment.setTexture(Some(&output));
            attachment.setLoadAction(MTLLoadAction::Clear);
            attachment.setStoreAction(MTLStoreAction::Store);
            // Nonzero sentinel exposes missing coverage, including policy k=0.
            attachment.setClearColor(MTLClearColor {
                red: 4294967295.0,
                green: 4294967295.0,
                blue: 4294967295.0,
                alpha: 4294967295.0,
            });
            let command = self
                .queue()
                .commandBuffer()
                .ok_or_else(|| MetalError::new("LOD command", "creation failed"))?;
            let encoder = command
                .renderCommandEncoderWithDescriptor(&pass)
                .ok_or_else(|| MetalError::new("LOD encoder", "creation failed"))?;
            encoder.setRenderPipelineState(&pipeline);
            encoder.setViewport(MTLViewport {
                originX: 0.0,
                originY: 0.0,
                width: 16.0,
                height: 16.0,
                znear: 0.0,
                zfar: 1.0,
            });
            // SAFETY: live resources are retained through completion. The generated
            // vertex function reads vertex_id only and the fragment reads slot zero.
            unsafe {
                encoder.setFragmentTexture_atIndex(Some(&texture), 0);
                encoder.setFragmentSamplerState_atIndex(Some(&sampler), 0);
                encoder.drawPrimitives_vertexStart_vertexCount(MTLPrimitiveType::Triangle, 0, 3);
            }
            encoder.endEncoding();
            command.commit();
            command.waitUntilCompleted();
            if command.status() != MTLCommandBufferStatus::Completed {
                return Err(MetalError::new(
                    "LOD completion",
                    command.error().map_or_else(
                        || format!("status {:?}", command.status()),
                        |e| e.localizedDescription().to_string(),
                    ),
                ));
            }
            let mut words = vec![[0u32; 4]; 256];
            // SAFETY: GPU completed; 256 uint4s hold the entire shared 16x16 target.
            unsafe {
                output.getBytes_bytesPerRow_fromRegion_mipmapLevel(
                    NonNull::from(words.as_mut_slice()).cast(),
                    16 * 16,
                    region(16),
                    0,
                );
            }
            Ok(words)
        })
    }
}
