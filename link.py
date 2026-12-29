"""Link an arm64 executable with the system frameworks on the target iOS device.
Uses text-only public symbol declarations. No dynamic lookup or embedded libraries.
For the platform toolchains and inputs see README.md."""
import os,pathlib,sys,subprocess,re,shutil
P=pathlib.Path
root=P(__file__).resolve().parent
work=P(os.environ.get('MXS_BUILD',str(P(os.environ['CARGO_HOME']).parent)))
target=P(os.environ['CARGO_TARGET_DIR'])
app=work/'out/Payload/MXS.app'
app.mkdir(exist_ok=True,parents=True)
stubs=work/'interfaces'
stubs.mkdir(exist_ok=True)
compiler=P(shutil.which('zig') or '')
if not compiler.is_file():
    import ziglang
    compiler=P(ziglang.__file__).parent/'zig.exe'
sysroot=P(subprocess.check_output(['rustc','--print','sysroot'],text=True).strip())
ld=sysroot/'lib/rustlib/x86_64-pc-windows-msvc/bin/rust-lld.exe'
def stub(name, symbols,classes='',ver='1',compat='1'):
    if not name.startswith('/'):
        name='/System/Library/Frameworks/'+name+'.framework/'+name
    f=stubs/(P(name).name+'.tbd')
    names=set(symbols.split())
    for cls in classes.split():
        names.add('_OBJC_CLASS_$_'+cls)
        names.add('_OBJC_METACLASS_$_'+cls)
    s="""--- !tapi-tbd
tbd-version: 4
targets: [ arm64-ios ]
install-name: '%s'
current-version: %s
compatibility-version: %s
exports:
  - targets: [ arm64-ios ]
    symbols: [ %s ]
...
"""%(name,ver,compat,', '.join("'"+x+"'" for x in sorted(names)))
    f.write_text(s,'utf-8')
    return f
# Standard Apple libc, libm, dispatch and pthread ABI used by the Swift-free Rust runtime.
system="""_CCRandomGenerateBytes __Unwind_Backtrace __Unwind_GetDataRelBase __Unwind_GetIP __Unwind_GetIPInfo
__Unwind_GetLanguageSpecificData __Unwind_GetRegionStart __Unwind_GetTextRelBase __Unwind_Resume
__Unwind_SetGR __Unwind_SetIP ___error ___exp10f ___sincos_stret ___sincosf_stret
__dyld_get_image_header __dyld_get_image_name __dyld_get_image_vmaddr_slide __dyld_image_count
__tlv_atexit __tlv_bootstrap _abort _acosf _atan2 _atanf _bzero _calloc _chmod _clock_gettime
_close _closedir _copyfile_state_alloc _copyfile_state_free _copyfile_state_get _cos _cosf
_dirfd _dispatch_release _dispatch_semaphore_create _dispatch_semaphore_signal _dispatch_semaphore_wait
_dispatch_time _exp _exp2 _exp2f _expf _fchmod _fclonefileat _fcntl _fcopyfile _fdopendir _fmod _fmodf
_free _fstat _fstatat _getcwd _getenv _hypotf _ldexpf _log10f _lseek _lstat _malloc _memcmp _memcpy
_memmove _memset _memset_pattern16 _mkdir _mmap _munmap _open _openat _opendir _posix_memalign
_pow _powf _pread _pthread_attr_destroy _pthread_attr_init _pthread_attr_setstacksize _pthread_cond_broadcast
_pthread_cond_destroy _pthread_cond_signal _pthread_cond_wait _pthread_create _pthread_detach _pthread_join
_pthread_mutex_destroy _pthread_mutex_init _pthread_mutex_lock _pthread_mutex_trylock _pthread_mutex_unlock
_pthread_mutexattr_destroy _pthread_mutexattr_init _pthread_mutexattr_settype _pthread_setname_np _pthread_threadid_np
_read _readdir _readv _realloc _realpath$DARWIN_EXTSN _rename _sched_yield _sin _sinf _stat _strerror_r _strlen
_sysconf _sysctlbyname _tanf _unlink _unlinkat _write _writev __Block_object_assign __Block_object_dispose
__NSConcreteStackBlock __NSConcreteGlobalBlock dyld_stub_binder ___stack_chk_guard ___stack_chk_fail _sqrt
_memchr _rmdir _renameat _readlink _fsync _ftruncate _access _strnlen _gettimeofday _arc4random_buf"""
darwin=(compiler.parent/'lib/libc/darwin/libSystem.tbd').read_text('utf-8')
miss=[s for s in system.split() if s not in darwin]
if miss:raise SystemExit('Unknown Darwin symbols '+str(miss))
libs=[
stub('/usr/lib/libSystem.B.dylib',system,ver='1319'),
stub('/usr/lib/libobjc.A.dylib',"""___objc_personality_v0 __objc_empty_cache
_objc_alloc _objc_alloc_init _objc_autoreleasePoolPop _objc_autoreleasePoolPush _objc_autoreleaseReturnValue _objc_copyWeak
_objc_destroyWeak _objc_getProperty _objc_initWeak _objc_loadWeakRetained _objc_msgSend _objc_msgSendSuper2 _objc_release
_objc_retain _objc_retainAutoreleasedReturnValue _objc_setProperty_atomic _objc_setProperty_nonatomic _objc_storeStrong
_objc_storeWeak _objc_retainBlock _objc_retainAutoreleaseReturnValue""",ver='228'),
stub('CoreFoundation','___CFConstantStringClassReference'),
stub('Foundation','_NSHomeDirectory _NSRunLoopCommonModes','NSObject NSArray NSBundle NSRunLoop NSString NSURL NSUserDefaults'),
stub('UIKit','_UIApplicationMain',"""UIActivityViewController UIAlertAction UIAlertController UIApplication UIButton
UIColor UIDocumentPickerViewController UIFont UIHoverGestureRecognizer UIImage UILabel UIResponder UIScrollView
UISegmentedControl UISlider UIView UIViewController UIWindow UIWindowScene"""),
stub('QuartzCore','','CADisplayLink CATransaction'),
stub('UniformTypeIdentifiers','_UTTypeZIP'),
stub('CoreGraphics','_CGColorSpaceCreateDeviceRGB _CGColorSpaceRelease _CGDataProviderCreateWithData _CGDataProviderRelease _CGImageCreate _CGImageRelease'),
stub('AudioToolbox','_AudioQueueAllocateBuffer _AudioQueueDispose _AudioQueueEnqueueBuffer _AudioQueueNewOutput _AudioQueuePause _AudioQueueStart')]
subprocess.run([compiler,'cc','-target','aarch64-ios.15.0','-fobjc-arc','-fblocks','-O2','-Wall','-Wextra','-Wno-unused-parameter','-Werror','-fvisibility=hidden','-fno-objc-arc-exceptions','-c',root/'ios/Game.m','-o',work/'game.o'],check=True)
subprocess.run([ld,'-flavor','darwin','-arch','arm64','-platform_version','ios','15.0','18.0','-pie','-dead_strip','-x','-S','-no_fixup_chains','-adhoc_codesign','-headerpad','0x3000','-o',app/'MXS',work/'game.o',target/'aarch64-apple-ios/release/libmxs.a',*libs],check=True)
print('iOS executable', (app/'MXS').stat().st_size, 'bytes')
