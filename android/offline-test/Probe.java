// SPDX-License-Identifier: GPL-2.0-or-later
// Standalone test app: real Android layout, Canvas, SharedPreferences and JNI.
// Test doubles replace accounts, the username resolver and Telegram RPC objects.
package org.telegram.messenger;
import android.content.SharedPreferences;
import android.app.Activity;
import android.graphics.*;
import android.text.*;
import android.util.Log;
import org.telegram.tgnet.TLRPC;
import org.telegram.ui.Components.RustGramArt;
import org.telegram.ui.Components.RustGramPalette;

import org.telegram.tgnet.ConnectionsManager;
class ChatObject {
    static boolean isChannelAndNotMegaGroup(TLRPC.Chat c){return false;}
    static boolean isNotInChat(TLRPC.Chat c){return false;}
}
class MessageObject {static long getPeerId(TLRPC.Peer p){return p.user_id!=0?p.user_id:-p.chat_id;}}
class UserConfig {
    static final int MAX_ACCOUNT_COUNT=4;
    static final UserConfig[] ALL={new UserConfig(1),new UserConfig(2)};
    final TLRPC.User u=new TLRPC.User();
    UserConfig(int id){u.id=id;u.first_name="NightLoose";u.username=id==1?"Reader":"NightLoose";}
    static UserConfig getInstance(int a){return ALL[a];}
    TLRPC.User getCurrentUser(){return u;}
    long getClientUserId(){return u.id;}
    SharedPreferences getPreferences(){return Probe.ctx.getSharedPreferences("probe"+u.id,0);}
}
class UserObject {static boolean hasPublicUsername(TLRPC.User u,String s){return u!=null && s.equalsIgnoreCase(u.username);}}
class MessagesController {
    static int UPDATE_MASK_NAME=1;
    TLRPC.InputPeer getInputPeer(long id){return new TLRPC.InputPeer(id);}
    TLRPC.Chat getChat(long id){return id==23?new TLRPC.Chat():null;}
    static MessagesController getInstance(int a){return new MessagesController();}
    TLRPC.User getUser(long id){return id==2?UserConfig.ALL[1].u:null;}
    MessagesController getUserNameResolver(){return this;}
    void resolve(String name,String ref,boolean force,Utilities.Callback<Long> done){
        done.run("NightLoose".equals(name)?2L:0L);
    }
}
class NotificationCenter {
    static int updateInterfaces=1;
    static NotificationCenter getInstance(int a){return new NotificationCenter();}
    void postNotificationName(int id,int flags){}
}
class NativeLoader {static boolean loaded(){return true;}}
class DialogObject {static boolean isEncryptedDialog(long id){return id==666;}}
class AndroidUtilities {
    static void runOnUIThread(Runnable r){r.run();}
    static void runOnUIThread(Runnable r,long ms){}
    static void cancelRunOnUIThread(Runnable r){}
}

