// Icon and version information of the Windows executable.
fn main() {
    println!("cargo:rerun-if-changed=assets/comix.ico");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") && std::path::Path::new("assets/comix.ico").exists() {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("assets/comix.ico");
        r.set("ProductName", "Comix");
        r.set("FileDescription", "Comix - Comic Book Viewer");
        r.set("LegalCopyright", "© 2005-2009 Pontus Ekberg, © 2026 Sebastian Sotomontes. GPL v2+");
        r.compile().expect("windows resources");
    }
}