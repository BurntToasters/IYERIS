//! A launch must resolve a local URI exactly once, preserve literal argv paths, and skip
//! malformed or non-local inputs while still considering later arguments.

use std::fs;
use std::path::Path;

use iyeris_core::launch::first_open_path_arg;
use serde_json::{json, Value};

pub(super) fn resolve_targets(root: &Path) -> Result<Value, String> {
    let directory = tempfile::tempdir_in(root).map_err(|error| error.to_string())?;
    let target = directory.path().join("local # %20 note.txt");
    let decoy = directory.path().join("fallback.txt");
    fs::write(&target, b"launch target\n").map_err(|error| error.to_string())?;
    fs::write(&decoy, b"fallback\n").map_err(|error| error.to_string())?;
    fs::write(directory.path().join("bad%ZZ.txt"), b"literal percent\n")
        .map_err(|error| error.to_string())?;
    let target = target.canonicalize().map_err(|error| error.to_string())?;
    let decoy = decoy.canonicalize().map_err(|error| error.to_string())?;
    let parent = directory.path().to_string_lossy();
    #[cfg(windows)]
    let parent = format!("/{}", parent.trim_start_matches(r"\\?\").replace('\\', "/"));
    let parent = parent
        .replace('%', "%25")
        .replace(' ', "%20")
        .replace('#', "%23");
    let uri_path = format!("{parent}/local%20%23%20%2520%20note.txt");
    let target = target.to_string_lossy().into_owned();
    let decoy = decoy.to_string_lossy().into_owned();
    let rejected = [
        format!("file://remote.invalid{uri_path}"),
        format!("file://{uri_path}?ignored"),
        format!("file://{uri_path}#ignored"),
        format!("file://{uri_path}%00"),
        format!("file://{parent}/bad%ZZ.txt"),
    ];
    for arg in rejected {
        let resolved = first_open_path_arg(&["iyeris".into(), arg, decoy.clone()]);
        if resolved.as_deref() != Some(&decoy) {
            return Err("Invalid launch URI prevented fallback to the next local path".into());
        }
    }
    for (kind, arg) in [
        ("plain", target.clone()),
        ("local URI", format!("file://{uri_path}")),
        ("localhost URI", format!("FILE://LOCALHOST{uri_path}")),
    ] {
        let resolved = first_open_path_arg(&["iyeris".into(), arg, decoy.clone()]);
        if resolved.as_deref() != Some(&target) {
            return Err(format!(
                "{kind} did not resolve to the intended existing file"
            ));
        }
    }
    Ok(json!({"target": "local # %20 note.txt", "accepted": 3, "fallbacks": 5}))
}
