    // SPDX-License-Identifier: GPL-2.0-or-later
    public static void main(String[] args){
        ctx=new Activity();
        System.load(args[0]);
        checks();
        sync();
        ConnectionsManager.pause=false;
        String add=RustGramTags.generate(1,1,"Beta",1,3),del=RustGramTags.generate(1,1,"",0,0);
        int[] state={-9};
        Utilities.Callback<Integer> cb=n->state[0]=n;
        TLRPC.messages_Messages full=new TLRPC.messages_Messages();
        for(int i=0;i<100;i++)full.messages.add(post(del,2500-i,2));
        ConnectionsManager.pages.add(full);
        RustGramSync.connect(0,-23,cb);
        expect(state[0]==RustGramSync.FAILED && RustGramSync.group(0)==0 && name(0).endsWith("#Alpha"),"page failure is atomic");

        int before=ConnectionsManager.calls;
        for(int j=0;j<4;j++){
            TLRPC.messages_Messages batch=new TLRPC.messages_Messages();
            for(int i=0;i<100;i++)batch.messages.add(post(add,2400-i-j*100,2));
            ConnectionsManager.pages.add(batch);
        }
        RustGramSync.connect(0,-23,cb);
        expect(state[0]==RustGramSync.LIMITED && ConnectionsManager.calls==before+4 && name(0).endsWith("#Beta"),"400 post limit");
        RustGramTags.inspect(0,card(del,2400,2));
        RustGramTags.inspect(0,card(add,2400,2));
        expect(name(0).equals("Anna"),"same second revoke wins");

        int prior=RustGramTags.revision(0);
        expect(RustGramTags.style(0)==0 && RustGramTags.motion(0),"default style");
        RustGramTags.chooseStyle(0,2);RustGramTags.toggleMotion(0);
        RustGramTags.chooseStyle(0,3);
        expect(RustGramTags.revision(0)==prior+2 && RustGramTags.style(0)==2 && RustGramTags.style(1)==0 && !RustGramTags.motion(0) && RustGramTags.motion(1),"local appearance isolation");
        UserConfig.ALL[1].u.username="AnotherName";
        before=ConnectionsManager.calls;
        RustGramSync.connect(0,-23,cb);
        expect(state[0]==RustGramSync.FAILED && ConnectionsManager.calls==before,"username lost");
        UserConfig.ALL[1].u.username="NightLoose";
        UserConfig.ALL[1].u.bot=true;
        RustGramSync.connect(0,-23,cb);
        expect(state[0]==RustGramSync.FAILED && ConnectionsManager.calls==before,"reject bot");
        UserConfig.ALL[1].u.bot=false;
        RustGramTags.toggle(0);
        RustGramSync.connect(0,-23,cb);
        expect(state[0]==RustGramSync.DISABLED && RustGramTags.emojiEnabled(0),"disabled");
        RustGramTags.toggle(0);
        ConnectionsManager.pause=true;
        RustGramSync.connect(0,-23,cb);
        RustGramSync.connect(0,-23,cb);
        expect(state[0]==RustGramSync.BUSY,"duplicate refresh");
        UserConfig.ALL[0].u.id=7;
        TLRPC.messages_Messages late=new TLRPC.messages_Messages();
        late.messages.add(post(add,2700,2));
        ConnectionsManager.paused.done(late,null);
        expect(state[0]==RustGramSync.DISABLED && name(0).equals("Anna") && RustGramSync.group(0)==0,"account changed");
        UserConfig.ALL[0].u.id=1;
        expect(name(0).equals("Anna"),"former account unchanged");
        System.out.println("PASS style and motion isolation, sync, partial failure, 400 result limit, tied revoke, changed username, bot, disabled tags, overlapping refresh, account switch");
    }
}
