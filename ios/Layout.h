// All distances in UIKit points except GX and GY, which are game pixels.
// The same functions are exercised by the non-UIKit desktop tests.
#pragma once
#define GX 1024.0
#define GY 576.0
typedef struct { double x,y; } Pt;
typedef struct { double x,y,w,h; } Box;
typedef struct { Box bounds; double factor; Pt pan; int fill; } Layout;
typedef struct { Pt origin, center; double began, span, originalScale; Pt anchor; int moved, multi, maxCount, ignore, paging; } Gesture;
static inline double small(double a,double b){return a<b?a:b;}
static inline double large(double a,double b){return a>b?a:b;}
static inline double clamp(double x,double a,double b){return small(large(x,a),b);}
static inline double gap(Pt a,Pt b){double x=a.x-b.x,y=a.y-b.y;return __builtin_sqrt(x*x+y*y);}
static inline Pt mid(Pt a,Pt b){return (Pt){(a.x+b.x)*.5,(a.y+b.y)*.5};}
static inline Pt middle(Box b){return (Pt){b.x+b.w*.5,b.y+b.h*.5};}
static inline Box frameFor(Layout m){
    Box b=m.bounds;
    double fit=small(b.w/GX,b.h/GY);
    double w=(m.fill ? b.w:GX*fit)*m.factor, h=(m.fill ? b.h:GY*fit)*m.factor;
    double rx=large((w-b.w)*.5,0),ry=large((h-b.h)*.5,0);
    return (Box){b.x+(b.w-w)*.5+clamp(m.pan.x,-rx,rx),b.y+(b.h-h)*.5+clamp(m.pan.y,-ry,ry),w,h};
}
static inline Pt unit(Box f,Pt s){return (Pt){(s.x-f.x)/large(f.w,1),(s.y-f.y)/large(f.h,1)};}
static inline Pt toGame(Box frame,Pt p){
    Pt a=unit(frame,p);
    if(a.x<0||a.x>=1||a.y<0||a.y>=1)return (Pt){-1,-1};
    return (Pt){(int)(a.x*GX),(int)(a.y*GY)};
}
static inline void home(Layout*m){m->factor=1;m->pan=(Pt){0,0};}
static inline void beginOne(Gesture*g,Pt at,double time){
    *g=(Gesture){.origin=at,.began=time,.maxCount=1};
}
static inline void moveOne(Gesture*g,Pt at){if(gap(at,g->origin)>8.0)g->moved=1;}
static inline int canTapOne(Gesture g){return !g.ignore&&!g.multi&&!g.moved;}
static inline void beginTwo(Gesture*g,Layout m,Pt a,Pt b){
    g->multi=1;g->maxCount=2;g->center=mid(a,b);g->span=large(12,gap(a,b));
    g->originalScale=m.factor;g->anchor=unit(frameFor(m),g->center);
}
static inline void moveTwo(Gesture*g,Layout*m,Pt a,Pt b){
    if(!g->multi||g->maxCount!=2)return;
    Pt current=mid(a,b);
    double d=gap(a,b);
    if(!g->moved && gap(current,g->center)<7 && __builtin_fabs(d-g->span)<8)return;
    g->moved=1;
    m->factor=clamp(g->originalScale*d/g->span,1,3);
    m->pan=(Pt){0,0};Box base=frameFor(*m);
    m->pan=(Pt){current.x-base.x-g->anchor.x*base.w,current.y-base.y-g->anchor.y*base.h};
    Box f=frameFor(*m);m->pan=(Pt){f.x-base.x,f.y-base.y};
}
static inline int clickTwo(Gesture g,double time){
    return !g.ignore&&g.multi&&g.maxCount==2&&!g.moved&&time-g.began<.32;
}
