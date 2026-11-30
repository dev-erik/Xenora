// SPDX-License-Identifier: GPL-3.0-or-later
// Original virtual launch-order scheduler. EXEC1; only lane0 is represented.
kernel void xenora_ordered_count(device const uint* input [[buffer(0)]],device uint* output [[buffer(1)]],uint gid [[thread_position_in_grid]]) {
 if(gid!=0u) return;
 uint v[3][256];for(uint w=0;w<3;w++)v[w][2]=1u;
 uint pc[3]={0,0,0},destination[3]={0,0,0},captured[3]={0,0,0},result[3]={0,0,0};
 uint counter=input[0],status=0,steps=0,next=0,issued=0,granted=0,lgkm=0,exp=0,ended=0;
 uint arrival=0,arrivals=0,ineligible=0,cursor=0;
 while(true){
  if(ended==7u)break;
  if(steps>=STEP_BUDGETu){status=2;break;}
  uint wave=3;
  for(uint j=0;j<3;j++){
   uint w=(cursor+j)%3,bit=1u<<w;
   if(ended&bit)continue;
   if(pc[w]>=lengths[w]){wave=w;break;}
   OrderedInst i=code[starts[w]+pc[w]];
   if(((i.op==3u&&(lgkm&bit))||(i.op==4u&&(exp&bit)))&&!(granted&bit))continue;
   wave=w;break;
  }
  if(wave==3u){status=1;break;}
  uint w=wave,bit=1u<<w;steps++;cursor=(w+1)%3;
  if(pc[w]>=lengths[w]){status=3;break;}
  OrderedInst i=code[starts[w]+pc[w]];
  if(i.op==0u)v[w][i.dst]=i.value;
  else if(i.op==1u)v[w][i.dst]=v[w][i.src];
  else if(i.op==2u){
   if((issued&bit)||v[w][i.src]!=1u||arrivals>=3u){status=3;break;}
   captured[w]=v[w][i.src];destination[w]=i.dst;
   issued|=bit;lgkm|=bit;exp|=bit;
   arrival|=(w+1u)<<(2u*arrivals);arrivals++;
   if(w!=next)ineligible++;
   // Release+done advances ownership at grant, not at guest wait acknowledgment.
   while(next<3u&&(issued&(1u<<next))){
    if(counter==0xffffffffu){status=3;break;}
    result[next]=counter;counter+=captured[next];
    v[next][destination[next]]=result[next];granted|=1u<<next;next++;
   }
   if(status!=0u)break;
  }
  else if(i.op==3u)lgkm&=~bit;
  else if(i.op==4u)exp&=~bit;
  else if(i.op==5u){} // VM/VS do not complete ordered GDS obligations.
  else if(i.op==6u){if((lgkm|exp)&bit){status=3;break;}ended|=bit;}
  else {status=3;break;}
  pc[w]++;
 }
 for(uint i=0;i<32;i++)output[i]=0;
 for(uint w=0;w<3;w++){output[w]=result[w];output[12+w]=pc[w];}
 output[3]=counter;output[4]=status;output[5]=steps;output[6]=next;
 output[7]=issued;output[8]=granted;output[9]=issued&~granted;
 output[10]=arrival;output[11]=arrivals;output[15]=lgkm;output[16]=exp;output[17]=ended;output[18]=ineligible;
}
