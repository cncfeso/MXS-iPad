"""Exercise real input and compare every picture instruction and live filename to the stock misses.
Run python -B qa/path_runs.py <extracted IPA root> after building tester and audit.
No game file is changed and no screenshot or dialogue is exported.
"""
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import hashlib, json, os, re, subprocess, sys, tempfile
from event_data import decode,read_game

work=Path(os.environ['CARGO_HOME']).parent
game=Path(sys.argv[1]).resolve()/'Payload/MXS.app/Game'
stock=read_game(work,game)
tester=work/'target/release/tester.exe'
def save_hashes():
    return {p.name:hashlib.sha256(p.read_bytes()).digest() for p in (game/'Save').glob('*.sav')}

before=save_hashes()
assert not before and not (game/"Save").exists()
with tempfile.TemporaryDirectory(dir=work,prefix='raw-paths-') as tmp:
    raw=subprocess.run([work/'target/release/audit.exe',game,'--coverage',tmp],
        input=('\n'+'\n'.join(stock.files)+'\n').encode(),capture_output=True,check=True,timeout=180)
bad={stock.files[int(i)] for i in re.findall(r'^(?:missing|empty)\t(\d+)',raw.stdout.decode(),re.M)}
locations={(c.event,c.at) for name in bad for c in stock.paths[name]}
assert len(bad)==147 and len(locations)==216
casefolded={p.casefold() for p in bad}
mapfile={path.casefold():i for i,(path,_) in stock.maps.items()}
index={m:next(mapfile[p.casefold()] for p in names if p.casefold() in mapfile)
       for m,names in stock.candidates.items()}
title='run 820;tap 466 339;run 130;'
boot=title+'out;pulse 2;run 30;pulse 16;run 120;'
jobs={
    'new':title+'out;pulse 16;run 390;',
    'pages':boot+'out;run 15;'+('wheel -1;run 42;page;'*7)+('wheel 1;run 42;page;'*7),
}

def run(pair):
    name,route=pair
    with tempfile.TemporaryDirectory(dir=work,prefix='picture-play-') as d:
        folder=Path(d)
        result=subprocess.run([tester,game,folder/'docs',folder],
            input=('watch;'+route+'info;report;exit\n').encode(),capture_output=True,check=True,timeout=240)
    text=result.stdout.decode()
    report=next(l for l in text.splitlines() if l.startswith('WATCH '))
    failure=[s for s in text.splitlines() if s.startswith('FAIL ')]
    assert not failure and 'failed=0' in report,(name,failure)
    sim,rendered,where=map(int,re.search(r'frame=(\d+) rendered=(\d+) map=(\d+)',text).groups())
    assert sim==rendered and sim==int(re.search(r'steps=(\d+)',report)[1]),name
    assert where==(0 if name=='pages' else 1),name
    maps={int(n) for n in re.search(r'maps=\{([^}]+)\}',report)[1].split(',')}
    assert maps=={'new':{0,1,3},'pages':{0}}[name],name
    if name=='pages':
        assert list(map(int,re.findall(r' page=(\d+)',text)))==[*range(2,9),*range(7,0,-1)]
    seen=Counter()
    events=set(json.loads(re.search(r'^WCE (.*)$',text,re.M)[1]))
    filenames={decode(l).replace('\\','/').casefold() for l in re.findall(r'^FILE (.*)$',text,re.M)}
    for key,pc,hits,args in re.findall(r'^LOC (\S+) (\d+) (\d+) (\[.+\])$',text,re.M):
        pc=int(pc)
        args=json.loads(args)
        def matches(event):
            commands=stock.cmds.get(event,())
            return pc<len(commands) and commands[pc].op==150 and commands[pc].a==args
        if key.startswith('A'):
            # CommandTrace may retain page 0 on another page or continue an
            # old event across a transfer. Check ALL compatible pages on the
            # maps visited, not just the runner's reported default page.
            m,evt,_=key[1:].split('.')
            prefixes=tuple(f'M{index[k]}.{evt}.' for k in maps)
            originals=[k for k in stock.cmds if k.startswith(prefixes) and matches(k)]
            assert originals,(name,key,pc,args)
            assert not any((k,pc) in locations for k in originals)
        else:
            assert matches(key),(name,key,pc)
            assert (key,pc) not in locations
        seen[key,pc,tuple(args)]+=int(hits)
    assert len(seen)==int(re.search(r'pictures=(\d+)',report)[1])
    assert seen and len(filenames)>0
    assert not (events & {220,354,380}), (name,events&{220,354,380})
    assert not (casefolded & filenames),name
    return name,sim,seen,events,filenames

frames=0
visits=Counter()
files=set()
event_ids=set()
with ThreadPoolExecutor(max_workers=2) as pool:
    for name,sim,seen,events,filenames in pool.map(run,jobs.items()):
        frames+=sim
        visits.update(seen)
        files.update(filenames)
        event_ids.update(events)
        print('PASS',name,sim,'frames',len(seen),'picture commands',len(filenames),'live names',flush=True)
assert save_hashes()==before
print('PASS',len(jobs),'routes',frames,'frames',len(event_ids),'common events',
      len(visits),'picture command signatures',sum(visits.values()),'executions',len(files),
      'live names, no original missing locations, missing names or decode failures, no bundled saves')
