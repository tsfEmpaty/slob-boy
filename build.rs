//! Embeds the app icon and version info into the Windows executable.
//! Only the MSVC toolchain is used for release builds, so other Windows
//! toolchains (e.g. GNU without windres) simply skip this step.

fn main() {
    println!("cargo:rerun-if-changed=assets/icon/icon.ico");
    #[cfg(windows)]
    {
        let windows = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows");
        let msvc = std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
        if !(windows && msvc) {
            return;
        }
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon/icon.ico");
        res.set("ProductName", "Slob Boy");
        res.set("FileDescription", "Slob Boy");
        if let Err(e) = res.compile() {
            println!("cargo:warning=could not embed the icon: {e}");
        }
    }
}
