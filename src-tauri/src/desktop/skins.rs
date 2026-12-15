// 2026-12-14：本地自定义皮肤包加载器（<app_data_dir>/skins/<slug>/skin.json + 最多 6 帧图片），零新增第三方依赖。
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Component, Path, PathBuf};

const MAX_FRAME_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Clone, Serialize, Deserialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct CustomSkinFrames {
    pub idle: String,
    pub tap_l: String,
    pub tap_r: String,
    pub cup: String,
    pub celebrate: String,
    pub sleepy: String,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CustomSkin {
    pub id: String,
    pub name: String,
    pub frames: CustomSkinFrames,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct SkinManifest {
    name: Option<String>,
    frames: Option<SkinManifestFrames>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct SkinManifestFrames {
    idle: Option<String>,
    tap_l: Option<String>,
    tap_r: Option<String>,
    cup: Option<String>,
    celebrate: Option<String>,
    sleepy: Option<String>,
}

pub fn skins_dir(app_dir: &Path) -> PathBuf {
    app_dir.join("skins")
}

// 2026-12-14：纯标准库 Base64 编码，避免为读取本地皮肤图引入额外 crate。
fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn is_safe_relative(rel: &str) -> bool {
    let p = Path::new(rel);
    !rel.trim().is_empty()
        && !p.is_absolute()
        && p.components()
            .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}

fn mime_for(path: &Path) -> Option<&'static str> {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => Some("image/png"),
        Some("webp") => Some("image/webp"),
        Some("gif") => Some("image/gif"),
        Some("jpg") | Some("jpeg") => Some("image/jpeg"),
        Some("svg") => Some("image/svg+xml"),
        _ => None,
    }
}

fn read_frame_data_url(skin_root: &Path, file_name: &str) -> Option<String> {
    if !is_safe_relative(file_name) {
        return None;
    }
    let path = skin_root.join(file_name);
    let mime = mime_for(&path)?;
    let meta = fs::metadata(&path).ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_FRAME_BYTES {
        return None;
    }
    let bytes = fs::read(&path).ok()?;
    Some(format!("data:{mime};base64,{}", encode_base64(&bytes)))
}

pub fn ensure_skins_dir(app_dir: &Path) -> Result<PathBuf, String> {
    let dir = skins_dir(app_dir);
    fs::create_dir_all(&dir).map_err(|e| format!("无法创建皮肤目录：{e}"))?;
    let readme = dir.join("README.txt");
    if !readme.exists() {
        let guide = concat!(
            "Lamby 自定义皮肤包说明\n",
            "=======================\n",
            "在此目录下新建子文件夹（如 my-cat），放入 skin.json 与 PNG/WebP/GIF 图片即可：\n\n",
            "skin.json 示例：\n",
            "{\n",
            "  \"name\": \"小橘猫\",\n",
            "  \"frames\": {\n",
            "    \"idle\": \"idle.png\",\n",
            "    \"tapL\": \"tapL.png\",\n",
            "    \"tapR\": \"tapR.png\",\n",
            "    \"cup\": \"cup.png\",\n",
            "    \"celebrate\": \"celebrate.png\",\n",
            "    \"sleepy\": \"sleepy.png\"\n",
            "  }\n",
            "}\n\n",
            "提示：至少提供 idle.png，其余动作帧省略时自动回退到 idle.png；单图不超过 2MB。\n"
        );
        let _ = fs::write(readme, guide);
    }
    Ok(dir)
}

pub fn load_custom_skins(app_dir: &Path) -> Vec<CustomSkin> {
    let dir = skins_dir(app_dir);
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(slug) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        let skin_id = format!("custom:{slug}");
        if !crate::store::is_valid_skin_id(&skin_id) {
            continue;
        }
        let manifest: SkinManifest = fs::read_to_string(path.join("skin.json"))
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default();
        let mf = manifest.frames.unwrap_or_default();
        let idle_file = mf.idle.as_deref().unwrap_or("idle.png");
        let Some(idle) = read_frame_data_url(&path, idle_file) else {
            continue;
        };
        let load_or_idle = |custom: Option<&str>, fallback: &str| {
            read_frame_data_url(&path, custom.unwrap_or(fallback)).unwrap_or_else(|| idle.clone())
        };
        let name = manifest
            .name
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| slug.to_string());
        out.push(CustomSkin {
            id: skin_id,
            name,
            frames: CustomSkinFrames {
                tap_l: load_or_idle(mf.tap_l.as_deref(), "tapL.png"),
                tap_r: load_or_idle(mf.tap_r.as_deref(), "tapR.png"),
                cup: load_or_idle(mf.cup.as_deref(), "cup.png"),
                celebrate: load_or_idle(mf.celebrate.as_deref(), "celebrate.png"),
                sleepy: load_or_idle(mf.sleepy.as_deref(), "sleepy.png"),
                idle,
            },
        });
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

fn sanitize_slug(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('-').to_string();
    if trimmed.is_empty() {
        format!("skin-{}", uuid::Uuid::new_v4().simple().to_string()[..6].to_string())
    } else {
        trimmed.chars().take(40).collect()
    }
}

fn is_allowed_pack_file(path: &Path) -> bool {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("json") | Some("png") | Some("webp") | Some("gif") | Some("jpg") | Some("jpeg")
        | Some("svg") => true,
        _ => false,
    }
}

