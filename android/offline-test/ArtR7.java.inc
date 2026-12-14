// SPDX-License-Identifier: GPL-2.0-or-later
package org.telegram.ui.Components;

import android.graphics.Canvas;
import android.graphics.LinearGradient;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.Shader;
import android.graphics.Typeface;
import android.text.SpannableString;
import android.text.Spanned;
import android.text.style.ReplacementSpan;

/** Original vector art for the RG palette. No downloaded stickers or fonts. */
public final class RustGramArt extends ReplacementSpan {
    private static final int[] TONES = {0xff006c65,0xff2454ba,0xff6935be,0xffa72561,0xffa2480c,0xff405368};
    private static final int[] LIGHT = {0xff13957e,0xff3d79da,0xff9159df,0xffd04879,0xffce6718,0xff64798e};
    private static final int[] A = {0,0xffff79ad,0xffffe253,0xff81c4ff,0xff76ffdf,0xffffa3dc,0xffffcb35,0xffa78aff,0xff90edff};
    private static final int[] B = {0,0xffda205c,0xfff37514,0xff5757e3,0xff008481,0xffae35ce,0xfff05722,0xff483cc6,0xff168dcc};
    public static final String[] MARK = {"","♡","✦","☾","♢","✿","☼","✈","☁"};
    private final String label;
    private final int tone, icon;
    private final Paint brush = new Paint(Paint.ANTI_ALIAS_FLAG | Paint.SUBPIXEL_TEXT_FLAG);
    private final Path shape = new Path();
    private final boolean badge;
    private final LinearGradient gradient;

    public RustGramArt(int i) {
        this(false, "", 0, i);
    }
    private RustGramArt(boolean badge, String name, int t, int i) {
        this.badge = badge;
        tone = Math.max(0, Math.min(5,t));
        icon = i >= 0 && i < MARK.length ? i : 0;
        label = name.isEmpty() ? "" : "#" + name;
        gradient = new LinearGradient(0,1,7,24,A[icon],B[icon],Shader.TileMode.CLAMP);
        brush.setTypeface(Typeface.DEFAULT_BOLD);
    }

