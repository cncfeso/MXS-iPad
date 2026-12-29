"""Package the self-contained arm64 application. Signing for a device is separate."""
from pathlib import Path
import os,sys,subprocess,zipfile,shutil,plistlib,stat,hashlib,io,tomllib
import resvg_py
from assets import check_tree
base=Path(__file__).resolve().parent
app=Path(sys.argv[1]).resolve()
dest=Path(sys.argv[2]).resolve()
assert app.name=='MXS.app' and app.parent.name=='Payload'
assert (app/'Game/Data/BasicData.wolf').is_file() and (app/'MXS').stat().st_size>3000000
check_tree(app/'Game')
if {p.name for p in app.iterdir()} != {'Game','MXS'}:
    raise SystemExit("Expected a clean application staging directory")
icon_assets={'Icon20@2x':40,'Icon20@3x':60,'Icon29@2x':58,'Icon29@3x':87,'Icon40@2x':80,'Icon40@3x':120,
             'Icon60@2x':120,'Icon60@3x':180,'Icon76':76,'Icon76@2x':152,'Icon83.5@2x':167}
for icon,side in icon_assets.items():
    data=resvg_py.svg_to_bytes(svg_path=str(base/'ios/Icon.svg'),width=side,height=side,skip_system_fonts=True)
    # Lossless PNG RGB output for legacy CFBundleIconFiles.
    subprocess.run(['ffmpeg','-loglevel','error','-y','-i','pipe:0','-pix_fmt','rgb24','-frames:v','1',str(app/(icon+'.png'))],input=data,check=True)
phone=['Icon20','Icon29','Icon40','Icon60']
tablet=phone+['Icon76','Icon83.5']
def icons(names):
    return dict(CFBundlePrimaryIcon=dict(CFBundleIconFiles=names,UIPrerenderedIcon=True))
orients=['UIInterfaceOrientationLandscapeLeft','UIInterfaceOrientationLandscapeRight']
info=dict(CFBundleExecutable='MXS', CFBundleDisplayName='妹相随', CFBundleName='MXS', CFBundlePackageType='APPL',
          CFBundleIdentifier='app.mxs.pocket.fresh',CFBundleVersion='8',CFBundleShortVersionString='1.6.1',
          CFBundleDevelopmentRegion='zh-Hans',CFBundleLocalizations=['zh-Hans'],CFBundleInfoDictionaryVersion='6.0',
          CFBundleIcons=icons(phone),CFBundleIconFiles=tablet,CFBundleSupportedPlatforms=['iPhoneOS'],
          LSRequiresIPhoneOS=True,MinimumOSVersion='15.0',UIDeviceFamily=[1,2],UIRequiredDeviceCapabilities=['arm64'],
          UIRequiresFullScreen=True,UIStatusBarHidden=True,UIViewControllerBasedStatusBarAppearance=True,
          UIUserInterfaceStyle='Dark',UIApplicationSupportsIndirectInputEvents=True,UILaunchScreen={},
          UISupportedInterfaceOrientations=orients,UIFileSharingEnabled=True,LSSupportsOpeningDocumentsInPlace=True,
          UIApplicationSceneManifest=dict(UIApplicationSupportsMultipleScenes=False,
              UISceneConfigurations=dict(UIWindowSceneSessionRoleApplication=[
                   dict(UISceneConfigurationName='Game',UISceneClassName='UIWindowScene',UISceneDelegateClassName='MXScene') ])))
info['UISupportedInterfaceOrientations~ipad']=orients
info['CFBundleIcons~ipad']=icons(tablet)
(app/'Info.plist').write_bytes(plistlib.dumps(info,fmt=plistlib.FMT_XML,sort_keys=True))
(app/'PkgInfo').write_bytes(b'APPL????')
# Retain engine and dependency licensing notices in the bundle.
notes=['MXS 1.6.1   •   Fresh start\nEasyWolf from https://github.com/Mysterken/EasyWolf\nRevision 32bda6f18cc5005782feaaa236f1889e46141be3\nChanges include an external audio device, sustained mouse input, touch controls and a localized legend for the album, data-driven menu captions, swipe and key paging in the save list, legacy map support, scoped picture path fallbacks and adjusted glyph outlines. Game data is supplied locally and remains separate from the runtime.',
        (base/'vendor/LICENSE-MIT').read_text('utf-8'),(base/'vendor/LICENSE-APACHE').read_text('utf-8'),(base/'vendor/CREDITS.md').read_text('utf-8'),
        (base/'vendor/crates/wolf-ui/fonts/OFL.txt').read_text('utf-8')]
cargo=Path(os.environ.get('CARGO_HOME',Path.home()/'.cargo'))
for pkg in tomllib.loads((base/'Cargo.lock').read_text('utf-8'))['package']:
    if not pkg.get('source','').startswith('registry+'):continue
    name=str(pkg['name']+'-'+pkg['version'])
    root=next((cargo/'registry/src').glob('*/'+name),None)
    if not root:continue
    desc=tomllib.loads((root/'Cargo.toml').read_text('utf-8'))['package']
    notes.append(name+'   '+desc.get('license','')+'   '+desc.get('repository',''))
    for file in sorted(root.iterdir()):
        if file.is_file() and file.name.upper().startswith(('LICENSE','NOTICE','COPYING')) and file.stat().st_size<102400:
            notes.append(file.read_text('utf-8',errors='replace'))
(app/'Acknowledgements.txt').write_text('\n\n'.join(notes),'utf-8')
if os.environ.get('MXS_RCODESIGN'):
    # Resource seal and ad-hoc CodeDirectory only. An Apple provisioning
    # profile and the account holder's signing step are still required.
    subprocess.run([os.environ['MXS_RCODESIGN'],'sign',str(app)],check=True)
def pack():
    tmp=dest.with_suffix('.ipa.partial')
    with zipfile.ZipFile(tmp,'w',allowZip64=False) as z:
        for d in [app.parent,app,*sorted(f for f in app.rglob('*') if f.is_dir())]:
            name=d.relative_to(app.parent.parent).as_posix()+'/'
            info=zipfile.ZipInfo(name,(2026,12,28,0,0,0))
            info.create_system=3;info.external_attr=((stat.S_IFDIR|0o755)<<16)|0x10
            z.writestr(info,b'')
        for path in sorted(f for f in app.rglob('*') if f.is_file()):
            name=path.relative_to(app.parent.parent).as_posix()
            info=zipfile.ZipInfo(name,(2026,12,28,0,0,0));info.create_system=3
            info.external_attr=(stat.S_IFREG | (0o755 if path.name=='MXS' else 0o644))<<16
            info.compress_type=zipfile.ZIP_STORED if path.suffix.lower() in ['.wolf','.png'] else zipfile.ZIP_DEFLATED
            with path.open('rb') as src,z.open(info,'w') as out:shutil.copyfileobj(src,out,1024*1024)
    with zipfile.ZipFile(tmp) as z:
        assert z.testzip() is None
    os.replace(tmp,dest)
    print(dest.name,dest.stat().st_size, 'bytes')
    with dest.open('rb') as f:print(hashlib.file_digest(f,'sha256').hexdigest())
pack()
