// SPDX-License-Identifier: GPL-2.0-or-later
// Fake transport for a network-free Android test package.
package org.telegram.tgnet;
import java.util.ArrayList;
public final class TLRPC {
    public static class Chat {}
    public static class Peer {public long user_id,chat_id;}
    public static class InputPeer {public long id;public InputPeer(long value){id=value;}}
    public static class TL_inputMessagesFilterEmpty {}
    public static class TL_messages_search {
        public InputPeer peer,from_id;public String q;public int flags,offset_id,limit,min_id;
        public Object saved_reaction=new Object(),filter;
    }
    public static class messages_Messages {public ArrayList<Message> messages=new ArrayList<>();}
    public static class TL_peerUser extends Peer {public TL_peerUser(long id){user_id=id;}}
    public static class MessageFwdHeader {public Peer from_id;public boolean imported;public int date,channel_post;public String from_name;}
    public static class MessageEntity {public String url;public int offset,length;}
    public static class TL_messageEntityTextUrl extends MessageEntity {}
    public static class User {public long id;public String username,first_name;public boolean deleted,bot;}
    public static class Message {
        public String message;public ArrayList<MessageEntity> entities=new ArrayList<>();
        public int id,date,send_state,edit_date;public long via_bot_id,dialog_id;
        public boolean post,out;public Peer from_id,peer_id;public MessageFwdHeader fwd_from;
    }
    public static class TL_message extends Message {}
}
