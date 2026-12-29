"""Exercise the shared C touch handler and page through empty slots.
python qa/hold.py checks
python qa/hold.py pages <extracted IPA root> <fresh QA id> [1|2|3]
Requires hold.dll and target/release/mxs.dll inside the isolated build directory.
"""
import ctypes as c, time, hashlib, sys, os
from pathlib import Path

work=Path(os.environ['CARGO_HOME']).parent
h=c.CDLL(str(work/'hold.dll'))
i,d,p,n=c.c_int,c.c_double,c.c_void_p,c.c_size_t
cb=c.CFUNCTYPE(None,i,i,i)
def bind(lib,name,args,ret=None):
    f=getattr(lib,name);f.argtypes=args;f.restype=ret
    return f
setup=bind(h,'setup',[cb,i])
begin=bind(h,'begin_screen',[d,d,d,i,i])
drag=bind(h,'drag',[d,d])
end=bind(h,'end_screen',[d,d])
confirm=bind(h,'begin_confirm',[i,i,i])
lift=bind(h,'end_confirm',[i])
tick=bind(h,'display_frame',[d],i)
multi=bind(h,'multitouch',[])
secondary=bind(h,'secondary',[d],i)
cancel=bind(h,'cancel_all',[])
album_frame=bind(h,'album_frame',[i])
list_frame=bind(h,'list_frame',[i])
press_back=bind(h,'begin_back',[])
lift_back=bind(h,'end_back',[i])
events=[]
def pt(x,y,fill=False):
    return (x+.5)*1376/1024,(y+.5)*(1032 if fill else 774)/576+(0 if fill else 129)
def mouse_events():return [e for e in events if e[0] in (2,13)]
down=(13,900,304);up=(13,-1,-1);click=(2,128,0)
def unit():
    sink=cb(lambda *values:events.append(values))
    for full in (0,1):
        x,y=pt(900,304,full)
        for fps in [30,60,120]:
            def fresh(preview=0,again=0):
                setup(sink,full);events.clear()
                begin(x,y,1,preview,again)
            def advance(sec):
                for f in range(int(fps*sec)):tick(300+f/fps)
            fresh();advance(.15);end(x,y);advance(1);assert mouse_events()==[click]
            fresh();advance(10);assert mouse_events()==[down]
            drag(x+6,y-3);assert mouse_events()==[down]
            end(x+5,y-1);end(x,y);advance(1);assert mouse_events()==[down,up]
            fresh();advance(.10);drag(x+25,y);advance(2);end(x,y);assert not mouse_events()
            fresh();advance(1);drag(x+17,y);assert mouse_events()==[down,up]
            drag(x,y);advance(2);end(x,y);assert mouse_events()==[down,up]
            fresh(1);advance(2);end(x,y);assert not mouse_events()
            fresh(1,1);advance(2);end(x,y);assert mouse_events()==[down,up]
            fresh(1,1);advance(.06);end(x,y);assert mouse_events()==[click]
            fresh(1);end(x,y);confirm(900,304,1);advance(2);lift(1);assert mouse_events()==[down,up]
            fresh(1);end(x,y);confirm(900,304,1);advance(.1);lift(1);assert mouse_events()==[click]
            fresh(1);end(x,y);confirm(900,304,1);advance(2);lift(0);lift(1);assert mouse_events()==[down,up]
            fresh(1);end(x,y);confirm(0,0,0);advance(1);lift(1);assert mouse_events()==[(2,16,0)]
            fresh();advance(.1);multi();advance(2);assert not mouse_events() and secondary(1.2)
            fresh();advance(.30);multi();advance(2);assert mouse_events()==[down,up] and not secondary(1.31)
            fresh();advance(.1);cancel();advance(1);end(x,y);assert not mouse_events()
            fresh();advance(1);cancel();advance(1);end(x,y);assert mouse_events()==[down,up]
            print('PASS 15 checks: fill',full,'refresh rate',fps)
            a,b=pt(930,552,full)
            abdown=(14,1,0);abup=(14,0,0)
            def album_events():return [e for e in events if e[0] in (2,13,14)]
            for preview in (0,1):
                setup(sink,full);events.clear();album_frame(1)
                begin(a,b,1,preview,0);advance(.12);end(a,b)
                assert not album_events()
                begin(a,b,1,preview,0);advance(.7);end(a,b)
                assert album_events()==[abdown,abup]
                events.clear();begin(a,b,1,preview,0);advance(.7);drag(a-30,b);end(a,b)
                assert album_events()==[abdown,abup]
                events.clear();begin(a,b,1,preview,0);advance(.7);multi();cancel()
                assert album_events()==[abdown,abup]
                events.clear();begin(a,b,1,preview,0);advance(.7);album_frame(0);end(a,b)
                assert album_events()==[abdown,abup]
                events.clear();begin(a,b,1,preview,0);advance(.7);end(a,b)
                assert album_events()==([] if preview else [(13,930,552),up])
            events.clear();press_back();advance(1);lift_back(1)
            assert album_events()==[(2,32,0)]
            album_frame(1);events.clear();press_back();advance(.12);lift_back(1)
            assert album_events()==[(2,32,0)]
            events.clear();press_back();advance(.1);lift_back(0);lift_back(1)
            assert not album_events()
            events.clear();press_back();advance(1);lift_back(0);lift_back(1)
            assert album_events()==[abdown,abup]
            events.clear();press_back();advance(1);album_frame(0);lift_back(1)
            assert album_events()==[abdown,abup]
            print('PASS album: exit, preview, drag, multitouch, short/long Back and page change')
            def turns():return [e for e in events if e[0] in (2,11,13,14)]
            for preview in (0,1):
                for dy in (-96,96):
                    setup(sink,full);events.clear();list_frame(1)
                    begin(x,y,1,preview,0);advance(.9)
                    assert not turns()
                    drag(x+9,y+dy/2);end(x+12,y+dy);end(x+12,y+dy)
                    assert turns()==[(11,1 if dy>0 else -1,0)]
                for dx,dy in [(4,36),(98,45),(70,0)]:
                    events.clear();begin(x,y,1,preview,0);advance(.1)
                    drag(x+dx,y+dy);end(x+dx,y+dy);assert not turns()
                events.clear();begin(x,y,1,preview,0);advance(.7)
                end(x,y);assert turns()==([] if preview else [click])
                events.clear();begin(x,y,1,preview,0);drag(x,y-120)
                list_frame(0);end(x,y-120);assert not turns()
                events.clear();begin(x,y,1,preview,0);drag(x,y-120);end(x,y-120)
                assert not turns()
            print('PASS page gesture: slow, reverse, tap, diagonal, alternate scene and preview')
