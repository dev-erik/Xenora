//! Decoder for Xenora's bounded little-endian gfx1030 instruction stream.

use std::fmt;

pub use xenora_isa::{
    Architecture, AtomicMemoryOp, BufferLoadKind, BufferMemoryOp, CompareRelation, ExportTarget,
    GwsOp, HalfInterpolationOp, ImageMemoryOp, ImageSampleMemoryOp, Instruction,
    InterpolationPhase, LocalMemoryOp, MemoryControlOp, MemoryOp, MemorySpace, PackedBinaryOp,
    ScalarAluOp, ScalarCompareOp, ScalarMaskOp, ScalarMemoryOp, ScalarSource, ScalarUnaryOp,
    TypedBufferMemoryOp, TypedVectorCompareOp, VectorAluOp, VectorBinaryOp, VectorBitBinaryOp,
    VectorClampOp, VectorCompareOp, VectorMadSadOp, VectorMaskOp, VectorProductOp, VectorSource,
    VectorTernaryOp, VectorUnaryOp, wide_input_pair, wide_output_pair,
};
use xenora_isa::{
    BUFFER_LOAD_DWORD, BUFFER_LOAD_SBYTE, BUFFER_LOAD_SSHORT, BUFFER_LOAD_UBYTE,
    BUFFER_LOAD_USHORT, BUFFER_STORE_DWORD, EXP, IMAGE_SAMPLE_LZ, IMAGE_STORE, S_BRANCH,
    S_CBRANCH_EXECNZ, S_CBRANCH_EXECZ, S_CBRANCH_SCC0, S_CBRANCH_SCC1, S_CBRANCH_VCCNZ,
    S_CBRANCH_VCCZ, S_ENDPGM, S_MOV_B32, S_WAITCNT, S_WAITCNT_VMCNT, S_WAITCNT_VSCNT, V_ADD_F32,
    V_AND_B32, V_ASHRREV_I32, V_CMP_EQ_I32, V_CMP_EQ_U32, V_CMP_GE_I32, V_CMP_GE_U32, V_CMP_GT_I32,
    V_CMP_GT_U32, V_CMP_LE_I32, V_CMP_LE_U32, V_CMP_LT_I32, V_CMP_LT_U32, V_CMP_NE_I32,
    V_CMP_NE_U32, V_INTERP_P1_F32, V_INTERP_P2_F32, V_LSHLREV_B32, V_LSHRREV_B32, V_MOV_B32,
    V_MUL_F32, V_OR_B32, V_XOR_B32,
};

use xenora_isa::meta::EncodingFamily;
use xenora_isa::semantics::FORM_IDS;
pub use xenora_isa::semantics::VectorBinary;

/// Metadata forms that [`decode`] turns into an [`Instruction`] for at least one
/// operand combination: the hand-written forms below followed by every form of
/// the semantic registry ([`xenora_isa::semantics::FORM_IDS`]). Operand
/// restrictions are listed in docs/status.toml; every other form in
/// [`xenora_isa::meta::FORMS`] is rejected as unsupported.
pub static SEMANTIC_FORMS: [(&str, EncodingFamily); HANDWRITTEN_FORMS.len() + FORM_IDS.len()] =
    concat_forms();

