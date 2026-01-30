// Build script to embed icon in Windows executable

#[cfg(target_os = "windows")]
fn main() {
    let mut res = winresource::WindowsResource::new();
    
    // Check if icon exists, if not use a default
    if std::path::Path::new("icon.ico").exists() {
        res.set_icon("icon.ico");
    }
    
    res.compile().unwrap();
}

#[cfg(not(target_os = "windows"))]
fn main() {
    // No-op on non-Windows platforms
}
