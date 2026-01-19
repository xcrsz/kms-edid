fn main() {
    cc::Build::new()
        .file("src/drm_consts.c")
        .compile("drm_consts");

    println!("cargo:rerun-if-changed=src/drm_consts.c");
}
