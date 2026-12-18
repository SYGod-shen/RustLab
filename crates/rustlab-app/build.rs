fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=RustLab.ico");
        println!("cargo:rerun-if-changed=Cargo.toml");
        winresource::WindowsResource::new()
            .set("ProductName", "RustLab")
            .set("FileDescription", "RustLab")
            .set("OriginalFilename", "RustLab.exe")
            .set_icon("RustLab.ico")
            .compile()
            .expect("embed RustLab Windows resources");
    }
}
