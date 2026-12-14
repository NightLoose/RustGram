// SPDX-License-Identifier: GPL-2.0-or-later
package org.telegram.messenger;
import android.app.Activity;
import android.graphics.*;
import android.os.SystemClock;
import android.text.*;
import android.util.Log;
import android.view.View;
import org.telegram.ui.Components.RustGramArt;

/** Count invalidation requests from the actual span with a visible Android host.
 *  Timestamps are injected. This test is independent of virtual device frame rate.
 */
final class MotionChecks extends View {
    final Activity owner;
    boolean tested;
    int frames;
    MotionChecks(Activity a){super(a);owner=a;}
    @Override public void postInvalidateOnAnimation(){
        frames++;
        super.postInvalidateOnAnimation();
    }
    int drawFrame(TextPaint paint,long birth){
        CharSequence label=RustGramArt.tag("Алина","22Дизайн",0,this,birth,paint,490);
        StaticLayout layout=new StaticLayout(label,paint,490,Layout.Alignment.ALIGN_NORMAL,1,0,false);
        Bitmap bitmap=Bitmap.createBitmap(490,86,Bitmap.Config.ARGB_8888);
        layout.draw(new Canvas(bitmap));
        int hash=0;
        for(int x=144;x<490;x+=2)for(int y=0;y<86;y+=2)hash=31*hash+bitmap.getPixel(x,y);
        bitmap.recycle();
        return hash;
    }
    @Override protected void onDraw(Canvas canvas){
        if(tested || !isAttachedToWindow() || !isShown() || getWindowVisibility()!=VISIBLE)return;
        tested=true;
        try{
            TextPaint p=new TextPaint(Paint.ANTI_ALIAS_FLAG);
            p.setTextSize(40);p.setColor(0xff202b3a);
            int before=frames;
            int off=drawFrame(p,0);
            EditorChecks.check(frames==before,"still frame");
            int early=drawFrame(p,SystemClock.uptimeMillis()-18);
            int middle=drawFrame(p,SystemClock.uptimeMillis()-278);
            if(RustGramArt.moving(true)){
                EditorChecks.check(frames==before+2 && early!=middle && early!=off && middle!=off,"live sweep");
            }else EditorChecks.check(frames==before && early==off && middle==off,"system animation disabled");
            int now=frames;
            int finished=drawFrame(p,SystemClock.uptimeMillis()-545);
            int expired=drawFrame(p,SystemClock.uptimeMillis()-800);
            EditorChecks.check(frames==now && finished==off && expired==off,"animation did not settle");
            Log.i("RG8Offline","Motion "+(RustGramArt.moving(true)?"active":"disabled")+" requests "+(now-before)+" then zero");
            Probe.passed();
        }catch(Throwable error){Log.e("RG8Offline","FAIL",error);}
        finally{post(owner::finish);}
    }
}
