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
        if cfg!(any(
            feature = "preview-0410",
            feature = "preview-0510",
            feature = "preview-0708",
            feature = "preview-regression"
        )) {
            use winresource::VersionInfo;
            let (lesson, minor, revision) = if cfg!(feature = "preview-regression") {
                ("04-10", 7_u64, 3)
            } else if cfg!(feature = "preview-0708") {
                ("07-08", 7_u64, 2)
            } else if cfg!(feature = "preview-0510") {
                ("05-10", 6, 2)
            } else {
                ("04-10", 6, 1)
            };
            let version = (minor << 32) | revision;
            resource
                .set("FileDescription", &format!("RustLab {lesson} Preview"))
                .set("OriginalFilename", &format!("RustLab-{lesson}.exe"))
                .set("FileVersion", &format!("0.{minor}.0.{revision}"))
                .set("ProductVersion", &format!("0.{minor}.0-preview.{revision}"))
                .set_version_info(VersionInfo::FILEVERSION, version)
                .set_version_info(VersionInfo::PRODUCTVERSION, version);
        }
        resource.compile().expect("embed RustLab Windows resources");
    }
}
