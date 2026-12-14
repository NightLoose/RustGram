// SPDX-License-Identifier: GPL-2.0-or-later
package org.telegram.messenger;

import java.io.File;
import java.io.RandomAccessFile;
import java.util.Arrays;
import java.util.Random;

public final class BridgeTest {
    private static void testRanges() throws Exception {
        long total = 5L << 30;
        DownloadRanges original = DownloadRanges.from(0, total);
        DownloadRanges d = original.complete(5, 10).complete(8, 21).complete(total-3, total);
        assert d.downloaded() == 19 && original.downloaded() == 0;
        assert d.complete(6, 8) == d && d.contiguous(10) == 11;
        assert d.next(total-2) == 0 && d.next(6) == 21;
        assert d.retry(4, 25).retry(total-5, total+5).downloaded() == 0;
        assert d.complete(0, total).next(0) == -1;
        assert d.complete(0, total).contiguous(0) == total;
        assert RustCore.changeRanges(new long[]{1}, RustCore.COMPLETE, 0, 3) == null;
        File path = File.createTempFile("parts", ".pt");
        try (RandomAccessFile f = new RandomAccessFile(path, "rw")) {
            f.writeInt(2);
            f.writeLong(31); f.writeLong(36);
            assert DownloadRanges.restore(f, 80, 80).downloaded() == 0;
            f.seek(f.length());
            f.writeLong(2); f.writeLong(20);
            f.writeLong(55); f.writeLong(80); // legacy trailing record
            DownloadRanges restored = DownloadRanges.restore(f, 80, 80);
            assert restored.downloaded() == 57 && restored.next(0) == 2;
            assert DownloadRanges.restore(f, 80, 25).downloaded() == 0;
            f.seek(0); f.writeInt(Integer.MAX_VALUE);
            assert DownloadRanges.restore(f, 80, 80).downloaded() == 0;
        } finally { path.delete(); }
    }

    private static void testOrder() {
        Random random = new Random(41);
        for (boolean filtered : new boolean[]{true, false}) {
            long[] keys = new long[20000];
            Integer[] indices = new Integer[10000];
            for (int i=0;i<indices.length;i++) {
                indices[i]=i;
                keys[2*i]=random.nextInt(4);
                keys[2*i+1]=random.nextInt(200)-100;
            }
            Arrays.sort(indices, (a,b) -> {
                int cmp=Long.compare(keys[2*b],keys[2*a]);
                if (cmp!=0) return cmp;
                int byValue=Long.compare(keys[2*a+1],keys[2*b+1]);
                return filtered && (keys[2*a]&1)!=0 ? byValue : -byValue;
            });
            int[] sorted=RustCore.dialogOrder(keys,filtered);
            for (int i=0;i<sorted.length;++i) assert indices[i]==sorted[i];
        }
    }

    private static void testGrants() {
        long admin=1001L, user=(1L<<35)+6735L;
        String link=RustGramGrant.make(user,"Тест_01",5,8);
        assert link!=null && !link.contains(Long.toString(user));
        RustGramGrant card=RustGramGrant.accept(admin,admin,120,link);
        assert card!=null && card.key.equals(RustGramGrant.target(user)) && card.value.equals("58Тест_01");
        assert !card.key.equals(RustGramGrant.target(user+1));
        assert !card.newer(130) && !card.newer(120) && card.newer(119);
        assert RustGramGrant.accept(admin,user,120,link)==null; // copied or edited link
        assert RustGramGrant.accept(0,0,120,link)==null;
        assert RustGramGrant.accept(admin,admin,0,link)==null;
        assert RustGramGrant.accept(admin,admin,120,link+"ff")==null;
        assert RustGramGrant.accept(admin,admin,120,link.replace("t.me/","untrusted.invalid/"))==null;
        assert RustGramGrant.make(-1,"abc",2,4)==null;
        assert RustGramGrant.make(0,"abc",2,4)==null;
        assert RustGramGrant.make(Long.MAX_VALUE,"abc",2,4)==null;
        assert RustGramGrant.make(user,"abc#",2,4)==null;
        String revoke=RustGramGrant.make(user,"",0,0);
        RustGramGrant gone=RustGramGrant.accept(admin,admin,120,revoke);
        assert gone!=null && gone.value.equals("00") && gone.newer(120);
        for(int i=1;i<=8;i++) {
            String grant=RustGramGrant.make(user,"",0,i);
            assert RustGramGrant.accept(admin,admin,121,grant).value.equals("0"+i);
        }
        System.out.println("Admin ID, user targeting, 8 icons, spoof rejection, revocation and stale cards passed");
    }