    public static CharSequence tag(CharSequence name, String code) {
        if (name == null || name.length() == 0 || code == null || code.length()<2 || code.equals("00")) return name;
        int color=code.charAt(0)-'0', icon=code.charAt(1)-'0';
        if (color<0 || color>5 || icon<0 || icon>8) return name;
        String t=code.substring(2);
        android.text.SpannableStringBuilder out=new android.text.SpannableStringBuilder(name);
        int start=out.length();
        out.append(" ").append(MARK[icon]);
        if (!t.isEmpty()) out.append("#").append(t);
        out.setSpan(new RustGramArt(true,t,color,icon),start,out.length(),Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
        return out;
    }

    public static CharSequence sample(int i) {
        SpannableString s=new SpannableString(MARK[i]);
        if (i!=0) s.setSpan(new RustGramArt(i),0,s.length(), Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
        return s;
    }

    private float width(float em) {
        if (!badge) return em*1.17f;
        brush.setTextSize(em*.68f);
        return em*(.93f+(icon!=0 ? (label.isEmpty()?.84f:1.04f) : 0f))+brush.measureText(label);
    }
    @Override public int getSize(Paint paint, CharSequence text, int start, int end, Paint.FontMetricsInt fm) {
        if(fm!=null) paint.getFontMetricsInt(fm);
        return (int)Math.ceil(width(paint.getTextSize()));
    }

    @Override public void draw(Canvas c,CharSequence text,int start,int end,float x,int top,int y,int bottom,Paint p) {
        float em=p.getTextSize(), cy=y+(p.ascent()+p.descent())*.5f;
        if(!badge) {
            drawIcon(c,x+.025f*em,cy-.56f*em,1.12f*em);
            return;
        }
        float w=width(em), half=em*.548f;
        brush.setStyle(Paint.Style.FILL);
        brush.setShader(new LinearGradient(x,cy-half,x+w,cy+half,LIGHT[tone],TONES[tone],Shader.TileMode.CLAMP));
        c.drawRoundRect(x+em*.29f,cy-half,x+w,cy+half,half,half,brush);
        brush.setShader(null);
        float offset=x+em*.61f;
        if (icon!=0){
            drawIcon(c,offset-.04f*em,cy-.46f*em,.92f*em);
            offset+=1.04f*em;
        }
        brush.setTypeface(Typeface.DEFAULT_BOLD);
        brush.setTextSize(em*.68f);
        brush.setColor(0xffffffff);
        c.drawText(label,offset,cy-(brush.ascent()+brush.descent())*.5f,brush);
    }
    private void star(float cx, float cy, float r) {
        shape.moveTo(cx,cy-r);
        shape.quadTo(cx+r*.14f,cy-r*.15f,cx+r,cy);
        shape.quadTo(cx+r*.13f,cy+r*.14f,cx,cy+r);
        shape.quadTo(cx-r*.13f,cy+r*.14f,cx-r,cy);
        shape.quadTo(cx-r*.14f,cy-r*.15f,cx,cy-r);
        shape.close();
    }
    private void drawIcon(Canvas canvas,float x,float y,float side) {
        int save=canvas.save();
        canvas.translate(x,y);
        canvas.scale(side/24f,side/24f);
        brush.setColor(0xffffffff);
        brush.setStyle(Paint.Style.FILL);
        brush.setShader(gradient);
        shape.reset();
        switch(icon){
            case 1:
                shape.moveTo(12,21.8f);shape.cubicTo(10,20,1,14.4f,1,8.5f);
                shape.cubicTo(1,2.4f,8,0,12,5.6f);shape.cubicTo(16,0,23,2.4f,23,8.5f);
                shape.cubicTo(23,14.4f,14,20,12,21.8f);shape.close();break;
            case 2: star(10,13,10.8f);star(19.2f,4.7f,4);star(20,19,3);break;
            case 3:
                shape.moveTo(14.5f,1.3f);shape.cubicTo(6,7,10,19,22.4f,15);
                shape.cubicTo(19,26,2,24,1.6f,12);shape.cubicTo(1,5,8,0,14.5f,1.3f);
                star(17,8,5);break;
            case 4:
                shape.moveTo(1,8.7f);shape.lineTo(6,2.4f);shape.lineTo(18,2.4f);shape.lineTo(23,8.7f);
                shape.lineTo(12,22.7f);shape.close();break;
            case 5:
                for(int i=0;i<6;i++) {
                    double a=i*Math.PI/3;
                    shape.addCircle(12+6.6f*(float)Math.cos(a),12+6.6f*(float)Math.sin(a),4.8f,Path.Direction.CW);
                }
                shape.addCircle(12,12,5,Path.Direction.CW);break;
            case 6:
                shape.addCircle(12,12,7,Path.Direction.CW);
                for(int i=0;i<8;i++){
                    double a=i*Math.PI/4;
                    shape.addCircle(12+10.2f*(float)Math.cos(a),12+10.2f*(float)Math.sin(a),1.6f,Path.Direction.CW);
                }
                break;
            case 7:
                shape.moveTo(.5f,12);shape.lineTo(23,1);shape.lineTo(18,22);
                shape.lineTo(11,17);shape.lineTo(7,21);shape.lineTo(7,14);shape.close();break;
            case 8:
                shape.moveTo(6,19.5f);shape.cubicTo(-1,19.5f,-1,9,5.4f,8.6f);
                shape.cubicTo(8,1,18,1,19,10);shape.cubicTo(25,10,25,19.5f,18,19.5f);shape.close();break;
            default: break;
        }
        canvas.drawPath(shape,brush);
        brush.setShader(null);
        brush.setColor(0xcfffffff);
        if(icon==4 || icon==7){
            shape.reset();shape.moveTo(7,icon==7?14:8.7f);
            if(icon==7){shape.lineTo(20,4);shape.lineTo(10,16);}
            else{shape.lineTo(17,8.7f);shape.lineTo(12,21);}
            shape.close();canvas.drawPath(shape,brush);
        } else if (icon==5) {
            brush.setColor(0xffffe68d);canvas.drawCircle(12,12,4,brush);
        } else if (icon==8 || icon==6 || icon==1) {
            brush.setColor(icon==1?0xff84224d:0xff20355f);
            canvas.drawCircle(9,12,1.05f,brush);canvas.drawCircle(15,12,1.05f,brush);
            brush.setStyle(Paint.Style.STROKE);brush.setStrokeWidth(1.05f);
            canvas.drawArc(10,12,14,15.5f,15,150,false,brush);
            brush.setStyle(Paint.Style.FILL);
            brush.setColor(0x99ffffff);canvas.drawCircle(7,icon==8?10:7,1.25f,brush);
        }
        canvas.restoreToCount(save);
    }
}
