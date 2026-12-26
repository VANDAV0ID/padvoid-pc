//! Puts the icon and version details into the Windows executable.

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("assets/icon.ico");
        r.set("ProductName", "PadVoid");
        r.set("FileDescription", "PadVoid controller tester");
        if let Err(e) = r.compile() {
            println!("cargo:warning=The executable gets no icon: {e}");
        }
    }
}
