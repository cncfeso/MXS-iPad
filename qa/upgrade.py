"""Test cold start, reload and interrupted import recovery without real save files.
Usage: python qa/upgrade.py <extracted IPA root>
"""
from pathlib import Path
from tempfile import TemporaryDirectory
import sys, os, ctypes as C, time, subprocess

root=Path(os.environ['CARGO_HOME']).parent
def boot(app,docs):
    # Launch a new runtime for every cold start. No live device data involved.
    lib=C.CDLL(str(root/'target/release/mxs.dll'))
    start=lib.mx_start
    start.argtypes=[C.c_char_p,C.c_char_p,C.c_int]
    start.restype=None
    send=lib.mx_input
    send.argtypes=[C.c_int,C.c_int,C.c_int]
    send.restype=None
    note=lib.mx_note
    note.argtypes=[C.c_void_p,C.c_size_t]
    note.restype=C.c_int
    buf=C.create_string_buffer(4096)
    def expect(code):
        end=time.monotonic()+12
        while time.monotonic()<end:
            n=note(buf,len(buf))
            if n:
                assert n==code,(code,n,buf.value.decode())
                return
            time.sleep(.01)
        raise AssertionError('no response from game')
    def start_paused():
        start(str(app).encode(),str(docs).encode(),3)
        send(4,1,0)
    start_paused()
    expect(1)
    time.sleep(.1)

def disk(docs):
    return {p.name:p.read_bytes() for p in (docs/'Save').iterdir() if p.is_file()}

def test(app):
    assert (app/'Data/BasicData.wolf').is_file() and not (app/'Save').exists()
    with TemporaryDirectory(prefix='mxs-boot-',dir=root) as temp:
        docs=Path(temp)/'Docs'
        def launch():
            result=subprocess.run([sys.executable,__file__,'--boot',app,docs],
                                  capture_output=True,timeout=35)
            if result.returncode:
                raise RuntimeError(result.stderr.decode('utf-8','replace'))
        launch()
        assert disk(docs)=={} and not (docs/'Backups').exists()
        assert (docs/'dlc.dat').read_bytes()==(app/'dlc.dat').read_bytes()
        launch()
        assert disk(docs)=={}
        print('PASS cold launch and relaunch with no saved games or system state')
        # A synthetic marker is sufficient here. The end-to-end test in pages.py
        # exercises real game save bytes created only during that test.
        sentinel={'SaveData07.sav':b'fixture', 'System.sav':b'state'}
        for name,data in sentinel.items():
            (docs/'Save'/name).write_bytes(data)
        launch()
        assert disk(docs)==sentinel and not (docs/'Backups').exists()
        (docs/'Save').rename(docs/'.mxs-previous')
        launch()
        assert disk(docs)==sentinel and not (docs/'.mxs-previous').exists()
        assert not (app/'Save').exists()
        print('PASS container data retained on relaunch and interrupted import recovered')

if __name__=='__main__':
    if sys.argv[1]=='--boot':
        boot(Path(sys.argv[2]),Path(sys.argv[3]))
    else:
        test(Path(sys.argv[1]).resolve()/'Payload/MXS.app/Game')