    public static void main(String[] args) throws Exception {
        if (!BridgeTest.class.desiredAssertionStatus()) throw new AssertionError("use -ea");
        System.load(args[0]);
        assert RustCore.tagTarget("4503599627370495") == (1L<<52)-1;
        assert RustCore.tagTarget("4503599627370496")==0 && RustCore.tagTarget("11 22")==0;
        assert RustCore.tagTarget("-10077")==0 && RustCore.tagTarget("42")==42 && RustCore.tagTarget(null)==0;
        assert RustCore.countdown(1500,1000,1500) == ((1000L<<32)|1000);
        assert RustCore.countdown(1500,1000,4500) == 0;
        assert RustCore.timeParts(3600) == 65536 && RustCore.timeParts(86400) == 16777216;
        float[] preset = RustCore.curve(.34f,1.56f,.64f,1f);
        assert preset.length == 1025 && preset[0] == 0 && preset[1024] == 1 && preset[800] > 1;
        testGrants();
        assert "23d081d0b6".equals(RustCore.badge("Ёж", 2, 3));
        assert "23Ёж".equals(RustCore.badge("23d081d0b6", -1, -1));
        assert RustCore.badge("test@bad", 1, 1) == null;
        assert RustCore.badge("00ff", -1, -1) == null;
        long plan = RustCore.downloadPlan(20L << 20, 16, 0, 8);
        assert (int)plan == 131072 && ((plan >>> 32) & 65535) == 16;
        assert RustCore.bandwidth(2e6, 1000, 4000, 1) == 2.6e6;
        long[] work = {1, 1L << 34};
        assert RustCore.scheduleDownloads(work, 2, 2, false, false, false);
        assert Arrays.equals(work, new long[]{1, 2});
        assert !RustCore.scheduleDownloads(work, 3, 2, false, false, false);
        assert "schuka".equals(RustCore.searchFold("щука", true));
        byte[] coded = DownloadRanges.from(1024, 5L << 30).encode();
        assert Arrays.equals(RustCore.restoreParts(Arrays.copyOfRange(coded, 4, coded.length),
                5L << 30, 1024), new long[]{1024, 5L << 30});
        assert RustCore.tileSample(1920,1080,360)==2;
        assert RustCore.tileRect(160,320,128)==((80L<<32)|(160L<<16)|128);
        assert RustCore.tileRect(0,320,128)==0;
        int[] timing=new int[251]; timing[7]=114; timing[17]=6;
        assert RustCore.frameStats(timing,1000)==((120L<<32)|7);
        assert RustCore.frameStats(null,1000)==0;
        assert RustCore.frameStats(new int[2],1000)==0;
        testOrder();
        testRanges();
        assert RustCore.uploadPlan(4L<<30,8192,true,false)==((524288L<<32)|16);
        assert RustCore.uploadPlan(1024,0,false,false)==0;
        assert RustCore.uploadCount(1025,131072,false,true)==2;
        assert RustCore.uploadLane(new int[]{3,0,1,0},4,2)==3;
        assert RustCore.uploadLane(new int[]{3},5,0)==-1;
        assert Arrays.equals(RustCore.grid(new float[]{0,1,1,1,1,1},100,400,100,true),
                new int[]{-100,25,25,25,-25,-100});
        assert Arrays.equals(RustCore.waveform(new byte[]{31,0},6),new float[]{7,7,0,0,0,0});
        assert Arrays.equals(RustCore.waveform(new byte[0],4),new float[4]);
        assert RustCore.orientation(46,0)==0 && RustCore.orientation(51,0)==90;
        assert RustCore.screenSize(1080,2400)==((432L<<32)|960);
        assert RustCore.nextFrame(3,10,7,true,true,0)==5;
        assert RustCore.nextFrame(9,10,-1,false,false,2)==(RustCore.LAST|RustCore.COUNT|RustCore.RESTART);
        System.out.println("Java/JNI to Rust: search, chat order, transfers, scheduling, restore, calls and animation passed");
    }
}
