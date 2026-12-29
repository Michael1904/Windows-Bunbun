fn main() {
    println!("cargo:rerun-if-changed=app.ico");
    println!("cargo:rerun-if-changed=app.manifest");
    winresource::WindowsResource::new().set_icon("app.ico").set_manifest_file("app.manifest").set("ProductName", "Bunbun").set("FileDescription", "Bunbun").compile().unwrap();
}
