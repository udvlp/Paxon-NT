//! Embeds a manifest with `requestedExecutionLevel asInvoker` into the helper (Windows, MSVC).
//!
//! Without it Windows runs a 32-bit program like this one with UAC virtualization: it reads
//! `HKLM\Software\FlexNet` through a copy under `HKCU\Software\Classes\VirtualStore` first,
//! which an old FlexNet set up without administrator rights may have left there, naming a
//! folder that is gone ("DLL nicht gefunden"). With the manifest it reads the machine's own
//! value, as it does with administrator rights.

fn main() {
    let windows = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows");
    let msvc = std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    if windows && msvc {
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg-bins=/MANIFESTUAC:level='asInvoker' uiAccess='false'");
    }
    println!("cargo:rerun-if-changed=build.rs");
}
