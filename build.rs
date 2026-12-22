//! Links the precompiled icon, cursors, manifest, and version into `wisp.exe`. The compiled file is
//! kept in `assets/`, so building does not require the Windows SDK's `rc.exe`.

fn main() {
    println!("cargo:rerun-if-changed=assets/wisp.res");
    println!(
        "cargo:rustc-link-arg-bins={}/assets/wisp.res",
        env!("CARGO_MANIFEST_DIR")
    );
}