const fn concat_forms<const N: usize>() -> [(&'static str, EncodingFamily); N] {
    let mut forms = [("", EncodingFamily::Sop2); N];
    let mut index = 0;
    while index < N {
        forms[index] = if index < HANDWRITTEN_FORMS.len() {
            HANDWRITTEN_FORMS[index]
        } else {
            FORM_IDS[index - HANDWRITTEN_FORMS.len()]
        };
        index += 1;
    }
    forms
}

/// Decoded forms not yet described by the semantic registry.
static HANDWRITTEN_FORMS: [(&str, EncodingFamily); 1329] = [
    ("IMAGE_GET_LOD", EncodingFamily::Mimg),
    ("S_MEMREALTIME", EncodingFamily::Smem),
    ("IMAGE_BVH_INTERSECT_RAY", EncodingFamily::Mimg),
    ("IMAGE_BVH64_INTERSECT_RAY", EncodingFamily::Mimg),
    ("V_INTERP_MOV_F32", EncodingFamily::Vintrp),
    ("V_INTERP_MOV_F32", EncodingFamily::Vop3),
    ("V_INTERP_P1LL_F16", EncodingFamily::Vop3),
    ("V_INTERP_P1LV_F16", EncodingFamily::Vop3),
    ("V_INTERP_P2_F16", EncodingFamily::Vop3),
    ("DS_ORDERED_COUNT", EncodingFamily::Ds),
    ("GLOBAL_LOAD_DWORD_ADDTID", EncodingFamily::Global),
    ("GLOBAL_STORE_DWORD_ADDTID", EncodingFamily::Global),
    ("DS_GWS_SEMA_RELEASE_ALL", EncodingFamily::Ds),
    ("DS_GWS_INIT", EncodingFamily::Ds),
    ("DS_GWS_SEMA_V", EncodingFamily::Ds),
    ("DS_GWS_SEMA_BR", EncodingFamily::Ds),
    ("DS_GWS_SEMA_P", EncodingFamily::Ds),
    ("DS_GWS_BARRIER", EncodingFamily::Ds),
    ("DS_APPEND", EncodingFamily::Ds),
    ("DS_CONSUME", EncodingFamily::Ds),
    ("S_BARRIER", EncodingFamily::Sopp),
    ("IMAGE_ATOMIC_FCMPSWAP", EncodingFamily::Mimg),
    ("IMAGE_ATOMIC_FMIN", EncodingFamily::Mimg),
    ("IMAGE_ATOMIC_FMAX", EncodingFamily::Mimg),
    ("DS_WRITE_ADDTID_B32", EncodingFamily::Ds),
    ("DS_READ_ADDTID_B32", EncodingFamily::Ds),
    ("BUFFER_GL0_INV", EncodingFamily::Mubuf),
    ("BUFFER_GL1_INV", EncodingFamily::Mubuf),
    ("S_GL1_INV", EncodingFamily::Smem),
    ("S_DCACHE_INV", EncodingFamily::Smem),
    ("S_ICACHE_INV", EncodingFamily::Sopp),
    ("S_INST_PREFETCH", EncodingFamily::Sopp),
    ("S_WAITCNT_EXPCNT", EncodingFamily::Sopk),
    ("S_WAITCNT_LGKMCNT", EncodingFamily::Sopk),
    ("S_WAITCNT_DEPCTR", EncodingFamily::Sopp),
    ("V_PIPEFLUSH", EncodingFamily::Vop1),
    ("V_PIPEFLUSH", EncodingFamily::Vop3),
    ("IMAGE_GATHER4", EncodingFamily::Mimg),
    ("IMAGE_GATHER4_CL", EncodingFamily::Mimg),
    ("IMAGE_GATHER4_L", EncodingFamily::Mimg),
    ("IMAGE_GATHER4_B", EncodingFamily::Mimg),
    ("IMAGE_GATHER4_B_CL", EncodingFamily::Mimg),
    ("IMAGE_GATHER4_LZ", EncodingFamily::Mimg),
    ("IMAGE_GATHER4_C", EncodingFamily::Mimg),
    ("IMAGE_GATHER4_C_CL", EncodingFamily::Mimg),
    ("IMAGE_GATHER4_C_L", EncodingFamily::Mimg),
    ("IMAGE_GATHER4_C_B", EncodingFamily::Mimg),
    ("IMAGE_GATHER4_C_B_CL", EncodingFamily::Mimg),
    ("IMAGE_GATHER4_C_LZ", EncodingFamily::Mimg),
    ("IMAGE_GATHER4_O", EncodingFamily::Mimg),
    ("IMAGE_GATHER4_CL_O", EncodingFamily::Mimg),
    ("IMAGE_GATHER4_L_O", EncodingFamily::Mimg),
    ("IMAGE_GATHER4_B_O", EncodingFamily::Mimg),
    ("IMAGE_GATHER4_B_CL_O", EncodingFamily::Mimg),
    ("IMAGE_GATHER4_LZ_O", EncodingFamily::Mimg),
    ("IMAGE_GATHER4_C_O", EncodingFamily::Mimg),
    ("IMAGE_GATHER4_C_CL_O", EncodingFamily::Mimg),
    ("IMAGE_GATHER4_C_L_O", EncodingFamily::Mimg),
    ("IMAGE_GATHER4_C_B_O", EncodingFamily::Mimg),
    ("IMAGE_GATHER4_C_B_CL_O", EncodingFamily::Mimg),
    ("IMAGE_GATHER4_C_LZ_O", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_C_CD_CL_G16", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_CD_O_G16", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_CD_CL_O_G16", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_C_CD_O_G16", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_C_CD_CL_O_G16", EncodingFamily::Mimg),
    ("IMAGE_LOAD_PCK_SGN", EncodingFamily::Mimg),
    ("IMAGE_LOAD_MIP_PCK", EncodingFamily::Mimg),
    ("IMAGE_LOAD_MIP_PCK_SGN", EncodingFamily::Mimg),
    ("IMAGE_STORE_PCK", EncodingFamily::Mimg),
    ("IMAGE_STORE_MIP_PCK", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_CL", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_D", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_D_CL", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_L", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_B", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_B_CL", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_C", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_C_CL", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_C_D", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_C_D_CL", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_C_L", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_C_B", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_C_B_CL", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_C_LZ", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_O", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_CL_O", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_D_O", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_D_CL_O", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_L_O", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_B_O", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_B_CL_O", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_LZ_O", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_C_O", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_C_CL_O", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_C_D_O", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_C_D_CL_O", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_C_L_O", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_C_B_O", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_C_B_CL_O", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_C_LZ_O", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_CD", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_CD_CL", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_C_CD", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_C_CD_CL", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_CD_O", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_CD_CL_O", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_C_CD_O", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_C_CD_CL_O", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_D_G16", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_D_CL_G16", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_C_D_G16", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_C_D_CL_G16", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_D_O_G16", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_D_CL_O_G16", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_C_D_O_G16", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_C_D_CL_O_G16", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_CD_G16", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_CD_CL_G16", EncodingFamily::Mimg),
    ("IMAGE_SAMPLE_C_CD_G16", EncodingFamily::Mimg),
    ("GLOBAL_ATOMIC_FCMPSWAP", EncodingFamily::Global),
    ("GLOBAL_ATOMIC_FMIN", EncodingFamily::Global),
    ("GLOBAL_ATOMIC_FMAX", EncodingFamily::Global),
    ("GLOBAL_ATOMIC_FCMPSWAP_X2", EncodingFamily::Global),
    ("GLOBAL_ATOMIC_FMIN_X2", EncodingFamily::Global),
    ("GLOBAL_ATOMIC_FMAX_X2", EncodingFamily::Global),
    ("FLAT_ATOMIC_FCMPSWAP", EncodingFamily::Flat),
    ("FLAT_ATOMIC_FMIN", EncodingFamily::Flat),
    ("FLAT_ATOMIC_FMAX", EncodingFamily::Flat),
    ("FLAT_ATOMIC_FCMPSWAP_X2", EncodingFamily::Flat),
    ("FLAT_ATOMIC_FMIN_X2", EncodingFamily::Flat),
    ("FLAT_ATOMIC_FMAX_X2", EncodingFamily::Flat),
    ("BUFFER_ATOMIC_FCMPSWAP", EncodingFamily::Mubuf),
    ("BUFFER_ATOMIC_FMIN", EncodingFamily::Mubuf),
    ("BUFFER_ATOMIC_FMAX", EncodingFamily::Mubuf),
    ("BUFFER_ATOMIC_FCMPSWAP_X2", EncodingFamily::Mubuf),
    ("BUFFER_ATOMIC_FMIN_X2", EncodingFamily::Mubuf),
    ("BUFFER_ATOMIC_FMAX_X2", EncodingFamily::Mubuf),
    ("DS_CMPST_F32", EncodingFamily::Ds),
    ("DS_MIN_F32", EncodingFamily::Ds),
    ("DS_MAX_F32", EncodingFamily::Ds),
    ("DS_ADD_F32", EncodingFamily::Ds),
    ("DS_CMPST_RTN_F32", EncodingFamily::Ds),
    ("DS_MIN_RTN_F32", EncodingFamily::Ds),
    ("DS_MAX_RTN_F32", EncodingFamily::Ds),
    ("DS_CMPST_F64", EncodingFamily::Ds),
    ("DS_MIN_F64", EncodingFamily::Ds),
    ("DS_MAX_F64", EncodingFamily::Ds),
    ("DS_ADD_RTN_F32", EncodingFamily::Ds),
    ("DS_CMPST_RTN_F64", EncodingFamily::Ds),
    ("DS_MIN_RTN_F64", EncodingFamily::Ds),
    ("DS_MAX_RTN_F64", EncodingFamily::Ds),
    ("IMAGE_LOAD", EncodingFamily::Mimg),
    ("IMAGE_LOAD_MIP", EncodingFamily::Mimg),
    ("IMAGE_LOAD_PCK", EncodingFamily::Mimg),
    ("IMAGE_STORE_MIP", EncodingFamily::Mimg),
    ("IMAGE_GET_RESINFO", EncodingFamily::Mimg),
    ("IMAGE_ATOMIC_SWAP", EncodingFamily::Mimg),
    ("IMAGE_ATOMIC_CMPSWAP", EncodingFamily::Mimg),
    ("IMAGE_ATOMIC_ADD", EncodingFamily::Mimg),
    ("IMAGE_ATOMIC_SUB", EncodingFamily::Mimg),
    ("IMAGE_ATOMIC_SMIN", EncodingFamily::Mimg),
    ("IMAGE_ATOMIC_UMIN", EncodingFamily::Mimg),
    ("IMAGE_ATOMIC_SMAX", EncodingFamily::Mimg),
    ("IMAGE_ATOMIC_UMAX", EncodingFamily::Mimg),
    ("IMAGE_ATOMIC_AND", EncodingFamily::Mimg),
    ("IMAGE_ATOMIC_OR", EncodingFamily::Mimg),
    ("IMAGE_ATOMIC_XOR", EncodingFamily::Mimg),
    ("IMAGE_ATOMIC_INC", EncodingFamily::Mimg),
    ("IMAGE_ATOMIC_DEC", EncodingFamily::Mimg),
    ("DS_NOP", EncodingFamily::Ds),
    ("BUFFER_ATOMIC_CSUB", EncodingFamily::Mubuf),
    ("BUFFER_LOAD_FORMAT_D16_HI_X", EncodingFamily::Mubuf),
    ("BUFFER_LOAD_FORMAT_D16_X", EncodingFamily::Mubuf),
    ("BUFFER_LOAD_FORMAT_D16_XY", EncodingFamily::Mubuf),
    ("BUFFER_LOAD_FORMAT_D16_XYZ", EncodingFamily::Mubuf),
    ("BUFFER_LOAD_FORMAT_D16_XYZW", EncodingFamily::Mubuf),
    ("BUFFER_STORE_FORMAT_D16_HI_X", EncodingFamily::Mubuf),
    ("BUFFER_STORE_FORMAT_D16_X", EncodingFamily::Mubuf),
    ("BUFFER_STORE_FORMAT_D16_XY", EncodingFamily::Mubuf),
    ("BUFFER_STORE_FORMAT_D16_XYZ", EncodingFamily::Mubuf),
    ("BUFFER_STORE_FORMAT_D16_XYZW", EncodingFamily::Mubuf),
    ("DS_READ2ST64_B32", EncodingFamily::Ds),
    ("DS_READ2ST64_B64", EncodingFamily::Ds),
    ("DS_READ_B128", EncodingFamily::Ds),
    ("DS_READ_B96", EncodingFamily::Ds),
    ("DS_WRAP_RTN_B32", EncodingFamily::Ds),
    ("DS_WRITE2ST64_B32", EncodingFamily::Ds),
    ("DS_WRITE2ST64_B64", EncodingFamily::Ds),
    ("DS_WRITE_B128", EncodingFamily::Ds),
    ("DS_WRITE_B96", EncodingFamily::Ds),
    ("DS_WRXCHG2ST64_RTN_B32", EncodingFamily::Ds),
    ("DS_WRXCHG2ST64_RTN_B64", EncodingFamily::Ds),
    ("GLOBAL_ATOMIC_CSUB", EncodingFamily::Global),
    ("S_BUFFER_LOAD_DWORD", EncodingFamily::Smem),
    ("S_BUFFER_LOAD_DWORDX16", EncodingFamily::Smem),
    ("S_BUFFER_LOAD_DWORDX2", EncodingFamily::Smem),
    ("S_BUFFER_LOAD_DWORDX4", EncodingFamily::Smem),
    ("S_BUFFER_LOAD_DWORDX8", EncodingFamily::Smem),
    ("S_LOAD_DWORD", EncodingFamily::Smem),
    ("S_LOAD_DWORDX16", EncodingFamily::Smem),
    ("S_LOAD_DWORDX2", EncodingFamily::Smem),
    ("S_LOAD_DWORDX4", EncodingFamily::Smem),
    ("S_LOAD_DWORDX8", EncodingFamily::Smem),
    ("TBUFFER_LOAD_FORMAT_D16_X", EncodingFamily::Mtbuf),
    ("TBUFFER_LOAD_FORMAT_D16_XY", EncodingFamily::Mtbuf),
    ("TBUFFER_LOAD_FORMAT_D16_XYZ", EncodingFamily::Mtbuf),
    ("TBUFFER_LOAD_FORMAT_D16_XYZW", EncodingFamily::Mtbuf),
    ("TBUFFER_LOAD_FORMAT_X", EncodingFamily::Mtbuf),
    ("TBUFFER_LOAD_FORMAT_XY", EncodingFamily::Mtbuf),
    ("TBUFFER_LOAD_FORMAT_XYZ", EncodingFamily::Mtbuf),
    ("TBUFFER_LOAD_FORMAT_XYZW", EncodingFamily::Mtbuf),
    ("TBUFFER_STORE_FORMAT_D16_X", EncodingFamily::Mtbuf),
    ("TBUFFER_STORE_FORMAT_D16_XY", EncodingFamily::Mtbuf),
    ("TBUFFER_STORE_FORMAT_D16_XYZ", EncodingFamily::Mtbuf),
    ("TBUFFER_STORE_FORMAT_D16_XYZW", EncodingFamily::Mtbuf),
    ("TBUFFER_STORE_FORMAT_X", EncodingFamily::Mtbuf),
    ("TBUFFER_STORE_FORMAT_XY", EncodingFamily::Mtbuf),
    ("TBUFFER_STORE_FORMAT_XYZ", EncodingFamily::Mtbuf),
    ("TBUFFER_STORE_FORMAT_XYZW", EncodingFamily::Mtbuf),
    ("BUFFER_LOAD_FORMAT_X", EncodingFamily::Mubuf),
    ("BUFFER_LOAD_FORMAT_XY", EncodingFamily::Mubuf),
    ("BUFFER_LOAD_FORMAT_XYZ", EncodingFamily::Mubuf),
    ("BUFFER_LOAD_FORMAT_XYZW", EncodingFamily::Mubuf),
    ("BUFFER_STORE_FORMAT_X", EncodingFamily::Mubuf),
    ("BUFFER_STORE_FORMAT_XY", EncodingFamily::Mubuf),
    ("BUFFER_STORE_FORMAT_XYZ", EncodingFamily::Mubuf),
    ("BUFFER_STORE_FORMAT_XYZW", EncodingFamily::Mubuf),
    ("BUFFER_LOAD_DWORDX2", EncodingFamily::Mubuf),
    ("BUFFER_LOAD_DWORDX4", EncodingFamily::Mubuf),
    ("BUFFER_LOAD_DWORDX3", EncodingFamily::Mubuf),
    ("BUFFER_STORE_BYTE", EncodingFamily::Mubuf),
    ("BUFFER_STORE_BYTE_D16_HI", EncodingFamily::Mubuf),
    ("BUFFER_STORE_SHORT", EncodingFamily::Mubuf),
    ("BUFFER_STORE_SHORT_D16_HI", EncodingFamily::Mubuf),
    ("BUFFER_STORE_DWORDX2", EncodingFamily::Mubuf),
    ("BUFFER_STORE_DWORDX4", EncodingFamily::Mubuf),
    ("BUFFER_STORE_DWORDX3", EncodingFamily::Mubuf),
    ("BUFFER_LOAD_UBYTE_D16", EncodingFamily::Mubuf),
    ("BUFFER_LOAD_UBYTE_D16_HI", EncodingFamily::Mubuf),
    ("BUFFER_LOAD_SBYTE_D16", EncodingFamily::Mubuf),
    ("BUFFER_LOAD_SBYTE_D16_HI", EncodingFamily::Mubuf),
    ("BUFFER_LOAD_SHORT_D16", EncodingFamily::Mubuf),
    ("BUFFER_LOAD_SHORT_D16_HI", EncodingFamily::Mubuf),
    ("BUFFER_ATOMIC_SWAP", EncodingFamily::Mubuf),
    ("BUFFER_ATOMIC_CMPSWAP", EncodingFamily::Mubuf),
    ("BUFFER_ATOMIC_ADD", EncodingFamily::Mubuf),
    ("BUFFER_ATOMIC_SUB", EncodingFamily::Mubuf),
    ("BUFFER_ATOMIC_SMIN", EncodingFamily::Mubuf),
    ("BUFFER_ATOMIC_UMIN", EncodingFamily::Mubuf),
    ("BUFFER_ATOMIC_SMAX", EncodingFamily::Mubuf),
    ("BUFFER_ATOMIC_UMAX", EncodingFamily::Mubuf),
    ("BUFFER_ATOMIC_AND", EncodingFamily::Mubuf),
    ("BUFFER_ATOMIC_OR", EncodingFamily::Mubuf),
    ("BUFFER_ATOMIC_XOR", EncodingFamily::Mubuf),
    ("BUFFER_ATOMIC_INC", EncodingFamily::Mubuf),
    ("BUFFER_ATOMIC_DEC", EncodingFamily::Mubuf),
    ("BUFFER_ATOMIC_SWAP_X2", EncodingFamily::Mubuf),
    ("BUFFER_ATOMIC_CMPSWAP_X2", EncodingFamily::Mubuf),
    ("BUFFER_ATOMIC_ADD_X2", EncodingFamily::Mubuf),
    ("BUFFER_ATOMIC_SUB_X2", EncodingFamily::Mubuf),
    ("BUFFER_ATOMIC_SMIN_X2", EncodingFamily::Mubuf),
    ("BUFFER_ATOMIC_UMIN_X2", EncodingFamily::Mubuf),
    ("BUFFER_ATOMIC_SMAX_X2", EncodingFamily::Mubuf),
    ("BUFFER_ATOMIC_UMAX_X2", EncodingFamily::Mubuf),
    ("BUFFER_ATOMIC_AND_X2", EncodingFamily::Mubuf),
    ("BUFFER_ATOMIC_OR_X2", EncodingFamily::Mubuf),
    ("BUFFER_ATOMIC_XOR_X2", EncodingFamily::Mubuf),
    ("BUFFER_ATOMIC_INC_X2", EncodingFamily::Mubuf),
    ("BUFFER_ATOMIC_DEC_X2", EncodingFamily::Mubuf),
    ("DS_WRITE2_B32", EncodingFamily::Ds),
    ("DS_CMPST_B32", EncodingFamily::Ds),
    ("DS_WRITE_B8", EncodingFamily::Ds),
    ("DS_WRITE_B16", EncodingFamily::Ds),
    ("DS_WRXCHG_RTN_B32", EncodingFamily::Ds),
    ("DS_WRXCHG2_RTN_B32", EncodingFamily::Ds),
    ("DS_CMPST_RTN_B32", EncodingFamily::Ds),
    ("DS_READ2_B32", EncodingFamily::Ds),
    ("DS_ADD_U64", EncodingFamily::Ds),
    ("DS_SUB_U64", EncodingFamily::Ds),
    ("DS_RSUB_U64", EncodingFamily::Ds),
    ("DS_INC_U64", EncodingFamily::Ds),
    ("DS_DEC_U64", EncodingFamily::Ds),
    ("DS_MIN_I64", EncodingFamily::Ds),
    ("DS_MAX_I64", EncodingFamily::Ds),
    ("DS_MIN_U64", EncodingFamily::Ds),
    ("DS_MAX_U64", EncodingFamily::Ds),
    ("DS_AND_B64", EncodingFamily::Ds),
    ("DS_OR_B64", EncodingFamily::Ds),
    ("DS_XOR_B64", EncodingFamily::Ds),
    ("DS_MSKOR_B64", EncodingFamily::Ds),
    ("DS_WRITE_B64", EncodingFamily::Ds),
    ("DS_WRITE2_B64", EncodingFamily::Ds),
    ("DS_CMPST_B64", EncodingFamily::Ds),
    ("DS_ADD_RTN_U64", EncodingFamily::Ds),
    ("DS_SUB_RTN_U64", EncodingFamily::Ds),
    ("DS_RSUB_RTN_U64", EncodingFamily::Ds),
    ("DS_INC_RTN_U64", EncodingFamily::Ds),
    ("DS_DEC_RTN_U64", EncodingFamily::Ds),
    ("DS_MIN_RTN_I64", EncodingFamily::Ds),
    ("DS_MAX_RTN_I64", EncodingFamily::Ds),
    ("DS_MIN_RTN_U64", EncodingFamily::Ds),
    ("DS_MAX_RTN_U64", EncodingFamily::Ds),
    ("DS_AND_RTN_B64", EncodingFamily::Ds),
    ("DS_OR_RTN_B64", EncodingFamily::Ds),
    ("DS_XOR_RTN_B64", EncodingFamily::Ds),
    ("DS_MSKOR_RTN_B64", EncodingFamily::Ds),
    ("DS_WRXCHG_RTN_B64", EncodingFamily::Ds),
    ("DS_WRXCHG2_RTN_B64", EncodingFamily::Ds),
    ("DS_CMPST_RTN_B64", EncodingFamily::Ds),
    ("DS_READ_B64", EncodingFamily::Ds),
    ("DS_READ2_B64", EncodingFamily::Ds),
    ("DS_WRITE_B8_D16_HI", EncodingFamily::Ds),
    ("DS_WRITE_B16_D16_HI", EncodingFamily::Ds),
    ("DS_READ_U8_D16", EncodingFamily::Ds),
    ("DS_READ_U8_D16_HI", EncodingFamily::Ds),
    ("DS_READ_I8_D16", EncodingFamily::Ds),
    ("DS_READ_I8_D16_HI", EncodingFamily::Ds),
    ("DS_READ_U16_D16", EncodingFamily::Ds),
    ("DS_READ_U16_D16_HI", EncodingFamily::Ds),
    ("GLOBAL_ATOMIC_SMIN_X2", EncodingFamily::Global),
    ("GLOBAL_ATOMIC_UMIN_X2", EncodingFamily::Global),
    ("GLOBAL_ATOMIC_SMAX_X2", EncodingFamily::Global),
    ("GLOBAL_ATOMIC_UMAX_X2", EncodingFamily::Global),
    ("GLOBAL_ATOMIC_AND_X2", EncodingFamily::Global),
    ("GLOBAL_ATOMIC_OR_X2", EncodingFamily::Global),
    ("GLOBAL_ATOMIC_XOR_X2", EncodingFamily::Global),
    ("GLOBAL_ATOMIC_INC_X2", EncodingFamily::Global),
    ("GLOBAL_ATOMIC_DEC_X2", EncodingFamily::Global),
    ("FLAT_ATOMIC_SMIN_X2", EncodingFamily::Flat),
    ("FLAT_ATOMIC_UMIN_X2", EncodingFamily::Flat),
    ("FLAT_ATOMIC_SMAX_X2", EncodingFamily::Flat),
    ("FLAT_ATOMIC_UMAX_X2", EncodingFamily::Flat),
    ("FLAT_ATOMIC_AND_X2", EncodingFamily::Flat),
    ("FLAT_ATOMIC_OR_X2", EncodingFamily::Flat),
    ("FLAT_ATOMIC_XOR_X2", EncodingFamily::Flat),
    ("FLAT_ATOMIC_INC_X2", EncodingFamily::Flat),
    ("FLAT_ATOMIC_DEC_X2", EncodingFamily::Flat),
    ("DS_ADD_U32", EncodingFamily::Ds),
    ("DS_SUB_U32", EncodingFamily::Ds),
    ("DS_RSUB_U32", EncodingFamily::Ds),
    ("DS_INC_U32", EncodingFamily::Ds),
    ("DS_DEC_U32", EncodingFamily::Ds),
    ("DS_MIN_I32", EncodingFamily::Ds),
    ("DS_MAX_I32", EncodingFamily::Ds),
    ("DS_MIN_U32", EncodingFamily::Ds),
    ("DS_MAX_U32", EncodingFamily::Ds),
    ("DS_AND_B32", EncodingFamily::Ds),
    ("DS_OR_B32", EncodingFamily::Ds),
    ("DS_XOR_B32", EncodingFamily::Ds),
    ("DS_MSKOR_B32", EncodingFamily::Ds),
    ("DS_WRITE_B32", EncodingFamily::Ds),
    ("DS_ADD_RTN_U32", EncodingFamily::Ds),
    ("DS_SUB_RTN_U32", EncodingFamily::Ds),
    ("DS_RSUB_RTN_U32", EncodingFamily::Ds),
    ("DS_INC_RTN_U32", EncodingFamily::Ds),
    ("DS_DEC_RTN_U32", EncodingFamily::Ds),
    ("DS_MIN_RTN_I32", EncodingFamily::Ds),
    ("DS_MAX_RTN_I32", EncodingFamily::Ds),
    ("DS_MIN_RTN_U32", EncodingFamily::Ds),
    ("DS_MAX_RTN_U32", EncodingFamily::Ds),
    ("DS_AND_RTN_B32", EncodingFamily::Ds),
    ("DS_OR_RTN_B32", EncodingFamily::Ds),
    ("DS_XOR_RTN_B32", EncodingFamily::Ds),
    ("DS_MSKOR_RTN_B32", EncodingFamily::Ds),
    ("DS_READ_B32", EncodingFamily::Ds),
    ("DS_READ_I8", EncodingFamily::Ds),
    ("DS_READ_U8", EncodingFamily::Ds),
    ("DS_READ_I16", EncodingFamily::Ds),
    ("DS_READ_U16", EncodingFamily::Ds),
    ("SCRATCH_LOAD_DWORDX4", EncodingFamily::Scratch),
    ("SCRATCH_LOAD_DWORDX3", EncodingFamily::Scratch),
    ("SCRATCH_STORE_BYTE", EncodingFamily::Scratch),
    ("SCRATCH_STORE_BYTE_D16_HI", EncodingFamily::Scratch),
    ("SCRATCH_STORE_SHORT", EncodingFamily::Scratch),
    ("SCRATCH_STORE_SHORT_D16_HI", EncodingFamily::Scratch),
    ("SCRATCH_STORE_DWORD", EncodingFamily::Scratch),
    ("SCRATCH_STORE_DWORDX2", EncodingFamily::Scratch),
    ("SCRATCH_STORE_DWORDX4", EncodingFamily::Scratch),
    ("SCRATCH_STORE_DWORDX3", EncodingFamily::Scratch),
    ("SCRATCH_LOAD_UBYTE_D16", EncodingFamily::Scratch),
    ("SCRATCH_LOAD_UBYTE_D16_HI", EncodingFamily::Scratch),
    ("SCRATCH_LOAD_SBYTE_D16", EncodingFamily::Scratch),
    ("SCRATCH_LOAD_SBYTE_D16_HI", EncodingFamily::Scratch),
    ("SCRATCH_LOAD_SHORT_D16", EncodingFamily::Scratch),
    ("SCRATCH_LOAD_SHORT_D16_HI", EncodingFamily::Scratch),
    ("GLOBAL_ATOMIC_SWAP", EncodingFamily::Global),
    ("GLOBAL_ATOMIC_CMPSWAP", EncodingFamily::Global),
    ("GLOBAL_ATOMIC_ADD", EncodingFamily::Global),
    ("GLOBAL_ATOMIC_SUB", EncodingFamily::Global),
    ("GLOBAL_ATOMIC_SMIN", EncodingFamily::Global),
    ("GLOBAL_ATOMIC_UMIN", EncodingFamily::Global),
    ("GLOBAL_ATOMIC_SMAX", EncodingFamily::Global),
    ("GLOBAL_ATOMIC_UMAX", EncodingFamily::Global),
    ("GLOBAL_ATOMIC_AND", EncodingFamily::Global),
    ("GLOBAL_ATOMIC_OR", EncodingFamily::Global),
    ("GLOBAL_ATOMIC_XOR", EncodingFamily::Global),
    ("GLOBAL_ATOMIC_INC", EncodingFamily::Global),
    ("GLOBAL_ATOMIC_DEC", EncodingFamily::Global),
    ("GLOBAL_ATOMIC_SWAP_X2", EncodingFamily::Global),
    ("GLOBAL_ATOMIC_CMPSWAP_X2", EncodingFamily::Global),
    ("GLOBAL_ATOMIC_ADD_X2", EncodingFamily::Global),
    ("GLOBAL_ATOMIC_SUB_X2", EncodingFamily::Global),
    ("FLAT_ATOMIC_SWAP", EncodingFamily::Flat),
    ("FLAT_ATOMIC_CMPSWAP", EncodingFamily::Flat),
    ("FLAT_ATOMIC_ADD", EncodingFamily::Flat),
    ("FLAT_ATOMIC_SUB", EncodingFamily::Flat),
    ("FLAT_ATOMIC_SMIN", EncodingFamily::Flat),
    ("FLAT_ATOMIC_UMIN", EncodingFamily::Flat),
    ("FLAT_ATOMIC_SMAX", EncodingFamily::Flat),
    ("FLAT_ATOMIC_UMAX", EncodingFamily::Flat),
    ("FLAT_ATOMIC_AND", EncodingFamily::Flat),
    ("FLAT_ATOMIC_OR", EncodingFamily::Flat),
    ("FLAT_ATOMIC_XOR", EncodingFamily::Flat),
    ("FLAT_ATOMIC_INC", EncodingFamily::Flat),
    ("FLAT_ATOMIC_DEC", EncodingFamily::Flat),
    ("FLAT_ATOMIC_SWAP_X2", EncodingFamily::Flat),
    ("FLAT_ATOMIC_CMPSWAP_X2", EncodingFamily::Flat),
    ("FLAT_ATOMIC_ADD_X2", EncodingFamily::Flat),
    ("FLAT_ATOMIC_SUB_X2", EncodingFamily::Flat),
    ("GLOBAL_LOAD_UBYTE", EncodingFamily::Global),
    ("GLOBAL_LOAD_SBYTE", EncodingFamily::Global),
    ("GLOBAL_LOAD_USHORT", EncodingFamily::Global),
    ("GLOBAL_LOAD_SSHORT", EncodingFamily::Global),
    ("GLOBAL_LOAD_DWORD", EncodingFamily::Global),
    ("GLOBAL_LOAD_DWORDX2", EncodingFamily::Global),
    ("GLOBAL_LOAD_DWORDX4", EncodingFamily::Global),
    ("GLOBAL_LOAD_DWORDX3", EncodingFamily::Global),
    ("GLOBAL_STORE_BYTE", EncodingFamily::Global),
    ("GLOBAL_STORE_BYTE_D16_HI", EncodingFamily::Global),
    ("GLOBAL_STORE_SHORT", EncodingFamily::Global),
    ("GLOBAL_STORE_SHORT_D16_HI", EncodingFamily::Global),
    ("GLOBAL_STORE_DWORD", EncodingFamily::Global),
    ("GLOBAL_STORE_DWORDX2", EncodingFamily::Global),
    ("GLOBAL_STORE_DWORDX4", EncodingFamily::Global),
    ("GLOBAL_STORE_DWORDX3", EncodingFamily::Global),
    ("GLOBAL_LOAD_UBYTE_D16", EncodingFamily::Global),
    ("GLOBAL_LOAD_UBYTE_D16_HI", EncodingFamily::Global),
    ("GLOBAL_LOAD_SBYTE_D16", EncodingFamily::Global),
    ("GLOBAL_LOAD_SBYTE_D16_HI", EncodingFamily::Global),
    ("GLOBAL_LOAD_SHORT_D16", EncodingFamily::Global),
    ("GLOBAL_LOAD_SHORT_D16_HI", EncodingFamily::Global),
    ("FLAT_LOAD_UBYTE", EncodingFamily::Flat),
    ("FLAT_LOAD_SBYTE", EncodingFamily::Flat),
    ("FLAT_LOAD_USHORT", EncodingFamily::Flat),
    ("FLAT_LOAD_SSHORT", EncodingFamily::Flat),
    ("FLAT_LOAD_DWORD", EncodingFamily::Flat),
    ("FLAT_LOAD_DWORDX2", EncodingFamily::Flat),
    ("FLAT_LOAD_DWORDX4", EncodingFamily::Flat),
    ("FLAT_LOAD_DWORDX3", EncodingFamily::Flat),
    ("FLAT_STORE_BYTE", EncodingFamily::Flat),
    ("FLAT_STORE_BYTE_D16_HI", EncodingFamily::Flat),
    ("FLAT_STORE_SHORT", EncodingFamily::Flat),
    ("FLAT_STORE_SHORT_D16_HI", EncodingFamily::Flat),
    ("FLAT_STORE_DWORD", EncodingFamily::Flat),
    ("FLAT_STORE_DWORDX2", EncodingFamily::Flat),
    ("FLAT_STORE_DWORDX4", EncodingFamily::Flat),
    ("FLAT_STORE_DWORDX3", EncodingFamily::Flat),
    ("FLAT_LOAD_UBYTE_D16", EncodingFamily::Flat),
    ("FLAT_LOAD_UBYTE_D16_HI", EncodingFamily::Flat),
    ("FLAT_LOAD_SBYTE_D16", EncodingFamily::Flat),
    ("FLAT_LOAD_SBYTE_D16_HI", EncodingFamily::Flat),
    ("FLAT_LOAD_SHORT_D16", EncodingFamily::Flat),
    ("FLAT_LOAD_SHORT_D16_HI", EncodingFamily::Flat),
    ("SCRATCH_LOAD_UBYTE", EncodingFamily::Scratch),
    ("SCRATCH_LOAD_SBYTE", EncodingFamily::Scratch),
    ("SCRATCH_LOAD_USHORT", EncodingFamily::Scratch),
    ("SCRATCH_LOAD_SSHORT", EncodingFamily::Scratch),
    ("SCRATCH_LOAD_DWORD", EncodingFamily::Scratch),
    ("SCRATCH_LOAD_DWORDX2", EncodingFamily::Scratch),
    ("V_SUB_CO_CI_U32", EncodingFamily::Vop2),
    ("V_SUB_CO_CI_U32", EncodingFamily::Vop3Sdst),
    ("V_SUBREV_CO_CI_U32", EncodingFamily::Vop2),
    ("V_SUBREV_CO_CI_U32", EncodingFamily::Vop3Sdst),
    ("V_ADD_CO_U32", EncodingFamily::Vop3Sdst),
    ("V_SUB_CO_U32", EncodingFamily::Vop3Sdst),
    ("V_SUBREV_CO_U32", EncodingFamily::Vop3Sdst),
    ("V_CMPX_EQ_I16", EncodingFamily::Vop3),
    ("V_CMPX_EQ_U16", EncodingFamily::Vop3),
    ("V_CMPX_EQ_U64", EncodingFamily::Vop3),
    ("V_CMPX_F_U64", EncodingFamily::Vop3),
    ("V_CMPX_GE_I16", EncodingFamily::Vop3),
    ("V_CMPX_GE_U16", EncodingFamily::Vop3),
    ("V_CMPX_GE_U64", EncodingFamily::Vop3),
    ("V_CMPX_GT_I16", EncodingFamily::Vop3),
    ("V_CMPX_GT_U16", EncodingFamily::Vop3),
    ("V_CMPX_GT_U64", EncodingFamily::Vop3),
    ("V_CMPX_LE_I16", EncodingFamily::Vop3),
    ("V_CMPX_LE_U16", EncodingFamily::Vop3),
    ("V_CMPX_LE_U64", EncodingFamily::Vop3),
    ("V_CMPX_LT_I16", EncodingFamily::Vop3),
    ("V_CMPX_LT_U16", EncodingFamily::Vop3),
    ("V_CMPX_LT_U64", EncodingFamily::Vop3),
    ("V_CMPX_NE_I16", EncodingFamily::Vop3),
    ("V_CMPX_NE_U16", EncodingFamily::Vop3),
    ("V_CMPX_NE_U64", EncodingFamily::Vop3),
    ("V_CMPX_T_U64", EncodingFamily::Vop3),
    ("V_CMPX_EQ_I16", EncodingFamily::Vopc),
    ("V_CMPX_EQ_U16", EncodingFamily::Vopc),
    ("V_CMPX_EQ_U64", EncodingFamily::Vopc),
    ("V_CMPX_F_U64", EncodingFamily::Vopc),
    ("V_CMPX_GE_I16", EncodingFamily::Vopc),
    ("V_CMPX_GE_U16", EncodingFamily::Vopc),
    ("V_CMPX_GE_U64", EncodingFamily::Vopc),
    ("V_CMPX_GT_I16", EncodingFamily::Vopc),
    ("V_CMPX_GT_U16", EncodingFamily::Vopc),
    ("V_CMPX_GT_U64", EncodingFamily::Vopc),
    ("V_CMPX_LE_I16", EncodingFamily::Vopc),
    ("V_CMPX_LE_U16", EncodingFamily::Vopc),
    ("V_CMPX_LE_U64", EncodingFamily::Vopc),
    ("V_CMPX_LT_I16", EncodingFamily::Vopc),
    ("V_CMPX_LT_U16", EncodingFamily::Vopc),
    ("V_CMPX_LT_U64", EncodingFamily::Vopc),
    ("V_CMPX_NE_I16", EncodingFamily::Vopc),
    ("V_CMPX_NE_U16", EncodingFamily::Vopc),
    ("V_CMPX_NE_U64", EncodingFamily::Vopc),
    ("V_CMPX_T_U64", EncodingFamily::Vopc),
    ("S_ANDN1_WREXEC_B32", EncodingFamily::Sop1),
    ("S_ANDN1_WREXEC_B64", EncodingFamily::Sop1),
    ("S_ANDN2_WREXEC_B32", EncodingFamily::Sop1),
    ("S_ANDN2_WREXEC_B64", EncodingFamily::Sop1),
    ("S_QUADMASK_B32", EncodingFamily::Sop1),
    ("S_QUADMASK_B64", EncodingFamily::Sop1),
    ("V_ADD_CO_CI_U32", EncodingFamily::Vop2),
    ("V_CNDMASK_B32", EncodingFamily::Vop2),
    ("V_CNDMASK_B32", EncodingFamily::Vop3),
    ("V_ADD_CO_CI_U32", EncodingFamily::Vop3Sdst),
    ("V_CMPX_CLASS_F64", EncodingFamily::Vop3),
    ("V_CMPX_EQ_F64", EncodingFamily::Vop3),
    ("V_CMPX_EQ_I64", EncodingFamily::Vop3),
    ("V_CMPX_F_F64", EncodingFamily::Vop3),
    ("V_CMPX_F_I64", EncodingFamily::Vop3),
    ("V_CMPX_GE_F64", EncodingFamily::Vop3),
    ("V_CMPX_GE_I64", EncodingFamily::Vop3),
    ("V_CMPX_GT_F64", EncodingFamily::Vop3),
    ("V_CMPX_GT_I64", EncodingFamily::Vop3),
    ("V_CMPX_LE_F64", EncodingFamily::Vop3),
    ("V_CMPX_LE_I64", EncodingFamily::Vop3),
    ("V_CMPX_LG_F64", EncodingFamily::Vop3),
    ("V_CMPX_LT_F64", EncodingFamily::Vop3),
    ("V_CMPX_LT_I64", EncodingFamily::Vop3),
    ("V_CMPX_NEQ_F64", EncodingFamily::Vop3),
    ("V_CMPX_NE_I64", EncodingFamily::Vop3),
    ("V_CMPX_NGE_F64", EncodingFamily::Vop3),
    ("V_CMPX_NGT_F64", EncodingFamily::Vop3),
    ("V_CMPX_NLE_F64", EncodingFamily::Vop3),
    ("V_CMPX_NLG_F64", EncodingFamily::Vop3),
    ("V_CMPX_NLT_F64", EncodingFamily::Vop3),
    ("V_CMPX_O_F64", EncodingFamily::Vop3),
    ("V_CMPX_TRU_F64", EncodingFamily::Vop3),
    ("V_CMPX_T_I64", EncodingFamily::Vop3),
    ("V_CMPX_U_F64", EncodingFamily::Vop3),
    ("V_CMPX_CLASS_F64", EncodingFamily::Vopc),
    ("V_CMPX_EQ_F64", EncodingFamily::Vopc),
    ("V_CMPX_EQ_I64", EncodingFamily::Vopc),
    ("V_CMPX_F_F64", EncodingFamily::Vopc),
    ("V_CMPX_F_I64", EncodingFamily::Vopc),
    ("V_CMPX_GE_F64", EncodingFamily::Vopc),
    ("V_CMPX_GE_I64", EncodingFamily::Vopc),
    ("V_CMPX_GT_F64", EncodingFamily::Vopc),
    ("V_CMPX_GT_I64", EncodingFamily::Vopc),
    ("V_CMPX_LE_F64", EncodingFamily::Vopc),
    ("V_CMPX_LE_I64", EncodingFamily::Vopc),
    ("V_CMPX_LG_F64", EncodingFamily::Vopc),
    ("V_CMPX_LT_F64", EncodingFamily::Vopc),
    ("V_CMPX_LT_I64", EncodingFamily::Vopc),
    ("V_CMPX_NEQ_F64", EncodingFamily::Vopc),
    ("V_CMPX_NE_I64", EncodingFamily::Vopc),
    ("V_CMPX_NGE_F64", EncodingFamily::Vopc),
    ("V_CMPX_NGT_F64", EncodingFamily::Vopc),
    ("V_CMPX_NLE_F64", EncodingFamily::Vopc),
    ("V_CMPX_NLG_F64", EncodingFamily::Vopc),
    ("V_CMPX_NLT_F64", EncodingFamily::Vopc),
    ("V_CMPX_O_F64", EncodingFamily::Vopc),
    ("V_CMPX_TRU_F64", EncodingFamily::Vopc),
    ("V_CMPX_T_I64", EncodingFamily::Vopc),
    ("V_CMPX_U_F64", EncodingFamily::Vopc),
    ("V_CMPX_CLASS_F16", EncodingFamily::Vopc),
    ("V_CMPX_F_U32", EncodingFamily::Vopc),
    ("V_CMPX_LT_U32", EncodingFamily::Vopc),
    ("V_CMPX_EQ_U32", EncodingFamily::Vopc),
    ("V_CMPX_LE_U32", EncodingFamily::Vopc),
    ("V_CMPX_GT_U32", EncodingFamily::Vopc),
    ("V_CMPX_NE_U32", EncodingFamily::Vopc),
    ("V_CMPX_GE_U32", EncodingFamily::Vopc),
    ("V_CMPX_T_U32", EncodingFamily::Vopc),
    ("V_CMPX_F_F16", EncodingFamily::Vopc),
    ("V_CMPX_LT_F16", EncodingFamily::Vopc),
    ("V_CMPX_EQ_F16", EncodingFamily::Vopc),
    ("V_CMPX_LE_F16", EncodingFamily::Vopc),
    ("V_CMPX_GT_F16", EncodingFamily::Vopc),
    ("V_CMPX_LG_F16", EncodingFamily::Vopc),
    ("V_CMPX_GE_F16", EncodingFamily::Vopc),
    ("V_CMPX_O_F16", EncodingFamily::Vopc),
    ("V_CMPX_U_F16", EncodingFamily::Vopc),
    ("V_CMPX_NGE_F16", EncodingFamily::Vopc),
    ("V_CMPX_NLG_F16", EncodingFamily::Vopc),
    ("V_CMPX_NGT_F16", EncodingFamily::Vopc),
    ("V_CMPX_NLE_F16", EncodingFamily::Vopc),
    ("V_CMPX_NEQ_F16", EncodingFamily::Vopc),
    ("V_CMPX_NLT_F16", EncodingFamily::Vopc),
    ("V_CMPX_TRU_F16", EncodingFamily::Vopc),
    ("V_CMPX_CLASS_F16", EncodingFamily::Vop3),
    ("V_CMPX_F_U32", EncodingFamily::Vop3),
    ("V_CMPX_LT_U32", EncodingFamily::Vop3),
    ("V_CMPX_EQ_U32", EncodingFamily::Vop3),
    ("V_CMPX_LE_U32", EncodingFamily::Vop3),
    ("V_CMPX_GT_U32", EncodingFamily::Vop3),
    ("V_CMPX_NE_U32", EncodingFamily::Vop3),
    ("V_CMPX_GE_U32", EncodingFamily::Vop3),
    ("V_CMPX_T_U32", EncodingFamily::Vop3),
    ("V_CMPX_F_F16", EncodingFamily::Vop3),
    ("V_CMPX_LT_F16", EncodingFamily::Vop3),
    ("V_CMPX_EQ_F16", EncodingFamily::Vop3),
    ("V_CMPX_LE_F16", EncodingFamily::Vop3),
    ("V_CMPX_GT_F16", EncodingFamily::Vop3),
    ("V_CMPX_LG_F16", EncodingFamily::Vop3),
    ("V_CMPX_GE_F16", EncodingFamily::Vop3),
    ("V_CMPX_O_F16", EncodingFamily::Vop3),
    ("V_CMPX_U_F16", EncodingFamily::Vop3),
    ("V_CMPX_NGE_F16", EncodingFamily::Vop3),
    ("V_CMPX_NLG_F16", EncodingFamily::Vop3),
    ("V_CMPX_NGT_F16", EncodingFamily::Vop3),
    ("V_CMPX_NLE_F16", EncodingFamily::Vop3),
    ("V_CMPX_NEQ_F16", EncodingFamily::Vop3),
    ("V_CMPX_NLT_F16", EncodingFamily::Vop3),
    ("V_CMPX_TRU_F16", EncodingFamily::Vop3),
    ("V_CMPX_F_F32", EncodingFamily::Vopc),
    ("V_CMPX_LT_F32", EncodingFamily::Vopc),
    ("V_CMPX_EQ_F32", EncodingFamily::Vopc),
    ("V_CMPX_LE_F32", EncodingFamily::Vopc),
    ("V_CMPX_GT_F32", EncodingFamily::Vopc),
    ("V_CMPX_LG_F32", EncodingFamily::Vopc),
    ("V_CMPX_GE_F32", EncodingFamily::Vopc),
    ("V_CMPX_O_F32", EncodingFamily::Vopc),
    ("V_CMPX_U_F32", EncodingFamily::Vopc),
    ("V_CMPX_NGE_F32", EncodingFamily::Vopc),
    ("V_CMPX_NLG_F32", EncodingFamily::Vopc),
    ("V_CMPX_NGT_F32", EncodingFamily::Vopc),
    ("V_CMPX_NLE_F32", EncodingFamily::Vopc),
    ("V_CMPX_NEQ_F32", EncodingFamily::Vopc),
    ("V_CMPX_NLT_F32", EncodingFamily::Vopc),
    ("V_CMPX_TRU_F32", EncodingFamily::Vopc),
    ("V_CMPX_F_I32", EncodingFamily::Vopc),
    ("V_CMPX_LT_I32", EncodingFamily::Vopc),
    ("V_CMPX_EQ_I32", EncodingFamily::Vopc),
    ("V_CMPX_LE_I32", EncodingFamily::Vopc),
    ("V_CMPX_GT_I32", EncodingFamily::Vopc),
    ("V_CMPX_NE_I32", EncodingFamily::Vopc),
    ("V_CMPX_GE_I32", EncodingFamily::Vopc),
    ("V_CMPX_T_I32", EncodingFamily::Vopc),
    ("V_CMPX_CLASS_F32", EncodingFamily::Vopc),
    ("V_CMPX_F_F32", EncodingFamily::Vop3),
    ("V_CMPX_LT_F32", EncodingFamily::Vop3),
    ("V_CMPX_EQ_F32", EncodingFamily::Vop3),
    ("V_CMPX_LE_F32", EncodingFamily::Vop3),
    ("V_CMPX_GT_F32", EncodingFamily::Vop3),
    ("V_CMPX_LG_F32", EncodingFamily::Vop3),
    ("V_CMPX_GE_F32", EncodingFamily::Vop3),
    ("V_CMPX_O_F32", EncodingFamily::Vop3),
    ("V_CMPX_U_F32", EncodingFamily::Vop3),
    ("V_CMPX_NGE_F32", EncodingFamily::Vop3),
    ("V_CMPX_NLG_F32", EncodingFamily::Vop3),
    ("V_CMPX_NGT_F32", EncodingFamily::Vop3),
    ("V_CMPX_NLE_F32", EncodingFamily::Vop3),
    ("V_CMPX_NEQ_F32", EncodingFamily::Vop3),
    ("V_CMPX_NLT_F32", EncodingFamily::Vop3),
    ("V_CMPX_TRU_F32", EncodingFamily::Vop3),
    ("V_CMPX_F_I32", EncodingFamily::Vop3),
    ("V_CMPX_LT_I32", EncodingFamily::Vop3),
    ("V_CMPX_EQ_I32", EncodingFamily::Vop3),
    ("V_CMPX_LE_I32", EncodingFamily::Vop3),
    ("V_CMPX_GT_I32", EncodingFamily::Vop3),
    ("V_CMPX_NE_I32", EncodingFamily::Vop3),
    ("V_CMPX_GE_I32", EncodingFamily::Vop3),
    ("V_CMPX_T_I32", EncodingFamily::Vop3),
    ("V_CMPX_CLASS_F32", EncodingFamily::Vop3),
    ("S_WQM_B32", EncodingFamily::Sop1),
    ("S_WQM_B64", EncodingFamily::Sop1),
    ("S_AND_SAVEEXEC_B64", EncodingFamily::Sop1),
    ("S_OR_SAVEEXEC_B64", EncodingFamily::Sop1),
    ("S_XOR_SAVEEXEC_B64", EncodingFamily::Sop1),
    ("S_ANDN2_SAVEEXEC_B64", EncodingFamily::Sop1),
    ("S_ORN2_SAVEEXEC_B64", EncodingFamily::Sop1),
    ("S_NAND_SAVEEXEC_B64", EncodingFamily::Sop1),
    ("S_NOR_SAVEEXEC_B64", EncodingFamily::Sop1),
    ("S_XNOR_SAVEEXEC_B64", EncodingFamily::Sop1),
    ("S_ANDN1_SAVEEXEC_B64", EncodingFamily::Sop1),
    ("S_ORN1_SAVEEXEC_B64", EncodingFamily::Sop1),
    ("S_AND_SAVEEXEC_B32", EncodingFamily::Sop1),
    ("S_OR_SAVEEXEC_B32", EncodingFamily::Sop1),
    ("S_XOR_SAVEEXEC_B32", EncodingFamily::Sop1),
    ("S_ANDN2_SAVEEXEC_B32", EncodingFamily::Sop1),
    ("S_ORN2_SAVEEXEC_B32", EncodingFamily::Sop1),
    ("S_NAND_SAVEEXEC_B32", EncodingFamily::Sop1),
    ("S_NOR_SAVEEXEC_B32", EncodingFamily::Sop1),
    ("S_XNOR_SAVEEXEC_B32", EncodingFamily::Sop1),
    ("S_ANDN1_SAVEEXEC_B32", EncodingFamily::Sop1),
    ("S_ORN1_SAVEEXEC_B32", EncodingFamily::Sop1),
    ("V_CMP_F_I64", EncodingFamily::Vopc),
    ("V_CMP_LT_I64", EncodingFamily::Vopc),
    ("V_CMP_EQ_I64", EncodingFamily::Vopc),
    ("V_CMP_LE_I64", EncodingFamily::Vopc),
    ("V_CMP_GT_I64", EncodingFamily::Vopc),
    ("V_CMP_NE_I64", EncodingFamily::Vopc),
    ("V_CMP_GE_I64", EncodingFamily::Vopc),
    ("V_CMP_T_I64", EncodingFamily::Vopc),
    ("V_CMP_F_U64", EncodingFamily::Vopc),
    ("V_CMP_LT_U64", EncodingFamily::Vopc),
    ("V_CMP_EQ_U64", EncodingFamily::Vopc),
    ("V_CMP_LE_U64", EncodingFamily::Vopc),
    ("V_CMP_GT_U64", EncodingFamily::Vopc),
    ("V_CMP_NE_U64", EncodingFamily::Vopc),
    ("V_CMP_GE_U64", EncodingFamily::Vopc),
    ("V_CMP_T_U64", EncodingFamily::Vopc),
    ("V_CMP_F_F64", EncodingFamily::Vopc),
    ("V_CMP_LT_F64", EncodingFamily::Vopc),
    ("V_CMP_EQ_F64", EncodingFamily::Vopc),
    ("V_CMP_LE_F64", EncodingFamily::Vopc),
    ("V_CMP_GT_F64", EncodingFamily::Vopc),
    ("V_CMP_LG_F64", EncodingFamily::Vopc),
    ("V_CMP_GE_F64", EncodingFamily::Vopc),
    ("V_CMP_O_F64", EncodingFamily::Vopc),
    ("V_CMP_U_F64", EncodingFamily::Vopc),
    ("V_CMP_NGE_F64", EncodingFamily::Vopc),
    ("V_CMP_NLG_F64", EncodingFamily::Vopc),
    ("V_CMP_NGT_F64", EncodingFamily::Vopc),
    ("V_CMP_NLE_F64", EncodingFamily::Vopc),
    ("V_CMP_NEQ_F64", EncodingFamily::Vopc),
    ("V_CMP_NLT_F64", EncodingFamily::Vopc),
    ("V_CMP_TRU_F64", EncodingFamily::Vopc),
    ("V_CMP_CLASS_F32", EncodingFamily::Vopc),
    ("V_CMP_CLASS_F16", EncodingFamily::Vopc),
    ("V_CMP_CLASS_F64", EncodingFamily::Vopc),
    ("V_CMP_F_I64", EncodingFamily::Vop3),
    ("V_CMP_LT_I64", EncodingFamily::Vop3),
    ("V_CMP_EQ_I64", EncodingFamily::Vop3),
    ("V_CMP_LE_I64", EncodingFamily::Vop3),
    ("V_CMP_GT_I64", EncodingFamily::Vop3),
    ("V_CMP_NE_I64", EncodingFamily::Vop3),
    ("V_CMP_GE_I64", EncodingFamily::Vop3),
    ("V_CMP_T_I64", EncodingFamily::Vop3),
    ("V_CMP_F_U64", EncodingFamily::Vop3),
    ("V_CMP_LT_U64", EncodingFamily::Vop3),
    ("V_CMP_EQ_U64", EncodingFamily::Vop3),
    ("V_CMP_LE_U64", EncodingFamily::Vop3),
    ("V_CMP_GT_U64", EncodingFamily::Vop3),
    ("V_CMP_NE_U64", EncodingFamily::Vop3),
    ("V_CMP_GE_U64", EncodingFamily::Vop3),
    ("V_CMP_T_U64", EncodingFamily::Vop3),
    ("V_CMP_F_F64", EncodingFamily::Vop3),
    ("V_CMP_LT_F64", EncodingFamily::Vop3),
    ("V_CMP_EQ_F64", EncodingFamily::Vop3),
    ("V_CMP_LE_F64", EncodingFamily::Vop3),
    ("V_CMP_GT_F64", EncodingFamily::Vop3),
    ("V_CMP_LG_F64", EncodingFamily::Vop3),
    ("V_CMP_GE_F64", EncodingFamily::Vop3),
    ("V_CMP_O_F64", EncodingFamily::Vop3),
    ("V_CMP_U_F64", EncodingFamily::Vop3),
    ("V_CMP_NGE_F64", EncodingFamily::Vop3),
    ("V_CMP_NLG_F64", EncodingFamily::Vop3),
    ("V_CMP_NGT_F64", EncodingFamily::Vop3),
    ("V_CMP_NLE_F64", EncodingFamily::Vop3),
    ("V_CMP_NEQ_F64", EncodingFamily::Vop3),
    ("V_CMP_NLT_F64", EncodingFamily::Vop3),
    ("V_CMP_TRU_F64", EncodingFamily::Vop3),
    ("V_CMP_CLASS_F32", EncodingFamily::Vop3),
    ("V_CMP_CLASS_F16", EncodingFamily::Vop3),
    ("V_CMP_CLASS_F64", EncodingFamily::Vop3),
    ("V_CMP_O_F16", EncodingFamily::Vop3),
    ("V_CMP_U_F16", EncodingFamily::Vop3),
    ("V_CMP_NGE_F16", EncodingFamily::Vop3),
    ("V_CMP_NLG_F16", EncodingFamily::Vop3),
    ("V_CMP_NGT_F16", EncodingFamily::Vop3),
    ("V_CMP_NLE_F16", EncodingFamily::Vop3),
    ("V_CMP_NEQ_F16", EncodingFamily::Vop3),
    ("V_CMP_NLT_F16", EncodingFamily::Vop3),
    ("V_CMP_F_F32", EncodingFamily::Vopc),
    ("V_CMP_O_F32", EncodingFamily::Vopc),
    ("V_CMP_U_F32", EncodingFamily::Vopc),
    ("V_CMP_NGE_F32", EncodingFamily::Vopc),
    ("V_CMP_NLG_F32", EncodingFamily::Vopc),
    ("V_CMP_NGT_F32", EncodingFamily::Vopc),
    ("V_CMP_NLE_F32", EncodingFamily::Vopc),
    ("V_CMP_NEQ_F32", EncodingFamily::Vopc),
    ("V_CMP_NLT_F32", EncodingFamily::Vopc),
    ("V_CMP_TRU_F32", EncodingFamily::Vopc),
    ("V_CMP_F_F16", EncodingFamily::Vopc),
    ("V_CMP_LT_F16", EncodingFamily::Vopc),
    ("V_CMP_EQ_F16", EncodingFamily::Vopc),
    ("V_CMP_LE_F16", EncodingFamily::Vopc),
    ("V_CMP_GT_F16", EncodingFamily::Vopc),
    ("V_CMP_LG_F16", EncodingFamily::Vopc),
    ("V_CMP_GE_F16", EncodingFamily::Vopc),
    ("V_CMP_O_F16", EncodingFamily::Vopc),
    ("V_CMP_U_F16", EncodingFamily::Vopc),
    ("V_CMP_NGE_F16", EncodingFamily::Vopc),
    ("V_CMP_NLG_F16", EncodingFamily::Vopc),
    ("V_CMP_NGT_F16", EncodingFamily::Vopc),
    ("V_CMP_NLE_F16", EncodingFamily::Vopc),
    ("V_CMP_NEQ_F16", EncodingFamily::Vopc),
    ("V_CMP_NLT_F16", EncodingFamily::Vopc),
    ("V_CMP_TRU_F16", EncodingFamily::Vopc),
    ("V_CMP_F_F32", EncodingFamily::Vop3),
    ("V_CMP_LT_F32", EncodingFamily::Vop3),
    ("V_CMP_EQ_F32", EncodingFamily::Vop3),
    ("V_CMP_LE_F32", EncodingFamily::Vop3),
    ("V_CMP_GT_F32", EncodingFamily::Vop3),
    ("V_CMP_LG_F32", EncodingFamily::Vop3),
    ("V_CMP_GE_F32", EncodingFamily::Vop3),
    ("V_CMP_O_F32", EncodingFamily::Vop3),
    ("V_CMP_U_F32", EncodingFamily::Vop3),
    ("V_CMP_NGE_F32", EncodingFamily::Vop3),
    ("V_CMP_NLG_F32", EncodingFamily::Vop3),
    ("V_CMP_NGT_F32", EncodingFamily::Vop3),
    ("V_CMP_NLE_F32", EncodingFamily::Vop3),
    ("V_CMP_NEQ_F32", EncodingFamily::Vop3),
    ("V_CMP_NLT_F32", EncodingFamily::Vop3),
    ("V_CMP_TRU_F32", EncodingFamily::Vop3),
    ("V_CMP_F_F16", EncodingFamily::Vop3),
    ("V_CMP_LT_F16", EncodingFamily::Vop3),
    ("V_CMP_EQ_F16", EncodingFamily::Vop3),
    ("V_CMP_LE_F16", EncodingFamily::Vop3),
    ("V_CMP_GT_F16", EncodingFamily::Vop3),
    ("V_CMP_LG_F16", EncodingFamily::Vop3),
    ("V_CMP_GE_F16", EncodingFamily::Vop3),
    ("V_CMP_TRU_F16", EncodingFamily::Vop3),
    ("V_CMP_LT_I16", EncodingFamily::Vopc),
    ("V_CMP_EQ_I16", EncodingFamily::Vopc),
    ("V_CMP_LE_I16", EncodingFamily::Vopc),
    ("V_CMP_GT_I16", EncodingFamily::Vopc),
    ("V_CMP_NE_I16", EncodingFamily::Vopc),
    ("V_CMP_GE_I16", EncodingFamily::Vopc),
    ("V_CMP_LT_U16", EncodingFamily::Vopc),
    ("V_CMP_EQ_U16", EncodingFamily::Vopc),
    ("V_CMP_LE_U16", EncodingFamily::Vopc),
    ("V_CMP_GT_U16", EncodingFamily::Vopc),
    ("V_CMP_NE_U16", EncodingFamily::Vopc),
    ("V_CMP_GE_U16", EncodingFamily::Vopc),
    ("V_CMP_F_I32", EncodingFamily::Vopc),
    ("V_CMP_T_I32", EncodingFamily::Vopc),
    ("V_CMP_F_U32", EncodingFamily::Vopc),
    ("V_CMP_T_U32", EncodingFamily::Vopc),
    ("V_CMP_LT_F32", EncodingFamily::Vopc),
    ("V_CMP_EQ_F32", EncodingFamily::Vopc),
    ("V_CMP_LE_F32", EncodingFamily::Vopc),
    ("V_CMP_GT_F32", EncodingFamily::Vopc),
    ("V_CMP_LG_F32", EncodingFamily::Vopc),
    ("V_CMP_GE_F32", EncodingFamily::Vopc),
    ("V_CMP_F_I32", EncodingFamily::Vop3),
    ("V_CMP_LT_I32", EncodingFamily::Vop3),
    ("V_CMP_EQ_I32", EncodingFamily::Vop3),
    ("V_CMP_LE_I32", EncodingFamily::Vop3),
    ("V_CMP_GT_I32", EncodingFamily::Vop3),
    ("V_CMP_NE_I32", EncodingFamily::Vop3),
    ("V_CMP_GE_I32", EncodingFamily::Vop3),
    ("V_CMP_T_I32", EncodingFamily::Vop3),
    ("V_CMP_F_U32", EncodingFamily::Vop3),
    ("V_CMP_LT_U32", EncodingFamily::Vop3),
    ("V_CMP_EQ_U32", EncodingFamily::Vop3),
    ("V_CMP_LE_U32", EncodingFamily::Vop3),
    ("V_CMP_GT_U32", EncodingFamily::Vop3),
    ("V_CMP_NE_U32", EncodingFamily::Vop3),
    ("V_CMP_GE_U32", EncodingFamily::Vop3),
    ("V_CMP_T_U32", EncodingFamily::Vop3),
    ("V_CMP_LT_I16", EncodingFamily::Vop3),
    ("V_CMP_EQ_I16", EncodingFamily::Vop3),
    ("V_CMP_LE_I16", EncodingFamily::Vop3),
    ("V_CMP_GT_I16", EncodingFamily::Vop3),
    ("V_CMP_NE_I16", EncodingFamily::Vop3),
    ("V_CMP_GE_I16", EncodingFamily::Vop3),
    ("V_CMP_LT_U16", EncodingFamily::Vop3),
    ("V_CMP_EQ_U16", EncodingFamily::Vop3),
    ("V_CMP_LE_U16", EncodingFamily::Vop3),
    ("V_CMP_GT_U16", EncodingFamily::Vop3),
    ("V_CMP_NE_U16", EncodingFamily::Vop3),
    ("V_CMP_GE_U16", EncodingFamily::Vop3),
    ("V_MULLIT_F32", EncodingFamily::Vop3),
    ("V_CVT_PK_U8_F32", EncodingFamily::Vop3),
    ("V_TRIG_PREOP_F64", EncodingFamily::Vop3),
    ("V_DOT2C_F32_F16", EncodingFamily::Vop2),
    ("V_PK_FMA_F16", EncodingFamily::Vop3p),
    ("V_DOT2_F32_F16", EncodingFamily::Vop3p),
    ("V_FMA_MIX_F32", EncodingFamily::Vop3p),
    ("V_FMA_MIXLO_F16", EncodingFamily::Vop3p),
    ("V_FMA_MIXHI_F16", EncodingFamily::Vop3p),
    ("V_DIV_FIXUP_F32", EncodingFamily::Vop3),
    ("V_DIV_FIXUP_F16", EncodingFamily::Vop3),
    ("V_RCP_IFLAG_F32", EncodingFamily::Vop1),
    ("V_RCP_IFLAG_F32", EncodingFamily::Vop3),
    ("V_RCP_F64", EncodingFamily::Vop1),
    ("V_RCP_F64", EncodingFamily::Vop3),
    ("V_RSQ_F64", EncodingFamily::Vop1),
    ("V_RSQ_F64", EncodingFamily::Vop3),
    ("V_SQRT_F64", EncodingFamily::Vop1),
    ("V_SQRT_F64", EncodingFamily::Vop3),
    ("V_QSAD_PK_U16_U8", EncodingFamily::Vop3),
    ("V_MQSAD_PK_U16_U8", EncodingFamily::Vop3),
    ("V_MQSAD_U32_U8", EncodingFamily::Vop3),
    ("V_MAD_U64_U32", EncodingFamily::Vop3Sdst),
    ("V_MAD_I64_I32", EncodingFamily::Vop3Sdst),
    ("V_DIV_SCALE_F32", EncodingFamily::Vop3Sdst),
    ("V_DIV_SCALE_F64", EncodingFamily::Vop3Sdst),
    ("V_DIV_FMAS_F32", EncodingFamily::Vop3),
    ("V_DIV_FMAS_F64", EncodingFamily::Vop3),
    ("V_DIV_FIXUP_F64", EncodingFamily::Vop3),
    ("V_FMA_F64", EncodingFamily::Vop3),
    ("V_ADD_F64", EncodingFamily::Vop3),
    ("V_MUL_F64", EncodingFamily::Vop3),
    ("V_MIN_F64", EncodingFamily::Vop3),
    ("V_MAX_F64", EncodingFamily::Vop3),
    ("V_LDEXP_F64", EncodingFamily::Vop3),
    ("V_CVT_I32_F64", EncodingFamily::Vop1),
    ("V_CVT_I32_F64", EncodingFamily::Vop3),
    ("V_CVT_F64_I32", EncodingFamily::Vop1),
    ("V_CVT_F64_I32", EncodingFamily::Vop3),
    ("V_CVT_F32_F64", EncodingFamily::Vop1),
    ("V_CVT_F32_F64", EncodingFamily::Vop3),
    ("V_CVT_F64_F32", EncodingFamily::Vop1),
    ("V_CVT_F64_F32", EncodingFamily::Vop3),
    ("V_CVT_U32_F64", EncodingFamily::Vop1),
    ("V_CVT_U32_F64", EncodingFamily::Vop3),
    ("V_CVT_F64_U32", EncodingFamily::Vop1),
    ("V_CVT_F64_U32", EncodingFamily::Vop3),
    ("V_TRUNC_F64", EncodingFamily::Vop1),
    ("V_TRUNC_F64", EncodingFamily::Vop3),
    ("V_CEIL_F64", EncodingFamily::Vop1),
    ("V_CEIL_F64", EncodingFamily::Vop3),
    ("V_RNDNE_F64", EncodingFamily::Vop1),
    ("V_RNDNE_F64", EncodingFamily::Vop3),
    ("V_FLOOR_F64", EncodingFamily::Vop1),
    ("V_FLOOR_F64", EncodingFamily::Vop3),
    ("V_FREXP_EXP_I32_F64", EncodingFamily::Vop1),
    ("V_FREXP_EXP_I32_F64", EncodingFamily::Vop3),
    ("V_FREXP_MANT_F64", EncodingFamily::Vop1),
    ("V_FREXP_MANT_F64", EncodingFamily::Vop3),
    ("V_FRACT_F64", EncodingFamily::Vop1),
    ("V_FRACT_F64", EncodingFamily::Vop3),
    ("V_LSHLREV_B64", EncodingFamily::Vop3),
    ("V_LSHRREV_B64", EncodingFamily::Vop3),
    ("V_ASHRREV_I64", EncodingFamily::Vop3),
    ("V_FMAC_LEGACY_F32", EncodingFamily::Vop2),
    ("V_FMAC_LEGACY_F32", EncodingFamily::Vop3),
    ("V_DOT4C_I32_I8", EncodingFamily::Vop2),
    ("V_FMAC_F32", EncodingFamily::Vop2),
    ("V_FMAC_F32", EncodingFamily::Vop3),
    ("V_FMAMK_F32", EncodingFamily::Vop2),
    ("V_FMAAK_F32", EncodingFamily::Vop2),
    ("V_FMAC_F16", EncodingFamily::Vop2),
    ("V_FMAC_F16", EncodingFamily::Vop3),
    ("V_FMAMK_F16", EncodingFamily::Vop2),
    ("V_FMAAK_F16", EncodingFamily::Vop2),
    ("V_PK_FMAC_F16", EncodingFamily::Vop2),
    ("V_FMA_LEGACY_F32", EncodingFamily::Vop3),
    ("V_FMA_F32", EncodingFamily::Vop3),
    ("V_FMA_F16", EncodingFamily::Vop3),
    ("V_PK_ADD_F16", EncodingFamily::Vop3p),
    ("V_PK_MUL_F16", EncodingFamily::Vop3p),
    ("V_PK_MIN_F16", EncodingFamily::Vop3p),
    ("V_PK_MAX_F16", EncodingFamily::Vop3p),
    ("S_BITCMP0_B64", EncodingFamily::Sopc),
    ("S_BITCMP1_B64", EncodingFamily::Sopc),
    ("S_MOV_B64", EncodingFamily::Sop1),
    ("S_CMOV_B64", EncodingFamily::Sop1),
    ("S_NOT_B64", EncodingFamily::Sop1),
    ("S_BREV_B64", EncodingFamily::Sop1),
    ("S_BCNT0_I32_B64", EncodingFamily::Sop1),
    ("S_BCNT1_I32_B64", EncodingFamily::Sop1),
    ("S_FF0_I32_B64", EncodingFamily::Sop1),
    ("S_FF1_I32_B64", EncodingFamily::Sop1),
    ("S_FLBIT_I32_B64", EncodingFamily::Sop1),
    ("S_FLBIT_I32_I64", EncodingFamily::Sop1),
    ("S_BITSET0_B64", EncodingFamily::Sop1),
    ("S_BITSET1_B64", EncodingFamily::Sop1),
    ("S_BITREPLICATE_B64_B32", EncodingFamily::Sop1),
    ("S_CSELECT_B64", EncodingFamily::Sop2),
    ("S_AND_B64", EncodingFamily::Sop2),
    ("S_OR_B64", EncodingFamily::Sop2),
    ("S_XOR_B64", EncodingFamily::Sop2),
    ("S_ANDN2_B64", EncodingFamily::Sop2),
    ("S_ORN2_B64", EncodingFamily::Sop2),
    ("S_NAND_B64", EncodingFamily::Sop2),
    ("S_NOR_B64", EncodingFamily::Sop2),
    ("S_XNOR_B64", EncodingFamily::Sop2),
    ("S_LSHL_B64", EncodingFamily::Sop2),
    ("S_LSHR_B64", EncodingFamily::Sop2),
    ("S_ASHR_I64", EncodingFamily::Sop2),
    ("S_BFM_B64", EncodingFamily::Sop2),
    ("S_BFE_U64", EncodingFamily::Sop2),
    ("S_BFE_I64", EncodingFamily::Sop2),
    ("S_CMP_EQ_U64", EncodingFamily::Sopc),
    ("S_CMP_LG_U64", EncodingFamily::Sopc),
    ("V_SIN_F32", EncodingFamily::Vop1),
    ("V_SIN_F32", EncodingFamily::Vop3),
    ("V_COS_F32", EncodingFamily::Vop1),
    ("V_COS_F32", EncodingFamily::Vop3),
    ("V_SIN_F16", EncodingFamily::Vop1),
    ("V_SIN_F16", EncodingFamily::Vop3),
    ("V_COS_F16", EncodingFamily::Vop1),
    ("V_COS_F16", EncodingFamily::Vop3),
    ("V_SAT_PK_U8_I16", EncodingFamily::Vop1),
    ("V_SAT_PK_U8_I16", EncodingFamily::Vop3),
    ("V_CVT_NORM_I16_F16", EncodingFamily::Vop1),
    ("V_CVT_NORM_I16_F16", EncodingFamily::Vop3),
    ("V_CVT_NORM_U16_F16", EncodingFamily::Vop1),
    ("V_CVT_NORM_U16_F16", EncodingFamily::Vop3),
    ("V_CVT_PKNORM_I16_F16", EncodingFamily::Vop3),
    ("V_CVT_PKNORM_U16_F16", EncodingFamily::Vop3),
    ("V_CVT_PKNORM_I16_F32", EncodingFamily::Vop3),
    ("V_CVT_PKNORM_U16_F32", EncodingFamily::Vop3),
    ("V_CVT_PKRTZ_F16_F32", EncodingFamily::Vop2),
    ("V_CVT_PKRTZ_F16_F32", EncodingFamily::Vop3),
    ("V_CVT_FLR_I32_F32", EncodingFamily::Vop1),
    ("V_CVT_FLR_I32_F32", EncodingFamily::Vop3),
    ("V_FRACT_F32", EncodingFamily::Vop1),
    ("V_FRACT_F32", EncodingFamily::Vop3),
    ("V_EXP_F32", EncodingFamily::Vop1),
    ("V_EXP_F32", EncodingFamily::Vop3),
    ("V_LOG_F32", EncodingFamily::Vop1),
    ("V_LOG_F32", EncodingFamily::Vop3),
    ("V_RCP_F32", EncodingFamily::Vop1),
    ("V_RCP_F32", EncodingFamily::Vop3),
    ("V_RSQ_F32", EncodingFamily::Vop1),
    ("V_RSQ_F32", EncodingFamily::Vop3),
    ("V_SQRT_F32", EncodingFamily::Vop1),
    ("V_SQRT_F32", EncodingFamily::Vop3),
    ("V_RCP_F16", EncodingFamily::Vop1),
    ("V_RCP_F16", EncodingFamily::Vop3),
    ("V_SQRT_F16", EncodingFamily::Vop1),
    ("V_SQRT_F16", EncodingFamily::Vop3),
    ("V_RSQ_F16", EncodingFamily::Vop1),
    ("V_RSQ_F16", EncodingFamily::Vop3),
    ("V_LOG_F16", EncodingFamily::Vop1),
    ("V_LOG_F16", EncodingFamily::Vop3),
    ("V_EXP_F16", EncodingFamily::Vop1),
    ("V_EXP_F16", EncodingFamily::Vop3),
    ("V_FRACT_F16", EncodingFamily::Vop1),
    ("V_FRACT_F16", EncodingFamily::Vop3),
    ("V_SUB_F32", EncodingFamily::Vop2),
    ("V_SUB_F32", EncodingFamily::Vop3),
    ("V_SUBREV_F32", EncodingFamily::Vop2),
    ("V_SUBREV_F32", EncodingFamily::Vop3),
    ("V_MUL_LEGACY_F32", EncodingFamily::Vop2),
    ("V_MUL_LEGACY_F32", EncodingFamily::Vop3),
    ("V_ADD_F16", EncodingFamily::Vop2),
    ("V_ADD_F16", EncodingFamily::Vop3),
    ("V_SUB_F16", EncodingFamily::Vop2),
    ("V_SUB_F16", EncodingFamily::Vop3),
    ("V_SUBREV_F16", EncodingFamily::Vop2),
    ("V_SUBREV_F16", EncodingFamily::Vop3),
    ("V_MUL_F16", EncodingFamily::Vop2),
    ("V_MUL_F16", EncodingFamily::Vop3),
    ("V_LDEXP_F16", EncodingFamily::Vop2),
    ("V_LDEXP_F16", EncodingFamily::Vop3),
    ("V_CUBEID_F32", EncodingFamily::Vop3),
    ("V_CUBESC_F32", EncodingFamily::Vop3),
    ("V_CUBETC_F32", EncodingFamily::Vop3),
    ("V_CUBEMA_F32", EncodingFamily::Vop3),
    ("V_MED3_F32", EncodingFamily::Vop3),
    ("V_MED3_F16", EncodingFamily::Vop3),
    ("V_LDEXP_F32", EncodingFamily::Vop3),
    ("V_PACK_B32_F16", EncodingFamily::Vop3),
    ("V_CVT_RPI_I32_F32", EncodingFamily::Vop1),
    ("V_CVT_RPI_I32_F32", EncodingFamily::Vop3),
    ("V_CVT_U16_F16", EncodingFamily::Vop1),
    ("V_CVT_U16_F16", EncodingFamily::Vop3),
    ("V_CVT_I16_F16", EncodingFamily::Vop1),
    ("V_CVT_I16_F16", EncodingFamily::Vop3),
    ("V_FREXP_MANT_F16", EncodingFamily::Vop1),
    ("V_FREXP_MANT_F16", EncodingFamily::Vop3),
    ("V_MIN_F32", EncodingFamily::Vop2),
    ("V_MIN_F32", EncodingFamily::Vop3),
    ("V_MAX_F32", EncodingFamily::Vop2),
    ("V_MAX_F32", EncodingFamily::Vop3),
    ("V_MAX_F16", EncodingFamily::Vop2),
    ("V_MAX_F16", EncodingFamily::Vop3),
    ("V_MIN_F16", EncodingFamily::Vop2),
    ("V_MIN_F16", EncodingFamily::Vop3),
    ("V_MIN3_F32", EncodingFamily::Vop3),
    ("V_MAX3_F32", EncodingFamily::Vop3),
    ("V_MIN3_F16", EncodingFamily::Vop3),
    ("V_MAX3_F16", EncodingFamily::Vop3),
    ("V_CVT_F32_I32", EncodingFamily::Vop1),
    ("V_CVT_F32_I32", EncodingFamily::Vop3),
    ("V_CVT_F32_U32", EncodingFamily::Vop1),
    ("V_CVT_F32_U32", EncodingFamily::Vop3),
    ("V_CVT_U32_F32", EncodingFamily::Vop1),
    ("V_CVT_U32_F32", EncodingFamily::Vop3),
    ("V_CVT_I32_F32", EncodingFamily::Vop1),
    ("V_CVT_I32_F32", EncodingFamily::Vop3),
    ("V_CVT_F16_F32", EncodingFamily::Vop1),
    ("V_CVT_F16_F32", EncodingFamily::Vop3),
    ("V_CVT_F32_F16", EncodingFamily::Vop1),
    ("V_CVT_F32_F16", EncodingFamily::Vop3),
    ("V_FREXP_EXP_I32_F32", EncodingFamily::Vop1),
    ("V_FREXP_EXP_I32_F32", EncodingFamily::Vop3),
    ("V_FREXP_MANT_F32", EncodingFamily::Vop1),
    ("V_FREXP_MANT_F32", EncodingFamily::Vop3),
    ("V_CVT_F16_U16", EncodingFamily::Vop1),
    ("V_CVT_F16_U16", EncodingFamily::Vop3),
    ("V_CVT_F16_I16", EncodingFamily::Vop1),
    ("V_CVT_F16_I16", EncodingFamily::Vop3),
    ("V_FREXP_EXP_I16_F16", EncodingFamily::Vop1),
    ("V_FREXP_EXP_I16_F16", EncodingFamily::Vop3),
    ("V_FLOOR_F16", EncodingFamily::Vop1),
    ("V_FLOOR_F16", EncodingFamily::Vop3),
    ("V_CEIL_F16", EncodingFamily::Vop1),
    ("V_CEIL_F16", EncodingFamily::Vop3),
    ("V_TRUNC_F16", EncodingFamily::Vop1),
    ("V_TRUNC_F16", EncodingFamily::Vop3),
    ("V_RNDNE_F16", EncodingFamily::Vop1),
    ("V_RNDNE_F16", EncodingFamily::Vop3),
    ("V_CVT_OFF_F32_I4", EncodingFamily::Vop1),
    ("V_CVT_OFF_F32_I4", EncodingFamily::Vop3),
    ("V_TRUNC_F32", EncodingFamily::Vop1),
    ("V_TRUNC_F32", EncodingFamily::Vop3),
    ("V_CEIL_F32", EncodingFamily::Vop1),
    ("V_CEIL_F32", EncodingFamily::Vop3),
    ("V_RNDNE_F32", EncodingFamily::Vop1),
    ("V_RNDNE_F32", EncodingFamily::Vop3),
    ("V_FLOOR_F32", EncodingFamily::Vop1),
    ("V_FLOOR_F32", EncodingFamily::Vop3),
    ("V_MAD_U16", EncodingFamily::Vop3),
    ("V_MIN3_I16", EncodingFamily::Vop3),
    ("V_MIN3_U16", EncodingFamily::Vop3),
    ("V_MAX3_I16", EncodingFamily::Vop3),
    ("V_MAX3_U16", EncodingFamily::Vop3),
    ("V_MED3_I16", EncodingFamily::Vop3),
    ("V_MED3_U16", EncodingFamily::Vop3),
    ("V_MAD_I16", EncodingFamily::Vop3),
    ("V_CVT_PK_U16_U32", EncodingFamily::Vop3),
    ("V_CVT_PK_I16_I32", EncodingFamily::Vop3),
    ("DS_PERMUTE_B32", EncodingFamily::Ds),
    ("DS_BPERMUTE_B32", EncodingFamily::Ds),
    ("DS_SWIZZLE_B32", EncodingFamily::Ds),
    ("V_PERMLANE16_B32", EncodingFamily::Vop3),
    ("V_PERMLANEX16_B32", EncodingFamily::Vop3),
    ("V_WRITELANE_B32", EncodingFamily::Vop3),
    ("V_MBCNT_LO_U32_B32", EncodingFamily::Vop3),
    ("V_MBCNT_HI_U32_B32", EncodingFamily::Vop3),
    ("V_MAD_I32_I24", EncodingFamily::Vop3),
    ("V_MAD_U32_U24", EncodingFamily::Vop3),
    ("V_SAD_U8", EncodingFamily::Vop3),
    ("V_SAD_HI_U8", EncodingFamily::Vop3),
    ("V_SAD_U16", EncodingFamily::Vop3),
    ("V_SAD_U32", EncodingFamily::Vop3),
    ("V_MUL_I32_I24", EncodingFamily::Vop3),
    ("V_MUL_HI_I32_I24", EncodingFamily::Vop3),
    ("V_MUL_U32_U24", EncodingFamily::Vop3),
    ("V_MUL_HI_U32_U24", EncodingFamily::Vop3),
    ("V_MIN_I32", EncodingFamily::Vop3),
    ("V_MAX_I32", EncodingFamily::Vop3),
    ("V_MIN_U32", EncodingFamily::Vop3),
    ("V_MAX_U32", EncodingFamily::Vop3),
    ("V_XNOR_B32", EncodingFamily::Vop3),
    ("V_SUB_NC_U32", EncodingFamily::Vop3),
    ("V_MOV_B32", EncodingFamily::Vop3),
    ("V_PERM_B32", EncodingFamily::Vop3),
    ("V_ADD_NC_I32", EncodingFamily::Vop3),
    ("V_SUB_NC_I32", EncodingFamily::Vop3),
    ("V_SUBREV_NC_U32", EncodingFamily::Vop3),
    ("V_AND_B32", EncodingFamily::Vop3),
    ("V_OR_B32", EncodingFamily::Vop3),
    ("V_XOR_B32", EncodingFamily::Vop3),
    ("V_LSHLREV_B32", EncodingFamily::Vop3),
    ("V_LSHRREV_B32", EncodingFamily::Vop3),
    ("V_ASHRREV_I32", EncodingFamily::Vop3),
    ("V_NOT_B32", EncodingFamily::Vop3),
    ("V_BFREV_B32", EncodingFamily::Vop3),
    ("V_FFBH_U32", EncodingFamily::Vop3),
    ("V_FFBL_B32", EncodingFamily::Vop3),
    ("V_FFBH_I32", EncodingFamily::Vop3),
    ("V_READFIRSTLANE_B32", EncodingFamily::Vop1),
    ("V_READFIRSTLANE_B32", EncodingFamily::Vop3),
    ("V_READLANE_B32", EncodingFamily::Vop3),
    ("BUFFER_LOAD_DWORD", EncodingFamily::Mubuf),
    ("BUFFER_LOAD_UBYTE", EncodingFamily::Mubuf),
    ("BUFFER_LOAD_SBYTE", EncodingFamily::Mubuf),
    ("BUFFER_LOAD_USHORT", EncodingFamily::Mubuf),
    ("BUFFER_LOAD_SSHORT", EncodingFamily::Mubuf),
    ("BUFFER_STORE_DWORD", EncodingFamily::Mubuf),
    ("EXP", EncodingFamily::Exp),
    ("IMAGE_SAMPLE_LZ", EncodingFamily::Mimg),
    ("IMAGE_STORE", EncodingFamily::Mimg),
    ("S_ADDK_I32", EncodingFamily::Sopk),
    ("S_BITSET0_B32", EncodingFamily::Sop1),
    ("S_BITSET1_B32", EncodingFamily::Sop1),
    ("S_BITCMP0_B32", EncodingFamily::Sopc),
    ("S_BITCMP1_B32", EncodingFamily::Sopc),
    ("S_CMOV_B32", EncodingFamily::Sop1),
    ("S_CMOVK_I32", EncodingFamily::Sopk),
    ("S_CMPK_EQ_I32", EncodingFamily::Sopk),
    ("S_CMPK_LG_I32", EncodingFamily::Sopk),
    ("S_CMPK_GT_I32", EncodingFamily::Sopk),
    ("S_CMPK_GE_I32", EncodingFamily::Sopk),
    ("S_CMPK_LT_I32", EncodingFamily::Sopk),
    ("S_CMPK_LE_I32", EncodingFamily::Sopk),
    ("S_CMPK_EQ_U32", EncodingFamily::Sopk),
    ("S_CMPK_LG_U32", EncodingFamily::Sopk),
    ("S_CMPK_GT_U32", EncodingFamily::Sopk),
    ("S_CMPK_GE_U32", EncodingFamily::Sopk),
    ("S_CMPK_LT_U32", EncodingFamily::Sopk),
    ("S_CMPK_LE_U32", EncodingFamily::Sopk),
    ("S_MOVK_I32", EncodingFamily::Sopk),
    ("S_MULK_I32", EncodingFamily::Sopk),
    ("S_BRANCH", EncodingFamily::Sopp),
    ("S_CBRANCH_EXECNZ", EncodingFamily::Sopp),
    ("S_CBRANCH_VCCNZ", EncodingFamily::Sopp),
    ("S_CBRANCH_EXECZ", EncodingFamily::Sopp),
    ("S_CBRANCH_SCC0", EncodingFamily::Sopp),
    ("S_CBRANCH_SCC1", EncodingFamily::Sopp),
    ("S_CBRANCH_VCCZ", EncodingFamily::Sopp),
    ("S_ENDPGM", EncodingFamily::Sopp),
    ("S_MOV_B32", EncodingFamily::Sop1),
    ("S_MOVRELS_B32", EncodingFamily::Sop1),
    ("S_MOVRELS_B64", EncodingFamily::Sop1),
    ("S_MOVRELD_B32", EncodingFamily::Sop1),
    ("S_MOVRELD_B64", EncodingFamily::Sop1),
    ("S_MOVRELSD_2_B32", EncodingFamily::Sop1),
    ("V_MOVRELD_B32", EncodingFamily::Vop1),
    ("V_MOVRELD_B32", EncodingFamily::Vop3),
    ("V_MOVRELS_B32", EncodingFamily::Vop1),
    ("V_MOVRELS_B32", EncodingFamily::Vop3),
    ("V_MOVRELSD_B32", EncodingFamily::Vop1),
    ("V_MOVRELSD_B32", EncodingFamily::Vop3),
    ("V_MOVRELSD_2_B32", EncodingFamily::Vop1),
    ("V_MOVRELSD_2_B32", EncodingFamily::Vop3),
    ("V_SWAP_B32", EncodingFamily::Vop1),
    ("V_SWAPREL_B32", EncodingFamily::Vop1),
    ("S_WAITCNT", EncodingFamily::Sopp),
    ("S_WAITCNT_VSCNT", EncodingFamily::Sopk),
    ("S_WAITCNT_VMCNT", EncodingFamily::Sopk),
    ("V_MIN3_I32", EncodingFamily::Vop3),
    ("V_MIN3_U32", EncodingFamily::Vop3),
    ("V_MAX3_I32", EncodingFamily::Vop3),
    ("V_MAX3_U32", EncodingFamily::Vop3),
    ("V_MED3_I32", EncodingFamily::Vop3),
    ("V_MED3_U32", EncodingFamily::Vop3),
    ("V_XAD_U32", EncodingFamily::Vop3),
    ("V_LERP_U8", EncodingFamily::Vop3),
    ("V_MSAD_U8", EncodingFamily::Vop3),
    ("V_MAD_U32_U16", EncodingFamily::Vop3),
    ("V_MAD_I32_I16", EncodingFamily::Vop3),
    ("V_BFE_I32", EncodingFamily::Vop3),
    ("V_LSHL_ADD_U32", EncodingFamily::Vop3),
    ("V_ADD_LSHL_U32", EncodingFamily::Vop3),
    ("V_LSHL_OR_B32", EncodingFamily::Vop3),
    ("V_BFM_B32", EncodingFamily::Vop3),
    ("V_BCNT_U32_B32", EncodingFamily::Vop3),
    ("V_BFE_U32", EncodingFamily::Vop3),
    ("V_ALIGNBIT_B32", EncodingFamily::Vop3),
    ("V_ALIGNBYTE_B32", EncodingFamily::Vop3),
    ("V_OR3_B32", EncodingFamily::Vop3),
    ("V_XOR3_B32", EncodingFamily::Vop3),
    ("V_MUL_LO_U32", EncodingFamily::Vop3),
    ("V_MUL_HI_U32", EncodingFamily::Vop3),
    ("V_MUL_HI_I32", EncodingFamily::Vop3),
    ("V_BFI_B32", EncodingFamily::Vop3),
    ("V_ADD3_U32", EncodingFamily::Vop3),
    ("V_AND_OR_B32", EncodingFamily::Vop3),
    ("V_CVT_F32_UBYTE0", EncodingFamily::Vop1),
    ("V_CVT_F32_UBYTE1", EncodingFamily::Vop1),
    ("V_CVT_F32_UBYTE2", EncodingFamily::Vop1),
    ("V_CVT_F32_UBYTE3", EncodingFamily::Vop1),
    ("V_CVT_F32_UBYTE0", EncodingFamily::Vop3),
    ("V_CVT_F32_UBYTE1", EncodingFamily::Vop3),
    ("V_CVT_F32_UBYTE2", EncodingFamily::Vop3),
    ("V_CVT_F32_UBYTE3", EncodingFamily::Vop3),
    ("V_ADD_NC_I16", EncodingFamily::Vop3),
    ("V_SUB_NC_I16", EncodingFamily::Vop3),
    ("V_ADD_NC_U16", EncodingFamily::Vop3),
    ("V_SUB_NC_U16", EncodingFamily::Vop3),
    ("V_MUL_LO_U16", EncodingFamily::Vop3),
    ("V_LSHRREV_B16", EncodingFamily::Vop3),
    ("V_ASHRREV_I16", EncodingFamily::Vop3),
    ("V_MAX_U16", EncodingFamily::Vop3),
    ("V_MAX_I16", EncodingFamily::Vop3),
    ("V_MIN_U16", EncodingFamily::Vop3),
    ("V_MIN_I16", EncodingFamily::Vop3),
    ("V_LSHLREV_B16", EncodingFamily::Vop3),
    ("V_DOT2_I32_I16", EncodingFamily::Vop3p),
    ("V_DOT2_U32_U16", EncodingFamily::Vop3p),
    ("V_DOT4_I32_I8", EncodingFamily::Vop3p),
    ("V_DOT4_U32_U8", EncodingFamily::Vop3p),
    ("V_DOT8_I32_I4", EncodingFamily::Vop3p),
    ("V_DOT8_U32_U4", EncodingFamily::Vop3p),
    ("V_PK_MAD_I16", EncodingFamily::Vop3p),
    ("V_PK_MAD_U16", EncodingFamily::Vop3p),
    ("V_PK_MUL_LO_U16", EncodingFamily::Vop3p),
    ("V_PK_ADD_I16", EncodingFamily::Vop3p),
    ("V_PK_SUB_I16", EncodingFamily::Vop3p),
    ("V_PK_LSHLREV_B16", EncodingFamily::Vop3p),
    ("V_PK_LSHRREV_B16", EncodingFamily::Vop3p),
    ("V_PK_ASHRREV_I16", EncodingFamily::Vop3p),
    ("V_PK_MAX_I16", EncodingFamily::Vop3p),
    ("V_PK_MIN_I16", EncodingFamily::Vop3p),
    ("V_PK_ADD_U16", EncodingFamily::Vop3p),
    ("V_PK_SUB_U16", EncodingFamily::Vop3p),
    ("V_PK_MAX_U16", EncodingFamily::Vop3p),
    ("V_PK_MIN_U16", EncodingFamily::Vop3p),
    ("V_ADD_F32", EncodingFamily::Vop2),
    ("V_ADD_F32", EncodingFamily::Vop3),
    ("V_MUL_F32", EncodingFamily::Vop3),
    ("V_ADD_NC_U32", EncodingFamily::Vop3),
    ("V_AND_B32", EncodingFamily::Vop2),
    ("V_ASHRREV_I32", EncodingFamily::Vop2),
    ("V_CMP_EQ_I32", EncodingFamily::Vopc),
    ("V_CMP_EQ_U32", EncodingFamily::Vopc),
    ("V_CMP_GE_I32", EncodingFamily::Vopc),
    ("V_CMP_GE_U32", EncodingFamily::Vopc),
    ("V_CMP_GT_I32", EncodingFamily::Vopc),
    ("V_CMP_GT_U32", EncodingFamily::Vopc),
    ("V_CMP_LE_I32", EncodingFamily::Vopc),
    ("V_CMP_LE_U32", EncodingFamily::Vopc),
    ("V_CMP_LT_I32", EncodingFamily::Vopc),
    ("V_CMP_LT_U32", EncodingFamily::Vopc),
    ("V_CMP_NE_I32", EncodingFamily::Vopc),
    ("V_CMP_NE_U32", EncodingFamily::Vopc),
    ("V_INTERP_P1_F32", EncodingFamily::Vop3),
    ("V_INTERP_P2_F32", EncodingFamily::Vop3),
    ("V_INTERP_P1_F32", EncodingFamily::Vintrp),
    ("V_INTERP_P2_F32", EncodingFamily::Vintrp),
    ("V_LSHLREV_B32", EncodingFamily::Vop2),
    ("V_LSHRREV_B32", EncodingFamily::Vop2),
    ("V_MOV_B32", EncodingFamily::Vop1),
    ("V_MUL_F32", EncodingFamily::Vop2),
    ("V_OR_B32", EncodingFamily::Vop2),
    ("V_XOR_B32", EncodingFamily::Vop2),
];

/// A successfully decoded instruction and its location in the input stream.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DecodedInstruction {
    /// Byte offset from the start of the stream.
    pub offset: usize,
    /// Total size in bytes, including any literal word.
    pub byte_len: u8,
    /// The decoded instruction and operand fields.
    pub instruction: Instruction,
}

impl DecodedInstruction {
    /// Destination byte offset of a branch, from the start of the stream.
    #[must_use]
    pub fn branch_target(&self) -> Option<usize> {
        match self.instruction {
            Instruction::Branch { target }
            | Instruction::BranchSccZero { target }
            | Instruction::BranchSccOne { target }
            | Instruction::BranchExecNonZero { target }
            | Instruction::BranchExecZero { target }
            | Instruction::BranchVccNonZero { target }
            | Instruction::BranchVccZero { target } => Some(target),
            _ => None,
        }
    }
}

impl fmt::Display for DecodedInstruction {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:04x}: {}", self.offset, self.instruction)
    }
}

