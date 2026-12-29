#pragma once
#if __has_include(<UIKit/UIKit.h>) && !defined(MXS_ABI)
#import <UIKit/UIKit.h>
#import <QuartzCore/QuartzCore.h>
#import <AudioToolbox/AudioToolbox.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>
#else
// Declarations for the freestanding arm64 build. Xcode uses the platform
// headers above. No framework binaries or SDK are embedded in this app.
typedef unsigned long NSUInteger, size_t;
typedef long NSInteger;
typedef double CGFloat, NSTimeInterval, CFTimeInterval;
typedef unsigned int UInt32;
typedef int OSStatus;
typedef _Bool BOOL;
#define YES ((BOOL)1)
#define NO ((BOOL)0)
#define nil ((id)0)
#define NULL ((void*)0)
typedef struct CGPoint {CGFloat x,y;} CGPoint;
typedef struct CGSize {CGFloat width,height;} CGSize;
typedef struct CGRect {CGPoint origin;CGSize size;} CGRect;
typedef struct UIEdgeInsets {CGFloat top,left,bottom,right;} UIEdgeInsets;
static inline CGRect CGRectMake(double x,double y,double w,double h){return (CGRect){{x,y},{w,h}};}
static inline CGPoint CGPointMake(double x,double y){return (CGPoint){x,y};}
#define CGRectZero ((CGRect){{0,0},{0,0}})
typedef const struct CGColor *CGColorRef;
typedef struct CGImage *CGImageRef;
typedef struct CGColorSpace *CGColorSpaceRef;
typedef struct CGDataProvider *CGDataProviderRef;
extern CGColorSpaceRef CGColorSpaceCreateDeviceRGB(void);
extern void CGColorSpaceRelease(CGColorSpaceRef);
extern CGDataProviderRef CGDataProviderCreateWithData(void*,const void*,size_t,void(*)(void*,const void*,size_t));
extern void CGDataProviderRelease(CGDataProviderRef);
extern CGImageRef CGImageCreate(size_t,size_t,size_t,size_t,size_t,CGColorSpaceRef,unsigned int,CGDataProviderRef,const CGFloat*,BOOL,int);
extern void CGImageRelease(CGImageRef);
enum { kCGImageAlphaNoneSkipLast=5,kCGBitmapByteOrder32Big=4<<12,kCGRenderingIntentDefault=0 };

