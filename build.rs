//! Puts the icon into the .exe, so that Explorer and the taskbar show it.
fn main() {
    println!("cargo:rerun-if-changed=assets/veloci.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut resource = winresource::WindowsResource::new();
    resource.set_icon("assets/veloci.ico");
    resource.set("ProductName", "Veloci");
    resource.set("FileDescription", "Veloci terminal");
    // The app works without an icon, so a missing resource compiler isn't fatal.
    if let Err(error) = resource.compile() {
        println!("cargo:warning=No icon in the .exe: {error}");
    }
}
