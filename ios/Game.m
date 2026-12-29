#import "IOS.h"
#import "Layout.h"
#import "Bridge.h"
#import "Pointer.h"

static UIColor *paper(void){return [UIColor colorWithWhite:.965 alpha:1];}
static UIColor *ink(void){return [UIColor colorWithWhite:.085 alpha:1];}
static UIColor *panel(void){return [UIColor colorWithWhite:.105 alpha:.97];}
static UIColor *accent(void){return [UIColor colorWithRed:1 green:.77 blue:.61 alpha:1];}
static NSUserDefaults *prefs(void){return [NSUserDefaults standardUserDefaults];}
static CGRect rect(Box b){return CGRectMake(b.x,b.y,b.w,b.h);}
static Pt point(CGPoint p){return (Pt){p.x,p.y};}
static UILabel *label(UIView *v,NSString *text,double size,double weight){
    UILabel*l=[UILabel new];l.font=[UIFont systemFontOfSize:size weight:weight];l.text=text;l.textColor=paper();
    l.userInteractionEnabled=NO;l.adjustsFontSizeToFitWidth=YES;l.minimumScaleFactor=.8;[v addSubview:l];return l;
}
static UIButton *button(UIView *v,NSString*text,NSString*symbol,NSString*name,id target,SEL action,int tag){
    UIButton*b=[UIButton buttonWithType:UIButtonTypeSystem];
    if(text)[b setTitle:text forState:UIControlStateNormal];
    if(symbol)[b setImage:[UIImage systemImageNamed:symbol] forState:UIControlStateNormal];
    b.accessibilityLabel=name?name:text;b.titleLabel.font=[UIFont systemFontOfSize:15 weight:.38];
    b.tintColor=paper(); b.layer.cornerRadius=13;b.tag=tag;
    if(action)[b addTarget:target action:action forControlEvents:UIControlEventTouchUpInside];
    [v addSubview:b];return b;
}
static void activation(UIButton *b,BOOL on){
    b.backgroundColor=on?accent():[UIColor clearColor];b.tintColor=on?ink():paper();
}
static void clearImage(void *token,const void*bytes,size_t len){mx_release(token);}
static void audioFill(void *p,AudioQueueRef queue,AudioQueueBufferRef buffer){
    unsigned int len=buffer->mAudioDataBytesCapacity;
    mx_sound(buffer->mAudioData,len/sizeof(float));
    buffer->mAudioDataByteSize=len;AudioQueueEnqueueBuffer(queue,buffer,0,NULL);
}
static AudioQueueRef audioStart(void){
    AudioStreamBasicDescription fmt={0};
    fmt.mSampleRate=48000;fmt.mFormatID=kAudioFormatLinearPCM;
    fmt.mFormatFlags=kAudioFormatFlagIsFloat|kAudioFormatFlagIsPacked;
    fmt.mBytesPerPacket=fmt.mBytesPerFrame=8;fmt.mFramesPerPacket=1;fmt.mChannelsPerFrame=2;fmt.mBitsPerChannel=32;
    AudioQueueRef q=NULL;
    if(AudioQueueNewOutput(&fmt,audioFill,NULL,NULL,NULL,0,&q)!=0 || !q)return NULL;
    for(int i=0;i<3;i++){
        AudioQueueBufferRef buf=NULL;
        if(AudioQueueAllocateBuffer(q,512*8,&buf)!=0){AudioQueueDispose(q,1);return NULL;}
        audioFill(NULL,q,buf);
    }
    if(AudioQueueStart(q,NULL)){AudioQueueDispose(q,1);return NULL;}
    return q;
}
@class MXSurface;
@interface MXController:UIViewController<UIDocumentPickerDelegate>
- (void)showOptions;
- (void)setActive:(BOOL)active;
- (void)stop;
@end
@interface MXSurface:UIView {
    UIView *_canvas,*_dock,*_reticle;
    UIButton *_preview,*_ok,*_back,*_more,*_fold,*_handle;
    NSArray<UIButton*> *_pad;
    Layout _layout;
    Gesture _gesture;
    Pt _cursor;
    BOOL _hasCursor,_previewOn,_compact,_expanded,_keys,_ready,_album,_pages;
    TouchPress _press;
    int _held;
    CGColorSpaceRef _space;
}
@property(weak) MXController *owner;
- (void)showFrame;
- (void)showPress:(BOOL)active;
- (void)advanceTouch:(double)displayTime;
- (void)cancel;
- (void)togglePreview;
- (void)setFill:(BOOL)fill;
- (void)resetSize;
- (void)markReady;
@end

