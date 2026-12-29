#pragma once
#include "Layout.h"
#include "Bridge.h"

// One contact owns the mouse. UIKit delivers no move events for a still
// finger, so the display link advances the pending press on its own clock.
// Only two events cross into the engine for a hold: down and up.
enum PressOwner { NoPress, CanvasPress, ConfirmPress, ConfirmKey, BackKey, AlbumButton, AlbumArea };
typedef struct {
    enum PressOwner owner;
    Pt target;
    double firstFrame;
    int down;
} TouchPress;

static inline int onCanvas(enum PressOwner owner){
    return owner==CanvasPress || owner==AlbumArea;
}
static inline int isAlbumReturn(enum PressOwner owner){
    return owner==AlbumButton || owner==AlbumArea;
}
static inline int onAlbumExit(Pt at,int album){
    // The original caption is at (860,547) with the progress bar underneath.
    // Pad the hit area inside the album footer, clear of the thumbnails.
    return album && at.x>=842 && at.x<GX && at.y>=536 && at.y<GY;
}

static inline int finishPress(TouchPress *p, int allowTap){
    TouchPress ended=*p;
    *p=(TouchPress){0};
    if(ended.down){
        if(isAlbumReturn(ended.owner))mx_input(AlbumBack,0,0);
        else mx_input(MouseHold,-1,-1);
    }else if(allowTap && ended.owner!=NoPress){
        if(ended.owner==ConfirmKey)sendKey(KeyOk);
        else if(ended.owner==BackKey || ended.owner==AlbumButton)sendKey(KeyBack);
        else if(ended.owner!=AlbumArea){
            mx_input(Aim,(int)ended.target.x,(int)ended.target.y);
            sendKey(Click);
        }
    }
    return ended.down;
}

static inline void armPress(TouchPress *p,enum PressOwner owner,Pt target){
    finishPress(p,0);
    if((onCanvas(owner)||owner==ConfirmPress) && (target.x<0 || target.x>=GX || target.y<0 || target.y>=GY))return;
    *p=(TouchPress){.owner=owner,.target=target,.firstFrame=-1};
}

static inline void armBack(TouchPress *p,int album){
    armPress(p,album?AlbumButton:BackKey,(Pt){0,0});
}

static inline int finishAlbumReturn(TouchPress *p,Gesture *g,int album){
    if(album || !isAlbumReturn(p->owner))return 0;
    finishPress(p,0);
    g->ignore=1;
    return 1;
}

static inline void armCanvas(TouchPress *p,Pt target,int preview,int repeat,int album){
    // Preview's first touch never spends points. A second touch on the
    // selected skill, or holding the dock's confirm button, can press it.
    if(onAlbumExit(target,album))armPress(p,AlbumArea,target);
    else if(!preview||repeat)armPress(p,CanvasPress,target);
    else finishPress(p,0);
}

static inline int advancePress(TouchPress *p,double displayTime){
    if(p->down || p->owner==NoPress || p->owner==ConfirmKey || p->owner==BackKey)return 0;
    if(p->firstFrame<0)p->firstFrame=displayTime;
    if(displayTime-p->firstFrame<.20)return 0;
    p->down=1;
    if(isAlbumReturn(p->owner))mx_input(AlbumBack,1,0);
    else mx_input(MouseHold,(int)p->target.x,(int)p->target.y);
    return 1;
}

// On a paged save list a stationary finger is a possible slow swipe.
// Commit a tap on release only. Other screens keep their held left button.
static inline int advanceContact(TouchPress *p,Gesture g,double displayTime){
    if(g.paging && !g.ignore && onCanvas(p->owner))return 0;
    return advancePress(p,displayTime);
}

static inline int turnPage(Gesture g,Pt end){
    if(!g.paging || g.ignore || g.multi || !g.moved)return 0;
    double dx=end.x-g.origin.x,dy=end.y-g.origin.y;
    if(__builtin_fabs(dy)<44 || __builtin_fabs(dy)<1.4*__builtin_fabs(dx))return 0;
    mx_input(Aim,-1,-1);
    mx_input(Wheel,dy<0?-1:1,0);
    return 1;
}

// A slide before activation previews only. Once held, tolerate a small
// wobble, then release without transferring the press to another option.
static inline int moveCanvas(TouchPress *p,Gesture *g,Pt at,int inside){
    if(onCanvas(p->owner) && p->down && inside && gap(at,g->origin)<=14)return 1;
    moveOne(g,at);
    if(!inside)g->moved=1;
    if(g->moved && onCanvas(p->owner))finishPress(p,0);
    return 0;
}

static inline void interruptPress(TouchPress *p,Gesture *g){
    if(finishPress(p,0))g->moved=1;
}
