// Small native adapter: same contact decisions and mouse events as MXSurface.
// Production code in Pointer.h runs unmodified, including its calls to mx_input.
#include "../ios/Pointer.h"
#ifdef _WIN32
#define API __declspec(dllexport)
#else
#define API __attribute__((visibility("default")))
#endif
typedef void (*Sink)(int,int,int);
static Sink sink;
static TouchPress p;
static int album,pages;
static Gesture g;
static Layout m;
void mx_input(int op,int x,int y){sink(op,x,y);}
API void setup(Sink output,int fill){
    sink=output;
    album=0;pages=0;p=(TouchPress){0};g=(Gesture){.ignore=1};
    m=(Layout){.bounds={0,0,1376,1032},.factor=1,.fill=fill};
}
API void begin_screen(double x,double y,double now,int preview,int repeat){
    Pt point={x,y};
    beginOne(&g,point,now);
    g.paging=pages;
    Pt target=toGame(frameFor(m),point);
    if(target.x<0){g.ignore=1;return;}
    mx_input(Aim,(int)target.x,(int)target.y);
    armCanvas(&p,target,preview,repeat,album);
}
API void drag(double x,double y){
    if(g.multi||g.ignore)return;
    Pt pt={x,y};
    Pt target=toGame(frameFor(m),pt);
    if(moveCanvas(&p,&g,pt,target.x>=0))return;
    if(!onCanvas(p.owner))mx_input(Aim,(int)target.x,(int)target.y);
}
API void end_screen(double x,double y){
    if(g.multi||g.ignore)return;
    drag(x,y);
    if(turnPage(g,(Pt){x,y}))finishPress(&p,0);
    else if(onCanvas(p.owner))finishPress(&p,canTapOne(g));
    g.ignore=1;
}
API void begin_confirm(int x,int y,int selected){
    if(!g.ignore||p.owner!=NoPress)return;
    armPress(&p,selected?ConfirmPress:ConfirmKey,(Pt){x,y});
}
API void end_confirm(int inside){
    if(p.owner==ConfirmPress||p.owner==ConfirmKey)finishPress(&p,inside);
}
API int display_frame(double now){return advanceContact(&p,g,now);}
API void multitouch(void){
    interruptPress(&p,&g);
    beginTwo(&g,m,g.origin,(Pt){g.origin.x-80,g.origin.y});
}
API int secondary(double now){return clickTwo(g,now);}
API void cancel_all(void){
    finishPress(&p,0);
    g.ignore=1;
    mx_input(Clear,0,0);
}
API void album_frame(int index_visible){
    album=index_visible;
    finishAlbumReturn(&p,&g,album);
}
API void list_frame(int visible){
    pages=visible;
    if(!g.ignore && !g.multi && g.paging!=pages)cancel_all();
}
API void begin_back(void){
    cancel_all();
    armBack(&p,album);
}
API void end_back(int inside){
    if(p.owner==BackKey||p.owner==AlbumButton)finishPress(&p,inside);
}