/// Decoder failures classified for callers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DecodeErrorKind {
    /// An instruction, second word or literal extends past the available input.
    Truncated {
        /// Number of bytes required at the instruction start.
        needed: u8,
        /// Number of bytes available at the instruction start.
        available: usize,
    },
    /// No supported opcode pattern matches the first word.
    UnsupportedOpcode {
        /// First instruction word in host integer order.
        word: u32,
    },
    /// A supported opcode uses an operand or modifier outside the subset.
    UnsupportedForm {
        /// Opcode mnemonic.
        mnemonic: &'static str,
        /// Details of the unsupported or reserved fields.
        detail: &'static str,
    },
    /// A forward branch leaves the stream or lands inside an instruction.
    InvalidBranchTarget {
        /// Destination byte offset from the start of the stream.
        target: usize,
    },
}

/// A decoder error and the offset of the offending instruction.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DecodeError {
    /// Byte offset from the start of the stream.
    pub offset: usize,
    /// Decoder-specific failure.
    pub kind: DecodeErrorKind,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "gfx1030 decode at byte 0x{:x}: ", self.offset)?;
        match self.kind {
            DecodeErrorKind::Truncated { needed, available } => {
                write!(
                    formatter,
                    "instruction requires {needed} bytes, found {available}"
                )
            }
            DecodeErrorKind::UnsupportedOpcode { word } => {
                write!(formatter, "unsupported opcode in 0x{word:08x}")
            }
            DecodeErrorKind::UnsupportedForm { mnemonic, detail } => {
                write!(formatter, "unsupported {mnemonic} form: {detail}")
            }
            DecodeErrorKind::InvalidBranchTarget { target } => {
                write!(
                    formatter,
                    "branch target 0x{target:x} is outside instruction boundaries"
                )
            }
        }
    }
}

