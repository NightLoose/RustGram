// SPDX-License-Identifier: GPL-2.0-or-later
package org.telegram.messenger;
import java.io.*;
import java.util.Arrays;
import java.nio.ByteBuffer;
import javax.crypto.Cipher;
import javax.crypto.spec.IvParameterSpec;
import javax.crypto.spec.SecretKeySpec;
import org.telegram.messenger.secretmedia.EncryptedFileInputStream;
import static org.telegram.messenger.Probe.expect;

final class MediaChecks {
    static byte[] data(int n,int seed){
        byte[] b=new byte[n];new java.util.Random(seed).nextBytes(b);return b;
    }
    static byte[] encode(String mode,byte[] k,byte[] iv,byte[] data) throws Exception {
        Cipher c=Cipher.getInstance("AES/"+mode+"/NoPadding");
        c.init(Cipher.ENCRYPT_MODE,new SecretKeySpec(k,"AES"),new IvParameterSpec(iv));
        return c.doFinal(data);
    }
    static void store(File f,byte[]... data) throws Exception {
        try(FileOutputStream s=new FileOutputStream(f)){for(byte[] p:data)s.write(p);}
    }
    static void run(File dir) throws Exception {
        byte[] key=data(32,32),iv=data(16,16),original=iv.clone(),saved=key.clone();
        for(long pos:new long[]{0,1,15,16,17,2147483645L,2147483648L,5368709125L,(1L<<36)-64}){
            byte[] cnt=iv.clone();
            ByteBuffer.wrap(cnt).putInt(12,(int)(pos/16));
            int skip=(int)(pos%16);
            byte[] reference=encode("CTR",key,cnt,new byte[skip+53]);
            byte[] want=new byte[63],got=new byte[63];
            System.arraycopy(reference,skip,want,5,53);
            ByteBuffer db=ByteBuffer.allocateDirect(got.length);
            Utilities.aesCtrDecryptionByteArray(got,key,iv,5,53,pos);
            expect(Arrays.equals(got,want),"CTR byte array "+pos);
            Utilities.aesCtrDecryption(db,key,iv,5,53,pos);
            db.get(got);
            expect(Arrays.equals(got,want),"CTR direct "+pos);
            expect(Arrays.equals(iv,original)&&Arrays.equals(key,saved),"input mutation");
        }
        try{
            Utilities.aesCtrDecryptionByteArray(new byte[64],key,iv,11,54,0);
            throw new AssertionError("overflow");
        }catch(IllegalArgumentException ok){}
        File k=File.createTempFile("rg7","key",dir),f=File.createTempFile("rg7","bin",dir);
        try{
            byte[] plain=data(119,812),counter=iv.clone();
            ByteBuffer.wrap(counter).putInt(12,0);
            store(k,key,iv);store(f,encode("CTR",key,counter,plain));
            try(EncryptedFileInputStream stream=new EncryptedFileInputStream(f,k)){
                expect(stream.read()==(plain[0]&255) && stream.skip(15)==15,"single and skip");
                byte[] dst=new byte[144];Arrays.fill(dst,(byte)88);
                expect(stream.read(dst,7,128)==103,"short final read");
                for(int i=0;i<dst.length;i++)expect(dst[i]==(i>=7 && i<110?plain[i-7+16]:88),"short read guard "+i);
                byte[] after=dst.clone();
                expect(stream.read(dst)==-1 && stream.skip(20)==0 && stream.read()==-1 &&
                    stream.read(dst,0,0)==0 && Arrays.equals(after,dst),"stable EOF");
            }
            store(k,key);
            try(EncryptedFileInputStream stream=new EncryptedFileInputStream(f,k)){
                throw new AssertionError("truncated test key");
            }catch(EOFException ok){}
            byte[] raw=data(4096,34);raw[0]=49;
            store(f,encode("CBC",key,iv,raw));
            try(EncryptedFileInputStream stream=new EncryptedFileInputStream(f,new SecureDocumentKey(key,iv))){
                expect(stream.skip(27)==27,"document skip");
                int at=76;byte[] tiny=new byte[17];
                for(int n;(n=stream.read(tiny,1,13))!=-1;){
                    expect(n>0 && n<=13,"document read");
                    for(int i=0;i<n;i++)expect(tiny[i+1]==raw[at++],"CBC byte "+at);
                }
                expect(at==raw.length,"CBC end");
            }
        }finally{k.delete();f.delete();}
    }
}
