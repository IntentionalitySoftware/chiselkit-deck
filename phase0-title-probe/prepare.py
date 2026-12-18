from pathlib import Path
from hashlib import sha256
import subprocess, tarfile, io


def fetch(url, digest):
    data = subprocess.check_output(["curl", "-fsSL", url])
    assert sha256(data).hexdigest() == digest
    return data


roboto = "https://raw.githubusercontent.com/googlefonts/roboto-2/38062f4b4a0be4346d07a928408da21602545e9e/"
Path("Roboto-Regular.ttf").write_bytes(fetch(roboto+"src/hinted/Roboto-Regular.ttf", "56a45233d29f11b4dfb86d248e921939d115778f87325e7ae8cc108383d6664d"))
Path("FONT-LICENSE").write_bytes(fetch(roboto+"LICENSE", "c71d239df91726fc519c6eb72d318ec65820627232b2f796219e87dcf35d0ab4"))
archive = fetch("https://static.crates.io/crates/oxml-layout/oxml-layout-0.16.0.crate", "321abd8dd33cf0d46bfeb701b9d420b905819da86fedd8dffe0411a379c767ca")
dest = Path("trimmed-layout")
dest.mkdir()
(dest/"LICENSE").write_bytes(fetch("https://raw.githubusercontent.com/tensorbee/rdocx/190cf33a06fe1be8fe4ecce1670fe53aa22e17c9/LICENSE","758ff824fa4418fadbdd5be334b33a13fa82ae78488cc776234c31e58187ae52"))
with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
    for member in tar:
        name = member.name.split("/",1)[1]
        if not (name == "Cargo.toml" or name.startswith("src/")) or not member.isfile():
            continue
        text = tar.extractfile(member).read().decode()
        if name == "Cargo.toml":
            text = text[:text.index("[dependencies.hypher]")] + text[text.index("[dependencies.icu_segmenter]"):]
        if name == "src/line.rs":
            text = text[:text.index("fn supported_hyphenation_language")] + "fn hyphenation_opportunities(_: &str, _: &str) -> Vec<usize> { Vec::new() }\n" + text[text.index("fn hyphenation_base"):]
        if name == "src/bundled_fonts.rs":
            text = """use std::sync::Arc;
pub(crate) fn register_bundled_faces(_: &mut fontdb::Database) {}
pub(crate) fn registered_bundled_ordinal(_: &Arc<dyn AsRef<[u8]> + Send + Sync>) -> Option<usize> { None }
pub(crate) fn bundled_font_source(_: usize) -> Option<Arc<[u8]>> { None }
pub fn bundled_font_data() -> Vec<(&'static str, &'static [u8])> { Vec::new() }
"""
        path = dest/name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
