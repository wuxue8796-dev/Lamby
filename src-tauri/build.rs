// 2026-11-30：纯业务测试可在不启动桌面的情况下执行。
fn main() {
    if std::env::var_os("CARGO_FEATURE_DESKTOP").is_some() {
        tauri_build::build();
    }
}