@implementation MXSurface
- (instancetype)initWithFrame:(CGRect)frame{
    if((self=[super initWithFrame:frame])){
        _space=CGColorSpaceCreateDeviceRGB();
        _gesture.ignore=1;
        self.multipleTouchEnabled=YES;self.clipsToBounds=YES;self.backgroundColor=[UIColor blackColor];
        _layout.factor=1;_layout.fill=[prefs() boolForKey:@"fill"];_previewOn=[prefs() boolForKey:@"hover"];
        _canvas=[UIView new];_canvas.userInteractionEnabled=NO;_canvas.opaque=YES;
        _canvas.backgroundColor=[UIColor blackColor];_canvas.layer.opaque=YES;
        _canvas.layer.magnificationFilter=@"linear";_canvas.layer.minificationFilter=@"trilinear";[self addSubview:_canvas];
        _reticle=[[UIView alloc] initWithFrame:CGRectMake(0,0,19,19)];
        _reticle.userInteractionEnabled=NO;_reticle.hidden=YES;_reticle.layer.cornerRadius=9.5;
        _reticle.layer.borderColor=accent().CGColor;_reticle.layer.borderWidth=2;
        _reticle.layer.shadowOffset=(CGSize){0,1};_reticle.layer.shadowOpacity=1;_reticle.layer.shadowRadius=2;
        _reticle.layer.shadowColor=[UIColor blackColor].CGColor;
        UIView *dot=[[UIView alloc]initWithFrame:CGRectMake(7.5,7.5,4,4)];
        dot.backgroundColor=ink();dot.layer.cornerRadius=2;dot.layer.borderWidth=.9;dot.layer.borderColor=paper().CGColor;
        [_reticle addSubview:dot];[self addSubview:_reticle];
        _dock=[UIView new];_dock.backgroundColor=panel();_dock.layer.cornerRadius=20;
        _dock.layer.borderColor=[UIColor colorWithWhite:1 alpha:.14].CGColor;_dock.layer.borderWidth=.6;
        [self addSubview:_dock];
        _handle=button(self,nil,@"ellipsis.circle.fill",@"展开操作栏",self,@selector(toggleBar),0);
        _handle.backgroundColor=[UIColor colorWithWhite:.08 alpha:.62];_handle.layer.cornerRadius=17;
        _fold=button(_dock,nil,@"gamecontroller",@"方向键",self,@selector(togglePad),0);
        _preview=button(_dock,@"悬停",nil,@"切换悬停模式",self,@selector(togglePreview),0);
        _back=button(_dock,@"返回",nil,nil,self,NULL,0);
        [_back addTarget:self action:@selector(beginBack) forControlEvents:UIControlEventTouchDown];
        [_back addTarget:self action:@selector(endBack) forControlEvents:UIControlEventTouchUpInside];
        [_back addTarget:self action:@selector(cancelBack) forControlEvents:UIControlEventTouchDragExit|UIControlEventTouchUpOutside|UIControlEventTouchCancel];
        _back.accessibilityHint=@"在回忆相册里，按住可退出相册";
        _ok=button(_dock,@"确认",nil,nil,self,NULL,0);
        [_ok addTarget:self action:@selector(beginConfirm) forControlEvents:UIControlEventTouchDown];
        [_ok addTarget:self action:@selector(endConfirm) forControlEvents:UIControlEventTouchUpInside];
        [_ok addTarget:self action:@selector(cancelConfirm) forControlEvents:UIControlEventTouchDragExit|UIControlEventTouchUpOutside|UIControlEventTouchCancel];
        _ok.accessibilityHint=@"悬停选中后，按住此键可持续按下鼠标左键";
        _more=button(_dock,nil,@"slider.horizontal.3",@"游戏设置",self,@selector(options),0);
        _pad=@[button(_dock,nil,@"arrow.left",@"左",self,NULL,KeyLeft),
               button(_dock,nil,@"arrow.up",@"上",self,NULL,KeyUp),
               button(_dock,nil,@"arrow.down",@"下",self,NULL,KeyDown),
               button(_dock,nil,@"arrow.right",@"右",self,NULL,KeyRight),
               button(_dock,@"C",nil,@"辅助键",self,NULL,KeySub)];
        for(NSUInteger i=0;i<_pad.count;i++){
            [_pad[i] addTarget:self action:@selector(press:) forControlEvents:UIControlEventTouchDown];
            [_pad[i] addTarget:self action:@selector(lift:) forControlEvents:UIControlEventTouchUpInside|UIControlEventTouchUpOutside|UIControlEventTouchCancel];
        }
        activation(_preview,_previewOn);
        UIHoverGestureRecognizer *hover=[[UIHoverGestureRecognizer alloc]initWithTarget:self action:@selector(hover:)];
        hover.cancelsTouchesInView=NO;[self addGestureRecognizer:hover];
    }
    return self;
}
- (void)dealloc{if(_space)CGColorSpaceRelease(_space);}
- (void)markReady{_ready=YES;[self setNeedsLayout];}
- (void)showFrame{
    unsigned int w=0,h=0;const void *token=NULL;
    const unsigned char *pixels=mx_frame(&w,&h,&token);
    if(!pixels)return;
    CGDataProviderRef provider=CGDataProviderCreateWithData((void*)token,pixels,(size_t)w*h*4,clearImage);
    if(!provider){mx_release(token);return;}
    CGImageRef image=CGImageCreate(w,h,8,32,4*w,_space,kCGBitmapByteOrder32Big|kCGImageAlphaNoneSkipLast,provider,NULL,YES,kCGRenderingIntentDefault);
    if(image){
        _album=mx_album_exit(token)!=0;
        _pages=mx_page_list(token)!=0;
        if(!_gesture.ignore && !_gesture.multi && _gesture.paging!=_pages){
            [self cancel];
        }
        if(finishAlbumReturn(&_press,&_gesture,_album)){
            [self showPress:NO];
            _hasCursor=NO;_reticle.hidden=YES;
        }
        [CATransaction begin];[CATransaction setDisableActions:YES];
        _canvas.layer.contents=(__bridge id)image;[CATransaction commit];CGImageRelease(image);
    }
    CGDataProviderRelease(provider);
}
- (void)position{
    Box f=frameFor(_layout);
    _canvas.frame=rect(f);
    if(_hasCursor)_reticle.center=CGPointMake(f.x+(_cursor.x+.5)*f.w/GX,f.y+(_cursor.y+.5)*f.h/GY);
}
- (void)layoutSubviews{
    [super layoutSubviews];
    double w=self.bounds.size.width,h=self.bounds.size.height;if(w<=1||h<=1)return;
    UIEdgeInsets safe=self.safeAreaInsets;
    // Full-width on iPad. Keep the sensor housing out of the interactive picture on phones.
    double left=safe.left,right=safe.right;
    _layout.bounds=(Box){left,0,large(1,w-left-right),h};
    double bh=52, avail=w-left-right;
    Box base=frameFor(_layout);
    double gapBelow=bh+small(18,safe.bottom)+6;
    BOOL spaceBelow=(_layout.factor==1 && ! _layout.fill && h-base.h>=gapBelow+8);
    if(spaceBelow && (h-base.h)*.5 < gapBelow){
        _layout.bounds.h=2*(h-gapBelow)-base.h;
        base=frameFor(_layout);
    }
    [self position];
    _compact=!spaceBelow;
    double unitWidth=small(avail>=1100?65:49,(avail-20)/(_keys?10.9:5.9));
    double bw=unitWidth*(_keys?10.9:5.9)+8;
    double y=spaceBelow ? small(h-bh-small(safe.bottom,18)-3,base.y+base.h+(h-base.y-base.h-bh)*.5) : h-bh-small(19,safe.bottom)-5;
    _dock.frame=CGRectMake(left+(avail-bw)*.5,y,bw,bh);
    _dock.hidden=!_ready || (_compact&&!_expanded);
    _handle.hidden=!_ready || !_compact;
    _handle.accessibilityLabel=_expanded?@"收起操作栏":@"展开操作栏";
    double x=w-right-48;
    if(right>=44)x=w-(right+44)*.5;
    _handle.frame=CGRectMake(x,large(3,safe.top),44,44);
    double j=4;
    _fold.frame=CGRectMake(j,4,unitWidth,44);j+=unitWidth;
    for(NSUInteger i=0;i<_pad.count;i++){
        _pad[i].hidden=!_keys;
        if(_keys){_pad[i].frame=CGRectMake(j,4,unitWidth,44);j+=unitWidth;}
    }
    _preview.frame=CGRectMake(j,4,unitWidth*1.3,44);j+=unitWidth*1.3;
    _back.frame=CGRectMake(j,4,unitWidth*1.3,44);j+=unitWidth*1.3;
    _ok.frame=CGRectMake(j,4,unitWidth*1.3,44);j+=unitWidth*1.3;
    _more.frame=CGRectMake(j,4,unitWidth,44);
}
- (void)toggleBar{_expanded=!_expanded;[self setNeedsLayout];}
- (void)togglePad{_keys=!_keys;activation(_fold,_keys);[self setNeedsLayout];}
- (void)togglePreview{
    _previewOn=!_previewOn;
    [prefs() setBool:_previewOn forKey:@"hover"];activation(_preview,_previewOn);[self cancel];
}
- (void)options{[_owner showOptions];}
- (void)showPress:(BOOL)active{
    BOOL returning=active && isAlbumReturn(_press.owner);
    activation(_back,returning);activation(_ok,active&&!returning);
    _reticle.layer.borderWidth=active&&!returning?3.5:2;
    if(returning)_reticle.hidden=YES;
    else if(active){
        _cursor=_press.target;_hasCursor=YES;_reticle.hidden=NO;
        [self position];
    }
}
- (void)advanceTouch:(double)displayTime{
    if(_ready && advanceContact(&_press,_gesture,displayTime))[self showPress:YES];
}
- (void)beginConfirm{
    if(!_ready||!_gesture.ignore||_press.owner!=NoPress)return;
    BOOL pointSelected=_hasCursor&&(_previewOn||!_reticle.hidden);
    armPress(&_press,pointSelected?ConfirmPress:ConfirmKey,_cursor);
}
- (void)endConfirm{
    if(_press.owner==ConfirmPress||_press.owner==ConfirmKey){
        if(finishPress(&_press,1))[self showPress:NO];
    }
}
- (void)cancelConfirm{
    if(_press.owner==ConfirmPress||_press.owner==ConfirmKey){
        if(finishPress(&_press,0))[self showPress:NO];
    }
}
- (void)beginBack{
    if(!_ready)return;
    [self cancel];
    armBack(&_press,_album);
}
- (void)endBack{
    if(_press.owner==BackKey||_press.owner==AlbumButton){
        if(finishPress(&_press,1))[self showPress:NO];
    }
}
- (void)cancelBack{
    if(_press.owner==BackKey||_press.owner==AlbumButton){
        if(finishPress(&_press,0))[self showPress:NO];
    }
}
- (void)press:(UIButton*)key{
    // A short press must reach at least one simulation step.
    if(finishPress(&_press,0))[self showPress:NO];
    _gesture.ignore=1;
    _held|=(int)key.tag;mx_input(Aim,-1,-1);_hasCursor=NO;_reticle.hidden=YES;
    mx_input(Hold,_held,0);
}
- (void)lift:(UIButton*)key{
    int bit=(int)key.tag;
    _held&=~bit;mx_input(Hold,_held,0);
}
- (void)resetSize{home(&_layout);_expanded=NO;[self cancel];[self setNeedsLayout];}
- (void)setFill:(BOOL)fill{_layout.fill=fill;[prefs() setBool:fill forKey:@"fill"];[self resetSize];}
- (void)cancel{
    if(finishPress(&_press,0))[self showPress:NO];
    _gesture.ignore=1;_held=0;_hasCursor=NO;_reticle.hidden=YES;
    mx_input(Clear,0,0);
}
- (void)aim:(Pt)p show:(BOOL)show{
    Pt g=toGame(frameFor(_layout),p);_hasCursor=g.x>=0;
    _cursor=g;_reticle.hidden=!show||!_hasCursor;
    mx_input(Aim,(int)g.x,(int)g.y);
    if(_hasCursor)_reticle.center=CGPointMake(p.x,p.y);
}
- (void)hover:(UIHoverGestureRecognizer*)hover{
    if(!_ready||!_gesture.ignore||_press.owner!=NoPress)return;
    if(hover.state==UIGestureRecognizerStateEnded||hover.state==UIGestureRecognizerStateCancelled){[self aim:(Pt){-1,-1} show:NO];return;}
    [self aim:point([hover locationInView:self]) show:NO];
}
- (int)collect:(UIEvent*)event into:(Pt*)points{
    int count=0;
    NSArray<UITouch*>*all=event.allTouches.allObjects;
    for(NSUInteger i=0;i<all.count;i++){
        UITouch*t=all[i];
        if(t.view!=self || t.phase==UITouchPhaseEnded || t.phase==UITouchPhaseCancelled)continue;
        if(count<2)points[count]=point([t locationInView:self]);
        count++;
    }
    return count;
}
- (void)touchesBegan:(NSSet<UITouch*>*)touches withEvent:(UIEvent*)event{
    if(!_ready)return;
    Pt pts[2];int n=[self collect:event into:pts];if(n==0)return;
    if(_compact&&_expanded){_expanded=NO;[self setNeedsLayout];}
    if(n==(int)touches.count){
        beginOne(&_gesture,pts[0],event.timestamp);
        _gesture.paging=_pages;
    }
    if(_press.owner!=NoPress){
        interruptPress(&_press,&_gesture);[self showPress:NO];
    }
    if(n>=3){_gesture.maxCount=n;_gesture.multi=1;_reticle.hidden=YES;return;}
    if(n==2){beginTwo(&_gesture,_layout,pts[0],pts[1]);_reticle.hidden=YES;return;}
    Pt hit=toGame(frameFor(_layout),pts[0]);
    if(hit.x<0){[self cancel];return;}
    BOOL repeat=_previewOn && _hasCursor && !_reticle.hidden && gap(point(_reticle.center),pts[0])<18
        && onAlbumExit(hit,_album)==onAlbumExit(_cursor,_album);
    if(!repeat)[self aim:pts[0] show:_previewOn];
    armCanvas(&_press,_cursor,_previewOn,repeat,_album);
}
- (void)touchesMoved:(NSSet<UITouch*>*)touches withEvent:(UIEvent*)event{
    if(!_ready||_gesture.ignore)return;
    Pt pts[2];int n=[self collect:event into:pts];
    if(n==2&&_gesture.multi){
        moveTwo(&_gesture,&_layout,pts[0],pts[1]);[self position];return;
    }
    if(_gesture.multi||n!=1)return;
    BOOL wasDown=_press.down;
    BOOL inside=toGame(frameFor(_layout),pts[0]).x>=0;
    if(moveCanvas(&_press,&_gesture,pts[0],inside))return;
    if(wasDown)[self showPress:NO];
    if(!onCanvas(_press.owner))[self aim:pts[0] show:YES];
}
- (void)touchesEnded:(NSSet<UITouch*>*)touches withEvent:(UIEvent*)event{
    if(!_ready||_gesture.ignore)return;
    Pt pts[2];if([self collect:event into:pts])return;
    if(_gesture.multi){
        if(_gesture.maxCount>=3 && event.timestamp-_gesture.began<.45){
            if(_layout.factor>1.02)[self resetSize];else [self options];
        }else if(clickTwo(_gesture,event.timestamp)){
            mx_input(Aim,-1,-1);_hasCursor=NO;sendKey(Secondary);
        }else{
            if(_layout.factor<1.045)home(&_layout);
            mx_input(Aim,-1,-1);_hasCursor=NO;[self setNeedsLayout];
        }
    }else{
        Pt p=point([touches.allObjects.firstObject locationInView:self]);
        BOOL wasDown=_press.down;
        moveCanvas(&_press,&_gesture,p,toGame(frameFor(_layout),p).x>=0);
        if(turnPage(_gesture,p)){
            finishPress(&_press,0);
            _hasCursor=NO;_reticle.hidden=YES;
        }else if(onCanvas(_press.owner)){
            finishPress(&_press,canTapOne(_gesture));
            _reticle.hidden=!_previewOn;
        }else if(!wasDown){
            [self aim:p show:YES];
        }
        if(wasDown)[self showPress:NO];
    }
    _gesture.ignore=1;
}
- (void)touchesCancelled:(NSSet<UITouch*>*)touches withEvent:(UIEvent*)event{[self cancel];}
@end

