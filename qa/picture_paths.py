"""Check the stock references, the exact iPad fallback paths and their trigger conditions.

Run python -B qa/picture_paths.py <extracted IPA root> after building audit.
Assertions are for the supplied data revision, not heuristics applied to other games.
"""
from collections import Counter, defaultdict
import os, sys, subprocess
from pathlib import Path
from event_data import read_game, decode

w=Path(os.environ['CARGO_HOME']).parent
root=Path(sys.argv[1]).resolve()/'Payload/MXS.app/Game'
audit=w/'target/release/audit.exe'
game=read_game(w,root)
cmds,names,allcmd=game.cmds,game.names,game.allcmd
db,fields,nums=game.db,game.fields,game.nums
paths,files=game.paths,game.files
assert len(allcmd)==201438
assert len(files)==2671
actual=subprocess.run([w/'target/release/audit.exe',root,'--check-paths'],input=('\n'.join(files)+'\n').encode('utf8'),stdout=subprocess.PIPE,check=True,timeout=350)
unresolved=set()
resolved={}
for line in actual.stdout.decode().splitlines():
    tag,*f=line.split('\t')
    if tag=='total':
        totals=tuple(map(int,f))
    elif tag=='missing':
        unresolved.add(files[int(f[0])])
    elif tag=='resolved':
        resolved[files[int(f[0])]]=(f[1],int(f[2]),int(f[3]))
    else:
        raise ValueError(tag)
print('TOTAL',totals, 'Unresolved',len(unresolved),'resolved',len(resolved))
for src,(dest,width,height) in resolved.items():
    print('resolved',src,dest,width,height,len(paths[src]))

missing=unresolved|set(resolved)
assert totals==(2671,147,138,2374) and len(missing)==147
assert len(unresolved)==138 and len(resolved)==9
assert sum(len(paths[s]) for s in resolved)==18
assert sum(len(paths[s]) for s in missing)==216
# Exclude exact stock references in other text, DB string fields and command types.
assert not any(s in missing for c in allcmd if c.op!=150 for s in c.s)
assert not any(s in missing for _,_,rows in db.values() for _,ss in rows for s in ss)
stock={decode(line) for line in subprocess.check_output([audit,root,'--inventory']).decode().split('\n') if line}
by_filename=defaultdict(set)
for name in stock:
    by_filename[Path(name).name.casefold()].add(name)
same_name={s:by_filename[Path(s).name.casefold()] for s in missing if by_filename[Path(s).name.casefold()]}
assert len(same_name)==8
blast='Picture/explosion.png'
sheet='BattleEffect/explosion.png'
assert same_name[blast]=={sheet} and resolved[blast]==(sheet,960,576)
assert all(c.a[3:6]==[5,3,1] for c in paths[blast]+paths[sheet])
assert {c.event for c in paths[sheet]}=={'E242'}
effect={f'Picture/word_effect{i}.png' for i in (30,36,55,56,57,58,59)}
assert set(same_name)==effect|{blast}
for src in effect:
    name=Path(src).name
    assert same_name[src]=={'word/'+name,'hword/'+name}
    assert resolved[src][0]=='hword/'+name
    assert all(c.event=='E354' and c.a[1] in (2200,2201) for c in paths[src])
working=[c for c in allcmd if c.op==150 and c.s and 'word_effect' in c.s[0] and c.s[0] not in missing]
assert len(working)==480 and all(c.s[0].startswith('hword/') for c in working)
assert sum(c.event=='E354' for c in working)==9
# The inferred suffix has two independent anchors, the immediate caller and the
# animation sequence in the same event. All the adjacent groups agree.
still='cg/event_14_06.jpg'
base='cg/event_14_06b.jpg'
assert resolved[still]==(base,1024,576)
assert cmds['E379'][108].s==[base] and cmds['E379'][108].a[1]==-9
assert cmds['E379'][109].a==[2000227,12,0,0]
frames=[c for c in cmds['E380'] if c.op==150 and c.a[1]==-9 and c.s and c.s[0]]
for group in (3,4,5,6,7):
    seq=frames[10*(group-1)+5:10*group]
    assert [resolved.get(c.s[0],(c.s[0],))[0] for c in seq]==[f'cg/event_14_{group:02d}{s}.jpg' for s in 'abbcb']
assert cmds['E380'][760].s==[still]
print('PASS exact same-name and same-animation evidence, unchanged bytes for every originally readable fixed path')

# All stock transfers have a constant target. Include every common event,
# even if it may actually be unreachable, as a possible source of transfer.
registered={i:ss[0] for i,(_,ss) in enumerate(db['SysDataBase',0][2]) if ss and ss[0].casefold().endswith('.mps')}
indices={path.casefold():num for num,(path,_) in game.maps.items()}
assert set(registered)==set(game.candidates)
selected={m:next(x for x in options if x.casefold() in indices) for m,options in game.candidates.items()}
assert selected==registered
assert game.startid==0 and not game.saves
transfers=[c for c in allcmd if c.op==130]
assert len(transfers)==9 and all(c.a[0] in (-1,-2) and 0<=c.a[3]<1000000 for c in transfers)
def file_of(event):
    return game.maps[event[1:].split('.')[0]][0] if event.startswith('M') else None
def closure(seeds):
    result=set(seeds)
    while True:
        maps={selected[m] for m in result}
        nxt=result|{c.a[3] for c in transfers if c.a[0]==-1 and (file_of(c.event) in maps or c.event.startswith('E'))}
        if result==nxt:
            return result,maps
        result=nxt
