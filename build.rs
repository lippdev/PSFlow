use std::{env, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=assets/psflow.rc");
    println!("cargo:rerun-if-changed=assets/PSFlow.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("assets/psflow.rc", embed_resource::NONE)
            .manifest_required()
            .expect("compile PSFlow icon");
    }
    println!("cargo:rerun-if-env-changed=PORTAL_NATIVE_DIR");
    let dir = env::var_os("PORTAL_NATIVE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("native"));
    println!("cargo:rustc-link-search=native={}", dir.display());
    println!("cargo:rustc-link-lib=dylib=portal_media");
}
