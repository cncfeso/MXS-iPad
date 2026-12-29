"""Prepare only the four native EasyWolf libraries. No game downloads."""
import os, sys, zipfile, pathlib, shutil, hashlib, urllib.request
base=pathlib.Path(__file__).resolve().parent
commit='32bda6f18cc5005782feaaa236f1889e46141be3'
expected='680ce3dd2ba8231b8677890d16b6ff4baf7a70905cb9f93d6201d54d3e34def5'
archive=pathlib.Path(sys.argv[1]) if len(sys.argv)>1 else base/'EasyWolf-source.zip'
if not archive.exists():
    urllib.request.urlretrieve('https://codeload.github.com/Mysterken/EasyWolf/zip/'+commit,archive)
if hashlib.sha256(archive.read_bytes()).hexdigest()!=expected:
    raise RuntimeError('EasyWolf source hash mismatch')
vendor=base/'vendor'
with zipfile.ZipFile(archive) as z:
    for x in z.infolist():
        if x.is_dir():continue
        key='/'.join(x.filename.split('/')[1:])
        if not key or '..' in key or '\\' in key:continue
        path=pathlib.Path(key)
        if key in ('LICENSE-MIT','LICENSE-APACHE','CREDITS.md','LEGAL.md','Cargo.toml','Cargo.lock') or key.startswith('crates/wolf-ui/fonts/') or (len(path.parts)>2 and path.parts[0]=='crates' and path.parts[1] in ('wolf-core','wolf-host','wolf-parsers','wolf-render') and path.parts[2] in ('src','Cargo.toml','build.rs')):
            p=vendor/path
            assert p.resolve().is_relative_to(vendor.resolve())
            p.parent.mkdir(exist_ok=True,parents=True)
            p.write_bytes(z.read(x))
if not (base/'Cargo.lock').exists():shutil.copyfile(vendor/'Cargo.lock',base/'Cargo.lock')
def change(key,fn):
    file=vendor/key
    file.write_text(fn(file.read_text('utf-8')),encoding='utf-8')
change('Cargo.toml',lambda t:t[:t.index('members =')]+'members = ["crates/wolf-host","crates/wolf-core","crates/wolf-render","crates/wolf-parsers"]\n\n'+t[t.index('[workspace.package]'):t.index('[profile.release]')])
# Core Audio owns the device. Keep the pure Rust decoder and the mixer.
change('crates/wolf-host/Cargo.toml',lambda t:t.replace('"playback", ','').replace('["std", "asm"]','["std"]'))
change('crates/wolf-host/src/native_audio/output.rs',lambda t:t[:t.index('    let mut sink = DeviceSinkBuilder')].replace('DeviceSinkBuilder, ','')+'    Err("Use the external audio mixer".into())\n}\n\n'+t[t.index('/// ' + chr(96) + 'low_latency' + chr(96) + ', or'):])
# At 2x/3x UI resolution the default one-pixel outline becomes too thin on light
# backgrounds. Widen the drawn stroke for large runs, leaving layout intact.
for key,declaration in [('picture/text.rs','painted'),('dialog/message_box.rs','paint')]:
    def draw(t):
        needle='let '+declaration+' = fonts.paint_for(&glyph.style, '
        assert t.count(needle)==1
        i=t.index(needle)
        j=t.index(';',i)+1
        return t[:i]+t[i:j].replace('let ','let mut ',1)+f"""
        if glyph.size >= 26 {{
            if let Some((width, _)) = {declaration}.border.as_mut() {{
                *width = (*width).max(if glyph.size >= 42 {{ 3 }} else {{ 2 }});
            }}
        }}"""+t[j:]
    change('crates/wolf-render/src/'+key,draw)
# A 3072 x 1728 picture uses just over 20 MiB. Allow a repeated picture
# to stay in the bounded cache on large iPads.
change('crates/wolf-render/src/picture/cache.rs',lambda t:t.replace(
    'Self::new(DEFAULT_BUDGET, DEFAULT_MAX_ENTRY)',
    'Self::new(96 << 20, 24 << 20)'))
# Apply our pinned, text-only engine changes. Exact context matching keeps a
# mismatched upstream file from silently losing a hunk. No git prerequisite.
def apply_compat(base_dir, diff):
    import re
    data=diff.splitlines(keepends=True)
    i=0
    while i<len(data):
        source=data[i].rstrip('\n')
        target=data[i+1].rstrip('\n')
        if not target.startswith('+++ b/crates/'):
            raise ValueError(target)
        key=target[6:]
        file=base_dir/key
        if not file.resolve().is_relative_to(base_dir.resolve()) or source not in ('--- a/'+key,'--- /dev/null'):
            raise ValueError(key)
        add=source=='--- /dev/null'
        lines=[] if add else file.read_text('utf8').splitlines(keepends=True)
        i+=2
        at=0
        output=[]
        while i<len(data) and data[i].startswith('@@ '):
            hunk=re.fullmatch(r'@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@\n',data[i])
            if not hunk:raise ValueError(data[i])
            start,n_before,_,n_after=(int(s or '1') for s in hunk.groups())
            start=max(0,start-1)
            i+=1
            if start<at or start>len(lines):raise ValueError(key)
            output+=lines[at:start]
            old=[];new=[]
            while i<len(data) and not data[i].startswith(('--- ','@@ ')):
                op=data[i][0]
                if op not in ' +-':raise ValueError(data[i])
                if op in ' -':old.append(data[i][1:])
                if op in ' +':new.append(data[i][1:])
                i+=1
            if len(old)!=n_before or len(new)!=n_after or lines[start:start+n_before]!=old:
                raise RuntimeError(f"Source mismatch in {key} at {start+1}")
            output+=new
            at=start+n_before
        result=''.join(output+lines[at:])
        if add and file.exists() and file.read_text('utf8')!=result:
            raise RuntimeError(f"Keep modified local file {key}")
        file.parent.mkdir(parents=True,exist_ok=True)
        file.write_text(result,encoding='utf8',newline='\n')
apply_compat(vendor,(base/'compat.patch').read_text('utf8'))
# Localize the original album's right-button legend for touch.
def album_label(t):
    before='        Ok(data) => CommonEvents::new(&data.events),'
    assert t.count(before)==1
    return t.replace(before,r'''        Ok(mut data) => {
            // Match the album's existing exit legend exactly. Only change the
            // local display string, never its input checks or saved game data.
            if let Some(album) = data.events.iter_mut().find(|e| e.id == 510) {
                for cmd in &mut album.commands {
                    if cmd.command_type == 150 && cmd.int_args.get(1) == Some(&10100)
                        && let Some(label) = cmd.str_args.first_mut()
                        && label.as_str() == r#"\f[12]EXIT "长按右键""#
                    {
                        label.0 = r"\f[12]EXIT 长按此处返回".to_owned();
                    }
                }
            }
            CommonEvents::new(&data.events)
        }''')
change('crates/wolf-host/src/assets.rs',album_label)
