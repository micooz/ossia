//! Platform support shared by local ONNX audio models.

/// Whether the bundled local audio workers are available on this platform.
pub fn supported() -> bool {
    cfg!(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "windows", target_arch = "x86_64")
    ))
}
