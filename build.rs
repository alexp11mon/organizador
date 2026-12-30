fn main() {
    println!("cargo::rerun-if-changed=icono.ico");
    winresource::WindowsResource::new().set_icon("icono.ico").compile().expect("no se pudo incrustar el icono");
}
