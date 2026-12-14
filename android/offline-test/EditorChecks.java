// SPDX-License-Identifier: GPL-2.0-or-later
package org.telegram.messenger;

import android.app.Activity;
import android.graphics.*;
import android.text.*;
import android.view.View;
import android.widget.TextView;
import java.util.HashSet;
import org.telegram.ui.Components.RustGramTagEditor;
import org.telegram.ui.Components.RustGramArt;
import org.telegram.ui.Components.ArtR7;
import org.telegram.ui.Components.ArtR8;

/** The production editor and ReplacementSpan, with synthetic identities and a local callback. */
final class EditorChecks implements RustGramTagEditor.Listener {
    static final long USER=5000000042L;
    int calls;
    long target;
    String label;
    int tone,icon;
    boolean removed;
    RustGramTagEditor view;
    public String name(long id){return id==USER?"Алина":id==77?"Максим":null;}
    public String stored(long id){return id==USER?"22Автор":null;}
    public void submit(long id,String text,int color,int glyph,boolean revoke){
        calls++;target=id;label=text;tone=color;icon=glyph;removed=revoke;
    }
    public void close(){}
    static void check(boolean ok,String message){if(!ok)throw new AssertionError(message);}
    TextView text(String key){return (TextView)view.findViewWithTag(key);}
    void click(String key){
        View v=view.findViewWithTag(key);
        check(v.isEnabled() && v.performClick(),"tap "+key);
    }
    void measureEditor(Activity a)throws Exception{
        float scale=a.getResources().getDisplayMetrics().density;
        int w=Math.round(390*scale);
        for(int pass=0;pass<2;pass++){
            view.measure(View.MeasureSpec.makeMeasureSpec(w,View.MeasureSpec.EXACTLY),
                View.MeasureSpec.makeMeasureSpec(Math.round(820*scale),View.MeasureSpec.AT_MOST));
            view.layout(0,0,w,view.getMeasuredHeight());
        }
        check(view.getHeight()>400*scale && text("preview").getWidth()>120*scale,"editor dimensions");
    }
    void editor(Activity a)throws Exception{
        view=new RustGramTagEditor(a,0xffffffff,true,0,false,USER,true,this);
        check(text("target").getText().toString().equals(""+USER),"reply id");
        check(text("tag").getText().toString().equals("Автор") && !text("action").isEnabled(),"existing tag");
        text("target").setText("77");
        check(text("tag").length()==0 && !text("action").isEnabled(),"no stale grant");
        for(String s:new String[]{"-10033","33 55","+79991112233","0","4503599627370496","4\u200b2"}){
            text("target").setText(s);
            check(!text("revoke").isEnabled() && !text("action").isEnabled(),"invalid recipient "+s);
        }
        text("target").setText(""+USER);
        text("tag").setText("1234567890123");
        check(!text("action").isEnabled(),"length");
        text("tag").setText("Дизайн");
        check(text("preview").getText().toString().contains("Алина") &&
            text("preview").getText().toString().contains("#Дизайн"),"live preview");
        measureEditor(a);
        text("tag").setText("#Дизайн");
        click("action");
        check(calls==1 && target==USER && !removed && label.equals("Дизайн") && tone==2 && icon==2,"edited action");
        check(!text("action").isEnabled(),"submit lock");
        view.release("Попробуйте ещё раз");
        click("revoke");
        check(calls==1 && !text("target").isEnabled() && text("status").getText().toString().contains(""+USER),"confirmation");
        click("revoke");
        check(calls==1 && text("target").isEnabled(),"cancel revoke");
        click("revoke");click("action");
        check(calls==2 && target==USER && removed && label.isEmpty() && icon==0 && tone==0,"revoke");
        view=new RustGramTagEditor(a,0xff172330,true,1,false,77,false,this);
        click("tone0");click("icon4");
        check(text("action").isEnabled(),"icon alone");
        click("clearIcon");check(!text("action").isEnabled(),"cannot issue empty tag");
        click("icon4");text("tag").setText("Команда");
        measureEditor(a);
        click("action");
        check(calls==3 && target==77 && tone==0 && icon==4 && !removed && label.equals("Команда"),"new grant");
    }
    static void run(Activity a)throws Exception{
        new EditorChecks().editor(a);
        TextPaint paint=new TextPaint(Paint.ANTI_ALIAS_FLAG);
        paint.setTextSize(38);paint.setColor(0xff1c2430);
        String who="Очень длинное имя участника группы";
        check(RustGramArt.tag(who,"28Дизайн",0,null,0,paint,90)==who,"narrow row");
        HashSet<Integer> hashes=new HashSet<>();
        for(int s=0;s<3;s++)for(int t=0;t<6;t++){
            CharSequence label=RustGramArt.tag(who,t+"2Модератор",s,null,0,paint,420);
            check(label instanceof Spanned && label.toString().contains("…") && label.toString().startsWith("Очень"),"fitted name");
            StaticLayout layout=new StaticLayout(label,paint,420,Layout.Alignment.ALIGN_NORMAL,1,0,false);
            check(layout.getLineCount()==1 && layout.getLineWidth(0)<=420,"single line");
            Bitmap rendered=Bitmap.createBitmap(420,90,Bitmap.Config.ARGB_8888);
            Canvas canvas=new Canvas(rendered);layout.draw(canvas);
            int sum=0;
            for(int x=0;x<420;x+=2)for(int y=0;y<90;y+=2)sum=31*sum+rendered.getPixel(x,y);
            check(hashes.add(sum),"variant "+s+" "+t);
            rendered.recycle();
        }
        check(hashes.size()==18,"18 combinations");
        Bitmap test=Bitmap.createBitmap(490,86,Bitmap.Config.ARGB_8888);
        Canvas canvas=new Canvas(test);
        StaticLayout old=new StaticLayout(ArtR7.tag("Алина","22Дизайн"),paint,490,Layout.Alignment.ALIGN_NORMAL,1,0,false);
        StaticLayout updated=new StaticLayout(ArtR8.tag("Алина","22Дизайн"),paint,490,Layout.Alignment.ALIGN_NORMAL,1,0,false);
        old.draw(canvas);updated.draw(canvas);
        ArtR7.allocations=ArtR8.allocations=0;
        for(int j=0;j<1000;j++){old.draw(canvas);updated.draw(canvas);}
        android.util.Log.i("RG8Offline","Gradients after warmup, 1000 draws per version, R7 "+ArtR7.allocations+" R8 "+ArtR8.allocations);
        check(ArtR7.allocations==1000 && ArtR8.allocations==0,"gradient reuse");
        test.recycle();
    }
}
