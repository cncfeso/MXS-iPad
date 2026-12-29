"""Offline check of all packaged events, font coverage and explicit asset paths.
Run after cargo build --release --locked --bin audit. Deliberately no story output.
The test process only writes in a disposable directory under CARGO_HOME's parent.
"""
import os, sys, re, json, subprocess, tempfile
from pathlib import Path
w=Path(os.environ["CARGO_HOME"]).parent
root=Path(sys.argv[1]).resolve()/"Payload/MXS.app/Game"
assert not (root/"Save").exists()
from event_data import decode, read_game
game=read_game(w,root)
cmds,db,maps=game.cmds,game.db,game.maps
allcmd,choices=game.allcmd,game.choices
paths,files=game.paths,game.files
def literal_branches(c):
    found=[]
    for d in cmds[c.event][c.at+1:]:
        if d.depth<c.depth:break
        if d.depth!=c.depth:continue
        if d.op==499:break
        if d.op==401:found.append(d.a[0])
    return found
def formatted_slot(s):
    return bool(re.fullmatch(r'(?:\\(?:c|f)\[\d+\])+\\(?:s|cself)\[\d+\]',s,re.I))
def contains_value(s):return bool(re.search(r'\\(?:s|v|cself|self|cdb|udb|sdb|sys[s]?)\[',s,re.I))
assert all(len(c.s)==c.a[0]&15 and literal_branches(c)==list(range(2,len(c.s)+2)) for c in choices)
assert all(c.s and all(s.strip() for s in c.s) for c in choices)
events=sum(key.startswith('E') for key in cmds)
pages=len(cmds)-events
n_dbrecords=sum(len(rows)for name,n,rows in db.values())
assert (events,pages,len(maps),len(allcmd),len(choices),len(db),n_dbrecords)==(550,134,9,201438,558,98,3078)
print('SCAN',events,'common events,',len(maps),'maps,',pages,'map pages,',len(allcmd),'commands,',len(db),'DB types,',n_dbrecords,'records')
dynamic=[c for c in choices if any(contains_value(s)for s in c.s)]
assert (len(dynamic),sum(contains_value(s)for c in dynamic for s in c.s))==(47,164)
formatted=[c for c in choices if any(formatted_slot(s)for s in c.s)]
pictures=[c for c in allcmd if c.op==150 and c.a[0]&0xf0==32 and c.s]
assert (len(formatted),sum(formatted_slot(s)for c in formatted for s in c.s))==(5,19)
assert all(c.a and c.a[0]!=0 for c in allcmd if c.op==123)
print('CHOICES', len(choices),'menus,',sum(len(c.s)for c in choices),'original ordinals, 164 variable rows,',len(formatted),'menus with styled string slots')
print('UI',len(pictures),'text pictures,',sum(c.op==101 for c in allcmd),'messages,',sum(c.op==123 for c in allcmd),'input commands')
print('MAP CHECK',sum(t[1] and bool(t[1][0]) and t[1][0].lower().endswith('.mps') for t in db['SysDataBase',0][2] if t[1]),'registered, all files scanned')
for row,ss in db['SysDataBase',0][2]:
    if ss and ss[0].lower().endswith('.mps'):assert ss[0].casefold() in {name.casefold() for name,n in maps.values()}

def glyphs(strings):
    return set(ch for s in strings for ch in s if ch.isprintable() and not ch.isspace())
gmenu=glyphs(s for c in choices for s in c.s)
gpic=glyphs(s for c in allcmd if c.op==150 and c.a[0]&0xf0==32 for s in c.s)
gtxt=glyphs(s for c in allcmd if c.op==101 for s in c.s)
gvar=glyphs(s for c in allcmd if c.op==122 for s in c.s)
gdb=glyphs(s for (kind,_),(_,_,rows) in db.items() for name,ss in rows for s in [name]+ss)
gall=gmenu|gpic|gtxt|gvar|gdb
with tempfile.TemporaryDirectory(dir=w,prefix='cover-')as d:
    result=subprocess.run([w/'target/release/audit.exe',root,'--coverage',d],input=('\n'.join([''.join(sorted(gall))]+files)+'\n').encode('utf8'),capture_output=True,check=True,timeout=180)
missing=[];headers=[];unknown=[]
for line in result.stdout.decode().splitlines():
    what,*vals=line.split('\t')
    if what=='glyphs': unknown=set(map(chr,json.loads(vals[0])))
    if what in ['missing','empty']:missing.append(files[int(vals[0])])
    if what=='header':headers.append(files[int(vals[0])])
    if what=='readable': print('READ',vals,len(files),'direct',sum(map(len,paths.values())))
print('glyphs',[(len(g),len(unknown & g))for g in (gmenu,gpic,gtxt,gvar,gdb,gall)],'missing-refs',len(missing),'other headers',len(headers))
assert not unknown, len(unknown)
assert not headers, len(headers)
# An old resource reference is distinct from an unreadable archive entry.
# Compare missing direct paths to the full archive directory table, preserving
# original omissions and never substituting a similarly named drawing.
inventory={decode(s).casefold() for s in subprocess.check_output([w/'target/release/audit.exe',root,'--inventory']).decode().split('\n') if s}
assert not any(s.casefold() in inventory for s in missing)
assert len(missing)==147 and all(Path(s).suffix.lower() in ('.png','.jpg') for s in missing)
print('SOURCE REFERENCES',len(missing),'unresolved literal image paths, also absent from archive directory')
print('PASS direct picture/sound headers, glyph coverage, event and DB structure')
subprocess.run([w/'target/release/audit.exe',root,'--replay'],check=True)
