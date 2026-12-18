fn main() {
    // Embed VERSIONINFO so the DLL has proper Windows file properties.
    println!("cargo:rerun-if-changed=car_spawner.rc");
    let _ = embed_resource::compile("car_spawner.rc", embed_resource::NONE);
}
