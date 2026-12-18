fn main() {
    // Compile injector.rc with rc.exe (located by embed-resource): embeds the Common Controls v6
    // application manifest (required by NWG for GetWindowSubclass and visual styles) and version info.
    println!("cargo:rerun-if-changed=injector.manifest");
    println!("cargo:rerun-if-changed=injector.rc");
    let _ = embed_resource::compile("injector.rc", embed_resource::NONE);
}
