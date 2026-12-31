fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/app.ico");
    res.set("FileDescription", "BipWhenMove");
    res.set("ProductName", "BipWhenMove");
    res.set("OriginalFilename", "BipWhenMove.exe");
    res.set("InternalName", "BipWhenMove");
    res.set("CompanyName", "BipWhenMove");
    res.set("LegalCopyright", "Copyright (C) 2026 BipWhenMove");
    res.set(
        "Comments",
        "Beep when motion is detected in a selected screen area.",
    );
    res.set_version_info(winresource::VersionInfo::FILEVERSION, 0x0001_0000_0000_0000);
    res.set_version_info(
        winresource::VersionInfo::PRODUCTVERSION,
        0x0001_0000_0000_0000,
    );
    res.compile()
        .expect("Unable to embed Windows icon and version information");
}
