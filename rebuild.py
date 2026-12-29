"""Rebuild a clean, save-free IPA from the supplied local archive on Windows. See README.md."""
from pathlib import Path
from tempfile import TemporaryDirectory
import os, shutil, subprocess, sys

project=Path(__file__).resolve().parent
if __name__=='__main__':
    if not __debug__:
        raise SystemExit("Verification requires Python without optimization")
    if sys.platform!='win32' or len(sys.argv)!=3:
        raise SystemExit('Windows: python rebuild.py source.zip-or-ipa new-output.ipa')
    source,dest=(Path(arg).resolve() for arg in sys.argv[1:])
    if not source.is_file() or dest.suffix.lower()!='.ipa' or dest.exists() or not dest.parent.is_dir():
        raise SystemExit('Select the input ZIP or IPA and an unused .ipa filename in an existing folder.')
    signer=os.environ.get('MXS_RCODESIGN') or shutil.which('rcodesign')
    if not signer or not Path(signer).is_file():
        raise SystemExit('Set MXS_RCODESIGN to the full path of rcodesign.exe.')
    with TemporaryDirectory(prefix='MXS-') as root:
        w=Path(root)
        built=w/'out/Payload/MXS.app'
        candidate=w/'MXS.ipa'
        env=os.environ.copy()
        env.update(MXS_BUILD=root,MXS_RCODESIGN=str(Path(signer).resolve()),PYTHONUTF8='1')
        env.setdefault('CARGO_HOME',str(Path.home()/'.cargo'))
        env.setdefault('CARGO_TARGET_DIR',str(w/'target'))
        env.setdefault('CARGO_BUILD_JOBS','5')
        # Cargo's encoded form handles spaces in a path. Apply to iOS builds only.
        if 'CARGO_TARGET_AARCH64_APPLE_IOS_RUSTFLAGS' not in env:
            env['CARGO_ENCODED_RUSTFLAGS']='\x1f'.join(
                f'--remap-path-prefix={p}={r}' for p,r in [
                    (Path.home(),'/mobile'),(Path(env['CARGO_HOME']),'/deps'),
                    (Path(env['CARGO_TARGET_DIR']),'/target'),(project,'/game'),(w,'/build')])
        def run(*cmd):
            subprocess.run(cmd,check=True,cwd=project,env=env)
        run(sys.executable,'assets.py',source,built)
        run('cargo','build','--target','aarch64-apple-ios','--release','--locked','--lib')
        run(sys.executable,'link.py')
        run(sys.executable,'pack.py',built,candidate)
        run(sys.executable,'qa/verify.py',candidate,source)
        with candidate.open('rb') as f,dest.open('xb') as out:
            shutil.copyfileobj(f,out,2**20)
        print('Built and checked:',dest)
