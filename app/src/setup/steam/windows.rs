//! Windows: Steam is found through the registry (`HKCU\Software\Valve\Steam`)
//! instead of assuming `C:\Program Files (x86)\Steam`: it can be on another
//! drive, and the active user can only be known by asking it directly
//! (`userdata` contains a folder for every account that has ever logged in on
//! this machine).

use std::path::PathBuf;

use anyhow::{Context, Result};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

use super::{active_account, Steam};

const STEAM_PROCESS: &str = "steam.exe";

/// Locates Steam and the active account.
pub fn locate() -> Result<Steam> {
    let root = registry::read_string(r"Software\Valve\Steam", "SteamPath")
        .map(|path| PathBuf::from(path.replace('/', "\\")))
        .filter(|path| path.is_dir())
        .context("Steam not found: HKCU\\Software\\Valve\\Steam\\SteamPath is missing")?;

    let exe = registry::read_string(r"Software\Valve\Steam", "SteamExe")
        .map(|path| PathBuf::from(path.replace('/', "\\")))
        .filter(|path| path.is_file())
        .unwrap_or_else(|| root.join("steam.exe"));

    let hint = registry::read_dword(r"Software\Valve\Steam\ActiveProcess", "ActiveUser");
    let account = active_account(&root, hint)?;
    Ok(Steam {
        root,
        exe,
        account,
        flatpak: false,
    })
}

/// Is there a Steam process running?
pub fn is_running() -> bool {
    let mut system = System::new();
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    system.processes().values().any(|process| {
        process
            .name()
            .to_string_lossy()
            .eq_ignore_ascii_case(STEAM_PROCESS)
    })
}

pub fn request_shutdown(steam: &Steam) -> Result<()> {
    std::process::Command::new(&steam.exe)
        .arg("-shutdown")
        .spawn()
        .with_context(|| format!("could not run {}", steam.exe.display()))?;
    Ok(())
}

pub fn start(steam: &Steam) -> Result<()> {
    std::process::Command::new(&steam.exe)
        .spawn()
        .with_context(|| format!("could not start {}", steam.exe.display()))?;
    Ok(())
}

mod registry {
    use windows_sys::Win32::System::Registry::{
        RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RRF_RT_REG_SZ,
    };

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn read_string(subkey: &str, name: &str) -> Option<String> {
        let (subkey, name) = (wide(subkey), wide(name));
        let mut size: u32 = 0;

        // First call: just asks how many bytes are needed.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut size,
            )
        };
        if status != 0 || size == 0 {
            return None;
        }

        let mut buffer = vec![0u16; (size as usize).div_ceil(2)];
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                buffer.as_mut_ptr().cast(),
                &mut size,
            )
        };
        if status != 0 {
            return None;
        }

        let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
        Some(String::from_utf16_lossy(&buffer[..len]))
    }

    pub fn read_dword(subkey: &str, name: &str) -> Option<u32> {
        let (subkey, name) = (wide(subkey), wide(name));
        let mut value: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;

        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_DWORD,
                std::ptr::null_mut(),
                (&mut value as *mut u32).cast(),
                &mut size,
            )
        };
        (status == 0).then_some(value)
    }
}
