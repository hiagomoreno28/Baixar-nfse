//! Coloca o ícone, o nome e a versão no executável do Windows.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=icone/notas-de-servico.ico");
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon("icone/notas-de-servico.ico")
        .set("ProductName", "Notas de serviço")
        .set("FileDescription", "Notas de serviço")
        .compile()
        .expect("não foi possível colocar o ícone no executável");
}