@class NSString,NSArray,NSDictionary,NSSet,NSURL,UIView,UITextField,UIColor,UIWindow,UIImage,UIFont,UIViewController,UIEvent,UITouch,UIWindowScene,UIGestureRecognizer,UIAlertAction,UIActivityViewController,UITraitCollection;
__attribute__((objc_root_class))
@interface NSObject { Class isa; }
+ (instancetype)new;
+ (instancetype)alloc;
+ (Class)class;
- (instancetype)init;
- (BOOL)isKindOfClass:(Class)c;
@end
@interface NSString:NSObject
+ (instancetype)stringWithUTF8String:(const char*)s;
+ (instancetype)stringWithFormat:(NSString*)format,...;
- (NSString*)stringByAppendingPathComponent:(NSString*)s;
- (BOOL)isEqualToString:(NSString*)other;
@property(readonly) const char *UTF8String;
@property(readonly) NSUInteger length;
@end
@interface NSArray<__covariant T>:NSObject
+ (instancetype)arrayWithObjects:(const id[])objects count:(NSUInteger)n;
- (T)objectAtIndexedSubscript:(NSUInteger)idx;
@property(readonly) NSUInteger count;
@property(readonly) T firstObject;
@end
@interface NSDictionary<__covariant K,__covariant V>:NSObject @end
@interface NSSet<__covariant T>:NSObject
@property(readonly) NSArray<T>* allObjects;
@property(readonly) NSUInteger count;
@end
@interface NSBundle:NSObject
+ (instancetype)mainBundle;
@property(readonly) NSString *bundlePath;
@end
@interface NSUserDefaults:NSObject
+ (instancetype)standardUserDefaults;
- (BOOL)boolForKey:(NSString*)s;
- (NSInteger)integerForKey:(NSString*)s;
- (id)objectForKey:(NSString*)s;
- (void)setBool:(BOOL)v forKey:(NSString*)key;
- (void)setInteger:(NSInteger)v forKey:(NSString*)key;
@end
@interface NSURL:NSObject
+ (instancetype)fileURLWithPath:(NSString*)path;
@property(readonly) NSString *path;
@end
@interface NSRunLoop:NSObject
+ (instancetype)mainRunLoop;
@end
extern NSString *const NSRunLoopCommonModes;
extern NSString *NSHomeDirectory(void);
@interface CALayer:NSObject
@property CGFloat cornerRadius,borderWidth;
@property CGColorRef borderColor,shadowColor;
@property float shadowOpacity;
@property CGFloat shadowRadius;
@property CGSize shadowOffset;
@property(copy) NSString *magnificationFilter,*minificationFilter;
@property(strong) id contents;
@property CGFloat contentsScale;
@property(getter=isOpaque) BOOL opaque;
@end
@interface CATransaction:NSObject
+ (void)begin;
+ (void)commit;
+ (void)setDisableActions:(BOOL)flag;
@end
@interface CADisplayLink:NSObject
+ (CADisplayLink*)displayLinkWithTarget:(id)t selector:(SEL)s;
- (void)addToRunLoop:(NSRunLoop*)loop forMode:(NSString*)mode;
- (void)invalidate;
@property NSInteger preferredFramesPerSecond;
@property(getter=isPaused) BOOL paused;
@property(readonly) double timestamp;
@end
@interface UIColor:NSObject
+ (UIColor*)colorWithWhite:(CGFloat)white alpha:(CGFloat)a;
+ (UIColor*)colorWithRed:(CGFloat)r green:(CGFloat)g blue:(CGFloat)b alpha:(CGFloat)a;
+ (UIColor*)clearColor;
+ (UIColor*)whiteColor;
+ (UIColor*)blackColor;
@property(readonly) CGColorRef CGColor;
@end
@interface UIFont:NSObject
+ (instancetype)systemFontOfSize:(CGFloat)size weight:(CGFloat)weight;
@end
@interface UIImage:NSObject
+ (UIImage*)systemImageNamed:(NSString*)name;
+ (UIImage*)imageNamed:(NSString*)name;
@end
@interface UIEvent:NSObject
@property(readonly) NSTimeInterval timestamp;
@property(readonly) NSSet<UITouch*> *allTouches;
@end
@interface UITouch:NSObject
- (CGPoint)locationInView:(UIView*)v;
@property(readonly) NSInteger phase;
@property(readonly) UIView *view;
@end
@interface UIGestureRecognizer:NSObject
- (instancetype)initWithTarget:(id)t action:(SEL)sel;
- (CGPoint)locationInView:(UIView*)v;
@property(readonly) NSInteger state;
@property BOOL cancelsTouchesInView;
@end
@interface UIHoverGestureRecognizer:UIGestureRecognizer @end
@interface UIResponder:NSObject
- (void)touchesBegan:(NSSet<UITouch*>*)touches withEvent:(UIEvent*)event;
- (void)touchesMoved:(NSSet<UITouch*>*)touches withEvent:(UIEvent*)event;
- (void)touchesEnded:(NSSet<UITouch*>*)touches withEvent:(UIEvent*)event;
- (void)touchesCancelled:(NSSet<UITouch*>*)touches withEvent:(UIEvent*)event;
@end
@interface UIView:UIResponder
- (instancetype)initWithFrame:(CGRect)frame;
- (void)addSubview:(UIView*)view;
- (void)removeFromSuperview;
- (void)addGestureRecognizer:(UIGestureRecognizer*)g;
- (void)setNeedsLayout;
- (void)layoutIfNeeded;
- (void)layoutSubviews;
- (void)safeAreaInsetsDidChange;
@property CGRect frame,bounds;
@property CGPoint center;
@property CGFloat alpha;
@property(getter=isHidden) BOOL hidden;
@property(getter=isUserInteractionEnabled) BOOL userInteractionEnabled;
@property(getter=isMultipleTouchEnabled) BOOL multipleTouchEnabled;
@property(getter=isOpaque) BOOL opaque;
@property BOOL clipsToBounds;
@property NSInteger tag,contentMode;
@property(strong) UIColor *backgroundColor,*tintColor;
@property(copy) NSString *accessibilityLabel,*accessibilityHint;
@property(readonly) CALayer *layer;
@property(readonly) UIEdgeInsets safeAreaInsets;
@property(readonly) UIView *superview;
@end
@interface UILabel:UIView
@property(copy) NSString *text;
@property(strong) UIColor *textColor;
@property(strong) UIFont *font;
@property NSInteger textAlignment,numberOfLines;
@property BOOL adjustsFontSizeToFitWidth;
@property CGFloat minimumScaleFactor;
@end
enum { UIControlEventTouchDragExit=1<<5 };
@interface UIControl:UIView
- (void)addTarget:(id)t action:(SEL)s forControlEvents:(NSUInteger)e;
@property(getter=isEnabled) BOOL enabled;
@property(getter=isSelected) BOOL selected;
@end
@interface UIButton:UIControl
+ (instancetype)buttonWithType:(NSInteger)t;
- (void)setTitle:(NSString*)title forState:(NSUInteger)state;
- (void)setTitleColor:(UIColor*)color forState:(NSUInteger)state;
- (void)setImage:(UIImage*)image forState:(NSUInteger)state;
@property(readonly) UILabel *titleLabel;
@end
@interface UITextField:UIControl
@property(copy) NSString *text,*placeholder;
@property NSInteger autocorrectionType;
@end
@interface UISlider:UIControl
@property float minimumValue,maximumValue,value;
@property(strong) UIColor *minimumTrackTintColor;
@end
@interface UISegmentedControl:UIControl
- (instancetype)initWithItems:(NSArray*)items;
@property NSInteger selectedSegmentIndex;
@property(strong) UIColor *selectedSegmentTintColor;
@end
@interface UIScrollView:UIView
@property CGSize contentSize;
@property BOOL showsVerticalScrollIndicator;
@property NSInteger contentInsetAdjustmentBehavior;
@end
@interface UIPopoverPresentationController:NSObject
@property(weak) UIView *sourceView;
@property CGRect sourceRect;
@property NSUInteger permittedArrowDirections;
@end
@interface UIViewController:UIResponder
@property(strong) UIView *view;
@property(readonly) UIViewController *presentedViewController;
@property(readonly) UIPopoverPresentationController *popoverPresentationController;
@property NSInteger modalPresentationStyle,overrideUserInterfaceStyle;
- (void)presentViewController:(UIViewController*)vc animated:(BOOL)animated completion:(void(^)(void))completion;
- (void)dismissViewControllerAnimated:(BOOL)flag completion:(void(^)(void))completion;
- (void)viewDidLoad;
- (void)viewDidLayoutSubviews;
- (void)didReceiveMemoryWarning;
- (BOOL)prefersStatusBarHidden;
- (BOOL)prefersHomeIndicatorAutoHidden;
@end
@interface UIAlertAction:NSObject
+ (instancetype)actionWithTitle:(NSString*)s style:(NSInteger)style handler:(void(^)(UIAlertAction*))handler;
@end
@interface UIAlertController:UIViewController
+ (instancetype)alertControllerWithTitle:(NSString*)title message:(NSString*)message preferredStyle:(NSInteger)style;
- (void)addAction:(UIAlertAction*)action;
- (void)addTextFieldWithConfigurationHandler:(void(^)(UITextField*))callback;
@property(readonly) NSArray<UITextField*> *textFields;
@end
@interface UIActivityViewController:UIViewController
- (instancetype)initWithActivityItems:(NSArray*)items applicationActivities:(NSArray*)apps;
@end
@interface UTType:NSObject @end
extern UTType *const UTTypeZIP;
@protocol UIDocumentPickerDelegate @end
@interface UIDocumentPickerViewController:UIViewController
- (instancetype)initForOpeningContentTypes:(NSArray<UTType*>*)types asCopy:(BOOL)copy;
@property(weak) id<UIDocumentPickerDelegate> delegate;
@property BOOL allowsMultipleSelection;
@end
@interface UISceneSession:NSObject @end
@interface UISceneConnectionOptions:NSObject @end
@interface UIScene:UIResponder @end
@interface UIWindowScene:UIScene @end
@interface UIWindow:UIView
- (instancetype)initWithWindowScene:(UIWindowScene*)scene;
- (void)makeKeyAndVisible;
@property(strong) UIViewController *rootViewController;
@end
@interface UIApplication:UIResponder
+ (instancetype)sharedApplication;
@property(getter=isIdleTimerDisabled) BOOL idleTimerDisabled;
@end
@protocol UIApplicationDelegate @end
@protocol UIWindowSceneDelegate @end
extern int UIApplicationMain(int,char **,NSString*,NSString*);
enum {UIControlStateNormal=0, UIControlStateHighlighted=1, UIControlEventTouchUpInside=1<<6, UIControlEventTouchDown=1, UIControlEventTouchUpOutside=1<<7, UIControlEventTouchCancel=1<<8, UIControlEventValueChanged=1<<12,UIButtonTypeCustom=0,UIButtonTypeSystem=1,UIAlertControllerStyleAlert=1,UIAlertActionStyleDefault=0,UIAlertActionStyleCancel=1,UIAlertActionStyleDestructive=2,UIUserInterfaceStyleDark=2,NSTextAlignmentCenter=1,NSTextAlignmentRight=2,UITouchPhaseEnded=3,UITouchPhaseCancelled=4,UIGestureRecognizerStateEnded=3,UIGestureRecognizerStateCancelled=4,UITextAutocorrectionTypeNo=1,UIScrollViewContentInsetAdjustmentNever=2,UIModalPresentationFullScreen=0};

