// 2026-12-03：原生零依赖开机自启管理（macOS LaunchAgents / Windows 注册表 Run），无需额外网络依赖。
use std::path::{Path, PathBuf};

const LABEL: &str = "com.lamby.desktop";

fn xml_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

// 2026-12-03：生成标准 macOS LaunchAgent plist，停用时保留文件但将 RunAtLoad 设为 false、Disabled 设为 true。
pub fn render_launch_agent_plist(exe_path: &Path, enabled: bool) -> String {
    let escaped = xml_escape(&exe_path.to_string_lossy());
    let run_at_load = if enabled { "<true/>" } else { "<false/>" };
    let disabled = if enabled { "<false/>" } else { "<true/>" };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>{LABEL}</string>
  <key>ProgramArguments</key>
  <array>
    <string>{escaped}</string>
  </array>
  <key>RunAtLoad</key>
  {run_at_load}
  <key>Disabled</key>
  {disabled}
</dict>
</plist>
"#
    )
}

pub fn parse_launch_agent_enabled(plist_content: &str) -> bool {
    let has_run = plist_content.contains("<key>RunAtLoad</key>")
        && plist_content
            .split("<key>RunAtLoad</key>")
            .nth(1)
            .and_then(|rest| rest.trim_start().strip_prefix("<true/>"))
            .is_some();
    let is_disabled = plist_content.contains("<key>Disabled</key>")
        && plist_content
            .split("<key>Disabled</key>")
            .nth(1)
            .and_then(|rest| rest.trim_start().strip_prefix("<true/>"))
            .is_some();
    has_run && !is_disabled
}

#[cfg(target_os = "macos")]
fn plist_path() -> Result<PathBuf, String> {
    let home = crate::integrations::user_home_dir().ok_or("无法获取用户主目录")?;
    Ok(home
        .join("Library")
        .join("LaunchAgents")
        .join(format!("{LABEL}.plist")))
}

pub fn is_enabled() -> Result<bool, String> {
    #[cfg(target_os = "macos")]
    {
        let path = plist_path()?;
        if !path.is_file() {
            return Ok(false);
        }
        let raw = std::fs::read_to_string(&path).map_err(|e| format!("读取开机自启配置失败：{e}"))?;
        Ok(parse_launch_agent_enabled(&raw))
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let out = std::process::Command::new("reg")
            .args([
                "query",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                "/v",
                "Lamby",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("检查 Windows 开机自启失败：{e}"))?;
        Ok(out.status.success())
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        Ok(false)
    }
}

pub fn set_enabled(enabled: bool) -> Result<bool, String> {
    #[cfg(target_os = "macos")]
    {
        let path = plist_path()?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("创建 LaunchAgents 目录失败：{e}"))?;
        }
        let exe = std::env::current_exe().map_err(|e| format!("无法获取当前程序路径：{e}"))?;
        let content = render_launch_agent_plist(&exe, enabled);
        std::fs::write(&path, content).map_err(|e| format!("写入开机自启配置失败：{e}"))?;
        Ok(enabled)
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        if enabled {
            let exe = std::env::current_exe().map_err(|e| format!("无法获取当前程序路径：{e}"))?;
            let value = format!("\"{}\"", exe.to_string_lossy());
            let status = std::process::Command::new("reg")
                .args([
                    "add",
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                    "/v",
                    "Lamby",
                    "/t",
                    "REG_SZ",
                    "/d",
                    &value,
                    "/f",
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .status()
                .map_err(|e| format!("写入 Windows 开机自启失败：{e}"))?;
            if !status.success() {
                return Err("写入 Windows 开机自启项失败".into());
            }
        } else {
            let _ = std::process::Command::new("reg")
                .args([
                    "delete",
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                    "/v",
                    "Lamby",
                    "/f",
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .status();
        }
        Ok(enabled)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = enabled;
        Err("当前系统暂不支持开机自启配置".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plist_reflects_enabled_and_disabled_states() {
        let exe = Path::new("/Applications/Lamby & Co.app/Contents/MacOS/lamby");
        let on = render_launch_agent_plist(exe, true);
        assert!(on.contains("Lamby &amp; Co.app"));
        assert!(parse_launch_agent_enabled(&on));

        let off = render_launch_agent_plist(exe, false);
        assert!(!parse_launch_agent_enabled(&off));
    }
}