// 2026-12-15：一键导入 .zip / .lambyskin 皮肤包（零新增依赖，严格校验后缀、体积与防路径穿越）。
pub fn import_skin_zip(app_dir: &Path, zip_path: &Path) -> Result<CustomSkin, String> {
    let ext = zip_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if !matches!(ext.as_str(), "zip" | "lambyskin") {
        return Err("请选择 .zip 或 .lambyskin 格式的皮肤包".into());
    }
    let meta = fs::metadata(zip_path).map_err(|e| format!("无法读取皮肤包：{e}"))?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > 20 * 1024 * 1024 {
        return Err("皮肤包文件为空或超过 20MB 限制".into());
    }

    let tmp_root = std::env::temp_dir().join(format!("lamby-skin-import-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&tmp_root).map_err(|e| format!("无法创建临时解压目录：{e}"))?;

    let extract_res = (|| -> Result<CustomSkin, String> {
        #[cfg(target_os = "windows")]
        let status = super::new_hidden_command("tar.exe")
            .args(["-xf"])
            .arg(zip_path)
            .arg("-C")
            .arg(&tmp_root)
            .status()
            .map_err(|e| format!("解压皮肤包失败：{e}"))?;
        #[cfg(not(target_os = "windows"))]
        let status = super::new_hidden_command("/usr/bin/unzip")
            .args(["-qq", "-o"])
            .arg(zip_path)
            .arg("-d")
            .arg(&tmp_root)
            .status()
            .map_err(|e| format!("解压皮肤包失败：{e}"))?;
        if !status.success() {
            return Err("皮肤包解压失败，请确认压缩包完整".into());
        }

        // 若顶层只有一个有效文件夹（排除 __MACOSX），自动进入该目录
        let entries: Vec<PathBuf> = fs::read_dir(&tmp_root)
            .map_err(|e| format!("读取解压内容失败：{e}"))?
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| !n.starts_with('.') && n != "__MACOSX")
            })
            .collect();
        let src_dir = if entries.len() == 1 && entries[0].is_dir() {
            entries[0].clone()
        } else {
            tmp_root.clone()
        };

        let raw_slug = if src_dir != tmp_root {
            src_dir
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("custom")
        } else {
            zip_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("custom")
        };
        let slug = sanitize_slug(raw_slug);
        let skins_root = ensure_skins_dir(app_dir)?;
        let dest_dir = skins_root.join(&slug);
        fs::create_dir_all(&dest_dir).map_err(|e| format!("无法创建目标皮肤目录：{e}"))?;

        let mut copied_images = 0usize;
        for entry in fs::read_dir(&src_dir)
            .map_err(|e| format!("扫描皮肤包失败：{e}"))?
            .flatten()
        {
            let p = entry.path();
            let lmeta = fs::symlink_metadata(&p).map_err(|e| format!("读取文件属性失败：{e}"))?;
            if lmeta.file_type().is_symlink() || !lmeta.is_file() {
                continue;
            }
            if !is_allowed_pack_file(&p) || lmeta.len() == 0 || lmeta.len() > MAX_FRAME_BYTES {
                continue;
            }
            let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if !is_safe_relative(name) {
                continue;
            }
            fs::copy(&p, dest_dir.join(name)).map_err(|e| format!("复制皮肤文件失败：{e}"))?;
            if mime_for(&p).is_some() {
                copied_images += 1;
            }
        }
        if copied_images == 0 {
            let _ = fs::remove_dir_all(&dest_dir);
            return Err("皮肤包内未找到有效的 PNG/WebP/GIF/SVG 图片".into());
        }
        let target_id = format!("custom:{slug}");
        load_custom_skins(app_dir)
            .into_iter()
            .find(|s| s.id == target_id)
            .ok_or_else(|| {
                let _ = fs::remove_dir_all(&dest_dir);
                "皮肤包缺少 idle.png（或在 skin.json 中指定 frames.idle）".to_string()
            })
    })();

    let _ = fs::remove_dir_all(&tmp_root);
    extract_res
}

