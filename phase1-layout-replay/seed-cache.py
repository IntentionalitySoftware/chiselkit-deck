"""Optional offline bootstrap from an existing Cargo home; reads only the source registry."""
from hashlib import sha256
from pathlib import Path
from shutil import copyfile
import sys
import tomllib

registry=Path(sys.argv[1]).expanduser()/"registry"
out=Path(".cargo-local/registry")
index="index.crates.io-1949cf8c6b5b557f"

def copy(rel,digest=None):
    src=registry/rel
    dest=out/rel
    if digest:
        assert sha256(src.read_bytes()).hexdigest()==digest
    if not dest.exists():
        dest.parent.mkdir(parents=True,exist_ok=True)
        copyfile(src,dest)

prefix=Path("index")/index
copy(prefix/"config.json")
for package in tomllib.loads(Path("Cargo.lock").read_text())["package"]:
    if "source" not in package:
        continue
    name=package["name"]
    version=package["version"]
    subdir=f"{name[:2]}/{name[2:4]}" if len(name)>=4 else f"3/{name[0]}" if len(name)==3 else str(len(name))
    copy(prefix/".cache"/subdir/name)
    copy(Path("cache")/index/f"{name}-{version}.crate",package["checksum"])
