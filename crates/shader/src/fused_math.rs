// SPDX-License-Identifier: GPL-3.0-or-later
// Original standalone candidate; public RDNA2 ISA §§6.4, 12.7, 12.10, 12.11.
// Fixed subset: RNE; FP32 input/output FTZ (signed zero); FP16 gradual underflow.
// Arithmetic NaNs canonicalized except lighting multiply, which quiets source 0
// while retaining its payload. Selection uses the existing IEEE-mode helper.
// Legacy zero product is +0 (explicit policy where guide says 0.0*x=0.0).
// Parent: snapshot destination, normalize literals to a*b+c, reject unsupported
// MODE/modifiers, merge scalar F16 low half, and reject unknown opcodes.
// Requires xenora_float_select and xenora_fused_flush. Compile with precise math,
// no fast-math / finite-only assumptions. See the local arithmetic checkpoint.
pub(crate) const FUSED_MSL: &str = r#"
inline uint xenora_fused_flush(uint x) {return (x & 0x7fffffffu)<0x00800000u ? x & 0x80000000u : x;}
// Two limbs hold finite half products exactly in units of 2^-48 (at most 81 bits).
inline ulong2 xenora_fused_shift(ulong v, uint s) {
    if (s == 0u) return ulong2(v, 0ul);
    return ulong2(v << s, v >> (64u-s)); // callers: s <= 58
}
inline bool xenora_fused_bit(ulong2 v, uint n) {
    return n < 64u ? ((v.x >> n)&1ul)!=0ul : ((v.y >> (n-64u))&1ul)!=0ul;
}
inline uint xenora_fused_half(uint a, uint b, uint c) {
    a &= 65535u; b &= 65535u; c &= 65535u;
    uint aa=a&32767u, bb=b&32767u, cc=c&32767u;
    uint ps=(a^b)&32768u, cs=c&32768u;
    if (aa>31744u || bb>31744u || cc>31744u) return 0x7e00u;
    if ((aa==31744u && bb==0u)||(bb==31744u && aa==0u)) return 0x7e00u;
    if (aa==31744u || bb==31744u) {
        if (cc==31744u && ps!=cs) return 0x7e00u;
        return ps|31744u;
    }
    if (cc==31744u) return c;
    uint ae=aa>>10, be=bb>>10, ce=cc>>10;
    ulong am=(aa&1023u)|(ae!=0u?1024u:0u);
    ulong bm=(bb&1023u)|(be!=0u?1024u:0u);
    ulong cm=(cc&1023u)|(ce!=0u?1024u:0u);
    ulong2 p=xenora_fused_shift(am*bm,max(ae,1u)+max(be,1u)-2u);
    ulong2 q=xenora_fused_shift(cm,max(ce,1u)+23u);
    ulong2 v; uint sign=ps;
    if (ps==cs) {
        v.x=p.x+q.x; v.y=p.y+q.y+ulong(v.x<p.x);
    } else {
        if (p.y<q.y || (p.y==q.y && p.x<q.x)) {ulong2 t=p;p=q;q=t;sign=cs;}
        v.x=p.x-q.x;v.y=p.y-q.y-ulong(p.x<q.x);
    }
    if ((v.x|v.y)==0ul) return ps==cs ? ps : 0u;
    uint top=v.y!=0ul ? 127u-uint(clz(v.y)) : 63u-uint(clz(v.x));
    uint shift=max(24u,top>10u?top-10u:0u);
    uint sig=0u;
    for(uint i=0u;i<11u;++i) if(xenora_fused_bit(v,shift+i)) sig|=1u<<i;
    bool sticky=false;
    for(uint i=0u;i+1u<shift;++i) sticky=sticky||xenora_fused_bit(v,i);
    if(xenora_fused_bit(v,shift-1u) && (sticky || (sig&1u)!=0u)) ++sig;
    if(sig==2048u) {sig=1024u;++shift;}
    if(shift>=54u) return sign|31744u;
    if(shift==24u && sig<1024u) return sign|sig;
    return sign|((shift-23u)<<10)|(sig&1023u);
}
// Exact finite FP32 multiply-add in units of 2^-298. Nine limbs cover the
// largest 48-bit significand product and retain every cancellation/rounding bit.
inline bool xenora_f32_acc_bit(thread const ulong *v,uint bit) {
    return ((v[bit/64u]>>(bit%64u))&1ul)!=0ul;
}
inline uint xenora_fused_f32_exact(uint a,uint b,uint c,bool legacy) {
    a=xenora_fused_flush(a); b=xenora_fused_flush(b); c=xenora_fused_flush(c);
    if(legacy && ((a&0x7fffffffu)==0u || (b&0x7fffffffu)==0u)) {a=0u;b=0u;}
    uint aa=a&0x7fffffffu,bb=b&0x7fffffffu,cc=c&0x7fffffffu;
    uint ps=(a^b)&0x80000000u,cs=c&0x80000000u;
    if(aa>0x7f800000u||bb>0x7f800000u||cc>0x7f800000u) return 0x7fc00000u;
    if((aa==0x7f800000u&&bb==0u)||(bb==0x7f800000u&&aa==0u))return 0x7fc00000u;
    if(aa==0x7f800000u||bb==0x7f800000u){
        if(cc==0x7f800000u&&ps!=cs)return 0x7fc00000u;
        return ps|0x7f800000u;
    }
    if(cc==0x7f800000u)return c;
    uint ae=aa>>23u,be=bb>>23u,ce=cc>>23u;
    ulong am=(aa&0x7fffffu)|(ae==0u?0u:0x800000u);
    ulong bm=(bb&0x7fffffu)|(be==0u?0u:0x800000u);
    ulong cm=(cc&0x7fffffu)|(ce==0u?0u:0x800000u);
    ulong p[9]={0ul},q[9]={0ul},v[9]={0ul};
    uint sp=max(ae,1u)+max(be,1u)-2u,sq=max(ce,1u)+148u;
    ulong product=am*bm;
    p[sp/64u]=product<<(sp%64u);
    if(sp%64u!=0u)p[sp/64u+1u]=product>>(64u-sp%64u);
    q[sq/64u]=cm<<(sq%64u);
    if(sq%64u!=0u)q[sq/64u+1u]=cm>>(64u-sq%64u);
    uint sign=ps;
    if(ps==cs){
        ulong carry=0ul;
        for(uint i=0u;i<9u;++i){ulong sum=p[i]+q[i];bool overflow=sum<p[i];v[i]=sum+carry;carry=ulong(overflow||v[i]<sum);}
    }else{
        bool less=false;
        for(int i=8;i>=0;--i){if(p[i]!=q[i]){less=p[i]<q[i];break;}}
        if(less){for(uint i=0u;i<9u;++i){ulong t=p[i];p[i]=q[i];q[i]=t;}sign=cs;}
        ulong borrow=0ul;
        for(uint i=0u;i<9u;++i){ulong diff=p[i]-q[i];bool under=p[i]<q[i];v[i]=diff-borrow;borrow=ulong(under||diff<borrow);}
    }
    int top=-1;
    for(int i=8;i>=0;--i){if(v[i]!=0ul){top=i*64+63-int(clz(v[i]));break;}}
    if(top<0)return ps==cs?ps:0u;
    uint shift=max(149u,uint(top)>23u?uint(top)-23u:0u);
    uint sig=0u;for(uint i=0u;i<24u;++i)if(xenora_f32_acc_bit(v,shift+i))sig|=1u<<i;
    bool sticky=false;
    for(uint i=0u;i<(shift-1u)/64u;++i)sticky=sticky||v[i]!=0ul;
    uint rem=(shift-1u)%64u;
    if(rem!=0u)sticky=sticky||(v[(shift-1u)/64u]&((1ul<<rem)-1ul))!=0ul;
    if(xenora_f32_acc_bit(v,shift-1u)&&(sticky||(sig&1u)!=0u))++sig;
    if(sig==0x1000000u){sig>>=1u;++shift;}
    if(shift>=403u)return sign|0x7f800000u;
    if(shift==149u&&sig<0x800000u)return sign; // flush AFTER rounding
    return sign|((shift-148u)<<23u)|(sig&0x7fffffu);
}
// Final arithmetic contracts: docs/research/remaining-arithmetic.md.
// Original integer conversion: the guard leaves exponents 126..134, so the
// rounding shift is 16..24. No native float-to-int exceptional conversion.
inline uint xenora_pack_byte(uint a, uint selector, uint seed) {
    uint magnitude=a&0x7fffffffu;
    uint byte=0u;
    if((a&0x80000000u)==0u && magnitude<=0x7f800000u) {
        if(magnitude>=0x437f0000u) byte=255u;
        else if(magnitude>0x3f000000u) {
            uint shift=150u-(a>>23u);
            uint significand=(a&0x7fffffu)|0x800000u;
            byte=significand>>shift;
            uint remainder=significand&((1u<<shift)-1u);
            uint midpoint=1u<<(shift-1u);
            if(remainder>midpoint || (remainder==midpoint && (byte&1u)!=0u)) ++byte;
        }
    }
    uint shift=8u*(selector&3u);
    return (seed&~(255u<<shift))|(byte<<shift);
}
inline uint xenora_lighting_multiply(uint a, uint b, uint c) {
    a=xenora_fused_flush(a); b=xenora_fused_flush(b); c=xenora_fused_flush(c);
    uint aa=a&0x7fffffffu, bb=b&0x7fffffffu, cc=c&0x7fffffffu;
    // The sentinel has priority over the legacy zero-product rule.
    if(b==0xff7fffffu || b==0xff800000u || bb>0x7f800000u
       || (c&0x80000000u)!=0u || cc==0u || cc>0x7f800000u) return 0xff7fffffu;
    if(aa==0u || bb==0u) return 0u;
    if(aa>0x7f800000u) return a|0x00400000u;
    uint sign=(a^b)&0x80000000u;
    if(aa==0x7f800000u || bb==0x7f800000u) return sign|0x7f800000u;
    // Normal inputs give a 47- or 48-bit exact integer product. Round its
    // significand to 24 bits BEFORE testing the unbounded exponent for FTZ.
    // Rounding directly to the binary32 subnormal lattice gives a different
    // answer immediately below the minimum normal boundary.
    ulong product=ulong((aa&0x7fffffu)|0x800000u)*ulong((bb&0x7fffffu)|0x800000u);
    uint shift=product>=(1ul<<47u)?24u:23u;
    int exponent=int(aa>>23u)+int(bb>>23u)-127+int(shift)-23;
    ulong mantissa=product>>shift;
    ulong remainder=product&((1ul<<shift)-1ul), midpoint=1ul<<(shift-1u);
    if(remainder>midpoint || (remainder==midpoint && (mantissa&1ul)!=0ul)) ++mantissa;
    if(mantissa==(1ul<<24u)) {mantissa>>=1u;++exponent;}
    if(exponent<=0) return sign;
    if(exponent>=255) return sign|0x7f800000u;
    return sign|(uint(exponent)<<23u)|(uint(mantissa)&0x7fffffu);
}
inline uint xenora_fused_math(uint op, uint a, uint b, uint c) {
    if(op==336u) return xenora_lighting_multiply(a,b,c);
    if(op==350u) return xenora_pack_byte(a,b,c);
    if(op==269u) {
        uint r=c;
        for(uint i=0u;i<4u;++i) {
            int x=int((a>>(8u*i))&255u),y=int((b>>(8u*i))&255u);
            x=x>=128?x-256:x; y=y>=128?y-256:y;
            r+=uint(x*y);
        }
        return r;
    }
    if(op==310u || op==311u || op==312u || op==843u) return xenora_fused_half(a,b,c);
    if(op==316u || (op>=1015u && op<=1018u)) {
        uint r=0u;
        for(uint lane=0u;lane<2u;++lane) {
            uint x=(a>>(16u*lane))&65535u,y=(b>>(16u*lane))&65535u;
            uint z=(c>>(16u*lane))&65535u,h;
            if(op==316u) h=xenora_fused_half(x,y,z);
            else if(op==1015u) h=xenora_fused_half(x,0x3c00u,y);
            // A signed zero addend preserves the sign of an exact zero product.
            else if(op==1016u) h=xenora_fused_half(x,y,(x^y)&0x8000u);
            else h=xenora_float_select(x,y,true,op==1018u);
            r|=h<<(16u*lane);
        }
        return r;
    }
    if(op==262u || op==299u || op==300u || op==301u || op==320u || op==331u) {
        return xenora_fused_f32_exact(a,b,c,op==262u || op==320u);
    }
    return 0x7fc00000u; // defensive poison; unknown op MUST be rejected by parent
}
"#;
