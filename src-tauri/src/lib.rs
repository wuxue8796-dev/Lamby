// 2026-11-30：业务库独立于桌面，可直接测试本地数据与计时。
#[cfg(feature = "desktop")]
mod desktop;
#[cfg(feature = "desktop")]
mod keyboard;
pub mod store;
#[cfg(feature = "desktop")]
pub use desktop::run;

// 2026-11-30：独立领域模块共享同一个 SQLite 连接。
pub mod autostart;
mod features;
#[cfg(feature = "desktop")]
pub mod hotkeys;
pub mod integrations;
pub mod lunar;
pub mod presence;
pub mod routines;
pub mod vocabulary;
