use std::error::Error;
use std::path::PathBuf;
use std::{env, fs};

const DEBUG_BIN_PATH: &str = "./target/debug/selfmod";
const RELEASE_BIN_PATH: &str = "./target/release/selfmod";

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed={DEBUG_BIN_PATH}");
    println!("cargo:rerun-if-changed={RELEASE_BIN_PATH}");

    let out_dir = PathBuf::from(env::var("OUT_DIR")?);
    let out_path = out_dir.join("generated.rs");
    let mut out = String::new();

    let debug_path = PathBuf::from(DEBUG_BIN_PATH);
    let release_path = PathBuf::from(RELEASE_BIN_PATH);

    let newest_bin_path = match (debug_path.exists(), release_path.exists()) {
        (true, false) => Some(debug_path),
        (false, true) => Some(release_path),

        (true, true) => {
            if fs::metadata(&debug_path)?.modified()? > fs::metadata(&release_path)?.modified()? {
                Some(debug_path)
            } else {
                Some(release_path)
            }
        }

        (false, false) => None,
    };

    match newest_bin_path {
        Some(source) => {
            let destination = out_dir.join("embedded");
            fs::copy(&source, &destination)?;

            println!("cargo:warning=embedding binary path: {}", source.display());

            out.push_str(&format!(
                "static PREV_BIN_PATH: Option<&str> = Some({destination:?});"
            ));
        }

        None => {
            println!("cargo:warning=no existing selfmod binary found");

            out.push_str("static PREV_BIN_PATH: Option<String> = None;");
        }
    };

    fs::write(out_path, out)?;


    Ok(())
}
