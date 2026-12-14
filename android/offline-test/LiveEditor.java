// SPDX-License-Identifier: GPL-2.0-or-later
package org.telegram.messenger;

import android.app.Activity;
import android.app.Dialog;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.graphics.Rect;
import android.os.Handler;
import android.os.Looper;
import android.util.Log;
import android.view.PixelCopy;
import android.view.View;
import java.io.File;
import java.io.FileOutputStream;
import org.telegram.ui.Components.RustGramTagEditor;

/** Read the actual pixels presented in an Android window. Use only synthetic data. */
final class LiveEditor {
    final Activity activity;
    final String mode;
    final RustGramTagEditor editor;
    final Dialog dialog;
    final int[] origin=new int[2];
    LiveEditor(Activity a,String style){
        activity=a;mode=style;
        boolean light="light".equals(style);
        EditorChecks form=new EditorChecks();
        editor=form.view=new RustGramTagEditor(a,light?0xffffffff:0xff172330,true,light?0:1,false,
            light?EditorChecks.USER:77,light,form);
        if(!light){form.click("tone0");form.click("icon4");}
        form.text("tag").setText(light?"Дизайн":"Команда");
        dialog=editor.dialog();
    }
    void open(){
        dialog.show();
        editor.postDelayed(()->{
            try{
                editor.getLocationInWindow(origin);
                int w=editor.getWidth(),h=editor.getHeight();
                EditorChecks.check(w>0 && h>0 && editor.isShown(),"visible editor");
                Bitmap image=Bitmap.createBitmap(w,h,Bitmap.Config.ARGB_8888);
                Rect area=new Rect(origin[0],origin[1],origin[0]+w,origin[1]+h);
                PixelCopy.request(dialog.getWindow(),area,image,result->save(result,image),new Handler(Looper.getMainLooper()));
            }catch(Throwable ex){fail(ex);}
        },1250);
    }
    void fail(Throwable ex){
        Log.e("RG8Window","FAIL "+mode,ex);
        dialog.dismiss();activity.finish();
    }
    void save(int result,Bitmap image){
        try{
            EditorChecks.check(result==PixelCopy.SUCCESS,"PixelCopy "+result);
            try(FileOutputStream stream=new FileOutputStream(new File(activity.getFilesDir(),"window-"+mode+".png"))){
                EditorChecks.check(image.compress(Bitmap.CompressFormat.PNG,100,stream),"PNG");
            }
            String[] keys={"close","revoke","action","icon1","icon2","icon3","icon4","icon5","icon6","icon7","icon8"};
            for(String key:keys)checkContrast(image,key);
            Log.i("RG8Window","Visible "+mode+" editor, both buttons, close and 8 icons, PixelCopy "+image.getWidth()+"x"+image.getHeight());
            dialog.dismiss();activity.finish();
        }catch(Throwable ex){fail(ex);}
        finally{image.recycle();}
    }
    void checkContrast(Bitmap image,String key){
        View v=editor.findViewWithTag(key);int[] xy=new int[2];v.getLocationInWindow(xy);
        int x0=xy[0]-origin[0]+v.getWidth()/5,x1=xy[0]-origin[0]+4*v.getWidth()/5;
        int y0=xy[1]-origin[1]+v.getHeight()/5,y1=xy[1]-origin[1]+4*v.getHeight()/5;
        int bg=image.getPixel(x0,y0);
        int count=0;
        for(int x=x0;x<x1;x++)for(int y=y0;y<y1;y++){
            int rgb=image.getPixel(x,y);
            int delta=Math.abs(Color.red(rgb)-Color.red(bg))+Math.abs(Color.green(rgb)-Color.green(bg))+Math.abs(Color.blue(rgb)-Color.blue(bg));
            if(delta>78)count++;
        }
        EditorChecks.check(count>28,"empty center "+key+" "+count);
    }
}