impl std::error::Error for DecodeError {}

/// Decodes a stream of instructions. Program termination, memory hazards and
/// register initialization are checked by later stages.
///
/// # Errors
///
/// Returns the failing byte offset for a truncated instruction, unsupported
/// opcode, unsupported form or invalid branch target. An empty stream
/// decodes to an empty list.
pub fn decode(
    architecture: Architecture,
    bytes: &[u8],
) -> Result<Vec<DecodedInstruction>, DecodeError> {
    let mut result = Vec::new();
    let mut offset = 0;
    while offset < bytes.len() {
        let decoded = decode_at(architecture, bytes, offset)?;
        offset += usize::from(decoded.byte_len);
        result.push(decoded);
    }
    for decoded in &result {
        if let Some(target) = decoded.branch_target()
            && result
                .binary_search_by_key(&target, |item| item.offset)
                .is_err()
        {
            return Err(DecodeError {
                offset: decoded.offset,
                kind: DecodeErrorKind::InvalidBranchTarget { target },
            });
        }
    }
    Ok(result)
}

/// Decodes the one instruction that starts at `offset` in `bytes`. Branch
/// targets are stream offsets, but whether they land on an instruction
/// boundary is left to the caller, which knows the rest of the stream.
///
/// # Errors
///
/// Returns `offset` with a truncated instruction, unsupported opcode or
/// unsupported form. An `offset` at or past the end is truncated.
pub fn decode_at(
    architecture: Architecture,
    bytes: &[u8],
    offset: usize,
) -> Result<DecodedInstruction, DecodeError> {
    let decode_instruction = match architecture {
        Architecture::Gfx1030 => decode_gfx1030,
    };
    let rest = bytes.get(offset..).unwrap_or_default();
    let (instruction, byte_len) =
        decode_instruction(rest, offset).map_err(|kind| DecodeError { offset, kind })?;
    Ok(DecodedInstruction {
        offset,
        byte_len,
        instruction,
    })
}

