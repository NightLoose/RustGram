// SPDX-License-Identifier: GPL-2.0-or-later
package org.telegram.messenger;

import java.io.*;
import java.util.*;

// Only model the Android boundary. Both queue algorithms come from actual Java sources.
class DispatchQueue2 {
    void cancelRunnable(Runnable r) {}
    void postRunnable(Runnable r, int ms) {}
}
class AppGlobalConfig {
    static class Cap {int value; int get(){return value;}}
    Cap smallQueueMaxActiveOperations=new Cap(),largeQueueMaxActiveOperations=new Cap();
}
class MessagesController {
    static final MessagesController instance=new MessagesController();
    static MessagesController getInstance(int id){return instance;}
    AppGlobalConfig config=new AppGlobalConfig();
}
class DownloadSpeedEstimator {
    static boolean fast;
    static boolean isFast(){return fast;}
}
class FileLoadOperation {
    int priority, action;
    boolean isStory, preFinished, started, ready;
    Object parentObject;
    boolean wasStarted(){return started;}
    int getPriority(){return priority;}
    boolean hasStoryStartData(){return ready;}
    void start(){action=1;}
    void pause(){action=2;}
    void cancel(){action=3;}
}
public class CompareJava {
    static volatile Object sink;
    static final Random random=new Random(74249);
    static final OriginalSearch reference=new OriginalSearch();
    static void queueTests(){
        int[] priority={Integer.MAX_VALUE,1<<20,1<<16,1,0,-1};
        Object[] parents={null,new Object(),new Object()};
        for(int i=0;i<10000;i++){
            int type=random.nextInt(2);
            DispatchQueue2 worker=new DispatchQueue2();
            OriginalQueue old=new OriginalQueue(0,"old",type,worker);
            FileLoaderPriorityQueue port=new FileLoaderPriorityQueue(0,"rust",type,worker);
            var cfg=MessagesController.instance.config;
            cfg.largeQueueMaxActiveOperations.value=random.nextInt(9);
            cfg.smallQueueMaxActiveOperations.value=random.nextInt(9);
            DownloadSpeedEstimator.fast=random.nextBoolean();
            int n=random.nextInt(33);
            for(int j=0;j<n;j++){
                var op=new FileLoadOperation();
                op.priority=priority[random.nextInt(priority.length)];
                op.isStory=random.nextBoolean();
                op.preFinished=random.nextInt(5)==0;
                op.started=random.nextBoolean();
                op.ready=random.nextBoolean();
                op.parentObject=parents[random.nextInt(3)];
                old.add(op);port.add(op);
            }
            old.checkLoadingOperations(true);
            int[] expected=new int[n];
            for(int j=0;j<n;j++){
                var op=old.allOperations.get(j);
                expected[j]=op.action;
                op.action=0;
            }
            port.checkLoadingOperations(true);
            for(int j=0;j<n;j++) assert expected[j]==port.allOperations.get(j).action : "queue mismatch "+i+" item "+j;
            assert old.tmpListOperations.equals(port.tmpListOperations);
        }
        System.out.println("10000 queue snapshots matched Telegram");
    }
    static long run(int n,Task t)throws Exception{
        long start=System.nanoTime();
        for(int i=0;i<n;i++) sink=t.run(i);
        return System.nanoTime()-start;
    }
    interface Task {Object run(int iteration)throws Exception;}
    static double median(double[] a){
        double[] copy=a.clone();
        Arrays.sort(copy);return (copy[5]+copy[6])/2;
    }
    static void bench(String key,int n, Task old, Task rust)throws Exception{
        double[] before=new double[12], after=new double[12];
        for(int i=-4;i<12;i++){
            double a,b;
            if((i&1)==0){a=run(n,old);b=run(n,rust);}else{b=run(n,rust);a=run(n,old);}
            if(i>=0){before[i]=a/1000/n;after[i]=b/1000/n;}
        }
        System.out.println("bench "+key+" "+median(before)+" "+median(after)+" "+n);
        for(int i=0;i<12;i++) System.out.println("pair "+key+" "+(i+1)+" "+before[i]+" "+after[i]);
    }
    static String[] corpus=new String[1024];
    static void searchTests() {
        for(int i=0;i<65536;i+=64){
            StringBuilder s=new StringBuilder(64);
            for(int j=i;j<i+64;j++)s.append((char)j);
            String text=s.toString();
            for(boolean ru:new boolean[]{true,false})assert reference.getTranslitString(text,ru,false).equals(RustCore.searchFold(text,ru));
        }
        String[] samples={"короткое имя","чай с чёрной смородиной","поиск по сообщениям и группам","щука и ёж 🦔","café déjà vu","news / 2026","中文 🙂","мария петрова"};
        for(int i=0;i<corpus.length;i++){
            String s=corpus[i]=samples[random.nextInt(samples.length)]+" "+i;
            assert reference.getTranslitString(s,true,false).equals(RustCore.searchFold(s,true));
        }
        System.out.println("65536 UTF-16 units in both modes and 1024 search strings matched Telegram");
    }
    // The R4 loader reads two long values per range and normalises them in Rust.
    static long[] restoreOld(RandomAccessFile f,long size)throws Exception {
        f.seek(0);
        int n=f.readInt();
        long[] raw=new long[2*n];
        for(int i=0;i<raw.length;i++)raw[i]=f.readLong();
        return RustCore.changeRanges(raw,RustCore.RESTORE,0,size);
    }
    static void parts(boolean timing)throws Exception{
        File file=File.createTempFile("r5-restore", ".pt");
        try(RandomAccessFile f=new RandomAccessFile(file,"rw")){
            for(int n:new int[]{0,1,8,256,4096}){
                f.seek(0);f.setLength(0);
                f.writeInt(n);
                for(int i=0;i<n;i++){ f.writeLong(3L*i);f.writeLong(3L*i+2); }
                long total=3L*n+5;
                byte[] bytes=new byte[(int)f.length()];
                f.seek(0);f.readFully(bytes);
                long[] old=restoreOld(f,total);
                assert Arrays.equals(bytes,RustCore.writeParts(old));
                assert Arrays.equals(bytes,DownloadRanges.restore(f,total,total).encode());
                f.seek(f.length());f.writeLong(99L);
                assert Arrays.equals(bytes,DownloadRanges.restore(f,total,total).encode());
                if(timing && n==256)bench("resume_256",5,i->restoreOld(f,total),i->DownloadRanges.restore(f,total,total));
            }
            assert RustCore.restoreParts(new byte[3],9,9)==null;
            assert RustCore.restoreParts(new byte[16],9,9)==null;
            assert RustCore.restoreParts(new byte[0],9,1)==null;
            assert RustCore.restoreParts(new byte[0],9,9).length==0;
        }finally{if(!file.delete())file.deleteOnExit();}
        System.out.println("Download file format, tails, invalid records and 0..4096 intervals passed");
    }
    public static void main(String[] args)throws Exception{
        System.load(args[0]);
        boolean timing=args.length==1;
        searchTests();
        queueTests();
        parts(timing);
        if(timing)bench("search",16384,i->reference.getTranslitString(corpus[i&1023],true,false),i->RustCore.searchFold(corpus[i&1023],true));
    }
}
