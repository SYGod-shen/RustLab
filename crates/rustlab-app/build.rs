fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=RustLab.ico");
        println!("cargo:rerun-if-changed=Cargo.toml");
        let mut resource = winresource::WindowsResource::new();
        resource
            .set("ProductName", "RustLab")
            .set("FileDescription", "RustLab")
            .set("OriginalFilename", "RustLab.exe")
            .set_icon("RustLab.ico");
        if cfg!(feature = "preview-0410") {
            use winresource::VersionInfo;
            let version = (6_u64 << 32) | 1;
            resource
                .set("FileDescription", "RustLab 04-10 Preview")
                .set("OriginalFilename", "RustLab-04-10.exe")
                .set("FileVersion", "0.6.0.1")
                .set("ProductVersion", "0.6.0-preview.1")
                .set_version_info(VersionInfo::FILEVERSION, version)
                .set_version_info(VersionInfo::PRODUCTVERSION, version);
        }
        resource.compile().expect("embed RustLab Windows resources");
    }
}
