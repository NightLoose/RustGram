// SPDX-License-Identifier: GPL-2.0-or-later
// BoringSSL performs cipher operations. Only offsets and lengths enter Rust.
#pragma once
#include <jni.h>
#include <stdint.h>
#include <openssl/aes.h>
#include <openssl/mem.h>
extern int32_t tgc_ctr_region(int64_t,int64_t,int32_t,int64_t,uint8_t *);
static void tgc_media_invalid(JNIEnv *env) {
    if ((*env)->ExceptionCheck(env)) return;
    jclass type=(*env)->FindClass(env,"java/lang/IllegalArgumentException");
    if(type)(*env)->ThrowNew(env,type,"Invalid media buffer or position");
}
static void tgc_media_ctr(JNIEnv *env,jobject direct,jbyteArray array,jbyteArray key,
                           jbyteArray iv,jint offset,jlong count,jlong pos){
    if((!direct && !array)||!key||!iv||(*env)->GetArrayLength(env,key)!=32||(*env)->GetArrayLength(env,iv)!=16){
        tgc_media_invalid(env);return;
    }
    const jlong cap=array?(*env)->GetArrayLength(env,array):(*env)->GetDirectBufferCapacity(env,direct);
    uint8_t local_iv[16]={0};
    (*env)->GetByteArrayRegion(env,iv,0,12,(jbyte *)local_iv);
    if((*env)->ExceptionCheck(env))return;
    const int32_t skip=tgc_ctr_region(pos,count,offset,cap,local_iv+12);
    if(skip<0||(uint64_t)count>SIZE_MAX){tgc_media_invalid(env);return;}
    if(!count)return;
    uint8_t *base=array?(uint8_t *)(*env)->GetByteArrayElements(env,array,NULL):
                         (uint8_t *)(*env)->GetDirectBufferAddress(env,direct);
    if(!base){tgc_media_invalid(env);return;}
    uint8_t raw[32]={0},stream[16]={0};
    AES_KEY schedule;
    unsigned int used=0;
    (*env)->GetByteArrayRegion(env,key,0,32,(jbyte *)raw);
    if(!(*env)->ExceptionCheck(env)&&AES_set_encrypt_key(raw,256,&schedule)==0){
        if(skip){
            uint8_t prefix[16]={0};
            AES_ctr128_encrypt(prefix,prefix,(size_t)skip,&schedule,local_iv,stream,&used);
            OPENSSL_cleanse(prefix,sizeof(prefix));
        }
        AES_ctr128_encrypt(base+offset,base+offset,(size_t)count,&schedule,local_iv,stream,&used);
    }else tgc_media_invalid(env);
    OPENSSL_cleanse(raw,sizeof(raw));
    OPENSSL_cleanse(&schedule,sizeof(schedule));
    OPENSSL_cleanse(stream,sizeof(stream));
    if(array)(*env)->ReleaseByteArrayElements(env,array,(jbyte *)base,0);
}
JNIEXPORT void JNICALL Java_org_telegram_messenger_Utilities_aesCtrDecryption(
        JNIEnv *env,jclass type,jobject buf,jbyteArray key,jbyteArray iv,jint off,jint len,jlong pos){
    (void)type;
    tgc_media_ctr(env,buf,NULL,key,iv,off,len,pos);
}
JNIEXPORT void JNICALL Java_org_telegram_messenger_Utilities_aesCtrDecryptionByteArray(
        JNIEnv *env,jclass type,jbyteArray buf,jbyteArray key,jbyteArray iv,jint off,jlong len,jlong pos){
    (void)type;
    tgc_media_ctr(env,NULL,buf,key,iv,off,len,pos);
}
