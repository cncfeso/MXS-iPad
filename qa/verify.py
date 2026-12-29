"""Verify a fresh MXS.ipa. Optionally compare its resources to a local ZIP or IPA."""
from pathlib import Path, PurePosixPath
import argparse, hashlib, plistlib, stat, struct, zipfile
import lief
import sys
from contextlib import nullcontext
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from assets import MANIFEST, source_prefix

def digest(f):
    return hashlib.file_digest(f,'sha256').digest()

def sha(path):
    with path.open('rb') as f:
        return digest(f).hex()

def check_seal(mach, data, bundle, meta, resources):
    # Verify the complete local ad hoc CodeDirectory, including Info,
    # the requirement set and the resource manifest. No device provisioning.
    sig = bytes(mach.code_signature.content)
    magic,total,n = struct.unpack_from('>III',sig)
    assert magic==0xfade0cc0 and total<=len(sig)
    blobs={}
    for i in range(n):
        slot,offset=struct.unpack_from('>II',sig,12+i*8)
        span=struct.unpack_from('>I',sig,offset+4)[0]
        assert span+offset<=total
        blobs[slot]=sig[offset:offset+span]
    cd=blobs[0]
    magic,length,version,flags,hashoff,ident,special,count,limit,sz,alg,platform,exp=struct.unpack_from('>9I4B',cd)
    assert magic==0xfade0c02 and length==len(cd) and flags&2 and alg==2 and sz==32
    assert cd[ident:].split(b'\0')[0].decode()==bundle
    assert limit==mach.code_signature.data_offset and special>=3
    assert count==(limit+(1<<exp)-1)//(1<<exp)
    for i,b in [(1, meta), (2, blobs[2]), (3,resources)]:
        assert cd[hashoff-i*sz:hashoff-i*sz+sz]==hashlib.sha256(b).digest()
    for i in range(count):
        block=data[i<<exp:min((i+1)<<exp,limit)]
        assert cd[hashoff+i*sz:hashoff+(i+1)*sz]==hashlib.sha256(block).digest()
    print('CodeDirectory:',count,'pages verified with SHA-256, ad hoc only,',bundle)

def check_mach(data, meta, manifest, info):
    fat=lief.MachO.parse(data)
    assert fat and len(fat)==1
    m=fat.at(0)
    assert m.header.cpu_type.name=='ARM64' and m.header.file_type.name=='EXECUTE'
    assert m.build_version.platform.name=='IOS' and m.build_version.minos==[15,0,0]
    assert m.has_code_signature and m.has_main_command
    assert all(s.file_offset%16384==0 and s.virtual_address%16384==0 for s in m.segments)
    assert m.get_section('__objc_classlist').size==32
    assert all(x+b'\0' in data for x in (b'MXScene',b'MXApp',b'MXController',b'MXSurface'))
    names=set(bytes(m.get_section('__objc_methname').content).split(b'\0'))
    assert b'isHidden' in names and b'hidden' not in names
    assert {b'scene:willConnectToSession:options:',b'sceneDidBecomeActive:',b'setRootViewController:',b'frame:',b'hover:'}<=names
    assert {b'advanceTouch:',b'beginConfirm',b'endConfirm',b'cancelConfirm',b'touchesCancelled:withEvent:',b'timestamp'}<=names
    assert {b'beginBack',b'endBack',b'cancelBack'}<=names
    assert b'mx_page_list' in data and b'mx_album_exit' in data
    assert r'\f[12]EXIT 长按此处返回'.encode('utf-8') in data
    # Gameplay captions belong to CommonEvent.dat, not to the player binary.
    for label in ('去海边！','大冒险啦！','去讨伐！','超级冒险啦！','讨伐委托'):
        assert label.encode('utf-8') not in data,label
    libs=list(m.libraries)
    assert len(libs)==9 and all(l.name.startswith(('/System/Library/Frameworks/','/usr/lib/')) for l in libs)
    assert all(0<x.library_ordinal<=len(libs) for x in m.bindings)
    assert not any(x in data for x in [b'\\Desktop\\', b'\\AppData\\Local\\',b'C:\\Users\\'])
    print('Mach-O: arm64, iOS 15+,',len(libs),'system libraries,',len(list(m.bindings)),'bindings')
    check_seal(m,data,info['CFBundleIdentifier'],meta,manifest)

