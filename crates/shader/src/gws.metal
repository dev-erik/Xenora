// SPDX-License-Identifier: GPL-3.0-or-later
// Original bounded virtual-wave interpreter. Only invocation0 owns this domain.
kernel void xenora_gws(device const uint* input [[buffer(0)]],device uint* output [[buffer(1)]],uint index [[thread_position_in_grid]]) {
 if(index!=0u) return;
 uint v[3][REGISTER_COUNT][32];
 for(uint w=0;w<3;w++) for(uint l=0;l<32;l++){v[w][0][l]=l;v[w][1][l]=input[w*32+l];}
 uint pc[3]={0,0,0},pending[3]={0,0,0},ready[3]={0,0,0},ended[3]={0,0,0},request[3]={0,0,0};
 uint counter[2]={0,0},flag[2]={0,0},initialized[2]={0,0};
 uint queue[2][3],qflag[2][3],count[2]={0,0},enqueued[2]={0,0},woken[2]={0,0},generations[2]={0,0};
 uint cursor=0,steps=0,status=0;
 while(true){
  if(ended[0]&&ended[1]&&ended[2]) break;
  if(steps>=STEP_BUDGETu){status=2;break;}
  uint w=3;
  for(uint j=0;j<3;j++){
   uint candidate=(cursor+j)%3;
   if(ended[candidate]) continue;
   GwsInst next=code[starts[candidate]+pc[candidate]];
   if(next.op==2u && pending[candidate] && !ready[candidate]) continue;
   w=candidate;break;
  }
  if(w==3u){status=1;break;}
  GwsInst inst=code[starts[w]+pc[w]];
  steps++;cursor=(w+1)%3;
  if(inst.op==0u || inst.op==1u){
   for(uint l=0;l<32;l++) v[w][inst.dst][l]=inst.op==0u?inst.value:v[w][inst.src][l];
  }else if(inst.op==2u){pending[w]=0;ready[w]=0;}
  else if(inst.op==4u){ended[w]=1;}
  else if(inst.op>=24u){
   uint r=inst.rid;
   uint value=0;
   if(inst.op==25u || inst.op==27u || inst.op==29u) value=v[w][inst.src][0];
   if((inst.op==25u && (value>1u || (r==1u && value!=1u))) || (inst.op==27u && value>3u) || (inst.op==29u && value!=1u)){status=4;break;}
   if(inst.op==25u){
    bool active=false;for(uint j=0;j<3;j++) if(pending[j] && request[j]==r) active=true;
    if(active){status=3;break;}
   }else if(!initialized[r]){status=3;break;}
   if(inst.op==24u && count[r]==0u && counter[r]>0u){status=3;break;}
   uint addition=inst.op==26u?1u:(inst.op==27u?value:0u);
   if(counter[r]+addition>1024u){status=4;break;}
   pending[w]=1;ready[w]=1;request[w]=r;
   if(inst.op==25u){initialized[r]=1;counter[r]=value;flag[r]=0;}
   else if(inst.op==28u){
    if(counter[r]>0u) counter[r]--;
    else{queue[r][count[r]++]=w;enqueued[r]++;ready[w]=0;}
   }else if(inst.op==29u){
    queue[r][count[r]]=w;qflag[r][count[r]]=flag[r];count[r]++;enqueued[r]++;ready[w]=0;
    if(counter[r]>0u) counter[r]--;
    else{
     flag[r]^=1u;counter[r]=value;generations[r]++;
     // Latch ready now; later flag toggles cannot revoke an earlier wakeup.
     for(uint j=0;j<count[r];j++) if(qflag[r][j]!=flag[r]){ready[queue[r][j]]=1;woken[r]++;}
     count[r]=0;
    }
   }else{
    if(inst.op==24u) counter[r]=count[r];else counter[r]+=addition;
    while(counter[r]>0u && count[r]>0u){
     uint awakened=queue[r][0];ready[awakened]=1;woken[r]++;counter[r]--;count[r]--;
     for(uint j=0;j<count[r];j++) queue[r][j]=queue[r][j+1];
    }
   }
  }
  pc[w]++;
 }
 for(uint i=0;i<160;i++) output[i]=0;
 for(uint w=0;w<3;w++) for(uint l=0;l<32;l++) output[w*32+l]=v[w][1][l];
 output[96]=status;output[97]=steps;
 for(uint r=0;r<2;r++){
  uint b=98+r*7,mask=0;for(uint j=0;j<count[r];j++)mask|=1u<<queue[r][j];
  output[b]=counter[r];output[b+1]=flag[r];output[b+2]=initialized[r];output[b+3]=mask;
  output[b+4]=enqueued[r];output[b+5]=woken[r];output[b+6]=generations[r];
 }
 for(uint w=0;w<3;w++){uint b=112+w*4;output[b]=pc[w];output[b+1]=pending[w];output[b+2]=ready[w];output[b+3]=ended[w];}
}
