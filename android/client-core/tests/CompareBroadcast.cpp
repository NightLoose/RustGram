// SPDX-License-Identifier: GPL-2.0-or-later
#include <cassert>
#include <cstdio>
#include <vector>
#include "BroadcastPartHeader.h"
#define parsePartHeaderLayout originalLayout
#define parsePartHeader originalHeader
#include "Original.cpp"
#undef parsePartHeaderLayout
#undef parsePartHeader

using namespace broadcast_media;
using Bytes=std::vector<uint8_t>;
void push(Bytes &b,uint32_t x) {
    for(int n=0;n<4;++n) b.push_back(x>>(n*8));
}
void field(Bytes &b,int n,bool extended){
    if(extended)push(b,(unsigned(n)<<8)|254);
    else b.push_back(n);
    for(int i=0;i<n;++i)b.push_back(i+1);
    while(b.size()%4)b.push_back(0);
}
int main(){
    size_t accepted=0,checked=0;
    for(int n:{0,1,2,3,4,8,253,254,255,257})
    for(int m:{0,1,2,3,7,253,254,255,272})
    for(int events:{-1,0,1,4})
    for(int delta:{-1,0,1,12,13,2147483647}) {
        Bytes b;
        push(b,0xa12e810d);field(b,n,n==254||n>255);push(b,7);
        push(b,events);push(b,delta);field(b,m,m>=254);
        push(b,m*90);push(b,0);
        b.resize(b.size()+13,0x33);
        for(size_t len=0;len<=b.size();++len){
            auto a=originalLayout(b.data(),len), t=parsePartHeaderLayout(b.data(),len);
            ++checked;
            assert(bool(a)==bool(t));
            if(!a)continue;
            assert(a->containerOffset==t->containerOffset&&a->containerLength==t->containerLength);
            assert(a->endpointOffset==t->endpointOffset&&a->endpointLength==t->endpointLength);
            assert(a->rotation==t->rotation&&a->sliceOffset==t->sliceOffset&&a->sliceSize==t->sliceSize);
            auto first=originalHeader(b.data(),len),second=parsePartHeader(b.data(),len);
            assert(first->container==second->container && first->endpointId==second->endpointId);
            ++accepted;
        }
    }
    printf("%zu broadcast layouts compared, %zu accepted, all matched upstream\n",checked,accepted);
}
