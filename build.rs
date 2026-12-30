fn main() {
    // 从 tauri.conf.json 读取版本号，注入为 APP_VERSION（main.rs 里 env! 使用）
    let conf = std::fs::read_to_string("src-tauri/tauri.conf.json").unwrap_or_default();
    let v = conf
        .split("\"version\"")
        .nth(1)
        .and_then(|s| s.split('"').nth(1))
        .unwrap_or("0.0.0")
        .to_string();
    println!("cargo:rerun-if-changed=src-tauri/tauri.conf.json");
    println!("cargo:rustc-env=APP_VERSION={v}");
}