fn word(bytes: &[u8], end: u8) -> Result<u32, DecodeErrorKind> {
    let end_index = usize::from(end);
    let Some(word) = bytes
        .get(end_index - 4..end_index)
        .and_then(|word| <[u8; 4]>::try_from(word).ok())
    else {
        return Err(DecodeErrorKind::Truncated {
            needed: end,
            available: bytes.len(),
        });
    };
    Ok(u32::from_le_bytes(word))
}

fn unsupported(mnemonic: &'static str, detail: &'static str) -> DecodeErrorKind {
    DecodeErrorKind::UnsupportedForm { mnemonic, detail }
}

fn decode_gfx1030(bytes: &[u8], offset: usize) -> Result<(Instruction, u8), DecodeErrorKind> {
    let first = word(bytes, 4)?;
    if first & 0xfc030000 == 0xc8020000 {
        let selector = first as u8;
        let attribute = ((first >> 10) & 63) as u8;
        if selector > 2 || attribute > 32 {
            return Err(unsupported(
                "v_interp_mov_f32_e32",
                "expected selector0..2 and attribute0..32",
            ));
        }
        return Ok((
            Instruction::ParameterLoad {
                e64: false,
                dst: (first >> 18) as u8,
                selector,
                attribute,
                component: ((first >> 8) & 3) as u8,
            },
            4,
        ));
    }
    if matches!(
        first & 0xffff0000,
        0xd6020000 | 0xd7420000 | 0xd7430000 | 0xd75a0000
    ) {
        let second = word(bytes, 8)?;
        let attribute = (second & 63) as u8;
        let component = ((second >> 6) & 3) as u8;
        let high = second & 256 != 0;
        let coord = (second >> 9) & 511;
        let source = (second >> 18) & 511;
        if first & 0xff00 != 0 || second >> 27 != 0 || attribute > 32 {
            return Err(unsupported(
                "parameter interpolation",
                "expected canonical fields and low destination half",
            ));
        }
        if first & 0xffff0000 == 0xd6020000 {
            if high || coord > 2 || source != 128 {
                return Err(unsupported(
                    "v_interp_mov_f32_e64",
                    "expected selector0..2 and canonical unused source",
                ));
            }
            return Ok((
                Instruction::ParameterLoad {
                    e64: true,
                    dst: first as u8,
                    selector: coord as u8,
                    attribute,
                    component,
                },
                8,
            ));
        }
        let op = match first & 0xffff0000 {
            0xd7420000 => HalfInterpolationOp::FirstLds,
            0xd7430000 => HalfInterpolationOp::FirstVgpr,
            _ => HalfInterpolationOp::Second,
        };
        if coord < 256
            || (op == HalfInterpolationOp::FirstLds && source != 128)
            || (op != HalfInterpolationOp::FirstLds && source < 256)
        {
            return Err(unsupported(
                op.mnemonic(),
                "expected VGPR sources and canonical unused fields",
            ));
        }
        return Ok((
            Instruction::InterpolateHalf {
                op,
                dst: first as u8,
                coordinate: coord as u8,
                source: (op != HalfInterpolationOp::FirstLds).then_some(source as u8),
                attribute,
                component,
                high,
            },
            8,
        ));
    }
    // LLVM gfx10 VOP3Interp: attribute in SRC0, coordinate in SRC1;
    // canonical unused SRC2 is inline zero (128), not an accumulator operand.
    if matches!(first & 0xffff0000, 0xd6000000 | 0xd6010000) {
        let second = word(bytes, 8)?;
        let phase = if first & 0x10000 == 0 {
            InterpolationPhase::First
        } else {
            InterpolationPhase::Second
        };
        if first & 0xff00 != 0 || second & !0x0001feff != 0x02020000 || second & 0x3f > 32 {
            return Err(unsupported(
                "v_interp_f32_e64",
                "expected plain VGPR coordinate, no modifiers and canonical unused fields",
            ));
        }
        return Ok((
            Instruction::Interpolate {
                e64: true,
                phase,
                dst: first as u8,
                coordinate: (second >> 9) as u8,
                attribute: (second & 0x3f) as u8,
                component: ((second >> 6) & 3) as u8,
            },
            8,
        ));
    }
    if first >> 26 == 55 && (first >> 14) & 3 == 2 && matches!((first >> 18) & 127, 22 | 23) {
        let second = word(bytes, 8)?;
        let store = (first >> 18) & 127 == 23;
        if first & 0x02033000 != 0
            || second & 0x008000ff != 0
            || (store && second >> 24 != 0)
            || (!store && second & 0xff00 != 0)
        {
            return Err(unsupported(
                "global_addtid",
                "expected LDS/cache flags and unused fields zero",
            ));
        }
        return Ok((
            Instruction::GlobalAddTid {
                store,
                data: if store {
                    (second >> 8) as u8
                } else {
                    (second >> 24) as u8
                },
                saddr: ((second >> 16) & 127) as u8,
                offset: ((first as i16) << 4) >> 4,
            },
            8,
        ));
    }
    if first >> 26 == 54 && (first >> 18) & 255 == 63 {
        let second = word(bytes, 8)?;
        if first & 0x30000 != 0x20000 || second & 0x00ffff00 != 0 {
            return Err(unsupported(
                "ds_ordered_count",
                "requires GDS and zero reserved/data fields",
            ));
        }
        return Ok((
            Instruction::OrderedCount {
                dst: (second >> 24) as u8,
                src: second as u8,
                offset: first as u16,
            },
            8,
        ));
    }
    if first >> 26 == 54 && matches!((first >> 18) & 255, 24..=29) {
        let second = word(bytes, 8)?;
        let op = match (first >> 18) & 255 {
            24 => GwsOp::ReleaseAll,
            25 => GwsOp::Init,
            26 => GwsOp::V,
            27 => GwsOp::BulkRelease,
            28 => GwsOp::P,
            _ => GwsOp::Barrier,
        };
        if first & 0x3ffc0 != 0x20000
            || second & 0xffffff00 != 0
            || (!op.has_source() && second != 0)
        {
            return Err(unsupported(
                op.mnemonic(),
                "expected GDS, resource0..63 and zero unused fields",
            ));
        }
        return Ok((
            Instruction::Gws {
                op,
                resource: (first & 63) as u8,
                source: op.has_source().then_some(second as u8),
            },
            8,
        ));
    }
    if first & 0xffff0000 == 0xbf8a0000 {
        if first != 0xbf8a0000 {
            return Err(unsupported("s_barrier", "expected zero unused immediate"));
        }
        return Ok((Instruction::WorkgroupBarrier, 4));
    }
    if matches!(first & 0xfffc0000, 0xd8f40000 | 0xd8f80000) {
        let second = word(bytes, 8)?;
        if first & 0x30000 != 0 || second & 0xffffff != 0 {
            return Err(unsupported(
                "ds_append/consume",
                "expected LDS addressing and zero unused fields",
            ));
        }
        return Ok((
            Instruction::SharedCounter {
                consume: first & 0xfffc0000 == 0xd8f40000,
                dst: (second >> 24) as u8,
                offset: first as u16,
            },
            8,
        ));
    }
    for op in MemoryControlOp::ALL {
        let (base, second, mask) = op.encoding();
        if first & mask == base & mask {
            let immediate = if op == MemoryControlOp::InstPrefetch {
                first as u16
            } else {
                0
            };
            let valid_immediate =
                op != MemoryControlOp::InstPrefetch || (1..=3).contains(&immediate);
            if first != base | u32::from(immediate)
                || !valid_immediate
                || (second.is_some() && Some(word(bytes, 8)?) != second)
            {
                return Err(unsupported(
                    op.mnemonic(),
                    "expected canonical unused fields and bounded control immediate",
                ));
            }
            return Ok((
                Instruction::MemoryControl { op, immediate },
                if second.is_some() { 8 } else { 4 },
            ));
        }
    }
    if matches!(first & 0xfffc0000, 0xdac00000 | 0xdac40000) {
        let second = word(bytes, 8)?;
        let store = first & 0x40000 == 0;
        if first & 0x30000 != 0 || second & if store { !0xff00 } else { !0xff000000 } != 0 {
            return Err(unsupported(
                "ds_addtid",
                "expected LDS and zero unused fields",
            ));
        }
        return Ok((
            Instruction::LocalAddTid {
                store,
                data: (second >> if store { 8 } else { 24 }) as u8,
                offset: first as u16,
            },
            8,
        ));
    }

    // Canonical 64-bit flat format, AMD RDNA2 Table 102; LLVM defaults use
    // SADDR=null (125), including FLAT's otherwise-unused scalar address.
    if first >> 26 == 0b110111 {
        let second = word(bytes, 8)?;
        let space = match (first >> 14) & 3 {
            0 => MemorySpace::Flat,
            1 => MemorySpace::Scratch,
            2 => MemorySpace::Global,
            _ => return Err(unsupported("memory", "reserved memory segment")),
        };
        let opcode = ((first >> 18) & 127) as u8;
        if let Some(op) = AtomicMemoryOp::from_opcode(space, opcode) {
            if first & 0x0202_3000 != 0 || second & 0x00ff_0000 != 0x007d_0000 {
                return Err(unsupported(
                    op.mnemonic(),
                    "atomic requires default modifiers and null scalar address",
                ));
            }
            if space == MemorySpace::Flat && first & 0x800 != 0 {
                return Err(unsupported(
                    op.mnemonic(),
                    "FLAT offset must be canonical unsigned 11-bit",
                ));
            }
            if opcode == 52 && first & (1 << 16) == 0 {
                return Err(unsupported(op.mnemonic(), "GLOBAL CSUB requires GLC"));
            }
            let address = second as u8;
            let data = (second >> 8) as u8;
            let returned = (second >> 24) as u8;
            let dst = if first & (1 << 16) != 0 {
                Some(returned)
            } else {
                if returned != 0 {
                    return Err(unsupported(
                        op.mnemonic(),
                        "nonreturning atomic requires zero VDST",
                    ));
                }
                None
            };
            if address == 255
                || u16::from(data) + u16::from(op.data_words()) > 256
                || dst.is_some_and(|d| u16::from(d) + u16::from(op.words()) > 256)
            {
                return Err(unsupported(op.mnemonic(), "atomic VGPR span exceeds v255"));
            }
            let immediate = (first & 4095) as i16;
            let offset = if space == MemorySpace::Global && immediate & 2048 != 0 {
                immediate - 4096
            } else {
                immediate
            };
            return Ok((
                Instruction::AtomicMemory {
                    op,
                    address,
                    data,
                    dst,
                    offset,
                },
                8,
            ));
        }
        let op = MemoryOp::from_opcode(space, opcode)
            .ok_or_else(|| unsupported("memory", "opcode outside bounded memory forms"))?;
        if first & 0x0203_3000 != 0 || second & 0x00ff_0000 != 0x007d_0000 {
            return Err(unsupported(
                op.mnemonic(),
                "requires default modifiers and null scalar address",
            ));
        }
        if space == MemorySpace::Flat && first & 0x800 != 0 {
            return Err(unsupported(
                op.mnemonic(),
                "FLAT offset must be canonical unsigned 11-bit",
            ));
        }
        let immediate = (first & 0xfff) as i16;
        let offset = if space != MemorySpace::Flat && immediate & 0x800 != 0 {
            immediate - 4096
        } else {
            immediate
        };
        let address = second as u8;
        let data = if op.is_store() {
            if second >> 24 != 0 {
                return Err(unsupported(op.mnemonic(), "store requires zero VDST"));
            }
            (second >> 8) as u8
        } else {
            if second & 0xff00 != 0 {
                return Err(unsupported(op.mnemonic(), "load requires zero VDATA"));
            }
            (second >> 24) as u8
        };
        if (space != MemorySpace::Scratch && address == 255)
            || u16::from(data) + u16::from(op.words()) > 256
        {
            return Err(unsupported(
                op.mnemonic(),
                "VGPR address or data span exceeds v255",
            ));
        }
        return Ok((
            Instruction::Memory {
                op,
                address,
                data,
                offset,
            },
            8,
        ));
    }
    // Typed comparisons use the existing VCC lane-mask contract. Keep VOP3
    // operand admission explicit: no arbitrary SGPR destination or modifiers.
    let compare_wide = first >> 26 == 53;
    let compare_opcode = if compare_wide {
        (first >> 16) & 1023
    } else {
        (first >> 17) & 255
    };
    if (compare_wide || first >> 25 == 62)
        && compare_opcode <= 255
        && let Some(op) = TypedVectorCompareOp::from_opcode(compare_opcode as u8)
        && (compare_wide || !matches!(compare_opcode, 129..=134 | 193..=198))
    {
        let mnemonic = op.mnemonic(compare_wide);
        let (src0, src1, len) = if compare_wide {
            let second = word(bytes, 8)?;
            if first & 0xffff != if op.writes_exec() { 126 } else { 106 }
                || second >> 18 != 128
                || second & 0x100 == 0
                || second & (0x100 << 9) == 0
            {
                return Err(unsupported(
                    mnemonic,
                    "comparison requires its fixed mask destination, plain VGPR sources and unused inline-zero SRC2",
                ));
            }
            (VectorSource::Register(second as u8), (second >> 9) as u8, 8)
        } else {
            if (op.writes_exec()
                || compare_opcode >= 200
                || op.is_pair()
                || matches!(compare_opcode, 136 | 143))
                && first & 0x100 == 0
            {
                return Err(unsupported(
                    mnemonic,
                    "comparison requires plain VGPR sources",
                ));
            }
            let (src0, len) = vector_src0(first, bytes, mnemonic)?;
            (src0, (first >> 9) as u8, len)
        };
        if (op.is_pair() && matches!(src0, VectorSource::Register(255)))
            || (op.src1_is_pair() && src1 == 255)
        {
            return Err(unsupported(mnemonic, "comparison source pair exceeds v255"));
        }
        return Ok((
            Instruction::VectorCompareTyped {
                op,
                src0,
                src1,
                wide: compare_wide,
            },
            len,
        ));
    }
    // Canonical mask forms: fixed VCC, two plain VGPR sources, no modifiers.
    if matches!(first >> 25, 1 | 40..=42)
        || matches!(
            first >> 16,
            0xd501 | 0xd528..=0xd52a | 0xd70f | 0xd710 | 0xd719
        )
    {
        let wide = first >> 26 == 53;
        let op = match if wide {
            (first >> 16) & 1023
        } else {
            first >> 25
        } {
            1 | 257 => VectorMaskOp::Select,
            40 | 296 => VectorMaskOp::AddCarry,
            41 | 297 => VectorMaskOp::SubBorrow,
            42 | 298 => VectorMaskOp::SubRevBorrow,
            783 => VectorMaskOp::Add,
            784 => VectorMaskOp::Sub,
            793 => VectorMaskOp::SubRev,
            _ => unreachable!(),
        };
        let (dst, a, b, len) = if wide {
            let tail = bytes
                .get(4..8)
                .ok_or_else(|| unsupported("vector mask", "truncated e64"))?;
            let fields = u32::from_le_bytes(tail.try_into().unwrap());
            if (first >> 8) & 255 != if op.writes_vcc() { 106 } else { 0 }
                || fields >> 27 != 0
                || (fields >> 18) & 511 != if op.reads_vcc() { 106 } else { 128 }
            {
                return Err(unsupported(
                    "vector mask",
                    "requires fixed VCC and no modifiers",
                ));
            }
            (first as u8, fields & 511, (fields >> 9) & 511, 8)
        } else {
            (
                ((first >> 17) & 255) as u8,
                first & 511,
                256 + ((first >> 9) & 255),
                4,
            )
        };
        if a < 256 || b < 256 {
            return Err(unsupported("vector mask", "requires plain VGPR sources"));
        }
        return Ok((
            Instruction::VectorMask {
                op,
                wide,
                dst,
                src0: a as u8,
                src1: b as u8,
            },
            len,
        ));
    }
    if first & 0xff80_0000 == 0xbe80_0000
        && let Some(op) = ScalarMaskOp::from_opcode((first >> 8) as u8)
    {
        let dst = ((first >> 16) & 127) as u8;
        let src = first as u8;
        if !(8..=105).contains(&dst)
            || src > 105
            || (op.is_64()
                && (dst > 104 || src > 104 || !dst.is_multiple_of(2) || !src.is_multiple_of(2)))
        {
            return Err(unsupported(
                op.mnemonic(),
                "mask operation requires normal SGPRs and aligned pairs; destination s8 or higher",
            ));
        }
        return Ok((Instruction::ScalarMask { op, dst, src }, 4));
    }
    let scalar_relative = ((first >> 8) & 255) as u8;
    if first & 0xff80_0000 == 0xbe80_0000 && matches!(scalar_relative, 46..=49 | 73) {
        let dst = ((first >> 16) & 127) as u8;
        let src = first as u8;
        if dst > 105
            || src > 105
            || (matches!(scalar_relative, 47 | 49)
                && (!dst.is_multiple_of(2) || !src.is_multiple_of(2) || dst > 104 || src > 104))
        {
            return Err(unsupported(
                "scalar relative move",
                "expected normal SGPRs and aligned pairs",
            ));
        }
        return Ok((
            Instruction::ScalarRelative {
                opcode: scalar_relative,
                dst,
                src,
            },
            4,
        ));
    }
    let relative_op = if first >> 25 == 63 {
        ((first >> 9) & 255) as u16
    } else if first >> 26 == 53 {
        ((first >> 16) & 1023).saturating_sub(384) as u16
    } else {
        0
    };
    if matches!(relative_op, 66 | 67 | 68 | 72 | 101 | 104) {
        let wide = first >> 26 == 53;
        if wide && matches!(relative_op, 101 | 104) {
            return Err(unsupported("vector swap", "unsupported VOP3 encoding"));
        }
        let (dst, src, len) = if wide {
            let second = word(bytes, 8)?;
            if first & 0xff00 != 0 || second & !511 != (128 << 9 | 128 << 18) {
                return Err(unsupported(
                    "vector relative move",
                    "modifiers and unused operands must be default",
                ));
            }
            (first as u8, second & 511, 8)
        } else {
            (((first >> 17) & 255) as u8, first & 511, 4)
        };
        if src < 256 {
            return Err(unsupported(
                "vector relative move",
                "only VGPR sources supported",
            ));
        }
        return Ok((
            Instruction::VectorRelative {
                opcode: relative_op as u8,
                wide,
                dst,
                src: src as u8,
            },
            len,
        ));
    }

    let wide = first >> 26 == 53;
    let pair_op = if wide {
        ((first >> 16) & 1023) as u16
    } else if first >> 25 == 63 {
        384 + ((first >> 9) & 255) as u16
    } else {
        0
    };
    if wide && matches!(pair_op, 374 | 375) {
        let t = word(bytes, 8)?;
        let (a, b, c) = (t & 511, (t >> 9) & 511, (t >> 18) & 511);
        if first & 0xff00 != 106 << 8 || t >> 27 != 0 {
            return Err(unsupported(
                "MAD64",
                "requires VCC destination and default modifiers",
            ));
        }
        if a < 256 || b < 256 || !(256..511).contains(&c) || first as u8 == 255 {
            return Err(unsupported("MAD64", "requires bounded VGPR operands"));
        }
        return Ok((
            Instruction::Mad64 {
                signed: pair_op == 375,
                dst: first as u8,
                src0: a as u8,
                src1: b as u8,
                src2: c as u8,
            },
            8,
        ));
    }
    if wide && matches!(pair_op, 370 | 371 | 373) {
        let t = word(bytes, 8)?;
        let (a, b, c) = (t & 511, (t >> 9) & 511, (t >> 18) & 511);
        let count = if pair_op == 373 { 4 } else { 2 };
        let dst = first & 255;
        if first & 0xff00 != 0 || t >> 27 != 0 {
            return Err(unsupported("multiword SAD", "non-default modifiers"));
        }
        if !(256..511).contains(&a) || b < 256 || c < 256 || c + count > 512 || dst + count > 256 {
            return Err(unsupported(
                "multiword SAD",
                "requires bounded VGPR pair/quad operands",
            ));
        }
        return Ok((
            Instruction::MultiwordSad {
                opcode: pair_op,
                dst: dst as u8,
                src0: a as u8,
                src1: b as u8,
                src2: c as u8,
            },
            8,
        ));
    }
    if wide && (365..=368).contains(&pair_op) {
        let t = word(bytes, 8)?;
        let src = [t & 511, (t >> 9) & 511, (t >> 18) & 511];
        let pair = matches!(pair_op, 366 | 368);
        let scale = pair_op <= 366;
        if first & 0xff00 != if scale { 106 << 8 } else { 0 }
            || t >> 27 != 0
            || (pair && first as u8 == 255)
            || src.iter().any(|r| *r < 256 || (pair && *r == 511))
            || (scale && src[0] != src[1] && src[0] != src[2])
        {
            return Err(unsupported(
                "division preparation",
                "requires default VGPR operands and VCC SDST",
            ));
        }
        return Ok((
            Instruction::VectorDivision {
                opcode: pair_op,
                dst: first as u8,
                sources: src.map(|r| r as u8),
            },
            8,
        ));
    }
    if wide && matches!(pair_op, 332 | 352 | 356..=359) {
        let tail = word(bytes, 8)?;
        let sources = [tail & 511, (tail >> 9) & 511, (tail >> 18) & 511];
        let count = if matches!(pair_op, 332 | 352) { 3 } else { 2 };
        if first & 0xff00 != 0
            || tail >> 27 != 0
            || first as u8 == 255
            || sources[..count].iter().any(|r| !(256..511).contains(r))
            || (count == 2 && !matches!(sources[2], 0 | 128))
        {
            return Err(unsupported(
                "FP64 arithmetic",
                "requires default bounded VGPR pairs",
            ));
        }
        return Ok((
            Instruction::VectorFp64 {
                opcode: pair_op,
                dst: first as u8,
                sources: sources.map(|r| r as u8),
            },
            8,
        ));
    }
    if xenora_isa::wide_opcode(pair_op) {
        let (dst, a, b, len) = if wide {
            let t = word(bytes, 8)?;
            let a = t & 511;
            let b = (t >> 9) & 511;
            if first & 0xff00 != 0
                || t >> 27 != 0
                || ((t >> 18) & 511 != 128
                    && !(matches!(pair_op, 360 | 372) && (t >> 18) & 511 == 0))
                || (pair_op < 767 && !matches!(pair_op, 360 | 372) && b != 128)
            {
                return Err(unsupported("vector pair", "non-default fields"));
            }
            (first as u8, a, b, 8)
        } else {
            (((first >> 17) & 255) as u8, first & 511, 128, 4)
        };
        if (matches!(pair_op, 360 | 372) && !(256..=511).contains(&b))
            || a < 256
            || (xenora_isa::wide_input_pair(pair_op) && a == 511)
            || (xenora_isa::wide_output_pair(pair_op) && dst == 255)
            || (pair_op >= 767 && !(256..511).contains(&b))
        {
            return Err(unsupported("vector pair", "requires bounded VGPR pairs"));
        }
        return Ok((
            Instruction::VectorWide {
                opcode: pair_op,
                wide,
                dst,
                src0: a as u8,
                src1: b as u8,
            },
            len,
        ));
    }
    let packed = first >> 23 == 0x198;
    let fused = if packed {
        1000 + ((first >> 16) & 127)
    } else if wide {
        (first >> 16) & 1023
    } else if first >> 31 == 0 {
        256 + ((first >> 25) & 63)
    } else {
        0
    };
    if matches!(
        fused,
        336 | 350
            | 258
            | 351
            | 863
            | 1014
            | 1019
            | 1032
            | 1033
            | 1034
            | 262
            | 269
            | 299
            | 300
            | 301
            | 310
            | 311
            | 312
            | 316
            | 320
            | 331
            | 843
            | 1015
            | 1016
            | 1017
            | 1018
    ) && !(wide && matches!(fused, 258 | 269 | 300 | 301 | 311 | 312 | 316))
    {
        let implicit = matches!(fused, 258 | 262 | 269 | 299 | 310 | 316);
        let literal = matches!(fused, 300 | 301 | 311 | 312);
        let packed_three = matches!(fused, 1014 | 1019 | 1032..=1034);
        let (dst, a, b, c, len) = if packed {
            let t = word(bytes, 8)?;
            let mix = matches!(fused, 1032..=1034);
            let first_flags = if mix { 0 } else { 0x4000 };
            let tail_flags = if mix { 0 } else { 0x18000000 };
            if first & 0xff00 != first_flags
                || t & 0xf8000000 != tail_flags
                || (!packed_three && (t >> 18) & 511 != 128)
            {
                return Err(unsupported("packed float", "non-default modifiers"));
            }
            (first as u8, t & 511, (t >> 9) & 511, (t >> 18) & 511, 8)
        } else if wide {
            let t = word(bytes, 8)?;
            let c = (t >> 18) & 511;
            if first & 0xff00 != 0 || t >> 27 != 0 || (implicit && c != 128) {
                return Err(unsupported("fused", "non-default fields"));
            }
            (first as u8, t & 511, (t >> 9) & 511, c, 8)
        } else {
            (
                ((first >> 17) & 255) as u8,
                first & 511,
                256 + ((first >> 9) & 255),
                128,
                if literal { 8 } else { 4 },
            )
        };
        if a < 256 || b < 256 || (!implicit && !literal && (!packed || packed_three) && c < 256) {
            return Err(unsupported("fused", "requires VGPR sources"));
        }
        let mut sources = [
            VectorSource::Register(a as u8),
            VectorSource::Register(b as u8),
            if implicit {
                VectorSource::Register(dst)
            } else if packed && !packed_three {
                VectorSource::Immediate(0)
            } else {
                VectorSource::Register(c as u8)
            },
        ];
        if literal {
            let k = VectorSource::Immediate(word(bytes, 8)?);
            if matches!(fused, 300 | 311) {
                sources = [sources[0], k, sources[1]];
            } else {
                sources[2] = k;
            }
        }
        return Ok((
            Instruction::VectorTernary {
                op: VectorTernaryOp::Fused {
                    opcode: fused as u16,
                    wide,
                },
                dst,
                src0: sources[0],
                src1: sources[1],
                src2: sources[2],
            },
            len,
        ));
    }

    let wide_code = if first >> 23 == 0x17d {
        Some(((first >> 8) & 255) as u16)
    } else if first >> 23 == 0x17e {
        Some(512 + ((first >> 16) & 127) as u16)
    } else if first >> 30 == 2 {
        Some(256 + ((first >> 23) & 127) as u16)
    } else {
        None
    };
    if let Some(op) = wide_code.and_then(xenora_isa::ScalarWideOp::from_code) {
        let dst = ((first >> 16) & 127) as u8;
        let src0 = first as u8;
        let src1 = (first >> 8) as u8;
        let valid = |r: u8, p: bool| r <= 105 && (!p || r <= 104 && r.is_multiple_of(2));
        if (!op.compares() && !valid(dst, op.destination_pair()))
            || !valid(src0, op.first_pair())
            || (op.binary() && !valid(src1, op.second_pair()))
        {
            return Err(unsupported(
                op.mnemonic(),
                "expected aligned normal SGPR pairs and normal 32-bit registers",
            ));
        }
        return Ok((
            Instruction::ScalarWide {
                op,
                dst,
                src0,
                src1,
            },
            4,
        ));
    }

    let math_opcode = if first >> 26 == 53 {
        Some(((first >> 16) & 1023) as u16)
    } else if first >> 25 == 63 {
        Some((((first >> 9) & 255) + 384) as u16)
    } else if first >> 31 == 0 {
        Some((((first >> 25) & 63) + 256) as u16)
    } else {
        None
    };
    if let Some(op) = math_opcode.and_then(xenora_isa::FloatMathOp::from_opcode) {
        let wide = first >> 26 == 53;
        let arity = op.arity();
        let (dst, src, len) = if wide {
            let tail = word(bytes, 8)?;
            let src = [tail & 511, (tail >> 9) & 511, (tail >> 18) & 511];
            if first & 0xff00 != 0 || tail >> 27 != 0 || src[arity..].iter().any(|s| *s != 128) {
                return Err(unsupported(
                    "float math",
                    "non-default modifiers or unused fields",
                ));
            }
            (first as u8, src, 8)
        } else {
            (
                ((first >> 17) & 255) as u8,
                [
                    first & 511,
                    if arity == 2 {
                        256 + ((first >> 9) & 255)
                    } else {
                        128
                    },
                    128,
                ],
                4,
            )
        };
        if src[..arity].iter().any(|s| *s < 256) {
            return Err(unsupported("float math", "requires VGPR sources"));
        }
        let source = |i: usize| {
            if i < arity {
                VectorSource::Register(src[i] as u8)
            } else {
                VectorSource::Immediate(0)
            }
        };
        return Ok((
            Instruction::VectorTernary {
                op: VectorTernaryOp::FloatMath { op, wide },
                dst,
                src0: source(0),
                src1: source(1),
                src2: source(2),
            },
            len,
        ));
    }
    let opcode = (first >> 16) & 1023;
    let short = (first >> 25) & 63;
    let wide = first >> 26 == 53 && matches!(opcode, 271 | 272 | 313 | 314 | 337 | 340 | 849 | 852);
    if wide || (first >> 31 == 0 && matches!(short, 15 | 16 | 57 | 58)) {
        let op = if wide { opcode } else { short + 256 };
        let three = matches!(op, 337 | 340 | 849 | 852);
        let (dst, sources, len) = if wide {
            let second = word(bytes, 8)?;
            let sources = [second & 511, (second >> 9) & 511, (second >> 18) & 511];
            if first & 0xff00 != 0 || second >> 27 != 0 || (!three && sources[2] != 128) {
                return Err(unsupported(
                    "float min/max",
                    "non-default modifiers or unused fields",
                ));
            }
            (first as u8, sources, 8)
        } else {
            (
                ((first >> 17) & 255) as u8,
                [first & 511, 256 + ((first >> 9) & 255), 128],
                4,
            )
        };
        if sources[..if three { 3 } else { 2 }]
            .iter()
            .any(|s| *s < 256)
        {
            return Err(unsupported("float min/max", "requires VGPR operands"));
        }
        return Ok((
            Instruction::VectorTernary {
                op: VectorTernaryOp::FloatMinMax {
                    half: matches!(op, 313 | 314 | 849 | 852),
                    maximum: matches!(op, 272 | 313 | 340 | 852),
                    three,
                    wide,
                },
                dst,
                src0: VectorSource::Register(sources[0] as u8),
                src1: VectorSource::Register(sources[1] as u8),
                src2: if three {
                    VectorSource::Register(sources[2] as u8)
                } else {
                    VectorSource::Immediate(0)
                },
            },
            len,
        ));
    }

    if first >> 26 == 53
        && matches!(
            opcode,
            832 | 850 | 851 | 853 | 854 | 856 | 857 | 862 | 874 | 875
        )
    {
        let second = word(bytes, 8)?;
        let fields = [second & 511, (second >> 9) & 511, (second >> 18) & 511];
        let packing = opcode >= 874;
        if first & 0xff00 != 0
            || second >> 27 != 0
            || fields[..if packing { 2 } else { 3 }]
                .iter()
                .any(|s| *s < 256)
            || (packing && fields[2] != 128)
        {
            return Err(unsupported(
                "16-bit integer VOP3",
                "requires default VGPR operands and no modifiers",
            ));
        }
        let op = match opcode {
            832 => VectorTernaryOp::MadU16,
            850 => VectorTernaryOp::Min3I16,
            851 => VectorTernaryOp::Min3U16,
            853 => VectorTernaryOp::Max3I16,
            854 => VectorTernaryOp::Max3U16,
            856 => VectorTernaryOp::Med3I16,
            857 => VectorTernaryOp::Med3U16,
            862 => VectorTernaryOp::MadI16,
            874 => VectorTernaryOp::PackU16,
            875 => VectorTernaryOp::PackI16,
            _ => unreachable!(),
        };
        return Ok((
            Instruction::VectorTernary {
                op,
                dst: first as u8,
                src0: VectorSource::Register(fields[0] as u8),
                src1: VectorSource::Register(fields[1] as u8),
                src2: if packing {
                    VectorSource::Immediate(0)
                } else {
                    VectorSource::Register(fields[2] as u8)
                },
            },
            8,
        ));
    }
    let short_op = (first >> 9) & 255;
    let is_short = first >> 25 == 63
        && matches!(short_op, 5..=8 | 10..=12 | 14 | 33..=36 | 63..=64 | 80..=83 | 89..=94);
    let is_wide = first >> 26 == 53
        && matches!(opcode, 389..=392 | 394..=396 | 398 | 417..=420 | 447..=448 | 464..=467 | 473..=478);
    if is_short || is_wide {
        let (op, dst, src, len) = if is_wide {
            let second = word(bytes, 8)?;
            if first & 0xff00 != 0 || second & !511 != 0x02010000 {
                return Err(unsupported(
                    "float unary",
                    "non-default modifiers/unused fields",
                ));
            }
            (opcode - 384, first as u8, second & 511, 8)
        } else {
            (short_op, ((first >> 17) & 255) as u8, first & 511, 4)
        };
        if src < 256 {
            return Err(unsupported("float unary", "requires VGPR source"));
        }
        let op = match op {
            5 => VectorTernaryOp::CvtF32I32 { wide: is_wide },
            6 => VectorTernaryOp::CvtF32U32 { wide: is_wide },
            7 => VectorTernaryOp::CvtU32F32 { wide: is_wide },
            8 => VectorTernaryOp::CvtI32F32 { wide: is_wide },
            10 => VectorTernaryOp::CvtF16F32 { wide: is_wide },
            11 => VectorTernaryOp::CvtF32F16 { wide: is_wide },
            63 => VectorTernaryOp::FrexpExpI32F32 { wide: is_wide },
            64 => VectorTernaryOp::FrexpMantF32 { wide: is_wide },
            80 => VectorTernaryOp::CvtF16U16 { wide: is_wide },
            81 => VectorTernaryOp::CvtF16I16 { wide: is_wide },
            12 => VectorTernaryOp::CvtRpiI32F32 { wide: is_wide },
            82 => VectorTernaryOp::CvtU16F16 { wide: is_wide },
            83 => VectorTernaryOp::CvtI16F16 { wide: is_wide },
            89 => VectorTernaryOp::FrexpMantF16 { wide: is_wide },
            90 => VectorTernaryOp::FrexpExpI16F16 { wide: is_wide },
            91 => VectorTernaryOp::FloorF16 { wide: is_wide },
            92 => VectorTernaryOp::CeilF16 { wide: is_wide },
            93 => VectorTernaryOp::TruncF16 { wide: is_wide },
            94 => VectorTernaryOp::RoundEvenF16 { wide: is_wide },
            14 => VectorTernaryOp::OffsetF32I4 { wide: is_wide },
            33 => VectorTernaryOp::TruncF32 { wide: is_wide },
            34 => VectorTernaryOp::CeilF32 { wide: is_wide },
            35 => VectorTernaryOp::RoundEvenF32 { wide: is_wide },
            36 => VectorTernaryOp::FloorF32 { wide: is_wide },
            _ => unreachable!(),
        };
        return Ok((
            Instruction::VectorTernary {
                op,
                dst,
                src0: VectorSource::Register(src as u8),
                src1: VectorSource::Immediate(0),
                src2: VectorSource::Immediate(0),
            },
            len,
        ));
    }
    let short_byte = first >> 25 == 0x3f && (17..=20).contains(&((first >> 9) & 255));
    let wide_byte = first >> 26 == 53 && (401..=404).contains(&((first >> 16) & 1023));
    if short_byte || wide_byte {
        let (byte, dst, source, len) = if wide_byte {
            let second = word(bytes, 8)?;
            if first & 0xff00 != 0 || second & !511 != 0x02010000 {
                return Err(unsupported(
                    "v_cvt_f32_ubyte_e64",
                    "unsupported modifiers or unused source fields",
                ));
            }
            (
                (((first >> 16) & 1023) - 401) as u8,
                first as u8,
                second & 511,
                8,
            )
        } else {
            (
                (((first >> 9) & 255) - 17) as u8,
                ((first >> 17) & 255) as u8,
                first & 511,
                4,
            )
        };
        if source < 256 {
            return Err(unsupported("v_cvt_f32_ubyte", "expected VGPR source"));
        }
        return Ok((
            Instruction::VectorTernary {
                op: VectorTernaryOp::ByteToFloat {
                    byte,
                    wide: wide_byte,
                },
                dst,
                src0: VectorSource::Register(source as u8),
                src1: VectorSource::Immediate(0),
                src2: VectorSource::Immediate(0),
            },
            len,
        ));
    }

    if first >> 26 == 53 && matches!((first >> 16) & 1023, 771 | 772 | 773 | 775..=782 | 788) {
        let second = word(bytes, 8)?;
        let op = match (first >> 16) & 1023 {
            781 => PackedBinaryOp::AddI16,
            782 => PackedBinaryOp::SubI16,
            771 => PackedBinaryOp::AddU16,
            772 => PackedBinaryOp::SubU16,
            773 => PackedBinaryOp::MulU16,
            775 => PackedBinaryOp::LshrB16,
            776 => PackedBinaryOp::AshrI16,
            777 => PackedBinaryOp::MaxU16,
            778 => PackedBinaryOp::MaxI16,
            779 => PackedBinaryOp::MinU16,
            780 => PackedBinaryOp::MinI16,
            788 => PackedBinaryOp::LshlB16,
            _ => unreachable!("guard admits only halfword binary forms"),
        };
        let src0 = second & 511;
        let src1 = (second >> 9) & 511;
        if first & 0xff00 != 0 || second >> 18 != 128 || src0 < 256 || src1 < 256 {
            return Err(unsupported(
                VectorTernaryOp::Halfword(op).mnemonic(),
                "expected unmodified low-half VGPR operands",
            ));
        }
        let dst = first as u8;
        return Ok((
            Instruction::VectorTernary {
                op: VectorTernaryOp::Halfword(op),
                dst,
                src0: VectorSource::Register(src0 as u8),
                src1: VectorSource::Register(src1 as u8),
                src2: VectorSource::Register(dst),
            },
            8,
        ));
    }
    if matches!(first >> 16, 0xcc00 | 0xcc09 | 0xcc14..=0xcc19) {
        let second = word(bytes, 8)?;
        let sources = [second & 511, (second >> 9) & 511, (second >> 18) & 511];
        let op = match first >> 16 {
            0xcc00 => VectorTernaryOp::PackedMadI16,
            0xcc09 => VectorTernaryOp::PackedMadU16,
            0xcc14 => VectorTernaryOp::DotI16,
            0xcc15 => VectorTernaryOp::DotU16,
            0xcc16 => VectorTernaryOp::DotI8,
            0xcc17 => VectorTernaryOp::DotU8,
            0xcc18 => VectorTernaryOp::DotI4,
            0xcc19 => VectorTernaryOp::DotU4,
            _ => unreachable!("guard admits only packed ternary forms"),
        };
        if first & 0xff00 != 0x4000
            || second & 0xf8000000 != 0x18000000
            || sources.iter().any(|s| *s < 256)
        {
            return Err(unsupported(
                op.mnemonic(),
                "expected unmodified packed VGPR halves",
            ));
        }
        return Ok((
            Instruction::VectorTernary {
                op,
                dst: first as u8,
                src0: VectorSource::Register(sources[0] as u8),
                src1: VectorSource::Register(sources[1] as u8),
                src2: VectorSource::Register(sources[2] as u8),
            },
            8,
        ));
    }
    if first & 0xff800000 == 0xcc000000
        && let Some(op) = PackedBinaryOp::from_opcode(((first >> 16) & 127) as u8)
    {
        let second = word(bytes, 8)?;
        let a = second & 511;
        let b = (second >> 9) & 511;
        if first & 0xff00 != 0x4000 || second & 0xfffc0000 != 0x1a000000 || a < 256 || b < 256 {
            return Err(unsupported(
                op.mnemonic(),
                "expected unmodified packed VGPR halves and canonical unused SRC2",
            ));
        }
        return Ok((
            Instruction::VectorBinaryE64 {
                op: VectorBinaryOp::Packed(op),
                dst: first as u8,
                src0: VectorSource::Register(a as u8),
                src1: VectorSource::Register(b as u8),
            },
            8,
        ));
    }

    // Spec-derived VOP3 opcode 386: AMD XML and Table 82 (pp. 257-258).
    // LLVM does not implement this encoding. Zero unused SRC1/SRC2 is our
    // bounded admission policy, not a claim of AMD canonical padding.
    if first & 0xffff0000 == 0xd5820000 {
        let second = word(bytes, 8)?;
        let dst = first as u8;
        if first & 0xff00 != 0 || dst > 105 || !(256..=511).contains(&second) {
            return Err(unsupported(
                "v_readfirstlane_b32",
                "expected normal SGPR destination, VGPR source, zero modifiers and project-selected zero padding",
            ));
        }
        return Ok((
            Instruction::ReadFirstLaneB32 {
                dst,
                src: second as u8,
            },
            8,
        ));
    }

    // AMD's machine-readable gfx1030 layout and LLVM place OP at [25:18].
    // The older PDF Table 94 shifts OP/GDS down one bit; do not use that layout.
    if first >> 26 == 0b110110 {
        let opcode = ((first >> 18) & 255) as u8;
        if let Some(op) = LocalMemoryOp::from_opcode(opcode) {
            let second = word(bytes, 8)?;
            let address = second as u8;
            let data = (second >> 8) as u8;
            let data1 = (second >> 16) as u8;
            let returned = (second >> 24) as u8;
            if op.is_nop() && (first & 0x3ffff != 0 || second != 0) {
                return Err(unsupported(
                    op.mnemonic(),
                    "DS_NOP requires zero unused fields",
                ));
            }
            if first & 0x0003_0000 != 0
                || (!op.is_dual() && op.bytes() < 12 && first & 0xff00 != 0)
                || (op.is_read() && data != 0)
                || (!op.uses_data1() && data1 != 0)
                || (!op.returns() && returned != 0)
            {
                return Err(unsupported(
                    op.mnemonic(),
                    "requires LDS mode, zero nondual OFFSET1 and canonical unused fields",
                ));
            }
            if u16::from(data) + u16::from(op.data_words()) > 256
                || (op.uses_data1() && u16::from(data1) + u16::from(op.words()) > 256)
                || (op.returns() && u16::from(returned) + u16::from(op.result_words()) > 256)
            {
                return Err(unsupported(op.mnemonic(), "local VGPR span exceeds v255"));
            }
            return Ok((
                Instruction::LocalMemory {
                    op,
                    address,
                    data,
                    data1,
                    dst: op.returns().then_some(returned),
                    offset: first as u16,
                },
                8,
            ));
        }
    }

    // gfx1030 DS uses OP[25:18], GDS[17], and reserved bit 16.
    let ds_opcode = first & 0xfffc0000;
    if matches!(ds_opcode, 0xdac80000 | 0xdacc0000 | 0xd8d40000) {
        let second = word(bytes, 8)?;
        let permute = ds_opcode == 0xdac80000;
        let bpermute = ds_opcode == 0xdacc0000;
        let mnemonic = match ds_opcode {
            0xdac80000 => "ds_permute_b32",
            0xdacc0000 => "ds_bpermute_b32",
            _ => "ds_swizzle_b32",
        };
        if first & 0x00030000 != 0
            || second
                & if permute || bpermute {
                    0x00ff0000
                } else {
                    0x00ffff00
                }
                != 0
        {
            return Err(unsupported(
                mnemonic,
                "expected LDS mode and zero reserved/unused fields",
            ));
        }
        let dst = (second >> 24) as u8;
        let source = second as u8;
        let offset = first as u16;
        return Ok((
            if permute {
                Instruction::DsPermuteB32 {
                    dst,
                    addr: source,
                    data: (second >> 8) as u8,
                    offset,
                }
            } else if bpermute {
                Instruction::DsBpermuteB32 {
                    dst,
                    addr: source,
                    data: (second >> 8) as u8,
                    offset,
                }
            } else {
                Instruction::DsSwizzleB32 {
                    dst,
                    src: source,
                    offset,
                }
            },
            8,
        ));
    }
    let perm_opcode = first & 0xffff0000;
    if matches!(perm_opcode, 0xd7770000 | 0xd7780000) {
        let second = word(bytes, 8)?;
        let cross_row = perm_opcode == 0xd7780000;
        let mnemonic = if cross_row {
            "v_permlanex16_b32"
        } else {
            "v_permlane16_b32"
        };
        let src = second & 511;
        let select_lo = (second >> 9) & 511;
        let select_hi = (second >> 18) & 511;
        if first & 0xe700 != 0
            || second & 0xf8000000 != 0
            || src < 256
            || select_lo > 105
            || select_hi > 105
        {
            return Err(unsupported(
                mnemonic,
                "expected VGPR data, normal SGPR selectors and FI/BC only",
            ));
        }
        return Ok((
            Instruction::Permlane16B32 {
                dst: first as u8,
                src: src as u8,
                select_lo: select_lo as u8,
                select_hi: select_hi as u8,
                cross_row,
                fetch_inactive: first & 0x800 != 0,
                bound_control: first & 0x1000 != 0,
            },
            8,
        ));
    }

    // Handwritten matches from pinned AMD rdna2.jsonl; generators remain unchanged.
    if first & 0xfe01fe00 == 0x7e000400 {
        let dst = ((first >> 17) & 255) as u8;
        let source = first & 511;
        if dst > 105 || source < 256 {
            return Err(unsupported(
                "v_readfirstlane_b32",
                "expected normal SGPR destination and VGPR source",
            ));
        }
        return Ok((
            Instruction::ReadFirstLaneB32 {
                dst,
                src: source as u8,
            },
            4,
        ));
    }
    if first & 0xffff0000 == 0xd7610000 {
        let second = word(bytes, 8)?;
        let src = second & 511;
        let lane = (second >> 9) & 511;
        if first & 0xff00 != 0
            || second >> 18 != 128
            || !matches!(src, 0..=105 | 128..=208 | 240..=248 | 255)
            || lane > 105
        {
            return Err(unsupported(
                "v_writelane_b32",
                "expected unmodified normal SGPR or constant data, normal SGPR index and inline-zero SRC2",
            ));
        }
        let (src, source_len) = if src == 255 {
            (ScalarSource::Immediate(word(bytes, 12)?), 8)
        } else {
            scalar_source(src as u8, bytes, "v_writelane_b32")?
        };
        return Ok((
            Instruction::WriteLaneB32 {
                dst: first as u8,
                src,
                lane: lane as u8,
            },
            source_len + 4,
        ));
    }
    if first & 0xffff0000 == 0xd7600000 {
        let second = word(bytes, 8)?;
        let dst = first as u8;
        let source = second & 511;
        let lane = (second >> 9) & 511;
        if first & 0xff00 != 0 || second >> 18 != 128 || dst > 105 || source < 256 || lane > 105 {
            return Err(unsupported(
                "v_readlane_b32",
                "expected unmodified VGPR source, normal SGPR destination/index and inline-zero SRC2",
            ));
        }
        return Ok((
            Instruction::ReadLaneB32 {
                dst,
                src: source as u8,
                lane: lane as u8,
            },
            8,
        ));
    }
    if first >> 26 == 0b111101 {
        let second = word(bytes, 8)?;
        if (first >> 18) & 255 == 37 {
            let dst = ((first >> 6) & 127) as u8;
            if first & !0x1fc0 != 0xf4940000 || second != 0 || dst > 104 || !dst.is_multiple_of(2) {
                return Err(unsupported(
                    "s_memrealtime",
                    "requires even normal SGPR pair, no flags or unused operand bits",
                ));
            }
            return Ok((
                Instruction::ScalarClock {
                    realtime: true,
                    dst,
                },
                8,
            ));
        }
        let op = ScalarMemoryOp::from_opcode(((first >> 18) & 255) as u8)
            .ok_or_else(|| unsupported("scalar memory", "unsupported load opcode"))?;
        let address = (first & 63) as u8 * 2;
        let data = ((first >> 6) & 127) as u8;
        let offset = second & 0x1fffff;
        let base_words = if op.is_buffer() { 4 } else { 2 };
        if first & 0x0003e000 != 0
            || second & 0xffe00000 != 0xfa000000
            || offset & 0x100003 != 0
            || u16::from(address) + base_words > 106
            || (op.is_buffer() && !address.is_multiple_of(4))
            || u16::from(data) + u16::from(op.words()) > 106
            || !data.is_multiple_of(op.words().min(4))
        {
            return Err(unsupported(
                op.mnemonic(),
                "requires normal aligned SGPR spans, NULL SOFFSET, zero flags and nonnegative aligned displacement",
            ));
        }
        return Ok((
            Instruction::ScalarMemory {
                op,
                address,
                data,
                offset,
            },
            8,
        ));
    }
    if first >> 26 == 0b111010 {
        let second = word(bytes, 8)?;
        let opcode = (((first >> 16) & 7) | ((second >> 18) & 8)) as u8;
        let op = TypedBufferMemoryOp::from_opcode(opcode).unwrap();
        let data = (second >> 8) as u8;
        let resource = (((second >> 16) & 31) * 4) as u8;
        if first & 0xf000 != 0x1000
            || second & 0xffc00000 != 0x80000000
            || resource > 100
            || u16::from(data) + u16::from(op.words()) > 256
        {
            return Err(unsupported(
                op.mnemonic(),
                "requires OFFEN, inline-zero SOFFSET, no flags and normal register spans",
            ));
        }
        return Ok((
            Instruction::TypedBufferMemory {
                op,
                address: second as u8,
                data,
                resource,
                offset: (first & 4095) as u16,
                format: ((first >> 19) & 127) as u8,
            },
            8,
        ));
    }
    // OFFEN selects the separate bounded buffer-frame contract. Leave the
    // exact six legacy IDXEN forms below unchanged, including zero offsets.
    if first >> 26 == 0b111000 && first & 0x3000 == 0x1000 {
        let second = word(bytes, 8)?;
        let opcode = ((first >> 18) & 255) as u8;
        let op = BufferMemoryOp::from_opcode(opcode)
            .ok_or_else(|| unsupported("buffer memory", "opcode outside bounded OFFEN forms"))?;
        let returning = first & (1 << 14) != 0;
        if first & 0x0003_8000 != 0
            || second & 0xffe0_0000 != 0x8000_0000
            || (returning && !op.is_atomic())
        {
            return Err(unsupported(
                op.mnemonic(),
                "requires OFFEN only, inline-zero SOFFSET and atomic-only GLC",
            ));
        }
        let address = second as u8;
        let data = (second >> 8) as u8;
        let resource = ((second >> 16) & 31) as u8 * 4;
        if resource > 100 || u16::from(data) + u16::from(op.data_words()) > 256 {
            return Err(unsupported(
                op.mnemonic(),
                "buffer register span exceeds normal registers",
            ));
        }
        return Ok((
            Instruction::BufferMemory {
                op,
                address,
                data,
                resource,
                offset: (first & 4095) as u16,
                returning,
            },
            8,
        ));
    }
    for (opcode, kind) in [
        (BUFFER_LOAD_UBYTE, BufferLoadKind::Ubyte),
        (BUFFER_LOAD_SBYTE, BufferLoadKind::Sbyte),
        (BUFFER_LOAD_USHORT, BufferLoadKind::Ushort),
        (BUFFER_LOAD_SSHORT, BufferLoadKind::Sshort),
    ] {
        if opcode.matches(first) {
            let len = opcode.byte_len();
            let second = word(bytes, len)?;
            let (data, index, resource) = buffer_operands(first, second, kind.mnemonic())?;
            return Ok((
                Instruction::BufferLoadNarrow {
                    kind,
                    data,
                    index,
                    resource,
                },
                len,
            ));
        }
    }
    if BUFFER_LOAD_DWORD.matches(first) {
        let len = BUFFER_LOAD_DWORD.byte_len();
        let second = word(bytes, len)?;
        let (data, index, resource) = buffer_operands(first, second, "buffer_load_dword")?;
        return Ok((
            Instruction::BufferLoadDword {
                data,
                index,
                resource,
            },
            len,
        ));
    }
    if BUFFER_STORE_DWORD.matches(first) {
        let len = BUFFER_STORE_DWORD.byte_len();
        let second = word(bytes, len)?;
        let (data, index, resource) = buffer_operands(first, second, "buffer_store_dword")?;
        return Ok((
            Instruction::BufferStoreDword {
                data,
                index,
                resource,
            },
            len,
        ));
    }
    if EXP.matches(first) {
        let len = EXP.byte_len();
        let sources = word(bytes, len)?.to_le_bytes();
        // RDNA 2 ISA section 13.9 (EXP). Match operand and reserved bits, including
        // the four enable bits, compression, DONE and valid-mask flags.
        let target = match first & 0x03ff_ffff {
            0x08cf => ExportTarget::Position0,
            0x020f => ExportTarget::Parameter0,
            operands if operands & !0x0870 == 0x100f => {
                ExportTarget::RenderTarget(((operands >> 4) & 7) as u8)
            }
            _ => {
                return Err(unsupported(
                    "exp",
                    "expected full uncompressed POS0 done, PARAM0, or MRT0..7 vm with explicit DONE",
                ));
            }
        };
        return Ok((
            Instruction::Export {
                target,
                sources,
                done: first & (1 << 11) != 0,
            },
            len,
        ));
    }
    if first >> 26 == 0b111100 {
        let opcode = (((first >> 18) & 127) | ((first & 1) << 7)) as u8;
        if opcode == 96 {
            let second = word(bytes, 8)?;
            let address = second as u8;
            let data = (second >> 8) as u8;
            let resource = (((second >> 16) & 31) * 4) as u8;
            let sampler = (((second >> 21) & 31) * 4) as u8;
            if first != 0xf1800308
                || second & 0xfc000000 != 0
                || address > 254
                || data > 254
                || !resource.is_multiple_of(8)
                || resource > 96
                || sampler > 100
            {
                return Err(unsupported(
                    "image_get_lod",
                    "requires normalized DIM2D DMASK3, normal operand spans and no extensions",
                ));
            }
            return Ok((
                Instruction::ImageGetLod {
                    address,
                    data,
                    resource,
                    sampler,
                },
                8,
            ));
        }
        if matches!(opcode, 230 | 231) {
            let second = word(bytes, 8)?;
            // RDNA2 Table48: A16=0; Table49 uses a four-SGPR resource.
            // LLVM gfx1030: DMASK15, UNRM1, R1281, DIM0, no NSA/sampler/extensions.
            let wide = opcode == 231;
            if first != if wide { 0xf19c9f01 } else { 0xf1989f01 } || second & 0xffe00000 != 0 {
                return Err(unsupported(
                    "image_bvh",
                    "requires canonical full-precision BVH fields",
                ));
            }
            let address = second as u8;
            let data = (second >> 8) as u8;
            let resource = (((second >> 16) & 31) * 4) as u8;
            if u16::from(address) + if wide { 12 } else { 11 } > 256 || data > 252 || resource > 100
            {
                return Err(unsupported(
                    "image_bvh",
                    "operand span exceeds normal registers",
                ));
            }
            return Ok((
                Instruction::ImageBvh {
                    wide,
                    address,
                    data,
                    resource,
                },
                8,
            ));
        }
        if let Some(op) = ImageSampleMemoryOp::from_opcode(opcode) {
            let second = word(bytes, 8)?;
            // DMASK=1, normalized DIM1D sample or DIM2D four-result gather.
            // Reject NSA, A16/D16, UNRM, coherency, faults and all reserved bits.
            if first & !0xfdfc_0001 != if op.is_gather() { 0x108 } else { 0x100 }
                || second & 0xfc00_0000 != 0
            {
                return Err(unsupported(
                    op.mnemonic(),
                    "expected normalized DIM1D sample or DIM2D gather, DMASK1, without extensions",
                ));
            }
            let address = second as u8;
            let data = (second >> 8) as u8;
            let resource = (((second >> 16) & 31) * 4) as u8;
            let sampler = (((second >> 21) & 31) * 4) as u8;
            if (op.is_gather() && data > 252)
                || u16::from(address) + u16::from(op.address_words()) > 256
                || !resource.is_multiple_of(8)
                || resource > 96
                || sampler > 100
            {
                return Err(unsupported(
                    op.mnemonic(),
                    "sample operand span exceeds normal registers or descriptor alignment",
                ));
            }
            return Ok((
                Instruction::ImageSampleMemory {
                    op,
                    address,
                    data,
                    resource,
                    sampler,
                },
                8,
            ));
        }
        if let Some(op) = ImageMemoryOp::from_opcode(opcode) {
            let second = word(bytes, 8)?;
            let dmask = ((first >> 8) & 15) as u8;
            let returning = first & (1 << 13) != 0;
            let valid_mask = match opcode {
                14 => matches!(dmask, 1 | 15),
                16 | 29 => dmask == 3,
                _ => dmask == 1,
            };
            if first & 0x0203_c0fe != 0
                || (first & 0x1000 != if opcode == 14 { 0 } else { 0x1000 })
                || second & 0xffe0_0000 != 0
                || !valid_mask
                || (returning && !op.is_atomic())
            {
                return Err(unsupported(
                    op.mnemonic(),
                    "expected DIM1D, canonical mask, UNRM for transfers, and optional atomic GLC",
                ));
            }
            let address = second as u8;
            let data = (second >> 8) as u8;
            let resource = (((second >> 16) & 31) * 4) as u8;
            let words = if opcode == 14 {
                dmask.count_ones() as u8
            } else {
                op.data_words()
            };
            if (op.has_mip() && address == 255)
                || u16::from(data) + u16::from(words) > 256
                || !resource.is_multiple_of(8)
                || resource > 96
            {
                return Err(unsupported(
                    op.mnemonic(),
                    "image operand span exceeds normal registers or descriptor alignment",
                ));
            }
            return Ok((
                Instruction::ImageMemory {
                    op,
                    address,
                    data,
                    resource,
                    dmask,
                    returning,
                },
                8,
            ));
        }
    }
    if IMAGE_STORE.matches(first) {
        let len = IMAGE_STORE.byte_len();
        let second = word(bytes, len)?;
        // AMD RDNA2 Tables 41/42 and 100/101: DIM1, UNRM1, contiguous
        // uint x/y. No sampler, NSA, A16/D16, coherency or fault extensions.
        if !matches!(first & 0x0203_fffe, 0x0000_1f08 | 0x0000_1108) || second & 0xffe0_0000 != 0 {
            return Err(unsupported(
                "image_store",
                "expected DIM1 UNRM1 DMASK15/1 with zero sampler and modifier bits",
            ));
        }
        let coord = second as u8;
        let data = (second >> 8) as u8;
        let resource = (((second >> 16) & 31) * 4) as u8;
        let dmask = ((first >> 8) & 15) as u8;
        if coord > 254 || (dmask == 15 && data > 252) || resource > 98 {
            return Err(unsupported(
                "image_store",
                "store source spans exceed normal registers",
            ));
        }
        return Ok((
            Instruction::ImageStore2D {
                data,
                coord,
                resource,
                dmask,
            },
            len,
        ));
    }
    if IMAGE_SAMPLE_LZ.matches(first) {
        let len = IMAGE_SAMPLE_LZ.byte_len();
        let second = word(bytes, len)?;
        let (dst, coord, resource, sampler) =
            image_sample_operands(first, second, "image_sample_lz")?;
        return Ok((
            if (first >> 3) & 7 == 5 {
                Instruction::ImageSampleLzArray {
                    dst,
                    coord,
                    resource,
                    sampler,
                }
            } else {
                Instruction::ImageSampleLz {
                    dst,
                    coord,
                    resource,
                    sampler,
                }
            },
            len,
        ));
    }
    for (opcode, phase) in [
        (V_INTERP_P1_F32, InterpolationPhase::First),
        (V_INTERP_P2_F32, InterpolationPhase::Second),
    ] {
        if opcode.matches(first) {
            return Ok((
                Instruction::Interpolate {
                    e64: false,
                    phase,
                    dst: (first >> 18) as u8,
                    coordinate: first as u8,
                    attribute: ((first >> 10) & 0x3f) as u8,
                    component: ((first >> 8) & 3) as u8,
                },
                opcode.byte_len(),
            ));
        }
    }
    if V_MOV_B32.matches(first) {
        return move_b32(first, bytes);
    }
    {
        use CompareRelation::{Equal, Greater, GreaterOrEqual, Less, LessOrEqual, NotEqual};
        for (opcode, relation, signed) in [
            (V_CMP_LT_I32, Less, true),
            (V_CMP_EQ_I32, Equal, true),
            (V_CMP_LE_I32, LessOrEqual, true),
            (V_CMP_GT_I32, Greater, true),
            (V_CMP_NE_I32, NotEqual, true),
            (V_CMP_GE_I32, GreaterOrEqual, true),
            (V_CMP_LT_U32, Less, false),
            (V_CMP_EQ_U32, Equal, false),
            (V_CMP_LE_U32, LessOrEqual, false),
            (V_CMP_GT_U32, Greater, false),
            (V_CMP_NE_U32, NotEqual, false),
            (V_CMP_GE_U32, GreaterOrEqual, false),
        ] {
            if opcode.matches(first) {
                return vector_compare(VectorCompareOp { relation, signed }, first, bytes);
            }
        }
    }
    if let Some(op) = CheckedVectorOp::from_word(first) {
        return vector_integer_vop3(op, first, bytes);
    }
    // Pinned AMD metadata: SOPK ENCODING[31:28] and OP[27:23] form
    // mask 0xff800000. Match complete opcodes so other scalar families and
    // S_WAITCNT_VSCNT retain their own decoding and operand checks.
    let cmpk_opcode = (first >> 23) & 31;
    if first >> 28 == 0xb && (3..=14).contains(&cmpk_opcode) {
        use ScalarCompareOp::*;
        let op = [
            CmpEqI32, CmpLgI32, CmpGtI32, CmpGeI32, CmpLtI32, CmpLeI32, CmpEqU32, CmpLgU32,
            CmpGtU32, CmpGeU32, CmpLtU32, CmpLeU32,
        ][(cmpk_opcode - 3) as usize];
        // SDST is a read-only source for CMPK, not a destination.
        let reg = ((first >> 16) & 127) as u8;
        if reg > 105 {
            return Err(unsupported(
                op.mnemonic(),
                "expected a normal SGPR comparison source",
            ));
        }
        let immediate = if cmpk_opcode < 9 {
            first as i16 as i32 as u32
        } else {
            first & 0xffff
        };
        return Ok((
            Instruction::ScalarCompare {
                op,
                src0: ScalarSource::Register(reg),
                src1: ScalarSource::Immediate(immediate),
            },
            4,
        ));
    }
    let sopk = first & 0xff80_0000;
    if matches!(sopk, 0xb000_0000 | 0xb780_0000 | 0xb800_0000) {
        let mnemonic = match sopk {
            0xb000_0000 => "s_movk_i32",
            0xb780_0000 => "s_addk_i32",
            _ => "s_mulk_i32",
        };
        let dst = ((first >> 16) & 0x7f) as u8;
        if dst > 105 {
            return Err(unsupported(mnemonic, "expected a normal SGPR destination"));
        }
        let src = ScalarSource::Immediate(first as i16 as i32 as u32);
        // RDNA2 section 12.2: ADDK/MULK read the old destination. Existing
        // AddI32 sets signed-overflow SCC; move and MulI32 preserve SCC.
        let instruction = if sopk == 0xb000_0000 {
            Instruction::ScalarMoveB32 { dst, src }
        } else {
            Instruction::ScalarAlu {
                op: if sopk == 0xb780_0000 {
                    ScalarAluOp::AddI32
                } else {
                    ScalarAluOp::MulI32
                },
                dst,
                src0: ScalarSource::Register(dst),
                src1: src,
            }
        };
        return Ok((instruction, 4));
    }
    // SOP1 partial-bit writes and conditional move retain their own state effects.
    let sop1 = first & 0xff80_ff00;
    if matches!(sop1, 0xbe80_1b00 | 0xbe80_1d00 | 0xbe80_0500) {
        let mnemonic = match sop1 {
            0xbe80_1b00 => "s_bitset0_b32",
            0xbe80_1d00 => "s_bitset1_b32",
            _ => "s_cmov_b32",
        };
        let dst = ((first >> 16) & 127) as u8;
        if dst > 105 {
            return Err(unsupported(mnemonic, "expected a normal SGPR destination"));
        }
        let (src, len) = scalar_source(first as u8, bytes, mnemonic)?;
        let instruction = if sop1 == 0xbe80_0500 {
            Instruction::ScalarConditionalMoveB32 { dst, src }
        } else {
            Instruction::ScalarBitSetB32 {
                dst,
                index: src,
                value: sop1 == 0xbe80_1d00,
            }
        };
        return Ok((instruction, len));
    }
    if first & 0xff80_0000 == 0xb100_0000 {
        let dst = ((first >> 16) & 127) as u8;
        if dst > 105 {
            return Err(unsupported(
                "s_cmovk_i32",
                "expected a normal SGPR destination",
            ));
        }
        return Ok((
            Instruction::ScalarConditionalMoveImmediateI32 {
                dst,
                immediate: first as i16,
            },
            4,
        ));
    }
    if matches!(first >> 16, 0xbf0c | 0xbf0d) {
        let value = first >> 16 == 0xbf0d;
        let mnemonic = if value {
            "s_bitcmp1_b32"
        } else {
            "s_bitcmp0_b32"
        };
        let src_bits = first as u8;
        let index_bits = (first >> 8) as u8;
        if src_bits == 255 && index_bits == 255 {
            return Err(unsupported(
                mnemonic,
                "only one source may select a literal",
            ));
        }
        let (src, src_len) = scalar_source(src_bits, bytes, mnemonic)?;
        let (index, index_len) = scalar_source(index_bits, bytes, mnemonic)?;
        return Ok((
            Instruction::ScalarBitCompareB32 { src, index, value },
            src_len.max(index_len),
        ));
    }
    if S_MOV_B32.matches(first) {
        let dst = ((first >> 16) & 0x7f) as u8;
        if !matches!(dst, 0..=107 | 124 | 126..=127) {
            return Err(unsupported(
                "s_mov_b32",
                "expected a normal SGPR or EXEC/VCC destination",
            ));
        }
        let (src, len) = scalar_source(first as u8, bytes, "s_mov_b32")?;
        return Ok((Instruction::ScalarMoveB32 { dst, src }, len));
    }
    if let Some(op) = ScalarUnaryOp::from_word(first) {
        // SOP1: SSRC0 in bits 0-7, SDST in bits 16-22.
        let mnemonic = op.mnemonic();
        let dst = ((first >> 16) & 0x7f) as u8;
        if dst > 105 {
            return Err(unsupported(mnemonic, "expected a normal SGPR destination"));
        }
        let (src, len) = scalar_source(first as u8, bytes, mnemonic)?;
        return Ok((Instruction::ScalarUnary { op, dst, src }, len));
    }
    if let Some(op) = ScalarCompareOp::from_word(first) {
        let mnemonic = op.mnemonic();
        let src0_bits = first as u8;
        let src1_bits = (first >> 8) as u8;
        if src0_bits == 255 && src1_bits == 255 {
            return Err(unsupported(
                mnemonic,
                "only one source may select a literal",
            ));
        }
        let (src0, len0) = scalar_source(src0_bits, bytes, mnemonic)?;
        let (src1, len1) = scalar_source(src1_bits, bytes, mnemonic)?;
        return Ok((
            Instruction::ScalarCompare { op, src0, src1 },
            len0.max(len1),
        ));
    }
    if S_BRANCH.matches(first) {
        let target = branch_target(first, offset, "s_branch")?;
        return Ok((Instruction::Branch { target }, S_BRANCH.byte_len()));
    }
    if let Some(op) = ScalarAluOp::from_word(first) {
        return scalar_alu(op, first, bytes);
    }
    if S_CBRANCH_SCC1.matches(first) {
        let target = branch_target(first, offset, "s_cbranch_scc1")?;
        return Ok((
            Instruction::BranchSccOne { target },
            S_CBRANCH_SCC1.byte_len(),
        ));
    }
    if S_CBRANCH_SCC0.matches(first) {
        let target = branch_target(first, offset, "s_cbranch_scc0")?;
        return Ok((
            Instruction::BranchSccZero { target },
            S_CBRANCH_SCC0.byte_len(),
        ));
    }
    if S_CBRANCH_EXECNZ.matches(first) {
        let target = branch_target(first, offset, "s_cbranch_execnz")?;
        return Ok((
            Instruction::BranchExecNonZero { target },
            S_CBRANCH_EXECNZ.byte_len(),
        ));
    }
    if S_CBRANCH_VCCNZ.matches(first) {
        let target = branch_target(first, offset, "s_cbranch_vccnz")?;
        return Ok((
            Instruction::BranchVccNonZero { target },
            S_CBRANCH_VCCNZ.byte_len(),
        ));
    }
    if S_CBRANCH_EXECZ.matches(first) {
        let target = branch_target(first, offset, "s_cbranch_execz")?;
        return Ok((
            Instruction::BranchExecZero { target },
            S_CBRANCH_EXECZ.byte_len(),
        ));
    }
    if S_CBRANCH_VCCZ.matches(first) {
        let target = branch_target(first, offset, "s_cbranch_vccz")?;
        return Ok((
            Instruction::BranchVccZero { target },
            S_CBRANCH_VCCZ.byte_len(),
        ));
    }
    if let Some(op) = VectorUnaryOp::from_word(first) {
        let dst = ((first >> 17) & 0xff) as u8;
        let (src, len) = vector_src0(first, bytes, op.assembly_name())?;
        return Ok((Instruction::VectorUnary { op, dst, src }, len));
    }
    if let Some(op) = VectorAluOp::from_word(first) {
        // VOP2: SRC0 in bits 0-8, VSRC1 in bits 9-16, VDST in bits 17-24.
        let dst = ((first >> 17) & 0xff) as u8;
        let src1 = ((first >> 9) & 0xff) as u8;
        let (src0, len) = vector_src0(first, bytes, op.assembly_name())?;
        return Ok((
            Instruction::VectorAlu {
                op,
                dst,
                src0,
                src1,
            },
            len,
        ));
    }
    if V_LSHLREV_B32.matches(first) {
        let dst = ((first >> 17) & 0xff) as u8;
        let src1 = ((first >> 9) & 0xff) as u8;
        let (src0, len) = vector_src0(first, bytes, "v_lshlrev_b32_e32")?;
        return Ok((Instruction::VectorLshlrevB32 { dst, src0, src1 }, len));
    }
    if V_ASHRREV_I32.matches(first) {
        let dst = ((first >> 17) & 0xff) as u8;
        let src1 = ((first >> 9) & 0xff) as u8;
        let (src0, len) = vector_src0(first, bytes, "v_ashrrev_i32_e32")?;
        return Ok((Instruction::VectorAshrrevI32 { dst, src0, src1 }, len));
    }
    if V_LSHRREV_B32.matches(first) {
        let dst = ((first >> 17) & 0xff) as u8;
        let src1 = ((first >> 9) & 0xff) as u8;
        let (src0, len) = vector_src0(first, bytes, "v_lshrrev_b32_e32")?;
        return Ok((Instruction::VectorLshrrevB32 { dst, src0, src1 }, len));
    }
    if V_AND_B32.matches(first) {
        let dst = ((first >> 17) & 0xff) as u8;
        let src1 = ((first >> 9) & 0xff) as u8;
        let (src0, len) = vector_src0(first, bytes, "v_and_b32_e32")?;
        return Ok((Instruction::VectorAndB32 { dst, src0, src1 }, len));
    }
    if V_OR_B32.matches(first) {
        let dst = ((first >> 17) & 0xff) as u8;
        let src1 = ((first >> 9) & 0xff) as u8;
        let (src0, len) = vector_src0(first, bytes, "v_or_b32_e32")?;
        return Ok((Instruction::VectorOrB32 { dst, src0, src1 }, len));
    }
    if V_XOR_B32.matches(first) {
        let dst = ((first >> 17) & 0xff) as u8;
        let src1 = ((first >> 9) & 0xff) as u8;
        let (src0, len) = vector_src0(first, bytes, "v_xor_b32_e32")?;
        return Ok((Instruction::VectorXorB32 { dst, src0, src1 }, len));
    }
    if matches!(first & 0xffff0000, 0xd5030000 | 0xd5080000) {
        let second = word(bytes, 8)?;
        let multiply = first & 0xffff0000 == 0xd5080000;
        let mnemonic = if multiply {
            "v_mul_f32_e64"
        } else {
            "v_add_f32_e64"
        };
        let a = second & 511;
        let b = (second >> 9) & 511;
        if first & 0xff00 != 0
            || second >> 27 != 0
            || (second >> 18) & 511 != 128
            || a < 256
            || b < 256
        {
            return Err(unsupported(
                mnemonic,
                "expected unmodified VGPR sources and unused SRC2 inline zero",
            ));
        }
        let (dst, src0, src1) = (first as u8, a as u8, b as u8);
        return Ok((
            if multiply {
                Instruction::VectorMulF32 { dst, src0, src1 }
            } else {
                Instruction::VectorAddF32 { dst, src0, src1 }
            },
            8,
        ));
    }
    if V_ADD_F32.matches(first) {
        let (dst, src0, src1) = vop2_registers(first, "v_add_f32_e32")?;
        return Ok((
            Instruction::VectorAddF32 { dst, src0, src1 },
            V_ADD_F32.byte_len(),
        ));
    }
    if V_MUL_F32.matches(first) {
        let (dst, src0, src1) = vop2_registers(first, "v_mul_f32_e32")?;
        return Ok((
            Instruction::VectorMulF32 { dst, src0, src1 },
            V_MUL_F32.byte_len(),
        ));
    }
    if S_WAITCNT.matches(first) {
        if first == 0xbf8cc07f {
            return Ok((Instruction::WaitLgkm, 4));
        }
        return scalar_form(
            first,
            S_WAITCNT.byte_len(),
            0xbf8c_3f70,
            Instruction::WaitLoad,
            "expected vmcnt(0) alone",
        );
    }
    if S_WAITCNT_VMCNT.matches(first) {
        return scalar_form(
            first,
            S_WAITCNT_VMCNT.byte_len(),
            0xbc7d_0000,
            Instruction::WaitVmcnt,
            "expected null, 0",
        );
    }
    if S_WAITCNT_VSCNT.matches(first) {
        return scalar_form(
            first,
            S_WAITCNT_VSCNT.byte_len(),
            0xbbfd_0000,
            Instruction::WaitStore,
            "expected null, 0",
        );
    }
    if S_ENDPGM.matches(first) {
        return scalar_form(
            first,
            S_ENDPGM.byte_len(),
            0xbf81_0000,
            Instruction::EndProgram,
            "expected zero immediate",
        );
    }

    Err(DecodeErrorKind::UnsupportedOpcode { word: first })
}

