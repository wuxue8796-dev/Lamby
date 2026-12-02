// 2026-11-30：桌面启动入口。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
fn main() {
    lamby_lib::run();
}