if __name__=='__main__' and sys.argv[1]=='checks': unit()

def play(root,name,scale):
    assert name.isalnum() and scale in [1,2,3]
    bundle=Path(root)/'Payload/MXS.app/Game'
    assert (bundle/'Data/BasicData.wolf').exists()
    temp=work/name
    temp.mkdir(exist_ok=False)
    docs=temp/'Documents'
    def saved(folder):
        return {f.name:hashlib.sha256(f.read_bytes()).digest() for f in (folder/'Save').glob('*.sav')}
    source=saved(bundle)
    assert not source and not (bundle/"Save").exists()
    dll=c.CDLL(str(work/'target/release/mxs.dll'))
    start=bind(dll,'mx_start',[c.c_char_p,c.c_char_p,i])
    event=bind(dll,'mx_input',[i,i,i])
    frame=bind(dll,'mx_frame',[c.POINTER(c.c_uint),c.POINTER(c.c_uint),c.POINTER(p)],p)
    release=bind(dll,'mx_release',[p])
    index_visible=bind(dll,'mx_album_exit',[p],i)
    list_visible=bind(dll,'mx_page_list',[p],i)
    note=bind(dll,'mx_note',[p,n],i)
    @cb
    def sink(op,x,y):
        events.append((op,x,y))
        event(op,x,y)
    fill=False
    setup(sink,int(fill))
    start(str(bundle).encode(),str(docs).encode(),scale)
    clock=time.monotonic
    t0=clock()
    opened=False
    in_album=False
    paging=False
    header=None
    page_changes=[]
    W=1024*scale;H=576*scale
    def pump(sec):
        nonlocal opened,in_album,paging,header
        due=clock()+sec
        while clock()<due:
            tick(clock())
            buf=c.create_string_buffer(1024)
            status=note(buf,1024)
            if status:
                assert status==1,(status,buf.value.decode())
                opened=True
            w=c.c_uint();height=c.c_uint();token=p()
            addr=frame(c.byref(w),c.byref(height),c.byref(token))
            if addr:
                try:
                    assert (w.value,height.value)==(W,H)
                    visible=bool(index_visible(token))
                    if visible!=in_album:
                        in_album=visible
                        page_changes.append(visible)
                        print(round(clock()-t0,2),'album index',visible,flush=True)
                    album_frame(int(visible))
                    paging=bool(list_visible(token))
                    list_frame(int(paging))
                    if paging:
                        rows=b''.join(c.string_at(addr+4*(W*y+62*scale),87*scale*4) for y in range(94*scale,133*scale))
                        header=hashlib.sha256(rows).digest()
                finally:release(token)
            time.sleep(.014)
    def tap(x,y):
        point=pt(x,y,fill)
        begin(*point,clock(),0,0);pump(.08);end(*point)
    for j in range(100):
        if opened:break
        pump(.04)
    assert opened
    assert saved(docs)==source
    pump(14.1);tap(466,339);pump(2.2)
    # With no previous progress the title defaults to New Game.
    event(1,-1,-1);event(2,2,0);pump(.75);event(2,16,0);pump(2.1)
    assert paging
    event(1,-1,-1);pump(.8)
    rows=[header]
    assert header and saved(docs)==source
    def swipe(dy,slow=False):
        events.clear()
        a,b=pt(300,300)
        begin(a,b,clock(),0,0);pump(.54 if slow else .06)
        drag(a,b+dy*.6);pump(.06);end(a,b+dy);pump(.68)
        assert not mouse_events() and paging and saved(docs)==source
        assert [e for e in events if e[0]==11]==[(11,1 if dy>0 else -1,0)]
    for page in range(2,9):
        swipe(-120,page==2)
        assert header not in rows,page
        rows.append(header)
    swipe(-120)
    assert header==rows[-1]
    swipe(120,True)
    assert header==rows[-2]
    for pos in range(5,-1,-1):
        event(3,1,0);pump(.13);event(3,0,0);pump(.56)
        assert paging and header==rows[pos]
    swipe(120)
    assert header==rows[0] and saved(docs)==source and saved(bundle)==source
    print('PASS all 8 pages, swipe and direction keys, both limits, no tap or save change')
    assert not (bundle/'Save').exists()

if __name__=='__main__' and sys.argv[1]=='pages':
    play(sys.argv[2],sys.argv[3],int(sys.argv[4]) if len(sys.argv)>4 else 3)
