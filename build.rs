fn main() {
    println!("cargo:rerun-if-changed=packaging/windows/d406-viewer.rc");
    println!("cargo:rerun-if-changed=assets/appicons/icon.ico");

    #[cfg(target_os = "windows")]
    {
        embed_resource::compile("packaging/windows/d406-viewer.rc", embed_resource::NONE)
            .manifest_optional()
            .unwrap();
    }
}
