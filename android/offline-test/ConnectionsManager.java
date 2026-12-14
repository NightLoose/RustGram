// SPDX-License-Identifier: GPL-2.0-or-later
package org.telegram.tgnet;
import java.util.ArrayDeque;
public final class ConnectionsManager {
    public static final int RequestFlagFailOnServerErrors=2;
    public static final ConnectionsManager instance=new ConnectionsManager();
    public static ConnectionsManager getInstance(int a){return instance;}
    public interface Callback {void done(Object response,Object error);}
    public static final ArrayDeque<TLRPC.messages_Messages> pages=new ArrayDeque<>();
    public static int calls=0;
    public static TLRPC.TL_messages_search last;
    public static Callback paused;
    public static boolean pause;
    public int sendRequest(TLRPC.TL_messages_search request,Callback cb,int flags){
        ++calls;last=request;
        if(!"RustGram".equals(request.q)||request.limit!=100||request.from_id.id!=2||
           request.peer.id!=-23||request.saved_reaction!=null)throw new AssertionError("query");
        if(pause)paused=cb;
        else if(pages.isEmpty())cb.done(null,new Exception("test offline"));
        else cb.done(pages.remove(),null);
        return calls;
    }
    public void cancelRequest(int id,boolean notify){}
}
