fn main() {
    // Tauri does not watch the icons, so a new one would not reach the program.
    println!("cargo:rerun-if-changed=icons");
    tauri_build::build()
}
