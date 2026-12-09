use std::{env, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=locales");
    let mut catalogs = std::fs::read_dir("locales")
        .expect("read translation catalogs")
        .map(|entry| entry.expect("read catalog path").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect::<Vec<_>>();
    catalogs.sort();
    let mut includes = String::from("&[\n");
    for path in catalogs {
        let file = path
            .file_name()
            .unwrap()
            .to_str()
            .expect("UTF-8 catalog name");
        includes.push_str(&format!(
            "    include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/locales/\", {file:?})),\n"
        ));
    }
    includes.push(']');
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo output directory"));
    std::fs::write(out.join("catalogs.rs"), includes).expect("embed translation catalogs");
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
