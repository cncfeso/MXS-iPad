"""Fail if a new build could silently include persistent state or extra files."""
from pathlib import Path
from tempfile import TemporaryDirectory
import sys
import unittest
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import assets


class PackagingTest(unittest.TestCase):
    def test_allowlist(self):
        with TemporaryDirectory() as d:
            game = Path(d)
            for name in assets.MANIFEST:
                path = game / name
                path.parent.mkdir(exist_ok=True)
                path.touch()
            assets.check_tree(game)
            for name in (
                "Save/SaveData01.sav", "Game/Save/System.sav", "Backups/a.zip",
                "Documents/AutoSave.sav", "Data/save1.jpg", "System.sav",
                "other.dat", "user.p12",
            ):
                with self.subTest(name=name):
                    p = game / name
                    p.parent.mkdir(parents=True, exist_ok=True)
                    p.write_bytes(b"not part of the release")
                    with self.assertRaises(ValueError):
                        assets.check_tree(game)
                    p.unlink()
                    for folder in p.parents:
                        if folder in (game, game / "Data"):
                            break
                        folder.rmdir()
            assets.check_tree(game)

    def test_inputs(self):
        with TemporaryDirectory() as d:
            # Only manifest members are considered, regardless of other ZIP entries.
            for prefix in ("", assets.IPA_ROOT):
                path = Path(d) / ("source.ipa" if prefix else "source.zip")
                with zipfile.ZipFile(path, "x") as z:
                    for name in assets.MANIFEST:
                        z.writestr(prefix + name, b"invalid")
                    z.writestr(prefix + "Save/System.sav", b"ignored")
                with zipfile.ZipFile(path) as z:
                    self.assertEqual(assets.source_prefix(z), prefix)
                with self.assertRaisesRegex(ValueError, "differs from manifest"):
                    assets.extract(path, path.with_name(path.name + ".output"))
                with self.assertRaises(FileExistsError):
                    assets.extract(path, path.parent)


if __name__ == "__main__":
    unittest.main()
