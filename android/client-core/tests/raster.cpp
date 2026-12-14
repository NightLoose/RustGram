// SPDX-License-Identifier: GPL-2.0-or-later
#include "../core.h"
#include <cassert>
#include <algorithm>
#include <array>
#include <chrono>
#include <climits>
#include <cmath>
#include <cstdlib>
#include <cstring>
#include <iostream>
#include <random>
#include <vector>
#include <string>
#define JNIEXPORT
#define JNICALL
#define JNI_ABORT 2
#define MAX(x,y) ((x)>(y))?(x):(y)
#define MIN(x,y) ((x)<(y))?(x):(y)
using jclass=void*;
using jobject=void*;
using jint=int;
using jbyte=int8_t;
using jshort=int16_t;
using jshortArray=int16_t*;
using jbyteArray=int8_t*;
struct JNIEnv {
    int8_t dest[63];
    void* GetDirectBufferAddress(void *p){return p;}
    int16_t *GetShortArrayElements(JNIEnv*,int16_t *p,int){return p;}
    void ReleaseShortArrayElements(JNIEnv*,int16_t*,int16_t*,int){}
    int8_t *NewByteArray(JNIEnv*,int len){assert(len==63);return dest;}
    void SetByteArrayRegion(JNIEnv*,int8_t *p,int start,int n,int8_t *src){
        assert(n==63 && start==0);
        memcpy(p,src,n);
    }
};
struct AndroidBitmapInfo {uint32_t width,height,stride,format;};
enum { ANDROID_BITMAP_RESULT_SUCCESS=0,ANDROID_BITMAP_FORMAT_RGBA_8888=1 };
static int AndroidBitmap_getInfo(JNIEnv*,void *p, AndroidBitmapInfo *out){
    auto img=*static_cast<TgcBitmap*>(p);
    *out={img.width,img.height,img.stride,1};
    return 0;
}
static int AndroidBitmap_lockPixels(JNIEnv*,void *img,void **pixels){*pixels=static_cast<TgcBitmap*>(img)->base;return 0;}
static int AndroidBitmap_unlockPixels(JNIEnv*,void*){return 0;}
#include "original.inc"
#include "audio.inc"
#undef MIN
#undef MAX
extern "C" {
struct Voice {uint64_t step,left;uint32_t used;uint16_t peak,bins[100];};
Voice tgc_voice_init(uint64_t);
void tgc_voice_add(Voice*,const int16_t*,uint32_t);
void tgc_voice_finish(const Voice*,uint8_t*);
}
using Bytes=std::vector<uint8_t>;
static std::mt19937 gen(74249);
static Bytes randomBytes(size_t n){
    Bytes b(n);for(auto &v:b)v=gen()&255;return b;
}
static volatile int observed;
static int stackChanged;
static JNIEnv env;
template<class F,class G>
void compare(const std::string& name,int loops,F old,G rust){
    auto measure=[&](const auto &fn){
        auto t=std::chrono::steady_clock::now();
        for(int i=0;i<loops;i++){observed=fn();asm volatile("":::"memory");}
        return std::chrono::duration<double,std::micro>(std::chrono::steady_clock::now()-t).count()/loops;
    };
    std::vector<double> a,b;
    for(int i=0;i<14;++i){
        double x,y;
        if(i&1){y=measure(rust);x=measure(old);}else{x=measure(old);y=measure(rust);}
        if(i>=2){a.push_back(x);b.push_back(y);}
    }
    auto median=[](std::vector<double> v){
        std::sort(v.begin(),v.end());return (v[5]+v[6])/2;
    };
    std::cout<<"bench "<<name<<" "<<median(a)<<" "<<median(b)<<" "<<loops<<"\n";
    for(size_t i=0;i<a.size();++i)std::cout<<"pair "<<name<<" "<<i+1<<" "<<a[i]<<" "<<b[i]<<"\n";
}
static void compareBytes(const char *what,const Bytes &x,const Bytes &y,int w,int h,int r){
    if(x==y)return;
    auto offset=std::mismatch(x.begin(),x.end(),y.begin()).first-x.begin();
    std::cerr<<what<<" "<<w<<"x"<<h<<" radius "<<r<<" byte "<<offset<<" ref "<<int(x[offset])<<" got "<<int(y[offset])<<std::endl;
    std::exit(1);
}
static void testBlur(int w,int h,int extra,int radius,bool small,bool is565,int loops){
    int stride=w*(is565?2:4)+extra;
    auto src=randomBytes(h*stride),x=src,y=src;
    TgcBitmap before{x.data(),uint32_t(w),uint32_t(h),uint32_t(stride)},after=before;after.base=y.data();
    auto old=[&]{
        if(small) Java_org_telegram_messenger_Utilities_blurBitmap(&env,nullptr,&before,radius);
        else Java_org_telegram_messenger_Utilities_stackBlurBitmap(&env,nullptr,&before,radius);
        return x[0];};
    auto rust=[&]{assert(tgc_blur(after,radius,small,is565));return y[0];};
    old();rust();
    if(!small){
        if(x!=y)++stackChanged;
        auto fixed=src;
        auto view=before;
        view.base=fixed.data();
        correctedStackBlur(&env,nullptr,&view,radius);
        compareBytes("corrected stack",fixed,y,w,h,radius);
    }
    if(!small && !loops){
        auto ref=src, tmp=src;
        for(int round=0;round<2;round++){
            for(int yy=0;yy<h;yy++) for(int xx=0;xx<w;xx++) for(int k=0;k<4;k++){
                int sum=0;
                for(int i=-radius;i<=radius;++i){
                    int col=std::clamp(xx+(round?0:i),0,w-1);
                    int row=std::clamp(yy+(round?i:0),0,h-1);
                    sum+=tmp[row*stride+col*4+k]*(radius+1-abs(i));
                }
                ref[yy*stride+xx*4+k]=sum/((radius+1)*(radius+1));
            }
            tmp=ref;
        }
        compareBytes("direct convolution",ref,y,w,h,radius);
    }
    if(small)compareBytes(is565?"blur565":"blur-thumbnail",x,y,w,h,radius);
    if(loops)compare(std::string(small?(is565?"rgb565":"thumb"):"stack")+"_"+std::to_string(w)+"_r"+std::to_string(radius),loops,old,rust);
}
static void testColor(int w,int h,int loops){
    auto src=randomBytes(w*h*4);
    TgcBitmap v{src.data(),uint32_t(w),uint32_t(h),uint32_t(w*4)};
    auto old=[&]{return Java_org_telegram_messenger_Utilities_averageBitmapColor(&env,nullptr,&v,1,2,w,h);};
    auto rust=[&]{return static_cast<jint>(tgc_average(v,1,2,w,h));};
    assert(old()==rust());
    if(loops)compare("average",loops,old,rust);
    if(w*h<=150*150){
        for(int k=0;k<3;k++){
            if(k)for(int i=0;i<w*h;i++)for(int j=0;j<3;j++)src[4*i+j]=i%100<(k==1?84:94)?0:220;
            assert(Java_org_telegram_messenger_Utilities_needInvert(&env,nullptr,&v)==tgc_invert_needed(v));
        }
    }
}
static void testCdt(int w,int h,int loops){
    auto src=randomBytes(w*h*4);
    Bytes x(16384),y(16384);
    std::vector<uint32_t> work(16*2*257);
    auto old=[&]{Java_org_telegram_messenger_Utilities_calcCDT(&env,nullptr,src.data(),w,h,x.data(),work.data());return x[11];};
    auto rust=[&]{assert(tgc_enhance(src.data(),w,h,y.data()));return y[11];};
    old();rust();compareBytes("CDT",x,y,w,h,0);
    if(loops)compare("contrast",loops,old,rust);
}
static void testWave(int n,int loops){
    std::vector<int16_t> pcm(n);for(auto &v:pcm)v=gen();
    uint8_t out[63]={};
    auto old=[&]{auto x=Java_org_telegram_messenger_MediaController_getWaveform2(&env,nullptr,pcm.data(),n);return int(x[0]);};
    auto rust=[&]{auto v=tgc_voice_init(n);tgc_voice_add(&v,pcm.data(),n);tgc_voice_finish(&v,out);return int(out[0]);};
    old();rust();assert(!memcmp(env.dest,out,63));
    if(loops)compare("voice_10s",loops,old,rust);
}
int main(int argc,char**){
    for(int i=0;i<256;i++){
        int w=1+gen()%128,h=1+gen()%97;
        testBlur(w,h,4*(i%3),1+gen()%75,false,false,0);
        testBlur(17+gen()%96,18+gen()%98,0,(int[]){1,3,7}[i%3],true,i%2,0);
        testColor(w+3,h+4,0);
        testCdt(w+4,h+4,0);
        testWave(1+gen()%12000,0);
    }
    std::cout<<"256 corrected stack cases matched direct kernel, "<<stackChanged<<" differ from uncorrected upstream. 256 thumbnail, 256 colour, 256 contrast, 256 voice cases matched upstream\n";
    if(argc>1)return 0;
    testBlur(720,1280,0,12,false,false,2);
    testBlur(256,256,0,7,false,false,15);
    testBlur(96,96,0,3,true,false,90);
    testBlur(96,96,0,7,true,true,60);
    testColor(1280,720,8);
    testCdt(1280,720,5);
    testWave(480000,10);
}