/// SOP2: SSRC0 in bits 0-7, SSRC1 in bits 8-15, SDST in bits 16-22.
/// Other SOP2 opcodes stay unsupported.
fn scalar_alu(
    op: ScalarAluOp,
    first: u32,
    bytes: &[u8],
) -> Result<(Instruction, u8), DecodeErrorKind> {
    let mnemonic = op.mnemonic();
    let dst = ((first >> 16) & 0x7f) as u8;
    if dst > 105 {
        return Err(unsupported(mnemonic, "expected a normal SGPR destination"));
    }
    let src0_bits = first as u8;
    let src1_bits = (first >> 8) as u8;
    if src0_bits == 255 && src1_bits == 255 {
        return Err(unsupported(
            mnemonic,
            "only one source may select a literal",
        ));
    }
    let (src0, len0) = scalar_source(src0_bits, bytes, mnemonic)?;
    let (src1, len1) = scalar_source(src1_bits, bytes, mnemonic)?;
    Ok((
        Instruction::ScalarAlu {
            op,
            dst,
            src0,
            src1,
        },
        len0.max(len1),
    ))
}

// AMD RDNA2 sections 5.2/6.2 (source selectors): exact single-precision
// bit patterns, also used as raw words by integer instructions. Callers match
// the full selector to 240..=248 before indexing; these consume no literal word.
fn inline_float_bits(selector: u32) -> u32 {
    const BITS: [u32; 9] = [
        0x3f00_0000, // 0.5
        0xbf00_0000, // -0.5
        0x3f80_0000, // 1.0
        0xbf80_0000, // -1.0
        0x4000_0000, // 2.0
        0xc000_0000, // -2.0
        0x4080_0000, // 4.0
        0xc080_0000, // -4.0
        0x3e22_f983, // 1/(2*pi)
    ];
    BITS[(selector - 240) as usize]
}

