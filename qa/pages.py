"""New Game, all 32 empty slots, save/restart, backup and import in empty storage."""
from pathlib import Path
from tempfile import TemporaryDirectory
import hashlib
import os
import re
import subprocess
import sys
import zipfile

WORK = Path(os.environ["CARGO_HOME"]).parent
TESTER = WORK / "target/release/tester.exe"
TITLE = "run 820;tap 466 339;run 130;out;"
EMPTY_LOAD = TITLE + "pulse 2;run 30;pulse 16;run 120;"
NEW = TITLE + "pulse 16;run 390;" + "pulse 16;run 70;" * 50 + "out;run 128;"
SAVE = "hover 44 527;run 20;tap 44 527;run 110;out;page;"
LAST_PAGE = "hold 2;run 80;hold 0;run 12;page;" + "wheel -1;run 40;page;" * 7
SAVE_LAST = "labels 12110 12113;hover 321 470;run 18;tap 321 470;run 140;labels 12110 12115;"
READ_LAST = TITLE + "pulse 16;run 100;page;labels 12110 12115;tap 322 477;run 201;page;labels 107 111;info;"


def hashes(docs):
    return {p.name.lower(): hashlib.sha256(p.read_bytes()).digest()
            for p in (docs / "Save").iterdir() if p.is_file()}


def run(game, docs, output, commands):
    result = subprocess.run([TESTER, game, docs, output], input=(commands + "exit\n").encode(),
                            check=True, timeout=120, capture_output=True)
    return result.stdout.decode()


def pages(output):
    return [int(n) for n in re.findall(r"page=(\d+) slots=4 paging=true", output)]


def new_backup(game, stage):
    docs = stage / "first"
    output = run(game, docs, stage, NEW + "info;labels 107 111;" + SAVE + LAST_PAGE + SAVE_LAST + "backup;")
    assert "map=1" in output and "sub_button01.png" in output
    assert pages(output) == [1, 2, 3, 4, 5, 6, 7, 8, 8]
    assert "没有存档" in output and "save32" in output and " 1天 " in output
    files = hashes(docs)
    assert set(files) == {"system.sav", "savedata32.sav"}
    backup = stage / "backup.zip"
    with zipfile.ZipFile(backup) as z:
        assert z.testzip() is None
        archive = {Path(n).name.lower(): hashlib.sha256(z.read(n)).digest() for n in z.namelist()}
        assert archive == files
    return backup


def verify_load(output):
    assert pages(output) == [8] and " 1天 " in output and "save32" in output
    assert "paging=false" in output and "sub_button01.png" in output and "map=1" in output


def test(game):
    assert not (game / "Save").exists()
    with TemporaryDirectory(prefix="fresh-pages-", dir=WORK) as tmp:
        stage = Path(tmp)
        empty = stage / "empty"
        page = "page;labels 12050 12113;"
        output = run(game, empty, stage, EMPTY_LOAD + page + "out;run 12;"
                     + ("wheel -1;run 45;" + page) * 7 + "wheel -1;run 42;page;"
                     + "wheel 1;run 42;page;" * 8)
        assert pages(output) == list(range(1, 9)) + list(range(8, 0, -1)) + [1]
        assert output.count("没有存档") == 32 and hashes(empty) == {}
        assert list(map(int, re.findall(r'"save(\d+)', output))) == list(range(1, 33))
        print("PASS 8 pages, 32 empty slots, both boundaries, zero files after browsing")

        backup = new_backup(game, stage)
        verify_load(run(game, stage / "first", stage, READ_LAST))
        print("PASS new game, day 1, slot 32, ZIP export and reload after restart")

        imported = stage / "imported"
        result = run(game, imported, stage, "import backup.zip;" + READ_LAST)
        assert "import 1 slots" in result and not (imported / "Backups").exists()
        verify_load(result)
        before = hashes(imported)
        for name in ("Save/SaveData02.sav", "Save/../System.sav"):
            with zipfile.ZipFile(stage / "bad.zip", "w") as z:
                z.writestr(name, b"invalid")
            run(game, imported, stage, "badzip bad.zip;")
            assert hashes(imported) == before
        run(game, imported, stage, "import backup.zip;")
        saved, = (imported / "Backups").glob("*.zip")
        with zipfile.ZipFile(saved) as z:
            assert {Path(n).name.lower(): hashlib.sha256(z.read(n)).digest()
                    for n in z.namelist()} == before
        assert not (game / "Save").exists() and backup.is_file()
        print("PASS first import, invalid input rejection, backup before replacement, clean bundle")


if __name__ == "__main__":
    test(Path(sys.argv[1]).resolve() / "Payload/MXS.app/Game")
