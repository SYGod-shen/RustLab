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
        if cfg!(any(feature = "preview-0410", feature = "preview-0510")) {
            use winresource::VersionInfo;
            let (lesson, revision) = if cfg!(feature = "preview-0510") {
                ("05-10", 2)
            } else {
                ("04-10", 1)
            };
            let version = (6_u64 << 32) | revision;
            resource
                .set("FileDescription", &format!("RustLab {lesson} Preview"))
                .set("OriginalFilename", &format!("RustLab-{lesson}.exe"))
                .set("FileVersion", &format!("0.6.0.{revision}"))
                .set("ProductVersion", &format!("0.6.0-preview.{revision}"))
                .set_version_info(VersionInfo::FILEVERSION, version)
                .set_version_info(VersionInfo::PRODUCTVERSION, version);
        }
        resource.compile().expect("embed RustLab Windows resources");
    }
}
