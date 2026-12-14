// SPDX-License-Identifier: GPL-2.0-or-later
package org.telegram.ui.Components;
import android.view.animation.Interpolator;
import java.util.Locale;
public final class CurveTest {
    static volatile double consumed;
    static final int SETS=100000;
    static long run(Interpolator[] items){
        double total=0;
        long t=System.nanoTime();
        for(int i=0;i<SETS;i++){
            float time=((i*97)&8191)/8191f;
            for(Interpolator item:items)total+=item.getInterpolation(time);
        }
        consumed=total;
        return (System.nanoTime()-t)/1000;
    }
    public static void main(String[] args){
        System.load(args[0]);
        Interpolator[] old={Original.DEFAULT,Original.EASE_OUT,Original.EASE_OUT_QUINT,
            Original.EASE_IN,Original.EASE_BOTH,Original.EASE_OUT_BACK};
        Interpolator[] fresh={CubicBezierInterpolator.DEFAULT,CubicBezierInterpolator.EASE_OUT,
            CubicBezierInterpolator.EASE_OUT_QUINT,CubicBezierInterpolator.EASE_IN,
            CubicBezierInterpolator.EASE_BOTH,CubicBezierInterpolator.EASE_OUT_BACK};
        float largest=0;
        for(int j=0;j<6;j++)for(int i=0;i<=10000;i++){
            float t=i/10000f;
            float a=old[j].getInterpolation(t),b=fresh[j].getInterpolation(t);
            assert Float.isFinite(a) && Float.isFinite(b);
            largest=Math.max(largest,Math.abs(a-b));
        }
        System.out.printf(Locale.ROOT,"60006 points, maximum delta vs original Java %.9f%n",largest);
        assert largest<0.01;
        System.out.println("per sample "+SETS*6+" calls in microseconds");
        for(int i=-6;i<12;i++){
            long a,b;
            if(i%2==0){a=run(old);b=run(fresh);}else{b=run(fresh);a=run(old);}
            if(i>=0)System.out.println("pair curves "+i+" "+a+" "+b);
        }
    }
}