def check(args):
    if not __debug__:
        raise SystemExit("Run without python -O")
    prefix='Payload/MXS.app/'
    origin=zipfile.ZipFile(args.original) if args.original else nullcontext()
    with zipfile.ZipFile(args.ipa) as z, origin as raw:
        base=source_prefix(raw) if raw else ""
        names=z.namelist()
        assert len(set(names))==len(names)
        for name in names:
            assert name=='Payload/' or name.startswith(prefix)
            assert '\\' not in name and ':' not in name and '..' not in PurePosixPath(name).parts
            assert not stat.S_ISLNK(z.getinfo(name).external_attr>>16)
        assert z.testzip() is None
        files={f[len(prefix):] for f in names if not f.endswith('/')}
        dirs={n for n in names if n.endswith('/')}
        assert dirs=={'Payload/',prefix,prefix+'Game/',prefix+'Game/Data/',prefix+'_CodeSignature/'}
        assert 'embedded.mobileprovision' not in files
        assert not z.comment and all(not f.comment and not f.extra for f in z.infolist())
        assert not any(part.lower() in ('save','backups','documents') or
                       part.lower().endswith(('.sav','.pictures','.zip','.p12','.mobileprovision'))
                       for n in names for part in PurePosixPath(n).parts)
        meta=z.read(prefix+'Info.plist')
        info=plistlib.loads(meta)
        assert info['CFBundleExecutable']=='MXS' and info['CFBundleDisplayName']=='妹相随'
        assert info['CFBundleIdentifier']=='app.mxs.pocket.fresh'
        assert info['CFBundleVersion']=='8' and info['CFBundleShortVersionString']=='1.6.1'
        assert info['UIDeviceFamily']==[1,2] and info['UIRequiresFullScreen']
        assert info['MinimumOSVersion']=='15.0' and info['UIRequiredDeviceCapabilities']==['arm64']
        assert info['UIApplicationSceneManifest']['UISceneConfigurations']['UIWindowSceneSessionRoleApplication'][0]['UISceneDelegateClassName']=='MXScene'
        for k in ('UISupportedInterfaceOrientations','UISupportedInterfaceOrientations~ipad'):
            assert set(info[k])=={'UIInterfaceOrientationLandscapeLeft','UIInterfaceOrientationLandscapeRight'}
        assert z.getinfo(prefix+'MXS').external_attr>>16 & 0o111==0o111
        icons=[f for f in files if f.startswith('Icon') and f.endswith('.png')]
        assert len(icons)==11
        for f in icons:
            d=z.read(prefix+f)
            width,height,depth,color=struct.unpack_from('>IIBB',d,16)
            assert width==height and color==2 and depth==8
        manifest=z.read(prefix+'_CodeSignature/CodeResources')
        entries=plistlib.loads(manifest)['files2']
        assert set(entries)==files-{'MXS','Info.plist','PkgInfo','_CodeSignature/CodeResources'}
        check_mach(z.read(prefix+'MXS'),meta,manifest,info)
        game=[f for f in entries if f.startswith('Game/')]
        assert set(game)=={'Game/'+n for n in MANIFEST}
        assert set(entries)==set(game)|set(icons)|{'Acknowledgements.txt'}
        assert len(files)==49 and len(entries)==45
        for f,record in entries.items():
            with z.open(prefix+f) as stream:
                actual=digest(stream)
            assert actual==record['hash2'],f
            if f in game:
                assert actual.hex()==MANIFEST[f[5:]],f
                if raw:
                    with raw.open(base+f[5:]) as stream:
                        assert digest(stream)==actual,f
        print('Archive: CRC OK,',len(files),'files,',len(entries),'sealed resources,',len(game),'game files, zero saved games, zero system saves')
        if args.game_out:
            args.game_out.mkdir(parents=True,exist_ok=False)
            for f in game:
                z.extract(prefix+f,args.game_out)
    print('PASS',args.ipa.name,args.ipa.stat().st_size,'bytes, SHA-256',sha(args.ipa))

if __name__=='__main__':
    a=argparse.ArgumentParser()
    a.add_argument('ipa',type=Path)
    a.add_argument('original',nargs='?',type=Path)
    a.add_argument('--game-out',type=Path)
    check(a.parse_args())
