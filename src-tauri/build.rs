fn main() {
    // Theo doi tung file frontend de cargo nhung lai asset khi co thay doi
    // (chi theo doi thu muc thi sua noi dung file se khong trigger rebuild).
    println!("cargo:rerun-if-changed=../dist");
    if let Ok(entries) = std::fs::read_dir("../dist") {
        for entry in entries.flatten() {
            println!(
                "cargo:rerun-if-changed=../dist/{}",
                entry.file_name().to_string_lossy()
            );
        }
    }
    tauri_build::build()
}
