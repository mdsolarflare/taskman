//! Zero-dependency Windows icon resource embedder.
//!
//! GPUI's Windows backend (`gpui_platform_windows::platform::load_icon`) loads
//! Win32 icon resource ID `1` via `LoadImageW(module, PCWSTR(1), IMAGE_ICON, ...)`.
//! This build script compiles `assets/taskman.ico` into a Win32 `.res` file on
//! MSVC targets (or invokes `windres` on GNU/MinGW targets) and links it into
//! the `native` binary so Explorer, Alt-Tab, and the taskbar show Taskman's icon.

use std::env;
use std::fs;
use std::path::PathBuf;

const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;
const ICON_RESOURCE_ID: u16 = 1;
const RES_MEMORY_FLAGS: u16 = 0x1030; // MOVEABLE | PURE | DISCARDABLE
const LANG_EN_US: u16 = 0x0409;

fn push_res_header(
    out: &mut Vec<u8>,
    data_size: u32,
    type_id: u16,
    name_id: u16,
    flags: u16,
    lang: u16,
) {
    out.extend_from_slice(&data_size.to_le_bytes());
    out.extend_from_slice(&32u32.to_le_bytes()); // HeaderSize
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&type_id.to_le_bytes());
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&name_id.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // DataVersion
    out.extend_from_slice(&flags.to_le_bytes()); // MemoryFlags
    out.extend_from_slice(&lang.to_le_bytes()); // LanguageId
    out.extend_from_slice(&0u32.to_le_bytes()); // Version
    out.extend_from_slice(&0u32.to_le_bytes()); // Characteristics
}

fn pad_to_dword(out: &mut Vec<u8>) {
    let rem = out.len() % 4;
    if rem != 0 {
        out.resize(out.len() + (4 - rem), 0);
    }
}