ids,live=closure([game.startid])
assert ids=={0,1,3}
targets=[c for name in missing for c in paths[name]]
groups=defaultdict(set)
for c in targets:
    assert c.op==150 and file_of(c.event) not in live
    groups[file_of(c.event) or c.event].add(c.s[0])
assert {k:len(v) for k,v in groups.items()}=={
    'MapData/Map002.mps':3,'MapData/Map031.mps':2,'MapData/SampleMapA_1.mps':133,
    'E220':1,'E354':7,'E380':1}
left={k:len(v&unresolved) for k,v in groups.items()}
assert sum(n for k,n in left.items() if k.startswith('MapData/'))==137
assert groups['E220']=={'Picture/paja_body2.png'} and 'Picture/paja_body2.png' in unresolved
print('PASS new game map closure',sorted(ids),'remaining by owner',left)

# Numeric direct, relative, reserved, by-name and database-selected calls.
# Resolve every row of an indexed lookup. There are no writes to the user DB.
assert all(((c.a[3]>>12)&15)==1 for c in allcmd if c.op==250 and (c.a[3]>>8)&15==2)
name_index={}
for k,name in names.items():
    if k.startswith('E') and name:
        name_index[name]=max(int(k[1:]),name_index.get(name,-1))
count=sum(e.startswith('E') for e in cmds)
def expand_id(c,n):
    if n<500000:
        return None
    if n<600000:
        return n-500000
    base=int(c.event[1:]) if c.event.startswith('E') else -1
    return min(count-1,max(0,base+n-600100))
def indirect(c):
    var=c.a[0]
    source=cmds[c.event]
    d=next(x for x in reversed(source[:c.at]) if x.op==250 and x.a[4:5]==[var])
    assert d.a[3]==0x51200
    t,r,f=d.a[:3]
    s=d.s+['']*4
    assert not s[2]
    t=next((i for (k,i) in db if k=='DataBase' and s[1] and db[k,i][0]==s[1]),t)
    k='DataBase',t
    if s[3] and s[3] in fields[k]:
        f=fields[k].index(s[3])
    # A missing positive-index user cell reads as zero in the interpreter.
    vals={row.get(f,0) for ri,row in enumerate(nums[k]) if r>=1000000 or r==ri}|{0}
    for x in source[d.at+1:c.at]:
        if x.op==121 and x.a[0]==var:
            assert x.a==[var,500000,0,256]
            vals={i+500000 for i in vals}
    return vals

calls=defaultdict(list)
modes=Counter()
for c in allcmd:
    if c.op==300:
        assert c.a[0]==0 and c.s[0] and '\\' not in c.s[0]
        modes['name']+=1
        calls[name_index.get(c.s[0])].append(c)
    if c.op in (210,211):
        raw=c.a[0]
        category='direct' if raw<600000 else 'relative' if raw<1000000 else 'db'
        modes[category]+=1
        for value in ({raw} if raw<1000000 else indirect(c)):
            calls[expand_id(c,value)].append(c)
assert modes=={'direct':20444,'relative':33,'db':12,'name':1170}
assert game.triggers['E220'][0]&15==0
assert not any(calls[i] for i in (220,354,380))
assert len(calls[379])==145 and all(c.op==210 and c.a[:2]==[500379,4] and max(c.a[2:])<1000000 for c in calls[379])
assert [c.a[5] for c in calls[379] if c.a[2]==6]==[1,1,1,1]
assert all(500220 not in c.a and names['E220'] not in c.s for c in allcmd)
print('PASS',sum(modes.values()),'call sites checked',dict(modes),'no caller for CE220')

# Check all explicit writes, ranges and the calculated references in the
# active map. Fail on new forms of indirection so they receive a new review.
assert not any(c.op==124 and c.a[1]&16 for c in allcmd)
assert not any(c.op==250 and (c.a[3]>>12)&15==1 and c.a[3]&15==1 for c in allcmd)
indirect_writes=[c for c in allcmd if c.op==121 and c.a[3]&16]
assert Counter(c.event for c in indirect_writes)=={'M5.6.0':50,'M5.6.1':46,'E163':4,'E183':3,'E265':1,'E266':3,'E267':1}
for event in ('M5.6.0','M5.6.1'):
    commands=cmds[event]
    pointers=[c.a for c in commands if c.op==121 and c.a[0]==2000399 and not c.a[3]&16]
    assert pointers==[[2000399,2000000,1100006,4]]
    assigned=[c.a for c in commands if c.op==121 and c.a[0]==1100006]
    assert assigned and all(a[1] not in (124,227) and a[2:]==[0,0] for a in assigned)
for v,event in ((124,'E354'),(227,'E380')):
    dest=2000000+v
    assert game.triggers[event]==[18,dest,1]
    assert {c.op for c in allcmd if dest in c.a}=={111,121}
    writes=[c for c in allcmd if c.op==121 and c.a[0]==dest]
    assert all(c.a[2:]==[0,0] for c in writes)
    ranges=[c for c in allcmd if c.op==121 and len(c.a)>4 and c.a[3]&65536 and c.a[0]<=dest<c.a[0]+c.a[4]]
    assert len(ranges)==2 and all(c.a[1:4]==[0,0,65536] for c in ranges)
    if v==124:
        assert {c.a[1] for c in writes if not file_of(c.event) or file_of(c.event) in live}=={0,1,4,5}
    else:
        assert [(c.event,c.at) for c in writes if c.a[1]==12]==[('E379',109)]
print('PASS variable guards, direct assignments, ranges and map variable indices')
subprocess.run([audit,root,'--gates'],check=True)
print('PASS stock 147 paths / 216 instructions, 9 fallbacks / 18 instructions, 138 remain dormant in this revision')