typedef struct {double mSampleRate;UInt32 mFormatID,mFormatFlags,mBytesPerPacket,mFramesPerPacket,mBytesPerFrame,mChannelsPerFrame,mBitsPerChannel,mReserved;} AudioStreamBasicDescription;
typedef struct AudioQueueBuffer { const UInt32 mAudioDataBytesCapacity; void *const mAudioData; UInt32 mAudioDataByteSize; void *mUserData; const UInt32 mPacketDescriptionCapacity; void *const mPacketDescriptions; UInt32 mPacketDescriptionCount; } AudioQueueBuffer;
typedef AudioQueueBuffer *AudioQueueBufferRef;
typedef struct OpaqueAudioQueue *AudioQueueRef;
typedef void (*AudioQueueOutputCallback)(void*,AudioQueueRef,AudioQueueBufferRef);
extern OSStatus AudioQueueNewOutput(const AudioStreamBasicDescription*,AudioQueueOutputCallback,void*,void*,void*,UInt32,AudioQueueRef*);
extern OSStatus AudioQueueAllocateBuffer(AudioQueueRef,UInt32,AudioQueueBufferRef*);
extern OSStatus AudioQueueEnqueueBuffer(AudioQueueRef,AudioQueueBufferRef,UInt32,const void*);
extern OSStatus AudioQueueStart(AudioQueueRef,const void*);
extern OSStatus AudioQueuePause(AudioQueueRef);
extern OSStatus AudioQueueDispose(AudioQueueRef,unsigned char);
enum {kAudioFormatLinearPCM=0x6c70636d,kAudioFormatFlagIsFloat=1,kAudioFormatFlagIsPacked=8};
#endif
