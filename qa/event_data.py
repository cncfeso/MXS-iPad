"""Read-only metadata shared by the static and runtime QA checks."""
import json, re, subprocess
from collections import namedtuple, defaultdict
from pathlib import Path
from types import SimpleNamespace

C=namedtuple('C','event at depth op a s')
def decode(t):
    return json.loads(re.sub(r'\\u\{([0-9a-f]+)\}', lambda m:json.dumps(chr(int(m[1],16)),ensure_ascii=True)[1:-1],t).replace(r'\0',r'\u0000'))

def read_game(w,root):
    cmds={};names={};db={};maps={};bad={};triggers={};nums=defaultdict(list);fields={};saves={};candidates={}
    out=subprocess.run([w/'target/release/audit.exe',root,'--flow'],stdout=subprocess.PIPE,check=True)
    for line in out.stdout.decode().split('\n'):
        if not line: continue
        rec,*p=line.split('\t')
        if rec=='event':
            key=p[0];names[key]=decode(p[1]);cmds[key]=[]
        elif rec=='cmd':
            cmds[key].append(C(key,int(p[0]),int(p[1]),int(p[2]),json.loads(p[3]),decode(p[4])))
        elif rec=='type':
            k=(p[0],int(p[1]))
            db[k]=(decode(p[2]),int(p[3]),[])
        elif rec=='row':
            db[k][2].append((decode(p[1]),decode(p[2])))
        elif rec=='map':maps[p[0]]=(decode(p[1]),int(p[2]))
        elif rec=='trigger':triggers[key]=list(map(int,p))
        elif rec=='page':triggers[key]=[int(p[0])]+[json.loads(x)for x in p[1:]]
        elif rec=='start':startid=int(p[0])
        elif rec=='candidates':candidates[int(p[0])]=decode(p[1])
        elif rec=='fields':fields[p[0],int(p[1])]=decode(p[2])
        elif rec=='save':saves[p[0]]=tuple(map(int,p[1:]))
        elif rec=='numeric':nums[k].append(dict(json.loads(p[1])))
        elif rec=='unreadable':bad[p[0]]=p[1:]
    allcmd=[c for e in cmds.values() for c in e]
    choices=[c for c in allcmd if c.op==102]
    paths=defaultdict(list)
    for c in allcmd:
        if c.op not in (140,150):continue
        if c.op==150 and c.a[0]&0xf0 not in (0,48):continue
        for s in c.s:
            if s and re.fullmatch(r'[^\\\n\r<>]+\.(?:png|jpe?g|bmp|mp3|wav|ogg)',s,re.I) and '..' not in s and not Path(s).is_absolute(): paths[s].append(c)
    files=sorted(paths)
    assert not bad, bad
    return SimpleNamespace(cmds=cmds, names=names, db=db, maps=maps, triggers=triggers,
        nums=nums, fields=fields, saves=saves, candidates=candidates, startid=startid,
        allcmd=allcmd, choices=choices, paths=paths, files=files)