/// Convert a standard `.ico` file (BMP or PNG entries) into a Win32 `.res` file
/// containing `RT_ICON` entries `1..=N` and `RT_GROUP_ICON` resource ID `1`.
fn ico_to_res(ico: &[u8]) -> Result<Vec<u8>, String> {
    if ico.len() < 6 {
        return Err("ICO file is shorter than 6-byte header".into());
    }
    let reserved = u16::from_le_bytes([ico[0], ico[1]]);
    let ico_type = u16::from_le_bytes([ico[2], ico[3]]);
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    if reserved != 0 || ico_type != 1 || count == 0 {
        return Err(format!(
            "invalid ICO header: reserved={reserved}, type={ico_type}, count={count}"
        ));
    }

    let dir_end = 6 + count * 16;
    if ico.len() < dir_end {
        return Err("ICO directory table is truncated".into());
    }

    let mut out = Vec::with_capacity(ico.len() + 64 * (count + 2));
    // Mandatory 32-byte null resource header at start of every Win32 .res file.
    push_res_header(&mut out, 0, 0, 0, 0, 0);

    let mut group_data = Vec::with_capacity(6 + count * 14);
    group_data.extend_from_slice(&ico[0..6]);

    for idx in 0..count {
        let entry_off = 6 + idx * 16;
        let entry = &ico[entry_off..entry_off + 16];
        let size = u32::from_le_bytes([entry[8], entry[9], entry[10], entry[11]]) as usize;
        let offset = u32::from_le_bytes([entry[12], entry[13], entry[14], entry[15]]) as usize;
        let end = offset
            .checked_add(size)
            .ok_or_else(|| format!("ICO entry {idx} overflows"))?;
        if end > ico.len() || size == 0 {
            return Err(format!("ICO entry {idx} out of bounds ({offset}..{end})"));
        }
        let icon_id = u16::try_from(idx + 1).map_err(|_| "too many ICO entries")?;

        push_res_header(
            &mut out,
            size as u32,
            RT_ICON,
            icon_id,
            RES_MEMORY_FLAGS,
            LANG_EN_US,
        );
        out.extend_from_slice(&ico[offset..end]);
        pad_to_dword(&mut out);

        // GRPICONDIRENTRY copies the first 12 bytes of ICONDIRENTRY, replacing
        // the 4-byte file offset with the 2-byte RT_ICON resource ID.
        group_data.extend_from_slice(&entry[0..12]);
        group_data.extend_from_slice(&icon_id.to_le_bytes());
    }

    push_res_header(
        &mut out,
        group_data.len() as u32,
        RT_GROUP_ICON,
        ICON_RESOURCE_ID,
        RES_MEMORY_FLAGS,
        LANG_EN_US,
    );
    out.extend_from_slice(&group_data);
    pad_to_dword(&mut out);

    Ok(out)
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/taskman.ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let ico_path = manifest_dir.join("assets").join("taskman.ico");
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();

    if target_env == "gnu" {
        let rc_path = out_dir.join("taskman.rc");
        let obj_path = out_dir.join("taskman.res.o");
        let escaped = ico_path.display().to_string().replace('\\', "\\\\");
        fs::write(&rc_path, format!("{ICON_RESOURCE_ID} ICON \"{escaped}\"\n"))
            .expect("write taskman.rc");
        let status = std::process::Command::new("windres")
            .arg(&rc_path)
            .arg("-o")
            .arg(&obj_path)
            .status();
        match status {
            Ok(s) if s.success() => {
                println!("cargo:rustc-link-arg-bins={}", obj_path.display());
            }
            _ => {
                println!("cargo:warning=windres unavailable; Windows taskbar icon not embedded");
            }
        }
        return;
    }

    let ico_bytes = fs::read(&ico_path).expect("read assets/taskman.ico");
    let res_bytes = ico_to_res(&ico_bytes).expect("build Win32 .res from assets/taskman.ico");
    let res_path = out_dir.join("taskman.res");
    fs::write(&res_path, res_bytes).expect("write taskman.res");
    println!("cargo:rustc-link-arg-bins={}", res_path.display());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_ico() -> Vec<u8> {
        let img1 = b"\x89PNG\r\n\x1a\nAAA"; // 11 bytes (tests DWORD padding)
        let img2 = b"\x89PNG\r\n\x1a\nBBBB"; // 12 bytes
        let off1 = 6u32 + 2 * 16;
        let off2 = off1 + img1.len() as u32;
        let mut ico = Vec::new();
        ico.extend_from_slice(&0u16.to_le_bytes());
        ico.extend_from_slice(&1u16.to_le_bytes());
        ico.extend_from_slice(&2u16.to_le_bytes());
        // Entry 1: 16x16
        ico.extend_from_slice(&[16, 16, 0, 0]);
        ico.extend_from_slice(&1u16.to_le_bytes());
        ico.extend_from_slice(&32u16.to_le_bytes());
        ico.extend_from_slice(&(img1.len() as u32).to_le_bytes());
        ico.extend_from_slice(&off1.to_le_bytes());
        // Entry 2: 256x256 (encoded as 0x0)
        ico.extend_from_slice(&[0, 0, 0, 0]);
        ico.extend_from_slice(&1u16.to_le_bytes());
        ico.extend_from_slice(&32u16.to_le_bytes());
        ico.extend_from_slice(&(img2.len() as u32).to_le_bytes());
        ico.extend_from_slice(&off2.to_le_bytes());
        ico.extend_from_slice(img1);
        ico.extend_from_slice(img2);
        ico
    }

    #[test]
    fn converts_ico_to_aligned_win32_res_with_group_id_1() {
        let res = ico_to_res(&sample_ico()).unwrap();
        assert_eq!(res.len() % 4, 0);

        // Null header
        assert_eq!(u32::from_le_bytes(res[0..4].try_into().unwrap()), 0);
        assert_eq!(u32::from_le_bytes(res[4..8].try_into().unwrap()), 32);

        // First RT_ICON (id=1, 11 bytes + 1 byte pad)
        let mut pos = 32;
        assert_eq!(
            u32::from_le_bytes(res[pos..pos + 4].try_into().unwrap()),
            11
        );
        assert_eq!(
            u16::from_le_bytes(res[pos + 10..pos + 12].try_into().unwrap()),
            RT_ICON
        );
        assert_eq!(
            u16::from_le_bytes(res[pos + 14..pos + 16].try_into().unwrap()),
            1
        );
        pos += 32 + 12;

        // Second RT_ICON (id=2, 12 bytes)
        assert_eq!(
            u32::from_le_bytes(res[pos..pos + 4].try_into().unwrap()),
            12
        );
        assert_eq!(
            u16::from_le_bytes(res[pos + 14..pos + 16].try_into().unwrap()),
            2
        );
        pos += 32 + 12;

        // RT_GROUP_ICON (id=1, 6 + 2 * 14 = 34 bytes)
        assert_eq!(
            u32::from_le_bytes(res[pos..pos + 4].try_into().unwrap()),
            34
        );
        assert_eq!(
            u16::from_le_bytes(res[pos + 10..pos + 12].try_into().unwrap()),
            RT_GROUP_ICON
        );
        assert_eq!(
            u16::from_le_bytes(res[pos + 14..pos + 16].try_into().unwrap()),
            ICON_RESOURCE_ID
        );
        let grp = &res[pos + 32..pos + 32 + 34];
        assert_eq!(u16::from_le_bytes(grp[4..6].try_into().unwrap()), 2);
        assert_eq!(u16::from_le_bytes(grp[18..20].try_into().unwrap()), 1);
        assert_eq!(u16::from_le_bytes(grp[32..34].try_into().unwrap()), 2);
        assert_eq!(grp[20], 0); // 256 encoded as 0
        assert_eq!(res.len(), pos + 32 + 36);
    }

    #[test]
    fn rejects_invalid_ico() {
        assert!(ico_to_res(&[]).is_err());
        assert!(ico_to_res(&[0, 0, 2, 0, 1, 0]).is_err()); // CUR, not ICO
    }
}
