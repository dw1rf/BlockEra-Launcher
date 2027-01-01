use crate::api::Result;

use std::path::Path;
use theseus::minecraft_skins::{
    self, Bytes, Cape, MinecraftSkinVariant, Skin, UrlOrBlob,
};

pub fn init<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("minecraft-skins")
        .invoke_handler(tauri::generate_handler![
            get_available_capes,
            get_available_skins,
            add_and_equip_custom_skin,
            add_custom_skin,
            set_default_cape,
            equip_skin,
            remove_custom_skin,
            unequip_skin,
            normalize_skin_texture,
            get_dragged_skin_data,
            export_skin_png,
            export_skin_media,
        ])
        .build()
}

/// `invoke('plugin:minecraft-skins|get_available_capes')`
///
/// See also: [minecraft_skins::get_available_capes]
#[tauri::command]
pub async fn get_available_capes() -> Result<Vec<Cape>> {
    Ok(minecraft_skins::get_available_capes().await?)
}

/// `invoke('plugin:minecraft-skins|get_available_skins')`
///
/// See also: [minecraft_skins::get_available_skins]
#[tauri::command]
pub async fn get_available_skins() -> Result<Vec<Skin>> {
    Ok(minecraft_skins::get_available_skins().await?)
}

/// `invoke('plugin:minecraft-skins|add_and_equip_custom_skin', texture_blob, variant, cape_override)`
///
/// See also: [minecraft_skins::add_and_equip_custom_skin]
#[tauri::command]
pub async fn add_and_equip_custom_skin(
    texture_blob: Bytes,
    variant: MinecraftSkinVariant,
    cape_override: Option<Cape>,
    expected_account: Option<uuid::Uuid>,
) -> Result<()> {
    Ok(minecraft_skins::add_and_equip_custom_skin(
        texture_blob,
        variant,
        cape_override,
        expected_account,
    )
    .await?)
}

#[tauri::command]
pub async fn add_custom_skin(
    texture_blob: Bytes,
    variant: MinecraftSkinVariant,
    expected_account: Option<uuid::Uuid>,
) -> Result<()> {
    Ok(minecraft_skins::add_custom_skin(
        texture_blob,
        variant,
        expected_account,
    )
    .await?)
}

/// `invoke('plugin:minecraft-skins|set_default_cape', cape)`
///
/// See also: [minecraft_skins::set_default_cape]
#[tauri::command]
pub async fn set_default_cape(cape: Option<Cape>) -> Result<()> {
    Ok(minecraft_skins::set_default_cape(cape).await?)
}

/// `invoke('plugin:minecraft-skins|equip_skin', skin)`
///
/// See also: [minecraft_skins::equip_skin]
#[tauri::command]
pub async fn equip_skin(skin: Skin) -> Result<()> {
    Ok(minecraft_skins::equip_skin(skin).await?)
}

/// `invoke('plugin:minecraft-skins|remove_custom_skin', skin)`
///
/// See also: [minecraft_skins::remove_custom_skin]
#[tauri::command]
pub async fn remove_custom_skin(skin: Skin) -> Result<()> {
    Ok(minecraft_skins::remove_custom_skin(skin).await?)
}

/// `invoke('plugin:minecraft-skins|unequip_skin')`
///
/// See also: [minecraft_skins::unequip_skin]
#[tauri::command]
pub async fn unequip_skin() -> Result<()> {
    Ok(minecraft_skins::unequip_skin().await?)
}

/// `invoke('plugin:minecraft-skins|normalize_skin_texture')`
///
/// See also: [minecraft_skins::normalize_skin_texture]
#[tauri::command]
pub async fn normalize_skin_texture(texture: UrlOrBlob) -> Result<Bytes> {
    Ok(minecraft_skins::normalize_skin_texture(&texture).await?)
}

/// `invoke('plugin:minecraft-skins|get_dragged_skin_data', path)`
///
/// See also: [minecraft_skins::get_dragged_skin_data]
#[tauri::command]
pub async fn get_dragged_skin_data(path: String) -> Result<Bytes> {
    let path = Path::new(&path);
    Ok(minecraft_skins::get_dragged_skin_data(path).await?)
}

/// Export a validated skin to the path selected in the native save dialog.
#[tauri::command]
pub async fn export_skin_png(
    path: std::path::PathBuf,
    texture_blob: Bytes,
) -> Result<()> {
    if texture_blob.len() > 2 * 1024 * 1024
        || !path.is_absolute()
        || !path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("png"))
    {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "Выберите файл PNG для сохранения скина (до 2 МБ).",
        )
        .into());
    }
    // Decode before touching the destination; corrupt input cannot truncate it.
    minecraft_skins::normalize_skin_texture(&UrlOrBlob::Blob(
        texture_blob.clone(),
    ))
    .await?;
    // Export the authored pixels exactly; normalization is validation only.
    tokio::fs::write(path, texture_blob).await?;
    Ok(())
}

const MAX_SKIN_MEDIA_BYTES: usize = 32 * 1024 * 1024;

#[derive(Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SkinMediaFormat {
    Png,
    Webm,
    Mp4,
}

impl SkinMediaFormat {
    fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Webm => "webm",
            Self::Mp4 => "mp4",
        }
    }

    fn filter(self) -> &'static str {
        match self {
            Self::Png => "PNG",
            Self::Webm => "WebM",
            Self::Mp4 => "MP4",
        }
    }
}

fn invalid_media() -> std::io::Error {
    std::io::Error::new(
        std::io::ErrorKind::InvalidInput,
        "Invalid skin studio media or output path.",
    )
}