fn scalar_source(
    bits: u8,
    bytes: &[u8],
    mnemonic: &'static str,
) -> Result<(ScalarSource, u8), DecodeErrorKind> {
    let value = u32::from(bits);
    match bits {
        0..=107 | 126..=127 => Ok((ScalarSource::Register(bits), 4)),
        128..=192 => Ok((ScalarSource::Immediate(value - 128), 4)),
        193..=208 => Ok((ScalarSource::Immediate(192u32.wrapping_sub(value)), 4)),
        240..=248 => Ok((ScalarSource::Immediate(inline_float_bits(value)), 4)),
        255 => Ok((ScalarSource::Immediate(word(bytes, 8)?), 8)),
        _ => Err(unsupported(
            mnemonic,
            "expected a normal SGPR, VCC/EXEC half, inline integer, inline float bits or literal",
        )),
    }
}

fn branch_target(
    first: u32,
    offset: usize,
    mnemonic: &'static str,
) -> Result<usize, DecodeErrorKind> {
    let displacement = isize::from(first as u16 as i16);
    // SOPP displacement is signed and relative to the next four-byte instruction.
    // Keep the final offset checked in both directions; stream-boundary validation
    // is performed separately after all instruction lengths are known.
    offset
        .checked_add_signed(4 + displacement * 4)
        .ok_or_else(|| unsupported(mnemonic, "target byte offset overflowed"))
}

