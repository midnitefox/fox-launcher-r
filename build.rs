fn main() {
    slint_build::compile_with_config(
        "ui/fox.slint",
        slint_build::CompilerConfiguration::new()
            .with_style("fluent-dark".into())
            .embed_resources(slint_build::EmbedResourcesKind::EmbedFiles),
    )
    .unwrap();
    let root = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo:rustc-link-arg-bin=fox-launcher-r={root}/art/fox.res");
    println!("cargo:rerun-if-changed=art");
}
