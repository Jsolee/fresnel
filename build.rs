// Windows: embed the icon and version info in Fresnel.exe.
fn main() {
    println!("cargo:rerun-if-changed=brand/icon/fresnel.ico");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("brand/icon/fresnel.ico").set("ProductName", "Fresnel").set("FileDescription", "Fresnel");
        r.compile().expect("Windows resources");
    }
}
