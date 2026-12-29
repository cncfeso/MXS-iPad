"""Real-time test of the iOS bridge on Windows, starting with a disposable, empty container."""
from pathlib import Path
from tempfile import TemporaryDirectory
import ctypes as C
import hashlib
import os
import sys
import threading
import time
import zipfile
from pages import WORK, hashes, new_backup

dll = C.CDLL(str(WORK / "target/release/mxs.dll"))
i, u, p, c, n = C.c_int, C.c_uint, C.c_void_p, C.c_char_p, C.c_size_t


def bind(name, args, result=None):
    f = getattr(dll, "mx_" + name)
    f.argtypes = args
    f.restype = result
    return f


start = bind("start", [c, c, i])
event = bind("input", [i, i, i])
frame = bind("frame", [C.POINTER(u), C.POINTER(u), C.POINTER(p)], p)
free = bind("release", [p])
sound = bind("sound", [p, n])
note = bind("note", [p, n], i)
importfile = bind("file", [c])
page_list = bind("page_list", [p], i)
finished = threading.Event()
peak, frames, size, paging = 0.0, 0, (0, 0), False
clock = time.monotonic


def mix():
    global peak
    audio = (C.c_float * 1024)()
    while not finished.is_set():
        sound(audio, len(audio))
        peak = max(peak, max(audio), -min(audio))
        finished.wait(512 / 48000)


def poll():
    global frames, size, paging
    width, height, token = u(), u(), p()
    if frame(C.byref(width), C.byref(height), C.byref(token)):
        try:
            size = width.value, height.value
            assert size in ((1024, 576), (2048, 1152), (3072, 1728))
            paging = bool(page_list(token))
            frames += 1
        finally:
            free(token)


def wait(sec):
    due = clock() + sec
    while clock() < due:
        poll()
        time.sleep(.012)
    poll()


def expect(code):
    buf = C.create_string_buffer(4096)
    end = clock() + 15
    while clock() < end:
        poll()
        result = note(buf, len(buf))
        if result:
            assert result == code, (result, buf.value.decode())
            return buf.value.decode()
        time.sleep(.015)
    raise RuntimeError("Missing status " + str(code))


def test(game, tmp):
    assert not (game / "Save").exists()
    docs = tmp / "fresh"
    # This fixture is created from New Game by normal input, outside the bundle.
    incoming = new_backup(game, tmp)
    start(str(game).encode(), str(docs).encode(), 2)
    event(4, 1, 0)
    expect(1)
    wait(.15)
    assert not hashes(docs)
    event(8, 0, 0)
    assert "没有可导出" in expect(4)
    assert not (docs / "Backups").exists()
    print("PASS first launch, zero files, empty export refused without creating a ZIP")
    bad = tmp / "invalid.zip"
    for name in ("Save/SaveData02.sav", "Save/../System.sav"):
        with zipfile.ZipFile(bad, "w") as z:
            z.writestr(name, b"invalid")
        importfile(str(bad).encode())
        expect(4)
        assert not hashes(docs)
    importfile(str(incoming).encode())
    expect(5)
    assert not (docs / "Backups").exists()
    assert hashes(docs) == hashes(tmp / "first")
    event(8, 0, 0)
    backup = Path(expect(3))
    with zipfile.ZipFile(backup) as z:
        assert {Path(k).name.lower(): hashlib.sha256(z.read(k)).digest()
                for k in z.namelist()} == hashes(docs)
    importfile(str(backup).encode())
    expect(5)
    assert len(list((docs / "Backups").glob("*.zip"))) == 2
    print("PASS invalid input rejection, first import, manual and automatic backups")

    event(4, 0, 0)
    wait(14.1)
    event(1, 466, 339)
    event(2, 128, 0)
    wait(2.2)
    event(1, -1, -1)
    event(2, 16, 0)
    wait(2.0)
    assert paging
    event(1, 322, 477)
    wait(.14)
    event(2, 128, 0)
    wait(3.5)
    assert not paging and frames > 90 and 0 < peak <= 1.001
    event(4, 1, 0)
    wait(.35)
    old_count = frames
    start(str(game).encode(), str(docs).encode(), 2)
    expect(1)
    wait(.35)
    assert frames > old_count
    for scale in (1, 2, 3):
        event(6, scale, 0)
        wait(.65)
        assert size == (1024 * scale, 576 * scale)
    event(7, 0, 0)
    assert not (game / "Save").exists()
    print("PASS reload, pause, reconnect, 3 scales, mixed audio, frames", frames)


if __name__ == "__main__":
    with TemporaryDirectory(prefix="fresh-live-", dir=WORK) as folder:
        worker = threading.Thread(target=mix, daemon=True)
        worker.start()
        try:
            test(Path(sys.argv[1]).resolve() / "Payload/MXS.app/Game", Path(folder))
        finally:
            finished.set()
            worker.join(2)
