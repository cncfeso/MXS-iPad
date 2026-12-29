"""Assemble the read-only game from an exact allowlist, never from a Save folder."""
from collections import Counter
from pathlib import Path, PurePosixPath
import hashlib
import json
import sys
import zipfile

MANIFEST = json.loads(Path(__file__).with_name("resources.json").read_text("utf-8"))
IPA_ROOT = "Payload/MXS.app/Game/"


def resource_name(name):
    parts = PurePosixPath(name).parts
    if not parts or str(PurePosixPath(name)) != name or "\\" in name or ":" in name:
        return False
    if len(parts) == 2 and parts[0] == "Data":
        return name.lower().endswith((".wolf", ".ttf"))
    return len(parts) == 1 and (name.lower().endswith(".ttf") or name == "dlc.dat")


if (not all(map(resource_name, MANIFEST))
        or Counter(Path(name).suffix.lower() for name in MANIFEST) != {".wolf": 23, ".ttf": 9, ".dat": 1}):
    raise ValueError("Unexpected resource manifest")


def source_prefix(archive):
    names = Counter(archive.namelist())
    prefix = IPA_ROOT if IPA_ROOT + "Data/BasicData.wolf" in names else ""
    if any(names[prefix + name] != 1 for name in MANIFEST):
        raise ValueError("Missing or duplicate game files in the input archive")
    return prefix


def extract(source, target):
    if target.exists():
        raise FileExistsError("Use a fresh staging folder")
    with zipfile.ZipFile(source) as archive:
        prefix = source_prefix(archive)
        for name, checksum in MANIFEST.items():
            entry = archive.getinfo(prefix + name)
            dest = target / name
            if not dest.resolve().is_relative_to(target.resolve()):
                raise ValueError(name)
            dest.parent.mkdir(exist_ok=True, parents=True)
            digest = hashlib.sha256()
            with archive.open(entry) as src, dest.open("xb") as out:
                while block := src.read(1024 * 1024):
                    digest.update(block)
                    out.write(block)
            if digest.hexdigest() != checksum:
                raise ValueError("Game file differs from manifest: " + name)
    print(f"Extracted {len(MANIFEST)} verified resources. No save data.")


def check_tree(game):
    items = list(game.rglob("*"))
    if any(p.is_symlink() for p in items):
        raise ValueError("Symlinks are not allowed in the application")
    if {p.relative_to(game).as_posix() for p in items} != set(MANIFEST) | {"Data"}:
        raise ValueError("Extra or missing game files. Check for saves and backups.")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit("Usage: python assets.py source.zip-or-ipa empty-app-directory")
    game = Path(sys.argv[2]) / "Game"
    extract(Path(sys.argv[1]), game)
    check_tree(game)
