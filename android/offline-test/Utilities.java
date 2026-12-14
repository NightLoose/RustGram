// SPDX-License-Identifier: GPL-2.0-or-later
package org.telegram.messenger;
public final class Utilities {
    interface Callback<T>{void run(T x);}
    public static native void aesCtrDecryption(java.nio.ByteBuffer buf,byte[] key,byte[] iv,int off,int len,long pos);
    public static native void aesCtrDecryptionByteArray(byte[] buf,byte[] key,byte[] iv,int off,long len,long pos);
    public static void aesCbcEncryptionByteArraySafe(byte[] b,byte[] k,byte[] iv,int off,int len,int n,int mode){
        throw new AssertionError("Unexpected one-shot call");
    }
}
