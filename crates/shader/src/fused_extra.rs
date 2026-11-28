// SPDX-License-Identifier: GPL-3.0-or-later
// Original implementation from public RDNA2 ISA, sections 12.10–12.12.
// Integration: append EXTRA_MSL after FUSED_MSL; call extra_math only for the
// listed opcodes. c for 258 is the snapshotted destination. 1034 returns its result shifted left 16 for the parent HIGH16 BFI;
// 1033 returns LOW16. 863/1033 also require parent merge.
// Encoding gate (parent): MIX first/tail flags 0/0; packed dot/FMA
// first/tail flags 0x4000/0x18000000. Reject other modifier selections.
// Contract: default VGPR sources/modifiers, RNE, FP32 input/output FTZ, gradual
// half underflow. No exceptions. Arithmetic NaNs canonical; FIXUP preserves
// numerator-first NaN payload/sign, quieting it as the public pseudocode says.
// DOT uses the requested single final rounding; the public DOT formula alone
// does not specify intermediate rounding or NaN payload/zero reduction order.
// Here an exact zero is negative only if every term has negative sign.
// FIXUP32: underflow is signed zero in this FTZ/RNE contract. The guide's
// exponent(S1)==255 overflow branch is unreachable after NaN/Inf handling;
// retain it literally, do not invent a quotient-exponent overflow condition.
// Raw exponent fields suffice after input FTZ. FIXUP16 has no exponent branches.
// No repo edits needed. Requires xenora_fused_flush, xenora_fused_half,
// xenora_fused_f32_exact, xenora_f32_acc_bit from existing FUSED_MSL.
pub(crate) const EXTRA_MSL: &str = r#"
inline uint extra_half32(uint h) {
    h &= 65535u; uint s=(h&32768u)<<16u,e=(h>>10u)&31u,m=h&1023u;
    if(e==31u)return s|0x7f800000u|(m<<13u);
    if(e!=0u)return s|((e+112u)<<23u)|(m<<13u);
    if(m==0u)return s;
    uint t=31u-uint(clz(m));
    return s|((t+103u)<<23u)|((m<<(23u-t))&0x7fffffu);
}
inline void extra_add(thread ulong *v,ulong m,uint shift) {
    uint k=shift/64u,r=shift%64u;
    ulong lo=m<<r,hi=r==0u?0ul:m>>(64u-r);
    ulong old=v[k]; v[k]+=lo; ulong carry=ulong(v[k]<old);
    ++k; old=v[k];v[k]+=hi;bool ov=v[k]<old;
    old=v[k];v[k]+=carry;carry=ulong(ov||v[k]<old);
    for(++k;k<9u;++k){old=v[k];v[k]+=carry;carry=ulong(v[k]<old);}
}
// Return a special product classification; otherwise accumulate exact product
// in positive or negative bins, measured in units of 2^-298.
inline uint extra_product(thread ulong *p,thread ulong *n,uint a,uint b) {
    uint aa=a&0x7fffffffu,bb=b&0x7fffffffu,s=(a^b)&0x80000000u;
    if(aa>0x7f800000u||bb>0x7f800000u ||
       (aa==0x7f800000u&&bb==0u)||(bb==0x7f800000u&&aa==0u))return 0x7fc00000u;
    if(aa==0x7f800000u||bb==0x7f800000u)return s|0x7f800000u;
    uint ae=aa>>23u,be=bb>>23u;
    ulong am=(aa&0x7fffffu)|(ae!=0u?0x800000u:0u);
    ulong bm=(bb&0x7fffffu)|(be!=0u?0x800000u:0u);
    if(s!=0u)extra_add(n,am*bm,max(ae,1u)+max(be,1u)-2u);
    else extra_add(p,am*bm,max(ae,1u)+max(be,1u)-2u);
    return s;
}
inline uint extra_finish(thread ulong *p,thread ulong *n,uint zeroSign,bool halfOut) {
    bool less=false;
    for(int i=8;i>=0;--i)if(p[i]!=n[i]){less=p[i]<n[i];break;}
    ulong v[9];ulong borrow=0ul;
    for(uint i=0u;i<9u;++i){
        ulong a=less?n[i]:p[i],b=less?p[i]:n[i],d=a-b;
        v[i]=d-borrow;borrow=ulong(a<b||d<borrow);
    }
    uint sign=less?0x80000000u:0u;
    int top=-1;for(int i=8;i>=0;--i)if(v[i]!=0ul){top=i*64+63-int(clz(v[i]));break;}
    if(top<0)return halfOut?zeroSign>>16u:zeroSign;
    uint precision=halfOut?11u:24u;
    // Half subnormal spacing 2^-24 => bit 274. Normal exponent field = shift-273.
    uint shift=max(halfOut?274u:149u,uint(top)>precision-1u?uint(top)-precision+1u:0u);
    uint sig=0u;for(uint i=0u;i<precision;++i)if(xenora_f32_acc_bit(v,shift+i))sig|=1u<<i;
    bool sticky=false;for(uint i=0u;i+1u<shift;++i)sticky=sticky||xenora_f32_acc_bit(v,i);
    if(xenora_f32_acc_bit(v,shift-1u)&&(sticky||(sig&1u)!=0u))++sig;
    if(sig==(1u<<precision)){sig>>=1u;++shift;}
    if(halfOut){
        sign>>=16u;
        if(shift>=304u)return sign|0x7c00u;
        if(shift==274u&&sig<1024u)return sign|sig;
        return sign|((shift-273u)<<10u)|(sig&1023u);
    }
    if(shift>=403u)return sign|0x7f800000u;
    if(shift==149u&&sig<0x800000u)return sign;
    return sign|((shift-148u)<<23u)|(sig&0x7fffffu);
}
inline uint extra_exact(uint a,uint b,uint c,uint d,uint e,bool dot,bool halfOut) {
    ulong p[9]={0ul},n[9]={0ul};
    uint x=extra_product(p,n,a,b),y=extra_product(p,n,c,0x3f800000u);
    uint z=dot?extra_product(p,n,d,e):0u;
    uint inf=0u;bool hasInf=false;
    uint terms[3]={x,y,z};
    for(uint i=0u;i<(dot?3u:2u);++i){
        uint mag=terms[i]&0x7fffffffu;
        if(mag>0x7f800000u)return halfOut?0x7e00u:0x7fc00000u;
        if(mag==0x7f800000u){
            if(hasInf&&inf!=terms[i])return halfOut?0x7e00u:0x7fc00000u;
            inf=terms[i];hasInf=true;
        }
    }
    if(hasInf)return halfOut?((inf>>16u)&0x8000u)|0x7c00u:inf;
    uint zeroSign=(a^b)&c&0x80000000u;
    if(dot)zeroSign&=d^e;
    return extra_finish(p,n,zeroSign,halfOut);
}
inline uint extra_fixup(uint a,uint b,uint c,bool h) {
    uint signMask=h?0x8000u:0x80000000u,inf=h?0x7c00u:0x7f800000u;
    uint quiet=h?0x200u:0x400000u,mask=signMask-1u;
    if(h){a&=65535u;b&=65535u;c&=65535u;}
    else {a=xenora_fused_flush(a);b=xenora_fused_flush(b);c=xenora_fused_flush(c);}
    uint bb=b&mask,cc=c&mask,s=(b^c)&signMask;
    if(cc>inf)return c|quiet;
    if(bb>inf)return b|quiet;
    if((bb==0u&&cc==0u)||(bb==inf&&cc==inf))return signMask|inf|quiet;
    if(bb==0u||cc==inf)return s|inf;
    if(bb==inf||cc==0u)return s;
    if(!h){
        if(int(cc>>23u)-int(bb>>23u)<-150)return s;
        if((bb>>23u)==255u)return s|inf;
    }
    return s|(a&mask);
}
inline uint extra_math(uint op,uint a,uint b,uint c) {
    if(op==351u||op==863u)return extra_fixup(a,b,c,op==863u);
    if(op==1014u)return xenora_fused_half(a,b,c)|(xenora_fused_half(a>>16u,b>>16u,c>>16u)<<16u);
    if(op==1032u)return xenora_fused_f32_exact(a,b,c,false);
    if(op==1033u||op==1034u){uint r=extra_exact(xenora_fused_flush(a),xenora_fused_flush(b),xenora_fused_flush(c),0u,0u,false,true);return op==1034u?r<<16u:r;}
    if(op==258u||op==1019u)return extra_exact(extra_half32(a),extra_half32(b),xenora_fused_flush(c),extra_half32(a>>16u),extra_half32(b>>16u),true,false);
    return 0x7fc00000u; // Parent MUST reject unsupported opcodes.
}
"#;
