#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
# Recompile the controller itself with a minimal fake chat, UI, timer and admin resolver.
# No Telegram account, device, test key or Android installation is required.
set -euo pipefail
src="$1/TMessagesProj/src/main/java/org/telegram/ui/Components/RustGramAdmin.java"
d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT
sed -e '/^package /d' -e '/^import /d' -e 's/android\.text\.TextUtils/TextUtils/g' -e 's/\btr(/RustGramPalette.tr(/g' "$src" > "$d/RustGramAdmin.java"
cat > "$d/Runner.java" <<'JAVA'
import java.util.function.Consumer;
import java.util.function.BiConsumer;
class TLRPC {
    static class User {long id;boolean deleted;String first_name,last_name,username;}
    static class TL_peerUser {long user_id;}
    static class Message {TL_peerUser from_id;int id=10;}
}
class MessageObject {
    long room=-3; boolean ad;
    TLRPC.Message messageOwner=new TLRPC.Message();
    long getDialogId(){return room;}
    boolean isSponsored(){return ad;}
}
class Dialog {
    boolean shown;Consumer<Dialog> end;
    boolean isShowing(){return shown;}
    void dismiss(){shown=false;end.accept(this);}
}
class AndroidUtilities {
    static Runnable timer;
    static void runOnUIThread(Runnable job){job.run();}
    static void runOnUIThread(Runnable job,int delay){timer=job;}
    static void cancelRunOnUIThread(Runnable job){if(timer==job)timer=null;}
}
class DialogObject {static boolean isEncryptedDialog(long id){return id==999;}}
class UserConfig {
    static long owner=5;
    static UserConfig getInstance(int a){return new UserConfig();}
    long getClientUserId(){return owner;}
}
class MessagesController {
    static MessagesController getInstance(int a){return new MessagesController();}
    TLRPC.User getUser(long id){return null;}
}
class UserObject {static String getUserName(TLRPC.User u){return u.first_name;}}
class TextUtils {static boolean isEmpty(String s){return s==null || s.length()==0;}}
class RustGramTags {
    static boolean allowed=true;
    static Consumer<Boolean> next;
    static final String LABEL="RustGram";
    static void checkAdmin(int a,Consumer<Boolean> done){next=done;}
    static boolean isCandidate(int a){return allowed;}
    static int style(int a){return 0;}
    static boolean motion(int a){return true;}
    static String stored(int a,long id){return null;}
    static String generate(int a,long id,String t,int c,int i){return id+"/"+t+"/"+c+"/"+i;}
}
class Toast {
    static int LENGTH_LONG,LENGTH_SHORT;
    static Toast makeText(Object a,String text,int duration){return new Toast();}
    void show(){}
}
class AlertDialog {static class Builder {void setPositiveButton(String t,BiConsumer<Object,Integer> cb){}}}
class Theme {static int key_dialogBackground;}
class ChatActivityEnterView {
    String value="";
    boolean editing,recording;
    boolean isEditingMessage(){return editing;}
    boolean isRecordingAudioVideo(){return recording;}
    String getFieldText(){return value;}
}
class ChatActivity {
    long room=-3;
    Dialog dialog;
    boolean isFinished;
    TLRPC.User peer;
    MessageObject reply;
    ChatActivityEnterView field=new ChatActivityEnterView();
    int getCurrentAccount(){return 0;}
    long getDialogId(){return room;}
    Object getParentActivity(){return this;}
    TLRPC.User getCurrentUser(){return peer;}
    MessageObject getReplyMessage(){return reply;}
    int getThemedColor(int key){return 0;}
    void showDialog(Dialog d,Consumer<Dialog> cb){dialog=d;d.end=cb;d.shown=true;}
    ChatActivityEnterView getChatActivityEnterView(){return field;}
}
class RustGramPalette {
    static String tr(String a,String b){return a;}
    static int drafts;
    static boolean insert(ChatActivity c,String s,String u,int icon){c.field.value=u;drafts++;return true;}
}
class RustGramTagEditor {
    interface Listener {
        String name(long id);String stored(long id);
        void submit(long id,String text,int tone,int icon,boolean revoke);void close();
    }
    static Listener listener;
    static long id;
    static boolean reply;
    static int releases;
    RustGramTagEditor(Object a,int bg,boolean ru,int look,boolean motion,long user,boolean selected,Listener cb){
        listener=cb;id=user;reply=selected;
    }
    Dialog dialog(){return new Dialog();}
    void release(String message){releases++;}
}
public class Runner {
    static void check(boolean ok){if(!ok)throw new AssertionError();}
    static void open(ChatActivity c){
        RustGramTags.next=null;
        RustGramAdmin.open(c);RustGramTags.next.accept(true);
        check(c.dialog.isShowing());
    }
    static void submit(){RustGramTagEditor.listener.submit(57L,"Test",2,4,false);}
    public static void main(String[] args) {
        ChatActivity c=new ChatActivity();
        RustGramTags.allowed=false;RustGramAdmin.open(c);check(RustGramTags.next==null);
        RustGramTags.allowed=true;c.room=999;RustGramAdmin.open(c);check(RustGramTags.next==null);
        c.room=-3;RustGramAdmin.open(c);RustGramTags.next.accept(false);check(c.dialog==null);
        c.reply=new MessageObject();open(c);check(!RustGramTagEditor.reply && RustGramTagEditor.id==0);
        c.dialog.dismiss();
        c.reply.messageOwner.from_id=new TLRPC.TL_peerUser();
        c.reply.messageOwner.from_id.user_id=5000000042L;
        c.reply.room=-4;open(c);check(RustGramTagEditor.id==0);c.dialog.dismiss();
        c.reply.room=-3;c.reply.ad=true;open(c);check(RustGramTagEditor.id==0);c.dialog.dismiss();
        c.reply.ad=false;open(c);check(RustGramTagEditor.id==5000000042L && RustGramTagEditor.reply);
        submit();c.field.value="existing";RustGramTags.next.accept(true);check(c.field.value.equals("existing"));
        c.field.value="";c.field.editing=true;submit();RustGramTags.next.accept(true);
        c.field.editing=false;c.field.recording=true;submit();RustGramTags.next.accept(true);
        c.field.recording=false;submit();RustGramTags.next.accept(false);
        check(RustGramTagEditor.releases==4 && RustGramPalette.drafts==0);
        submit();AndroidUtilities.timer.run();RustGramTags.next.accept(true);
        check(RustGramTagEditor.releases==5 && RustGramPalette.drafts==0);
        submit();c.dialog.dismiss();RustGramTags.next.accept(true);check(RustGramPalette.drafts==0);
        open(c);submit();UserConfig.owner=6;RustGramTags.next.accept(true);check(RustGramPalette.drafts==0);
        UserConfig.owner=5;open(c);submit();c.room=-4;RustGramTags.next.accept(true);check(RustGramPalette.drafts==0);
        c.room=57;c.peer=new TLRPC.User();c.peer.id=57;open(c);check(RustGramTagEditor.id==57 && !RustGramTagEditor.reply);
        submit();RustGramTags.next.accept(true);RustGramTags.next.accept(true);
        check(c.field.value.equals("57/Test/2/4") && RustGramPalette.drafts==1 && !c.dialog.isShowing());
        c.field.value="";open(c);RustGramTagEditor.listener.submit(57,"Test",2,4,true);
        RustGramTags.next.accept(true);check(c.field.value.equals("57//0/0") && RustGramPalette.drafts==2);
        System.out.println("PASS controller, user reply, unknown sender, ads, wrong room, direct chat, denied admin, encrypted chat, timeout, late callbacks, draft preservation, editing, recording, account switch, grant and revoke");
    }
}
JAVA
javac -encoding UTF-8 -d "$d" "$d"/*.java
java -ea -cp "$d" Runner
