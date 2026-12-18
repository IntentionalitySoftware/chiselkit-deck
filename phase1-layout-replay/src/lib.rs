mod layout;
mod text;

use serde_json::{json, Value};
use sha2::{Digest, Sha256};

fn apply(req: &Value) -> Result<Value, Value> {
    let old = &req["state"];
    let before = layout::resolve(old)?;
    let mut state = old.clone();
    for edit in req["edits"].as_array().unwrap() {
        let k = edit["key"].as_str().unwrap();
        if !before.contains_key(k) {
            return Err(
                json!({"ok":false,"code":"UnknownKey","message":"Unknown slot","details":{"key":k}}),
            );
        }
        state["text"][k] = edit["text"].clone();
    }
    let scene = layout::resolve(&state).map_err(|mut error| {
        if error["details"]["axis"] == "height" {
            let path = error["proof"]["path"].as_array().unwrap();
            let key = path
                .iter()
                .find(|k| {
                    let k = k.as_str().unwrap();
                    let height =
                        |f: &Value| f["rect"][3].as_i64().unwrap() - f["rect"][1].as_i64().unwrap();
                    state["text"][k] != old["text"][k]
                        && height(&error["proof"]["scene"][k]) > height(&before[k])
                })
                .unwrap()
                .clone();
            error["details"]["key"] = key;
        }
        error
    })?;
    let mut changes = vec![];
    let mut previous = vec![];
    for (k, b) in &before {
        let direct = old["text"][k] != state["text"][k];
        if direct {
            previous.push(json!({"key":k,"text":old["text"][k]}));
        }
        if direct || b != &scene[k] {
            changes.push(json!({"key":k,"direct":direct,
                "before":{"text":old["text"][k],"frame":b},
                "after":{"text":state["text"][k],"frame":scene[k]}}));
        }
    }
    let digest: String = Sha256::digest(state.to_string().as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    Ok(
        json!({"ok":true,"value":{"state":state,"changes":changes,"previous":previous},"scene":scene,"digest":digest}),
    )
}

pub fn run(request: &[u8]) -> Vec<u8> {
    let req = serde_json::from_slice(request).unwrap();
    apply(&req).unwrap_or_else(|e| e).to_string().into_bytes()
}

#[cfg(target_arch = "wasm32")]
mod wasm {
    const LIMIT: usize = 512 * 1024;
    static mut IO: [u8; LIMIT] = [0; LIMIT];
    #[no_mangle]
    pub extern "C" fn buffer() -> *mut u8 {
        (&raw mut IO).cast()
    }
    #[no_mangle]
    pub extern "C" fn batch(n: usize) -> usize {
        let io = unsafe { &mut *(&raw mut IO) };
        let out = super::run(&io[..n]);
        io[..out.len()].copy_from_slice(&out);
        out.len()
    }
}