fn vop2_registers(first: u32, mnemonic: &'static str) -> Result<(u8, u8, u8), DecodeErrorKind> {
    if first & 0x100 == 0 {
        return Err(unsupported(
            mnemonic,
            "expected two unmodified VGPR sources",
        ));
    }
    Ok(((first >> 17) as u8, first as u8, (first >> 9) as u8))
}

fn image_sample_operands(
    first: u32,
    second: u32,
    mnemonic: &'static str,
) -> Result<(u8, u8, u8, u8), DecodeErrorKind> {
    // In word 0:
    // Bits 1..2: NSA (must be 0 for contiguous VADDR)
    // Bits 3..5: DIM (1 = 2D, 5 = 2D-array; RDNA2 Table 41)
    // Bit 7: DLC (0)
    // Bits 8..11: DMASK (0xf for RGBA 4-component return)
    // Bit 12: UNORM (0)
    // Bit 13: GLC (0)
    // Bit 14: DA (0)
    // Bit 15: R128 (0)
    // Bit 16: TFE (0)
    // Bit 25: SLC (0)
    // Bit 0 & Bits 18..24: OP (0x27 / 39)
    // Bits 26..31: ENCODING (0x3c)
    // Mask off OP and ENCODING (bits 0, 18..24, 26..31).
    // The expected variable bits for 2D RGBA8 sampling:
    // dim = 1 (bits 3..5 = 1 << 3 = 0x8), dmask = 0xf (bits 8..11 = 0xf << 8 = 0xf00).
    // All other modifier flags (NSA, DLC, UNORM, GLC, DA, R128, TFE, SLC) must be zero.
    const MODIFIER_MASK: u32 = 0x0203_fffe;
    const EXPECTED_2D_RGBA: u32 = 0x0000_0f08;

    const EXPECTED_ARRAY_RGBA: u32 = 0x0000_0f28;
    if !matches!(
        first & MODIFIER_MASK,
        EXPECTED_2D_RGBA | EXPECTED_ARRAY_RGBA
    ) {
        return Err(unsupported(
            mnemonic,
            "expected DIM 1 or 5 and dmask:0xf with zero modifier flags",
        ));
    }

    // In word 1:
    // Bits 0..7: VADDR (u8)
    // Bits 8..15: VDATA (u8)
    // Bits 16..20: SRSRC >> 2 (5 bits)
    // Bits 21..25: SSAMP >> 2 (5 bits)
    // Bits 26..29: reserved (must be 0)
    // Bit 30: A16 (0)
    // Bit 31: D16 (0)
    if second & 0xfc00_0000 != 0 {
        return Err(unsupported(
            mnemonic,
            "expected 32-bit float coordinates and data without A16/D16",
        ));
    }

    let coord = (second & 0xff) as u8;
    let dst = ((second >> 8) & 0xff) as u8;
    let resource = (((second >> 16) & 0x1f) * 4) as u8;
    let sampler = (((second >> 21) & 0x1f) * 4) as u8;

    if (first >> 3) & 7 == 5 && (coord > 253 || dst > 252) {
        return Err(unsupported(
            mnemonic,
            "array coordinate/data spans exceed v255",
        ));
    }

    // RDNA 2 resource descriptor (T#) requires 8 SGPRs; sampler (S#) requires 4 SGPRs.
    // SGPR range is 0..=105 for normal allocatable registers.
    if resource > 98 {
        return Err(unsupported(
            mnemonic,
            "resource descriptor must fit in normal SGPRs s[0:105]",
        ));
    }
    if sampler > 102 {
        return Err(unsupported(
            mnemonic,
            "sampler descriptor must fit in normal SGPRs s[0:105]",
        ));
    }

    Ok((dst, coord, resource, sampler))
}

fn buffer_operands(
    first: u32,
    second: u32,
    mnemonic: &'static str,
) -> Result<(u8, u8, u8), DecodeErrorKind> {
    // OFFSET, OFFEN, IDXEN, GLC, DLC, LDS and the reserved bit before OP.
    const ADDRESS_MODE_MASK: u32 = 0x0003_ffff;
    const IDXEN: u32 = 1 << 13;

    // SOFFSET is inline zero. TFE, SLC and the reserved high operand bit are zero.
    if first & ADDRESS_MODE_MASK != IDXEN || second & 0xffe0_0000 != 0x8000_0000 {
        return Err(unsupported(
            mnemonic,
            "expected idxen alone with zero offsets",
        ));
    }

    let index = second as u8;
    let data = (second >> 8) as u8;
    let resource = ((second >> 16) & 0x1f) as u8 * 4;
    // AMD RDNA 2 ISA §3.6.2. A resource descriptor requires four normal SGPRs.
    if resource > 102 {
        return Err(unsupported(
            mnemonic,
            "resource descriptor must fit in normal SGPRs",
        ));
    }
    Ok((data, index, resource))
}

/// VOPC: SRC0 in bits 0-8, VSRC1 in bits 9-16 (RDNA 2 ISA section 12.9). The
/// destination is implicitly VCC (width selected by the consumer's wave mode).
/// Wave64 comparisons reading VCC are rejected by configured consumers under
/// AMD section 6.2.4; decoding remains wave-size independent.
fn vector_compare(
    op: VectorCompareOp,
    first: u32,
    bytes: &[u8],
) -> Result<(Instruction, u8), DecodeErrorKind> {
    let src1 = ((first >> 9) & 0xff) as u8;
    let (src0, len) = vector_src0(first, bytes, op.mnemonic())?;
    Ok((Instruction::VectorCompare { op, src0, src1 }, len))
}

/// The 9-bit SRC0 of a VOPC or VOP2 word: a VGPR, `s0-s105`, a VCC/EXEC half, an
/// inline integer -16..64, inline float bits (240..248), or a literal word;
/// everything else is unsupported.
fn vector_src0(
    first: u32,
    bytes: &[u8],
    mnemonic: &'static str,
) -> Result<(VectorSource, u8), DecodeErrorKind> {
    let source = first & 0x1ff;
    let base_len = 4;
    Ok(match source {
        0..=107 | 126..=127 => (VectorSource::Scalar(source as u8), base_len),
        128..=192 => (VectorSource::Immediate(source - 128), base_len),
        193..=208 => (
            VectorSource::Immediate(192u32.wrapping_sub(source)),
            base_len,
        ),
        240..=248 => (VectorSource::Immediate(inline_float_bits(source)), base_len),
        255 => {
            let len = base_len + 4;
            (VectorSource::Immediate(word(bytes, len)?), len)
        }
        256..=511 => (VectorSource::Register(source as u8), base_len),
        _ => {
            return Err(unsupported(
                mnemonic,
                "expected a VGPR, normal SGPR, VCC/EXEC half, inline integer, inline float bits or literal",
            ));
        }
    })
}

fn move_b32(first: u32, bytes: &[u8]) -> Result<(Instruction, u8), DecodeErrorKind> {
    let dst = (first >> 17) as u8;
    let source = first & 0x1ff;
    let base_len = V_MOV_B32.byte_len();
    let (src, len) = match source {
        0..=107 | 126..=127 => (VectorSource::Scalar(source as u8), base_len),
        128..=192 => (VectorSource::Immediate(source - 128), base_len),
        193..=208 => (
            VectorSource::Immediate(192u32.wrapping_sub(source)),
            base_len,
        ),
        240..=248 => (VectorSource::Immediate(inline_float_bits(source)), base_len),
        255 => {
            let len = base_len + 4;
            (VectorSource::Immediate(word(bytes, len)?), len)
        }
        256..=511 => (VectorSource::Register(source as u8), base_len),
        _ => {
            return Err(unsupported(
                "v_mov_b32_e32",
                "expected a VGPR, normal SGPR, VCC/EXEC half, inline integer, inline float bits or literal",
            ));
        }
    };
    Ok((Instruction::MoveB32 { dst, src }, len))
}

// Explicit identities keep arity independent of arithmetic category.
enum CheckedVectorOp {
    Move,
    MadSad(VectorMadSadOp),
    BinaryAlias(VectorBinaryOp),
    UnaryAlias(VectorUnaryOp),
    Product(VectorProductOp),
    BitBinary(VectorBitBinaryOp),
    Ternary(VectorTernaryOp),
}
impl CheckedVectorOp {
    fn from_word(first: u32) -> Option<Self> {
        Some(match first & 0xffff0000 {
            0xd5810000 => Self::Move,
            0xd5420000 => Self::MadSad(VectorMadSadOp::MadI32I24),
            0xd5430000 => Self::MadSad(VectorMadSadOp::MadU32U24),
            0xd55a0000 => Self::MadSad(VectorMadSadOp::SadU8),
            0xd55b0000 => Self::MadSad(VectorMadSadOp::SadHiU8),
            0xd55c0000 => Self::MadSad(VectorMadSadOp::SadU16),
            0xd55d0000 => Self::MadSad(VectorMadSadOp::SadU32),

            0xd5090000 => Self::BinaryAlias(VectorBinaryOp::Alu(VectorAluOp::MulI32I24)),
            0xd50a0000 => Self::BinaryAlias(VectorBinaryOp::Alu(VectorAluOp::MulHiI32I24)),
            0xd50b0000 => Self::BinaryAlias(VectorBinaryOp::Alu(VectorAluOp::MulU32U24)),
            0xd50c0000 => Self::BinaryAlias(VectorBinaryOp::Alu(VectorAluOp::MulHiU32U24)),
            0xd5110000 => Self::BinaryAlias(VectorBinaryOp::Alu(VectorAluOp::MinI32)),
            0xd5120000 => Self::BinaryAlias(VectorBinaryOp::Alu(VectorAluOp::MaxI32)),
            0xd5130000 => Self::BinaryAlias(VectorBinaryOp::Alu(VectorAluOp::MinU32)),
            0xd5140000 => Self::BinaryAlias(VectorBinaryOp::Alu(VectorAluOp::MaxU32)),
            0xd51e0000 => Self::BinaryAlias(VectorBinaryOp::Alu(VectorAluOp::XnorB32)),
            0xd5250000 => Self::BinaryAlias(VectorBinaryOp::Alu(VectorAluOp::AddNcU32)),
            0xd5260000 => Self::BinaryAlias(VectorBinaryOp::Alu(VectorAluOp::SubNcU32)),
            0xd5270000 => Self::BinaryAlias(VectorBinaryOp::Alu(VectorAluOp::SubrevNcU32)),
            0xd77f0000 => Self::BinaryAlias(VectorBinaryOp::AddNcI32),
            0xd7760000 => Self::BinaryAlias(VectorBinaryOp::SubNcI32),
            0xd51b0000 => Self::BinaryAlias(VectorBinaryOp::AndB32),
            0xd51c0000 => Self::BinaryAlias(VectorBinaryOp::OrB32),
            0xd51d0000 => Self::BinaryAlias(VectorBinaryOp::XorB32),
            0xd51a0000 => Self::BinaryAlias(VectorBinaryOp::LshlrevB32),
            0xd5160000 => Self::BinaryAlias(VectorBinaryOp::LshrrevB32),
            0xd5180000 => Self::BinaryAlias(VectorBinaryOp::AshrrevI32),
            0xd5b70000 => Self::UnaryAlias(VectorUnaryOp::NotB32),
            0xd5b80000 => Self::UnaryAlias(VectorUnaryOp::BfrevB32),
            0xd5b90000 => Self::UnaryAlias(VectorUnaryOp::FfbhU32),
            0xd5ba0000 => Self::UnaryAlias(VectorUnaryOp::FfblB32),
            0xd5bb0000 => Self::UnaryAlias(VectorUnaryOp::FfbhI32),

            0xd5690000 => Self::Product(VectorProductOp::MulLoU32),
            0xd56a0000 => Self::Product(VectorProductOp::MulHiU32),
            0xd56c0000 => Self::Product(VectorProductOp::MulHiI32),
            0xd7630000 => Self::BitBinary(VectorBitBinaryOp::BfmB32),
            0xd7640000 => Self::BitBinary(VectorBitBinaryOp::BcntU32B32),
            0xd7650000 => Self::BitBinary(VectorBitBinaryOp::MbcntLoU32B32),
            0xd7660000 => Self::BitBinary(VectorBitBinaryOp::MbcntHiU32B32),
            0xd54a0000 => Self::Ternary(VectorTernaryOp::BfiB32),
            0xd76d0000 => Self::Ternary(VectorTernaryOp::Add3U32),
            0xd7710000 => Self::Ternary(VectorTernaryOp::AndOrB32),
            0xd5480000 => Self::Ternary(VectorTernaryOp::BfeU32),
            0xd54e0000 => Self::Ternary(VectorTernaryOp::AlignbitB32),
            0xd54f0000 => Self::Ternary(VectorTernaryOp::AlignbyteB32),
            0xd7720000 => Self::Ternary(VectorTernaryOp::Or3B32),
            0xd5780000 => Self::Ternary(VectorTernaryOp::Xor3B32),
            0xd5490000 => Self::Ternary(VectorTernaryOp::BfeI32),
            0xd7460000 => Self::Ternary(VectorTernaryOp::LshlAddU32),
            0xd7470000 => Self::Ternary(VectorTernaryOp::AddLshlU32),
            0xd76f0000 => Self::Ternary(VectorTernaryOp::LshlOrB32),
            0xd5520000 => Self::Ternary(VectorTernaryOp::Min3I32),
            0xd5530000 => Self::Ternary(VectorTernaryOp::Min3U32),
            0xd5550000 => Self::Ternary(VectorTernaryOp::Max3I32),
            0xd5560000 => Self::Ternary(VectorTernaryOp::Max3U32),
            0xd5580000 => Self::Ternary(VectorTernaryOp::Med3I32),
            0xd5590000 => Self::Ternary(VectorTernaryOp::Med3U32),
            0xd7440000 => Self::Ternary(VectorTernaryOp::PermB32),
            0xd7450000 => Self::Ternary(VectorTernaryOp::XadU32),
            0xd54d0000 => Self::Ternary(VectorTernaryOp::LerpU8),
            0xd5710000 => Self::Ternary(VectorTernaryOp::MsadU8),
            0xd7730000 => Self::Ternary(VectorTernaryOp::MadU32U16),
            0xd7750000 => Self::Ternary(VectorTernaryOp::MadI32I16),

            _ => return None,
        })
    }
    fn clamp_op(&self) -> Option<VectorClampOp> {
        Some(match self {
            Self::BinaryAlias(VectorBinaryOp::Alu(VectorAluOp::MulI32I24)) => VectorClampOp::MulI24,
            Self::BinaryAlias(VectorBinaryOp::Alu(VectorAluOp::MulU32U24)) => VectorClampOp::MulU24,
            Self::BinaryAlias(VectorBinaryOp::Alu(VectorAluOp::AddNcU32)) => VectorClampOp::AddU32,
            Self::BinaryAlias(VectorBinaryOp::Alu(VectorAluOp::SubNcU32)) => VectorClampOp::SubU32,
            Self::BinaryAlias(VectorBinaryOp::Alu(VectorAluOp::SubrevNcU32)) => {
                VectorClampOp::SubrevU32
            }
            Self::BinaryAlias(VectorBinaryOp::AddNcI32) => VectorClampOp::AddI32,
            Self::BinaryAlias(VectorBinaryOp::SubNcI32) => VectorClampOp::SubI32,
            _ => return None,
        })
    }
    fn arity(&self) -> usize {
        match self {
            Self::Product(_) | Self::BitBinary(_) | Self::BinaryAlias(_) => 2,
            Self::Move | Self::UnaryAlias(_) => 1,
            Self::Ternary(_) | Self::MadSad(_) => 3,
        }
    }
    fn mnemonic(&self) -> &'static str {
        match self {
            Self::Move => "v_mov_b32_e64",
            Self::BinaryAlias(op) => op.assembly_name(),
            Self::UnaryAlias(op) => match op {
                VectorUnaryOp::NotB32 => "v_not_b32_e64",
                VectorUnaryOp::BfrevB32 => "v_bfrev_b32_e64",
                VectorUnaryOp::FfbhU32 => "v_ffbh_u32_e64",
                VectorUnaryOp::FfblB32 => "v_ffbl_b32_e64",
                VectorUnaryOp::FfbhI32 => "v_ffbh_i32_e64",
            },
            Self::Product(op) => op.mnemonic(),
            Self::BitBinary(op) => op.mnemonic(),
            Self::Ternary(op) => op.mnemonic(),
            Self::MadSad(op) => op.mnemonic(),
        }
    }
}

// Decode aliases through the same bounded source and modifier checks.
fn vector_integer_vop3(
    op: CheckedVectorOp,
    first: u32,
    bytes: &[u8],
) -> Result<(Instruction, u8), DecodeErrorKind> {
    let mnemonic = op.mnemonic();
    let second = word(bytes, 8)?;
    let clamped = if first & 0x8000 != 0 {
        op.clamp_op()
    } else {
        None
    };
    let forbidden_first = if clamped.is_some() || matches!(&op, CheckedVectorOp::MadSad(_)) {
        0x7f00
    } else {
        0xff00
    };
    if first & forbidden_first != 0 || second & 0xf8000000 != 0 {
        return Err(unsupported(
            mnemonic,
            "expected no input or output modifiers",
        ));
    }
    let raw = [second & 511, (second >> 9) & 511, (second >> 18) & 511];
    if raw[op.arity()..].iter().any(|&selector| selector != 128) {
        return Err(unsupported(
            mnemonic,
            if op.arity() == 1 {
                "expected canonical unused SRC1 and SRC2 inline zero"
            } else {
                "expected canonical unused SRC2 inline zero"
            },
        ));
    }
    let active = &raw[..op.arity()];
    // Preserve selector identity: a forced literal equal to an inline constant
    // still consumes one scalar-bus slot. All literal positions share one key.
    let mut scalar_keys = [u32::MAX; 2];
    for &selector in active {
        if matches!(selector, 0..=107 | 126..=127 | 255) && !scalar_keys.contains(&selector) {
            if let Some(slot) = scalar_keys.iter_mut().find(|key| **key == u32::MAX) {
                *slot = selector;
            } else {
                return Err(unsupported(
                    mnemonic,
                    "expected at most two distinct scalar-bus inputs",
                ));
            }
        }
    }
    let len = if active.contains(&255) { 12 } else { 8 };
    let literal = if len == 12 {
        Some(word(bytes, len)?)
    } else {
        None
    };
    let mad16 = matches!(
        op,
        CheckedVectorOp::Ternary(VectorTernaryOp::MadU32U16 | VectorTernaryOp::MadI32I16)
    );
    // Nonliteral selectors use the existing bounded vector-source domain.
    // Every active literal position receives the same single trailing word.
    let mut sources = [VectorSource::Immediate(0); 3];
    for (position, (slot, &selector)) in sources.iter_mut().zip(active).enumerate() {
        *slot = if mad16 && position < 2 && (240..=248).contains(&selector) {
            // AMD RDNA2 Table 20: inline payload width follows the operand.
            // These are half-format bits consumed as integers, not FP arithmetic.
            const HALF_INLINE: [u32; 9] = [
                0x3800, 0xb800, 0x3c00, 0xbc00, 0x4000, 0xc000, 0x4400, 0xc400, 0x3118,
            ];
            VectorSource::Immediate(HALF_INLINE[(selector - 240) as usize])
        } else if let Some(value) = literal.filter(|_| selector == 255) {
            VectorSource::Immediate(value)
        } else {
            vector_src0(selector, bytes, mnemonic)?.0
        };
    }
    let dst = first as u8;
    let [src0, src1, src2] = sources;
    if let Some(op) = clamped {
        return Ok((
            Instruction::VectorClampedE64 {
                op,
                dst,
                src0,
                src1,
            },
            len,
        ));
    }
    let instruction = match op {
        CheckedVectorOp::Move => Instruction::MoveB32 { dst, src: src0 },
        CheckedVectorOp::MadSad(op) => Instruction::VectorMadSad {
            op,
            clamp: first & 0x8000 != 0,
            dst,
            src0,
            src1,
            src2,
        },
        CheckedVectorOp::BinaryAlias(VectorBinaryOp::Alu(VectorAluOp::AddNcU32))
            if matches!(
                (src0, src1),
                (VectorSource::Register(_), VectorSource::Register(_))
            ) =>
        {
            add_u32(first, second)?
        }
        CheckedVectorOp::BinaryAlias(op) => Instruction::VectorBinaryE64 {
            op,
            dst,
            src0,
            src1,
        },
        CheckedVectorOp::UnaryAlias(op) => Instruction::VectorUnaryE64 { op, dst, src: src0 },
        CheckedVectorOp::Product(op) => Instruction::VectorProduct {
            op,
            dst,
            src0,
            src1,
        },
        CheckedVectorOp::BitBinary(op) => Instruction::VectorBitBinary {
            op,
            dst,
            src0,
            src1,
        },
        CheckedVectorOp::Ternary(op) => Instruction::VectorTernary {
            op,
            dst,
            src0,
            src1,
            src2,
        },
    };
    Ok((instruction, len))
}

fn add_u32(first: u32, second: u32) -> Result<Instruction, DecodeErrorKind> {
    let src0 = second & 0x1ff;
    let src1 = (second >> 9) & 0x1ff;
    // All output and input modifiers are clear. The unused third source uses
    // the gfx1030 assembler's inline-zero operand encoding.
    if first & 0xff00 != 0 || second >> 18 != 128 || src0 < 256 || src1 < 256 {
        return Err(unsupported(
            "v_add_nc_u32_e64",
            "expected two VGPR sources and no modifiers",
        ));
    }
    Ok(Instruction::AddNoCarryU32 {
        dst: first as u8,
        src0: src0 as u8,
        src1: src1 as u8,
    })
}

fn scalar_form(
    word: u32,
    byte_len: u8,
    expected: u32,
    instruction: Instruction,
    detail: &'static str,
) -> Result<(Instruction, u8), DecodeErrorKind> {
    if word == expected {
        Ok((instruction, byte_len))
    } else {
        Err(unsupported(instruction.mnemonic(), detail))
    }
}