@implementation MXController {
    MXSurface *_surface;
    CADisplayLink *_link;
    AudioQueueRef _audio;
    UIView *_cover,*_sheet,*_body;
    UIScrollView *_scroll;
    UIButton *_play,*_home,*_export,*_import,*_title;
    UILabel *_heading,*_screenLabel,*_qualityLabel,*_volumeLabel,*_tips,*_status,*_opening;
    UISegmentedControl *_quality,*_fit;
    UISlider *_volume;
    BOOL _busy,_active,_ready,_textOpen,_stopped;
    int _request;
    NSString *_pending;
}
- (BOOL)prefersStatusBarHidden{return YES;}
- (BOOL)prefersHomeIndicatorAutoHidden{return YES;}
- (void)viewDidLoad{
    [super viewDidLoad];
    self.overrideUserInterfaceStyle=UIUserInterfaceStyleDark;
    self.view.backgroundColor=[UIColor blackColor];
    _surface=[[MXSurface alloc]initWithFrame:self.view.bounds];_surface.owner=self;[self.view addSubview:_surface];
    _opening=label(self.view,@"妹 相 随",23,.58);_opening.textAlignment=NSTextAlignmentCenter;
    _opening.backgroundColor=[UIColor blackColor];
    [self buildOptions];
    _link=[CADisplayLink displayLinkWithTarget:self selector:@selector(frame:)];
    _link.preferredFramesPerSecond=60;
    [_link addToRunLoop:[NSRunLoop mainRunLoop] forMode:NSRunLoopCommonModes];
    NSString *bundle=[NSBundle.mainBundle.bundlePath stringByAppendingPathComponent:@"Game"];
    NSString *docs=[NSHomeDirectory() stringByAppendingPathComponent:@"Documents"];
    mx_start(bundle.UTF8String,docs.UTF8String,(int)(3-_quality.selectedSegmentIndex));
    mx_input(Volume,(int)_volume.value,0);
    [self syncPause];
}
- (void)buildOptions{
    _cover=[UIView new];_cover.backgroundColor=[UIColor colorWithWhite:0 alpha:.56];
    _cover.hidden=YES;[self.view addSubview:_cover];
    _sheet=[UIView new];_sheet.backgroundColor=ink();_sheet.layer.cornerRadius=25;_sheet.clipsToBounds=YES;
    _sheet.layer.borderColor=[UIColor colorWithWhite:1 alpha:.15].CGColor;_sheet.layer.borderWidth=.6;[_cover addSubview:_sheet];
    _heading=label(_sheet,@"游戏设置",21,.55);
    _play=button(_sheet,@"继续游戏",nil,nil,self,@selector(resume),0);activation(_play,YES);
    _scroll=[UIScrollView new];_scroll.contentInsetAdjustmentBehavior=UIScrollViewContentInsetAdjustmentNever;
    _scroll.showsVerticalScrollIndicator=YES;[_sheet addSubview:_scroll];
    _body=[UIView new];[_scroll addSubview:_body];
    _screenLabel=label(_body,@"画面",16,.26);
    _qualityLabel=label(_body,@"画质",16,.26);
    _volumeLabel=label(_body,@"音量",16,.26);
    _fit=[[UISegmentedControl alloc]initWithItems:@[@"等比",@"铺满"]];
    _fit.selectedSegmentIndex=[prefs() boolForKey:@"fill"]?1:0;
    [_fit addTarget:self action:@selector(changeFit) forControlEvents:UIControlEventValueChanged];[_body addSubview:_fit];
    _quality=[[UISegmentedControl alloc]initWithItems:@[@"超清",@"高清",@"流畅"]];
    CGSize screen=self.view.bounds.size;
    NSInteger quality=[prefs() integerForKey:@"quality"];
    if(quality<1||quality>3)quality=large(screen.width,screen.height)>=1100?3:2;
    _quality.selectedSegmentIndex=3-quality;
    [_quality addTarget:self action:@selector(changeQuality) forControlEvents:UIControlEventValueChanged];[_body addSubview:_quality];
    _volume=[UISlider new];_volume.minimumValue=0;_volume.maximumValue=100;
    _volume.value=[prefs() objectForKey:@"volume"]?(float)[prefs() integerForKey:@"volume"]:80;
    _volume.minimumTrackTintColor=accent();_volume.accessibilityLabel=@"游戏音量";
    [_volume addTarget:self action:@selector(changeVolume) forControlEvents:UIControlEventValueChanged];[_body addSubview:_volume];
    _home=button(_body,@"还原缩放",nil,nil,self,@selector(resetView),0);
    _export=button(_body,@"导出存档",nil,nil,self,@selector(exportSaves),0);
    _import=button(_body,@"导入存档",nil,nil,self,@selector(chooseSaves),0);
    _title=button(_body,@"回到标题",nil,nil,self,@selector(returnTitle),0);
    _home.backgroundColor=_export.backgroundColor=_import.backgroundColor=_title.backgroundColor=panel();
    _title.tintColor=accent();
    _tips=label(_body,@"轻点选择，按住可加点，滑动查看说明。\n开启「悬停」后，先点技能，再按住原位置或下方的「确认」。\n双指轻点返回，捏合缩放。三指轻点还原或打开设置。",14,.02);
    _tips.numberOfLines=0;_tips.textColor=[UIColor colorWithWhite:.76 alpha:1];_tips.adjustsFontSizeToFitWidth=NO;
    _status=label(_body,@"",13,.16);_status.textColor=accent();_status.numberOfLines=2;
}
- (void)viewDidLayoutSubviews{
    [super viewDidLayoutSubviews];CGRect r=self.view.bounds;_surface.frame=r;_opening.frame=r;_cover.frame=r;
    double width=r.size.width,height=r.size.height;
    UIEdgeInsets s=self.view.safeAreaInsets;
    double w=small(width-s.left-s.right-26,434),h=small(height-s.top-s.bottom-22,486);
    if(w<220||h<160)return;
    _sheet.frame=CGRectMake(s.left+(width-s.left-s.right-w)*.5,s.top+(height-s.top-s.bottom-h)*.5,w,h);
    _heading.frame=CGRectMake(22,16,w-164,39);
    _play.frame=CGRectMake(w-122,13,104,43);
    _scroll.frame=CGRectMake(0,65,w,h-65);
    _body.frame=CGRectMake(0,0,w,421);_scroll.contentSize=(CGSize){w,421};
    double d=22,ctrl=106,span=w-ctrl-d;
    _screenLabel.frame=CGRectMake(d,0,ctrl-d,48);_fit.frame=CGRectMake(ctrl,5,span,38);
    _qualityLabel.frame=CGRectMake(d,50,ctrl-d,48);_quality.frame=CGRectMake(ctrl,55,span,38);
    _volumeLabel.frame=CGRectMake(d,100,ctrl-d,48);_volume.frame=CGRectMake(ctrl,102,span,44);
    double bw=(w-2*d-10)/2;
    _home.frame=CGRectMake(d,158,bw,46);_title.frame=CGRectMake(d+bw+10,158,bw,46);
    _export.frame=CGRectMake(d,214,bw,46);_import.frame=CGRectMake(d+bw+10,214,bw,46);
    _tips.frame=CGRectMake(d,270,w-d*2,98);_status.frame=CGRectMake(d,367,w-d*2,42);
}
- (void)syncPause{
    BOOL stop=!_active||!_cover.hidden||_textOpen||_stopped;
    mx_input(Pause,stop,0);[UIApplication sharedApplication].idleTimerDisabled=!stop;
    if(stop){
        [_surface cancel];
        if(_audio)AudioQueuePause(_audio);
    }else if(_ready){
        if(_audio&&AudioQueueStart(_audio,NULL)!=0){AudioQueueDispose(_audio,1);_audio=NULL;}
        if(!_audio)_audio=audioStart();
    }
}
- (void)setActive:(BOOL)active{
    _active=active;_link.paused=!active;[self syncPause];
}
- (void)stop{
    _stopped=YES;[self syncPause];[_link invalidate];_link=nil;
    if(_audio){AudioQueueDispose(_audio,1);_audio=NULL;}
}
- (void)didReceiveMemoryWarning{[super didReceiveMemoryWarning];mx_input(Trim,0,0);}
- (void)showOptions{
    if(!_ready||_textOpen)return;
    _cover.hidden=NO;_status.text=_audio?@"":@"声音设备暂不可用。可切回游戏重试。";[self syncPause];
}
- (void)resume{
    if(_busy)return;
    _cover.hidden=YES;[self syncPause];
}
- (void)changeFit{[_surface setFill:_fit.selectedSegmentIndex==1];}
- (void)changeQuality{
    int scale=(int)(3-_quality.selectedSegmentIndex);
    [prefs() setInteger:scale forKey:@"quality"];mx_input(Quality,scale,0);
}
- (void)changeVolume{
    int n=(int)(_volume.value+.5);mx_input(Volume,n,0);[prefs() setInteger:n forKey:@"volume"];
}
- (void)resetView{[_surface resetSize];[self resume];}
- (void)confirm:(NSString*)title message:(NSString*)s action:(NSString*)verb handler:(void(^)(void))block{
    if(self.presentedViewController)return;
    UIAlertController *a=[UIAlertController alertControllerWithTitle:title message:s preferredStyle:UIAlertControllerStyleAlert];
    [a addAction:[UIAlertAction actionWithTitle:@"取消" style:UIAlertActionStyleCancel handler:nil]];
    [a addAction:[UIAlertAction actionWithTitle:verb style:UIAlertActionStyleDestructive handler:^(UIAlertAction*action){block();}]];
    [self presentViewController:a animated:YES completion:nil];
}
- (void)returnTitle{
    [self confirm:@"回到标题？" message:@"当前未保存的进度会丢失。" action:@"回到标题" handler:^{
        mx_input(Reset,0,0);[self->_surface resetSize];[self resume];
    }];
}
- (void)busy:(BOOL)busy{
    _busy=busy;
    _play.enabled=_home.enabled=_title.enabled=_export.enabled=_import.enabled=!busy;
}
- (void)exportSaves{
    [self busy:YES];_status.text=@"正在整理存档…";mx_input(Export,0,0);
}
- (void)share:(NSString*)file{
    UIActivityViewController *sheet=[[UIActivityViewController alloc]initWithActivityItems:@[[NSURL fileURLWithPath:file]] applicationActivities:nil];
    UIPopoverPresentationController *pop=sheet.popoverPresentationController;
    pop.sourceView=_export;pop.sourceRect=_export.bounds;
    [self presentViewController:sheet animated:YES completion:nil];
}
- (void)chooseSaves{
    if(self.presentedViewController)return;
    UIDocumentPickerViewController *picker=[[UIDocumentPickerViewController alloc]initForOpeningContentTypes:@[UTTypeZIP] asCopy:YES];
    picker.allowsMultipleSelection=NO;picker.delegate=self;
    [self presentViewController:picker animated:YES completion:nil];
}
- (void)documentPicker:(UIDocumentPickerViewController*)picker didPickDocumentsAtURLs:(NSArray<NSURL*>*)urls{
    NSString *path=urls.firstObject.path;
    if(path.length){_request=7;_pending=path;}
}
- (void)inputText:(NSString*)initial cancel:(BOOL)cancel{
    _textOpen=YES;[self syncPause];
    UIAlertController *a=[UIAlertController alertControllerWithTitle:@"输入文字" message:nil preferredStyle:UIAlertControllerStyleAlert];
    [a addTextFieldWithConfigurationHandler:^(UITextField*t){t.text=initial;t.autocorrectionType=UITextAutocorrectionTypeNo;}];
    __weak UIAlertController*wa=a;
    [a addAction:[UIAlertAction actionWithTitle:@"确认" style:UIAlertActionStyleDefault handler:^(UIAlertAction*action){
        NSString *s=wa.textFields.firstObject.text?:@"";
        mx_answer(s.UTF8String);self->_textOpen=NO;[self syncPause];
    }]];
    if(cancel)[a addAction:[UIAlertAction actionWithTitle:@"取消" style:UIAlertActionStyleCancel handler:^(UIAlertAction*action){
        mx_answer(NULL);self->_textOpen=NO;[self syncPause];
    }]];
    [self presentViewController:a animated:YES completion:nil];
}
- (void)dispatchNote:(int)n text:(NSString*)s{
    switch(n){
    case 1:_ready=YES;[_surface markReady];[_opening removeFromSuperview];_opening=nil;[self syncPause];break;
    case 2:case 6:[self inputText:s cancel:n==2];break;
    case 3:[self busy:NO];_status.text=@"已存到「文件」里的 Backups 文件夹。";[self share:s];break;
    case 4:case 5:{
        [self busy:NO];_status.text=s;
        UIAlertController *a=[UIAlertController alertControllerWithTitle:n==4?@"存档操作未完成":@"导入完成" message:s preferredStyle:UIAlertControllerStyleAlert];
        [a addAction:[UIAlertAction actionWithTitle:@"好" style:UIAlertActionStyleDefault handler:^(UIAlertAction*action){
            if(n==5){[self->_surface resetSize];[self resume];}
        }]];
        [self presentViewController:a animated:YES completion:nil];break;
    }
    case 7:{
        [self confirm:@"导入存档并回到标题？" message:@"如有本机存档，会先备份再替换同名栏位。未保存的进度会丢失。" action:@"导入" handler:^{
            [self busy:YES];self->_status.text=@"正在检查存档…";mx_file(s.UTF8String);
        }];break;}
    case -1:_opening.text=s;_opening.numberOfLines=0;_opening.font=[UIFont systemFontOfSize:17 weight:.2];[UIApplication sharedApplication].idleTimerDisabled=NO;break;
    default:break;
    }
}
- (void)frame:(CADisplayLink*)sender{
    if(_active && _cover.hidden && !_textOpen && !_stopped && !self.presentedViewController)
        [_surface advanceTouch:sender.timestamp];
    [_surface showFrame];
    if(!_active||self.presentedViewController)return;
    if(_request){int n=_request;NSString*s=_pending;_pending=nil;_request=0;[self dispatchNote:n text:s];return;}
    unsigned char text[4096];int n=mx_note(text,sizeof(text));
    if(n){[self dispatchNote:n text:[NSString stringWithUTF8String:(const char*)text]];}
}
@end

@interface MXApp:UIResponder<UIApplicationDelegate>
@end
@implementation MXApp
- (BOOL)application:(UIApplication*)application didFinishLaunchingWithOptions:(NSDictionary*)opts{return YES;}
@end
@interface MXScene:UIResponder<UIWindowSceneDelegate>
@property(strong) UIWindow *window;
@property(strong) MXController *controller;
@end
@implementation MXScene
- (void)scene:(UIScene*)scene willConnectToSession:(UISceneSession*)session options:(UISceneConnectionOptions*)options{
    if(![scene isKindOfClass:[UIWindowScene class]])return;
    self.controller=[MXController new];self.window=[[UIWindow alloc]initWithWindowScene:(UIWindowScene*)scene];
    self.window.rootViewController=self.controller;[self.window makeKeyAndVisible];
}
- (void)sceneWillResignActive:(UIScene*)scene{[self.controller setActive:NO];}
- (void)sceneDidBecomeActive:(UIScene*)scene{[self.controller setActive:YES];}
- (void)sceneDidDisconnect:(UIScene*)scene{[self.controller stop];self.controller=nil;self.window=nil;}
@end
int main(int argc, char **argv){
    @autoreleasepool{return UIApplicationMain(argc,argv,nil,@"MXApp");}
}
