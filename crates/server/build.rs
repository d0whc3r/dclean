//! Picks the UI folder that the server embeds: the built UI, or a placeholder page when
//! `apps/desktop/dist` is not built yet, so the server always compiles.

use std::path::PathBuf;

const PLACEHOLDER: &str = "<!doctype html>\n<title>dclean</title>\n<p>The dclean UI is not built. Run <code>pnpm build</code>, then build dclean again.</p>\n";

fn main() -> std::io::Result<()> {
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default());
    let dist = manifest.join("../../apps/desktop/dist");
    println!("cargo:rerun-if-changed={}", dist.display());
    let dir = if dist.join("index.html").is_file() {
        dist
    } else {
        let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default()).join("ui");
        std::fs::create_dir_all(&out)?;
        std::fs::write(out.join("index.html"), PLACEHOLDER)?;
        out
    };
    println!("cargo:rustc-env=DCLEAN_UI_DIR={}", dir.display());
    Ok(())
}
