//! Muelle-sj: "always show every tray icon". Windows keeps, for each
//! notification icon, whether it shows on the taskbar or in the hidden-icons
//! flyout (`IsPromoted` under `HKCU\Control Panel\NotifyIconSettings`, the
//! same choice as Settings → Personalization → Taskbar → Other system tray
//! icons). New icons start hidden, so while the setting is on this runs again
//! whenever that key changes. The icons it turned on are remembered, and only
//! those are turned back off when the setting goes off.
use std::{collections::BTreeSet, path::PathBuf};
use windows::{
    Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_READ, KEY_SET_VALUE, REG_DWORD,
        RRF_RT_REG_DWORD, RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW, RegSetValueExW,
    },
    core::{PCWSTR, PWSTR, w},
};

const ROOT: PCWSTR = w!("Control Panel\\NotifyIconSettings");
const VALUE: PCWSTR = w!("IsPromoted");
/// Icons Windows remembers are a few dozen; this bounds a damaged key.
const MAX_ICONS: u32 = 4096;

struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: A key we opened, closed once.
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

fn state_path() -> PathBuf {
    muelle_config::default_path().with_file_name("tray-promoted-by-muelle-sj.txt")
}

fn remembered() -> BTreeSet<String> {
    std::fs::read_to_string(state_path())
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()))
        .map(str::to_owned)
        .collect()
}

fn remember(ids: &BTreeSet<String>) -> std::io::Result<()> {
    let path = state_path();
    if ids.is_empty() {
        return match std::fs::remove_file(path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        };
    }
    let text: String = ids.iter().map(|id| format!("{id}\n")).collect();
    std::fs::write(path, text)
}

fn open(
    parent: HKEY,
    name: PCWSTR,
    access: windows::Win32::System::Registry::REG_SAM_FLAGS,
) -> Option<Key> {
    let mut key = HKEY::default();
    // SAFETY: Opens a key under one we hold; closed by `Key`.
    unsafe { RegOpenKeyExW(parent, name, None, access, &mut key) }
        .ok()
        .ok()?;
    Some(Key(key))
}

fn promoted(key: &Key) -> Option<u32> {
    let mut data = 0u32;
    let mut size = 4u32;
    // SAFETY: A DWORD into a 4-byte buffer.
    unsafe {
        RegGetValueW(
            key.0,
            None,
            VALUE,
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut data).cast()),
            Some(&mut size),
        )
    }
    .ok()
    .ok()?;
    Some(data)
}

fn set_promoted(key: &Key, on: bool) -> bool {
    // SAFETY: Writes one DWORD value of a key opened with KEY_SET_VALUE.
    unsafe {
        RegSetValueExW(
            key.0,
            VALUE,
            None,
            REG_DWORD,
            Some(&u32::from(on).to_le_bytes()),
        )
    }
    .is_ok()
}

/// The numeric subkeys, one per icon Windows remembers.
fn icon_ids(root: &Key) -> Vec<String> {
    let mut ids = Vec::new();
    for index in 0..MAX_ICONS {
        let mut name = [0u16; 256];
        let mut len = name.len() as u32;
        // SAFETY: Enumerates into a bounded buffer.
        let found = unsafe {
            RegEnumKeyExW(
                root.0,
                index,
                Some(PWSTR(name.as_mut_ptr())),
                &mut len,
                None,
                None,
                None,
                None,
            )
        };
        if found.is_err() {
            break;
        }
        let id = String::from_utf16_lossy(&name[..len as usize]);
        if !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()) {
            ids.push(id);
        }
    }
    ids
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Shows every icon Windows remembers on the taskbar. Returns how many it
/// turned on this time; nothing is written for icons already shown, so the
/// change this makes to the key settles after one more pass.
pub fn show_all() -> usize {
    let Some(root) = open(HKEY_CURRENT_USER, ROOT, KEY_READ) else {
        return 0;
    };
    let mut mine = remembered();
    let mut turned = 0;
    for id in icon_ids(&root) {
        let name = wide(&id);
        let Some(key) = open(
            root.0,
            PCWSTR(name.as_ptr()),
            KEY_QUERY_VALUE | KEY_SET_VALUE,
        ) else {
            continue;
        };
        if promoted(&key) == Some(1) {
            continue;
        }
        if set_promoted(&key, true) {
            turned += 1;
            mine.insert(id);
        }
    }
    if turned > 0
        && let Err(error) = remember(&mine)
    {
        muelle_shell::log::line(&format!("iconos de bandeja: no se recordaron: {error}"));
    }
    turned
}

/// Hides again the icons `show_all` turned on, unless the user has hidden or
/// removed them since. Returns how many.
pub fn restore() -> usize {
    let mine = remembered();
    if mine.is_empty() {
        return 0;
    }
    let mut restored = 0;
    if let Some(root) = open(HKEY_CURRENT_USER, ROOT, KEY_READ) {
        for id in &mine {
            let name = wide(id);
            let Some(key) = open(
                root.0,
                PCWSTR(name.as_ptr()),
                KEY_QUERY_VALUE | KEY_SET_VALUE,
            ) else {
                continue;
            };
            if promoted(&key) == Some(1) && set_promoted(&key, false) {
                restored += 1;
            }
        }
    }
    if let Err(error) = remember(&BTreeSet::new()) {
        muelle_shell::log::line(&format!("iconos de bandeja: {error}"));
    }
    restored
}

/// Applies the setting: shows every icon while on; when off, gives back
/// what an earlier "on" changed.
pub fn apply(show: bool) {
    let changed = if show { show_all() } else { restore() };
    if changed > 0 {
        muelle_shell::log::line(&format!(
            "iconos de bandeja: {changed} {}",
            if show {
                "mostrados"
            } else {
                "ocultos de nuevo"
            }
        ));
    }
}
