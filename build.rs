fn main() {
    println!("cargo:rerun-if-changed=assets/icons/tiya-icon.ico");

    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icons/tiya-icon.ico");
        res.set("ProductName", "Tiya Photos");
        res.set("CompanyName", "Rituraj (Tiya Software)");
        res.set(
            "FileDescription",
            "Tiya Photos by Rituraj — Your photos. Your memories. Your world.",
        );
        res.set("LegalCopyright", "Copyright (C) Rituraj — Tiya Software");
        if let Err(err) = res.compile() {
            println!("cargo:warning=winresource compile skipped: {err}");
        }
    }
}
