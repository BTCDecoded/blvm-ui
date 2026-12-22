fn main() {
    println!("cargo:rerun-if-changed=deploy/windows/commons-node.ico");
    println!("cargo:rerun-if-changed=deploy/windows/commons-node.manifest");

    #[cfg(windows)]
    {
        if std::env::var_os("CARGO_FEATURE_DESKTOP").is_some() {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("deploy/windows/commons-node.ico");
            res.set("ProductName", "Commons Node");
            res.set("FileDescription", "Commons Node — Bitcoin Commons Operator Console");
            res.set("CompanyName", "Bitcoin Commons");
            res.set("LegalCopyright", "Copyright (c) Bitcoin Commons Contributors");
            res.set_manifest_file("deploy/windows/commons-node.manifest");
            if let Err(e) = res.compile() {
                panic!("failed to compile Windows resource for commons-node: {e}");
            }
        }
    }
}
