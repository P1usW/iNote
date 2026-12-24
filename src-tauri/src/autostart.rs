use tauri::AppHandle;
use tauri_plugin_autostart::ManagerExt;

pub const ARG: &str = "--autostart";
#[cfg(windows)]
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

#[tauri::command]
pub fn autostart(app: AppHandle, enabled: Option<bool>) -> Result<bool, String> {
    registration(&app, enabled).map_err(|error| error.to_string())
}

#[cfg(not(windows))]
fn registration(app: &AppHandle, enabled: Option<bool>) -> anyhow::Result<bool> {
    let manager = app.autolaunch();

    match enabled {
        Some(true) => manager.enable()?,
        Some(false) => manager.disable()?,
        None => {}
    }

    Ok(manager.is_enabled()?)
}

#[cfg(windows)]
fn registered(name: &str) -> anyhow::Result<bool> {
    // windows-registry returns an HRESULT, not the raw Win32 error number.
    const FILE_NOT_FOUND: i32 = 0x80070002_u32 as i32;

    match windows_registry::CURRENT_USER
        .open(RUN)
        .and_then(|key| key.get_string(name))
    {
        Err(error) if error.code().0 == FILE_NOT_FOUND => Ok(false),
        Err(error) => Err(error.into()),
        Ok(_) => Ok(true),
    }
}

#[cfg(windows)]
fn registration(app: &AppHandle, enabled: Option<bool>) -> anyhow::Result<bool> {
    use auto_launch::{AutoLaunch, WindowsEnableMode};
    use windows_registry::CURRENT_USER;

    let name = &app.package_info().name;

    // The plugin's default backend tries HKLM first, and disable() removes both
    // machine and user entries. Scope writes to HKCU even in an elevated process.
    if enabled == Some(true) {
        AutoLaunch::new(
            name,
            &std::env::current_exe()?.to_string_lossy(),
            WindowsEnableMode::CurrentUser,
            &[ARG],
        )
        .enable()?;
    }

    if !registered(name)? {
        return Ok(false);
    }

    if enabled == Some(false) {
        CURRENT_USER
            .options()
            .write()
            .open(RUN)?
            .remove_value(name)?;
        return Ok(false);
    }

    // Respect the user's separate Startup Apps switch in Windows.
    Ok(app.autolaunch().is_enabled()?)
}

#[cfg(all(test, windows))]
#[test]
fn missing_login_item_is_disabled() -> anyhow::Result<()> {
    assert!(!registered(&format!(
        "iNote-missing-test-{}",
        std::process::id()
    ))?);
    Ok(())
}
