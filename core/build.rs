//! Builds one character into the program: the folder in `characters` that the
//! VIPET_CHARACTER environment variable names, or the masked lovebird.

use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::{env, fs};

const DEFAULT_CHARACTER: &str = "masked-lovebird";

fn files_in(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap_or_else(|e| panic!("cannot read {}: {e}", folder.display())) {
        let path = entry.unwrap().path();
        if path.is_dir() { files_in(&path, found) } else { found.push(path) }
    }
}

fn main() {
    let project = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("set by Cargo")).join("..");
    let name = env::var("VIPET_CHARACTER").unwrap_or_else(|_| DEFAULT_CHARACTER.into());
    let character = project.join("characters").join(&name);
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("set by Cargo"));
    println!("cargo:rerun-if-env-changed=VIPET_CHARACTER");
    println!("cargo:rerun-if-changed={}", character.display());

    let mut files = Vec::new();
    files_in(&character, &mut files);
    files.retain(|file| *file != character.join("icon.ico")); // Only the Windows program needs it.
    files.sort();
    let mut code = String::from("&[\n");
    for file in files {
        let inside = file.strip_prefix(&character).unwrap().to_str().expect("a plain file name").replace('\\', "/");
        writeln!(code, "({inside:?}, include_bytes!({file:?})),").unwrap();
    }
    code.push(']');
    fs::write(out.join("built_in.rs"), code).unwrap();
}