public class Probe extends Activity {
    static Activity ctx;
    static void expect(boolean good,String error){if(!good)throw new IllegalStateException(error);}
    static TLRPC.Message card(String url,int date,long sender){
        TLRPC.TL_message m=new TLRPC.TL_message();
        m.id=date; m.date=date;m.peer_id=new TLRPC.TL_peerUser(1);m.from_id=new TLRPC.TL_peerUser(sender);
        m.message="RustGram";
        TLRPC.TL_messageEntityTextUrl e=new TLRPC.TL_messageEntityTextUrl();
        e.url=url;e.length=8;m.entities.add(e);return m;
    }
    static String name(int a){return RustGramTags.name(a,1,"Anna").toString();}
    static TLRPC.Message post(String url,int date,long sender){
        TLRPC.Message m=card(url,date,sender);
        m.peer_id=new TLRPC.Peer();m.peer_id.chat_id=23;
        return m;
    }
    static void sync(){
        expect(RustCore.countdown(1500,1000,1500)==((1000L<<32)|1000),"clock");
        expect(RustCore.timeParts(3600)==65536,"hour");
        float[] table=RustCore.curve(.34f,1.56f,.64f,1f);
        expect(table.length==1025 && table[0]==0 && table[800]>1 && table[1024]==1,"curve");
        String add=RustGramTags.generate(1,1,"Alpha",1,3),del=RustGramTags.generate(1,1,"",0,0);
        int[] state={-8};
        Utilities.Callback<Integer> cb=n->state[0]=n;
        RustGramSync.onResume(0);
        expect(ConnectionsManager.calls==0,"opt-in");
        TLRPC.messages_Messages first=new TLRPC.messages_Messages(),last=new TLRPC.messages_Messages();
        first.messages.add(card(add,500,2));
        first.messages.add(post(add,499,9));
        TLRPC.Message forward=post(add,498,3);forward.fwd_from=new TLRPC.MessageFwdHeader();
        forward.fwd_from.date=498;forward.fwd_from.from_id=new TLRPC.TL_peerUser(2);
        first.messages.add(forward);
        first.messages.add(post(del,497,2));
        for(int i=496;i>400;i--)first.messages.add(post(add,i,2));
        last.messages.add(post(add,395,2));
        ConnectionsManager.pages.add(first);ConnectionsManager.pages.add(last);
        RustGramSync.connect(0,-23,cb);
        expect(state[0]==1 && name(0).equals("Anna") && RustGramSync.group(0)==-23 &&
            RustGramSync.group(1)==0 && ConnectionsManager.calls==2 && ConnectionsManager.last.offset_id==401,"group revoke and isolation");
        RustGramSync.onResume(0);
        expect(ConnectionsManager.calls==2,"cooldown");
        RustGramSync.connect(0,-23,cb);
        expect(state[0]==RustGramSync.FAILED && RustGramSync.group(0)==-23 && ConnectionsManager.last.min_id==499,"offline");
        last.messages.clear();last.messages.add(post(add,501,2));
        ConnectionsManager.pages.add(last);RustGramSync.connect(0,-23,cb);
        expect(state[0]==1 && name(0).endsWith("#Alpha") && ConnectionsManager.last.min_id==499,"incremental");
        RustGramTags.toggleEmoji(0);
        expect(!RustGramTags.emojiEnabled(0) && RustGramTags.enabled(0),"separate switches");
        RustGramTags.toggleEmoji(0);
        ConnectionsManager.pause=true;
        RustGramSync.connect(0,-23,cb);
        RustGramSync.disconnect(0);
        last.messages.clear();last.messages.add(post(del,502,2));
        ConnectionsManager.paused.done(last,null);
        expect(RustGramSync.group(0)==0 && name(0).endsWith("#Alpha"),"late response");
    }
    static void checks(){
        for(UserConfig u:UserConfig.ALL) u.getPreferences().edit().clear().commit();
        boolean[] check={true,false};
        RustGramTags.checkAdmin(0,ok->check[0]=ok);
        RustGramTags.checkAdmin(1,ok->check[1]=ok);
        expect(!check[0] && check[1],"role");
        String url=RustGramTags.generate(1,1,"Тест",3,4);
        expect(url!=null && RustGramTags.generate(0,1,"Fake",3,4)==null,"draft");
        TLRPC.Message original=card(url,100,2);
        RustGramTags.inspect(0,card(url,101,3));
        TLRPC.Message edited=card(url,105,2);edited.edit_date=101;RustGramTags.inspect(0,edited);
        TLRPC.Message fwd=card(url,110,3);fwd.fwd_from=new TLRPC.MessageFwdHeader();
        fwd.fwd_from.date=100;fwd.fwd_from.from_name="NightLoose";RustGramTags.inspect(0,fwd);
        expect(name(0).equals("Anna"),"untrusted");
        fwd.fwd_from.from_id=new TLRPC.TL_peerUser(2);fwd.fwd_from.from_name=null;
        RustGramTags.inspect(0,fwd);
        expect(name(0).endsWith("#Тест") && name(1).equals("Anna"),"attributed");
        RustGramTags.toggle(0);expect(name(0).equals("Anna"),"off");RustGramTags.toggle(0);
        RustGramTags.inspect(0,card(RustGramTags.generate(1,1,"",0,0),120,2));
        RustGramTags.inspect(0,original);
        expect(name(0).equals("Anna"),"revocation");
        RustGramTags.inspect(0,card(url,121,2));
        expect(name(0).endsWith("#Тест"),"direct");
        TextPaint p=new TextPaint(Paint.ANTI_ALIAS_FLAG);p.setTextSize(42);p.setColor(Color.BLACK);
        java.util.HashSet<Integer> shapes=new java.util.HashSet<>();
        for(int i=1;i<=8;i++){
            TLRPC.Message m=card("https://t.me/RustGramZXC#rg6-e"+i,200,1);
            m.message="a"+RustGramArt.MARK[i]+"b";m.entities.get(0).offset=1;m.entities.get(0).length=1;
            CharSequence s=RustGramPalette.render(0,m,m.message);
            expect(s instanceof Spanned && ((Spanned)s).getSpans(0,3,RustGramArt.class).length==1,"symbol"+i);
            Bitmap bm=Bitmap.createBitmap(210,128,Bitmap.Config.ARGB_8888);
            StaticLayout layout=new StaticLayout(s,p,210,Layout.Alignment.ALIGN_NORMAL,1,0,false);
            layout.draw(new Canvas(bm));int hash=0,n=0;
            for(int y=0;y<bm.getHeight();y++)for(int x=0;x<bm.getWidth();x++) {
                int px=bm.getPixel(x,y);
                if(Color.alpha(px)>0 && Color.red(px)!=Color.blue(px)){n++;hash=31*hash+px;}
            }
            expect(n>90 && shapes.add(hash),"canvas "+i);
            m.entities.get(0).offset=0;
            expect(RustGramPalette.render(0,m,m.message)==m.message,"mismatch");
        }
        for(int t=0;t<6;t++){
            CharSequence s=RustGramArt.tag("Anna",t+"4Тест");
            Bitmap bm=Bitmap.createBitmap(420,100,Bitmap.Config.ARGB_8888);
            new StaticLayout(s,p,420,Layout.Alignment.ALIGN_NORMAL,1,0,false).draw(new Canvas(bm));
            int n=0;
            for(int y=0;y<90;y++)for(int x=150;x<400;x++)if(Color.alpha(bm.getPixel(x,y))>0)n++;
            expect(n>1000,"tag "+t);
        }
    }
    @Override public void onCreate(android.os.Bundle b){
        super.onCreate(b);
        try{
            ctx=this;System.loadLibrary("probe");
            if(getIntent().hasExtra("preview")){
                new LiveEditor(this,getIntent().getStringExtra("preview")).open();
                return;
            }
            checks();sync();MediaChecks.run(getCacheDir());EditorChecks.run(this);
            setContentView(new MotionChecks(this));
        }catch(Throwable failure){Log.e("RG8Offline","FAIL",failure);finish();}
    }
    static void passed(){
        Log.i("RG8Offline","PASS 8 icons, 6 badge colors, admin and recipient, copy rejection, attributed forward, revoke and replay, group sync, timers, curves, CTR, CBC, R8 editor, 18 variants, long names");
    }
}