// 2026-12-15：一键在 skins/template-demo/ 生成可直接编辑的规范皮肤模板（复用内置敲键盘小羊帧作为起步参考）。
pub fn create_skin_template(app_dir: &Path) -> Result<PathBuf, String> {
    let root = ensure_skins_dir(app_dir)?;
    let demo = root.join("my-custom-pet");
    fs::create_dir_all(&demo).map_err(|e| format!("无法创建模板目录：{e}"))?;
    let manifest_path = demo.join("skin.json");
    if !manifest_path.exists() {
        let sample = r#"{
  "name": "我的自定义小宠",
  "frames": {
    "idle": "idle.png",
    "tapL": "tapL.png",
    "tapR": "tapR.png",
    "cup": "cup.png",
    "celebrate": "celebrate.png",
    "sleepy": "sleepy.png"
  }
}
"#;
        fs::write(&manifest_path, sample).map_err(|e| format!("写入模板 skin.json 失败：{e}"))?;
    }
    let hint = demo.join("如何替换图片.txt");
    if !hint.exists() {
        fs::write(
            &hint,
            "将你自己的透明背景 PNG/WebP/GIF 命名为 idle.png（必填，其余帧可选，缺失自动回退到 idle.png）放入此目录，\n回到 Lamby 设置 → 外观 → 点击「刷新」即可使用，或打包为 .zip 分享给朋友一键导入。\n",
        )
        .map_err(|e| format!("写入说明失败：{e}"))?;
    }
    Ok(demo)
}

#[cfg(test)]
mod tests {
    use super::{ensure_skins_dir, load_custom_skins};
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("lamby-skins-{tag}-{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    // 2026-12-14：校验自定义皮肤包加载、缺帧回退 idle.png、路径穿越拦截与 README 初始化。
    #[test]
    fn custom_skins_load_fallback_and_block_path_traversal() {
        let root = temp_dir("load");
        let skins_root = ensure_skins_dir(&root).unwrap();
        assert!(skins_root.join("README.txt").exists());

        // 1. 合法皮肤包：仅提供 idle.png 与 tapL.png，其余动作自动回退到 idle.png
        let valid_dir = skins_root.join("momo_cat");
        fs::create_dir_all(&valid_dir).unwrap();
        fs::write(
            valid_dir.join("skin.json"),
            r#"{"name":"小橘猫","frames":{"idle":"idle.png","tapL":"tapL.png"}}"#,
        )
        .unwrap();
        fs::write(valid_dir.join("idle.png"), b"PNG_IDLE").unwrap();
        fs::write(valid_dir.join("tapL.png"), b"PNG_TAPL").unwrap();

        // 2. 路径穿越皮肤包：指向 ../secret.png，应被静默跳过
        fs::write(skins_root.join("secret.png"), b"SECRET").unwrap();
        let bad_dir = skins_root.join("evil-pack");
        fs::create_dir_all(&bad_dir).unwrap();
        fs::write(
            bad_dir.join("skin.json"),
            r#"{"name":"Bad","frames":{"idle":"../secret.png"}}"#,
        )
        .unwrap();

        let loaded = load_custom_skins(&root);
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].id, "custom:momo_cat");
        assert_eq!(loaded[0].name, "小橘猫");
        assert!(loaded[0].frames.idle.starts_with("data:image/png;base64,"));
        assert_ne!(loaded[0].frames.tap_l, loaded[0].frames.idle);
        assert_eq!(loaded[0].frames.sleepy, loaded[0].frames.idle);

        let _ = fs::remove_dir_all(&root);
    }
}
