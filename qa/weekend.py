"""Optional advanced menu test using an external Friday-evening QA fixture.
Run qa/weekend.py <extracted IPA root> <path to a compatible Friday slot file>.
Only use a dedicated test file with the scripted menu options unlocked.
The fixture is copied into temporary player storage and never enters the IPA.
"""
from pathlib import Path
import hashlib, json, os, re, subprocess, sys, tempfile

work=Path(os.environ['CARGO_HOME']).parent
tester=work/'target/release/tester.exe'
game=Path(sys.argv[1]).resolve()/'Payload/MXS.app/Game'
assert tester.is_file() and not (game/'Save').exists()
if len(sys.argv)<3:
    print("SKIP weekend menu test requires a separate Friday evening QA fixture")
    sys.exit(0)
fixture=Path(sys.argv[2]).resolve()
assert fixture.is_file() and fixture.suffix.lower()=='.sav'
initial=hashlib.sha256(fixture.read_bytes()).digest()
# Use ordinary input throughout. Rest early on Friday, choose the second topic,
# then pass through the weekly plan and morning greetings.
friday=('run 820;tap 466 339;run 130;tap 124 475;run 80;tap 320 371;run 215;'
        'hover 100 348;run 20;tap 100 348;run 75;tap 520 532;run 78;'
        'hover 510 449;run 20;tap 510 449;run 99;')
ok='pulse 16;run 95;'
out='hover 512 200;run 26;tap 512 200;run 100;'+ok*3
morning=friday+ok*6+'pulse 2;run 15;'+ok*23+out
noon='pulse 16;run 126;'*13+out
# The unfiltered player exposes these numbered 401 branches. Keep the GUI
# labels separate from the first dialogue of the branch the click reaches.
cases={
    2:('在村里随便走走','和妹妹去散散步吧'),
    3:('逛街 100G','今天去街上走走吧'),
    4:('去游泳！ 500G','好，今天去游泳吧'),
    5:('去海边！ 1000G','请大家一起去海边吧'),
    7:('大冒险啦！','耶！大冒险啦'),
    8:('去讨伐！','委托'),
    9:('超级冒险啦！','久违的大冒险'),
}
menus={'am':[2,3,4,5,7,8,9], 'pm':[2,5,7,8,9]}
def names(period):
    return [cases[n][0] for n in menus[period]]
def centers(period):
    return [264+27*j for j in range(len(menus[period]))]

def play(stage,inputs):
    folder = stage / 'Docs' / 'Save'
    folder.mkdir(parents=True)
    (folder / 'SaveData03.sav').write_bytes(fixture.read_bytes())
    result=subprocess.run([tester,game,stage/'Docs',stage],input=(inputs+'exit\n').encode(),
                          capture_output=True,check=True,timeout=120)
    output=result.stdout.decode()
    rows=[]
    for opts,idx in re.findall(r'choices=Some\(\((\[.*?\]), (\d+)\)\)',output):
        labels=json.loads(opts.replace(r'\u{3000}',r'\u3000'))
        rows.append(([' '.join(label.split()) for label in labels],int(idx)))
    return output,rows

def check_print(stage,name,scale,ys):
    # Confirm that each label and each price really reaches the framebuffer.
    rgba=(stage/(name+'.rgba')).read_bytes()
    width=1024*scale
    assert len(rgba)==width*576*scale*4
    for key,y in zip(menus[name],ys,strict=True):
        ranges=[(445,519,38)]
        if key in (3,4,5):ranges.append((532,589,14))
        for left,right,threshold in ranges:
            white=0
            for j in range((y-9)*scale,(y+9)*scale):
                start=4*(j*width+left*scale)
                white+=sum(b>204 for b in rgba[start:start+4*(right-left)*scale:4])
            assert white>threshold*scale**2,(scale,name,key,white,left)

for scale in (1,2,3):
    with tempfile.TemporaryDirectory(dir=work,prefix='weekend-') as d:
        t=Path(d)
        inputs=morning+f'scale {scale};run 32;'
        expected=[]
        for period in ('am','pm'):
            if period=='pm':inputs+=noon
            inputs+=f'shot {period};'
            for j,y in enumerate(centers(period)):
                inputs+=f'hover 495 {y};run 15;ui;'
                expected.append((names(period),j))
            inputs+='out;run 8;pulse 2;run 26;ui;'
            expected.append((names(period),0))
        result,rows=play(t,inputs)
        assert rows==expected,rows
        for period in ('am','pm'):check_print(t,period,scale,centers(period))
        print('PASS',scale,'morning and noon, labels, cursor wrap, hit tests')
for period in ('am','pm'):
    for index,y in enumerate(centers(period)):
        with tempfile.TemporaryDirectory(dir=work,prefix='branch-') as d:
            command=morning+(noon if period=='pm' else '')
            command+=f'hover 495 {y};run 16;ui;tap 495 {y};run 92;ui;'
            result,rows=play(Path(d),command)
            name,dialogue=cases[menus[period][index]]
            assert rows[0]==(names(period),index) and dialogue in result.splitlines()[-1],result
            print('PASS branch',period,index+1,name)
assert hashlib.sha256(fixture.read_bytes()).digest()==initial and not (game/'Save').exists()
print('PASS original saves unchanged')