fn validate_skin_media(format: SkinMediaFormat, data: &[u8]) -> std::io::Result<()> {
    if data.is_empty() || data.len() > MAX_SKIN_MEDIA_BYTES {
        return Err(invalid_media());
    }
    let valid = match format {
        SkinMediaFormat::Png => {
            // Validate the PNG signature, mandatory IHDR and IEND, and bounded image dimensions.
            // Unlike export_skin_png, render images are not restricted to 64 × 64.
            if data.len() < 45
                || !data.starts_with(b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR")
                || !data.ends_with(b"\x00\x00\x00\x00IEND\xaeB\x60\x82")
            {
                false
            } else {
                let width = u32::from_be_bytes(data[16..20].try_into().unwrap());
                let height = u32::from_be_bytes(data[20..24].try_into().unwrap());
                width > 0 && height > 0 && width <= 1920 && height <= 1920
                    && u64::from(width) * u64::from(height) <= 1920 * 1080
            }
        }
        SkinMediaFormat::Webm => {
            // MediaRecorder WebM starts with EBML and contains a WebM DocType in the short header.
            // Its segments can have unknown length while streaming.
            data.len() > 32
                && data.starts_with(b"\x1a\x45\xdf\xa3")
                && data[..data.len().min(1024)]
                    .windows(7)
                    .any(|window| window == b"\x42\x82\x84webm")
        }
        SkinMediaFormat::Mp4 => {
            // Fragmented and regular MP4 both start with an ftyp box.
            data.len() > 24
                && data.get(4..8) == Some(b"ftyp")
                && {
                    let size = u32::from_be_bytes(data[..4].try_into().unwrap()) as usize;
                    (16..=data.len()).contains(&size)
                        && size % 4 == 0
                        && data[8..size]
                            .chunks_exact(4)
                            .any(|brand| matches!(brand, b"isom" | b"iso2" | b"iso5" | b"iso6" | b"avc1" | b"mp41" | b"mp42" | b"M4V " | b"mp4v" | b"dash"))
                }
        }
    };
    if valid {
        Ok(())
    } else {
        Err(invalid_media())
    }
}

fn validate_media_path(format: SkinMediaFormat, path: &Path) -> std::io::Result<()> {
    if path.is_absolute()
        && path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case(format.extension()))
    {
        Ok(())
    } else {
        Err(invalid_media())
    }
}

/// Save only studio image/video data, through a native picker owned by the command.
/// The webview never supplies a filesystem path. Invalid bytes cannot truncate any file.
#[tauri::command]
pub async fn export_skin_media<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    media_blob: Bytes,
    format: SkinMediaFormat,
) -> Result<bool> {
    use tauri_plugin_dialog::DialogExt;

    validate_skin_media(format, &media_blob)?;
    let Some(selection) = app
        .dialog()
        .file()
        .add_filter(format.filter(), &[format.extension()])
        .set_file_name(format!("blockera-skin.{}", format.extension()))
        .blocking_save_file()
    else {
        return Ok(false);
    };
    let path = selection.into_path().map_err(|_| invalid_media())?;
    validate_media_path(format, &path)?;
    tokio::fs::write(path, media_blob).await?;
    Ok(true)
}

#[cfg(test)]
mod skin_media_export_tests {
    use super::*;

    #[test]
    fn media_signatures_match_format() {
        let mut png = Vec::from(&b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR"[..]);
        png.extend_from_slice(&1080u32.to_be_bytes());
        png.extend_from_slice(&1920u32.to_be_bytes());
        png.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
        png.extend_from_slice(b"\x00\x00\x00\x00IEND\xaeB\x60\x82");
        assert!(validate_skin_media(SkinMediaFormat::Png, &png).is_ok());
        png[16..20].copy_from_slice(&4000u32.to_be_bytes());
        assert!(validate_skin_media(SkinMediaFormat::Png, &png).is_err());
        assert!(validate_skin_media(SkinMediaFormat::Webm, &png).is_err());

        let mut webm = Vec::from(&b"\x1a\x45\xdf\xa3\x42\x82\x84webm"[..]);
        webm.resize(40, 0);
        assert!(validate_skin_media(SkinMediaFormat::Webm, &webm).is_ok());
        assert!(validate_skin_media(SkinMediaFormat::Mp4, &webm).is_err());

        let mut mp4 = Vec::from(&b"\x00\x00\x00\x18ftypisom\x00\x00\x00\x00isommp42"[..]);
        mp4.extend_from_slice(b"\x00\x00\x00\x08mdat");
        assert!(validate_skin_media(SkinMediaFormat::Mp4, &mp4).is_ok());
        assert!(validate_skin_media(SkinMediaFormat::Webm, &mp4).is_err());
        assert!(validate_skin_media(SkinMediaFormat::Png, b"not a PNG").is_err());
    }

    #[test]
    fn destination_requires_absolute_matching_extension() {
        let dir = std::env::temp_dir();
        assert!(validate_media_path(SkinMediaFormat::Webm, &dir.join("skin.WEBM")).is_ok());
        assert!(validate_media_path(SkinMediaFormat::Webm, &dir.join("skin.exe")).is_err());
        assert!(validate_media_path(SkinMediaFormat::Png, Path::new("relative.png")).is_err());
    }
}

#[cfg(test)]
mod skin_export_tests {
    use super::*;

    #[tokio::test]
    async fn invalid_skin_does_not_truncate_existing_export() {
        let path = std::env::temp_dir()
            .join(format!("blockera-skin-export-{}.png", uuid::Uuid::new_v4()));
        tokio::fs::write(&path, b"existing export").await.unwrap();
        let result =
            export_skin_png(path.clone(), Bytes::from_static(b"not a PNG"))
                .await;
        assert!(result.is_err());
        assert_eq!(tokio::fs::read(&path).await.unwrap(), b"existing export");
        tokio::fs::remove_file(path).await.unwrap();
    }
}
