fn main() {
    slint_build::compile_with_config(
        "ui/app.slint",
        slint_build::CompilerConfiguration::new().with_style("fluent-light".into()),
    )
    .expect("no se pudo compilar la interfaz");
    // Icono y manifiesto del ejecutable.
    embed_resource::compile("assets/app.rc", embed_resource::NONE).manifest_optional().unwrap();
}
