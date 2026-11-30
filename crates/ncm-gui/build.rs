fn main() {
    println!("cargo:rerun-if-changed=assets/ncm2mp3.rc");
    println!("cargo:rerun-if-changed=assets/ncm2mp3.ico");

    if std::env::var_os("CARGO_CFG_TARGET_OS").is_some_and(|os| os == "windows") {
        embed_resource::compile_for("assets/ncm2mp3.rc", ["ncm2mp3-gui"], embed_resource::NONE)
            .manifest_required()
            .expect("failed to embed the Windows app icon");
    }
}
