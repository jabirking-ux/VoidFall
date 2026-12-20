fn main() {
    #[cfg(windows)]
    {
        for bin in ["voidfall", "voidfall-noc"] {
            println!("cargo:rustc-link-arg-bin={bin}=/MANIFEST:EMBED");
            println!("cargo:rustc-link-arg-bin={bin}=/MANIFESTUAC:level='requireAdministrator' uiAccess='false'");
        }
    }
}
