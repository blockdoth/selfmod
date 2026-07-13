use std::error::Error;
use std::path::PathBuf;
use std::{env, fs};

const DEBUG_BIN_PATH: &str = "./target/debug/selfmodb";
const RELEASE_BIN_PATH: &str = "./target/release/selfmodb";

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed={DEBUG_BIN_PATH}");
    println!("cargo:rerun-if-changed={RELEASE_BIN_PATH}");

    let out_dir = PathBuf::from(env::var("OUT_DIR")?);
    let out_path = out_dir.join("generated.rs");
    let mut out = String::new();

    let debug_path = PathBuf::from(DEBUG_BIN_PATH);
    let release_path = PathBuf::from(RELEASE_BIN_PATH);

    let res = match (debug_path.exists(), release_path.exists()) {
        (true, false) => Some((debug_path, true)),
        (false, true) => Some((release_path, false)),

        (true, true) => {
            if fs::metadata(&debug_path)?.modified()? > fs::metadata(&release_path)?.modified()? {
                Some((debug_path, true))
            } else {
                Some((release_path, false))
            }
        }

        (false, false) => None,
    };

    match res {
        Some((prev_bin_path, is_debug)) => {
            let destination = out_dir.join("newest_bin");
            fs::copy(&prev_bin_path, &destination)?;

            println!("cargo:warning=embedding binary path: {}", prev_bin_path.display());

            if is_debug {
              out.push_str("static PREV_BIN_TYPE: Option<&str> = Some(\"debug\");");
            }else {
              out.push_str("static PREV_BIN_TYPE: Option<&str> = Some(\"release\");");

            }
            
            out.push_str(&format!(
                "static PREV_BIN_PATH: Option<&str> = Some({destination:?});"
            ));
        }

        None => {
            println!("cargo:warning=no existing selfmod binary found");

            out.push_str("static PREV_BIN_TYPE: Option<&str> = None;");
            out.push_str("static PREV_BIN_PATH: Option<&str> = None;");
        }
    };

    fs::write(out_path, out)?;

    Ok(())
}
