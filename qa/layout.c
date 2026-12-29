#include "../ios/Layout.h"
#include "../ios/Bridge.h"
#include <assert.h>
#include <stdio.h>
static void check(Box bounds,int fill){
    Layout l={.bounds=bounds,.factor=1,.fill=fill};
    Box b=frameFor(l);
    assert(b.w<=bounds.w+.01 && b.h<=bounds.h+.01);
    assert(__builtin_fabs(b.w-bounds.w)<.01 || __builtin_fabs(b.h-bounds.h)<.01);
    if(!fill)assert(__builtin_fabs(b.w/b.h-GX/GY)<.0001);
    for(int x=0;x<1024;x+=7)for(int y=0;y<576;y+=5){
        Pt screen={b.x+b.w*(x+.5)/GX,b.y+b.h*(y+.5)/GY};
        Pt p=toGame(b,screen);
        assert(p.x==x && p.y==y);
    }
    assert(toGame(b,(Pt){b.x-2,b.y}).x==-1);
    Pt center=middle(b);
    Pt a={center.x-100,center.y},d={center.x+100,center.y};
    Gesture g;
    beginOne(&g,a,1);
    assert(canTapOne(g));
    moveOne(&g,d);assert(!canTapOne(g));
    beginOne(&g,a,1);
    beginTwo(&g,l,a,d);assert(!canTapOne(g));assert(clickTwo(g,1.16));
    moveTwo(&g,&l,(Pt){center.x-200,center.y},(Pt){center.x+200,center.y});
    assert(l.factor==2&&!clickTwo(g,1.16));
    assert(gap(toGame(frameFor(l),center),(Pt){512,288})<1.5);
    for(int dx=-1;dx<=1;dx+=2)for(int dy=-1;dy<=1;dy+=2){
        l.pan=(Pt){dx*10000,dy*10000};
        Box f=frameFor(l);
        if(f.w>=bounds.w)assert(f.x<=bounds.x+.1 && f.x+f.w>=bounds.x+bounds.w-.1);
        if(f.h>=bounds.h)assert(f.y<=bounds.y+.1 && f.y+f.h>=bounds.y+bounds.h-.1);
    }
    home(&l);assert(l.factor==1 && !l.pan.x && !l.pan.y);
    printf("area %.0f x %.0f, fill %d, canvas %.1f x %.1f\n",bounds.w,bounds.h,fill,b.w,b.h);
}
int main(){
    Box devices[]={{0,0,1376,1032},{0,0,1024,768},{0,0,1180,820},{0,0,1194,834},{0,0,1366,1024},{0,0,1133,744},{0,0,1210,834},{0,0,667,375},{47,0,750,390},{59,0,814,430},{0,0,1280,720},{0,0,744,1133}};
    Layout m4={.bounds=devices[0],.factor=1};
    Box tablet=frameFor(m4);
    assert(tablet.x==0 && tablet.y==129 && tablet.w==1376 && tablet.h==774);
    assert(tablet.w*2==2752 && tablet.h*2==1548);
    assert(m4.bounds.h-tablet.y-tablet.h>52+21);
    m4.fill=1;
    tablet=frameFor(m4);
    assert(tablet.w*2==2752 && tablet.h*2==2064 && tablet.x==0 && tablet.y==0);
    for(unsigned i=0;i<sizeof devices/sizeof devices[0];i++)
        for(int f=0;f<2;f++)check(devices[i],f);
    puts("PASS: screen fit, coordinate inversion, hover, click, cancel, pinch, pan and reset");
}
