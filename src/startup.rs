use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::process::Command;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

const TASK_NAME: &str = "RustyClock";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

pub fn is_enabled() -> bool {
    Command::new("schtasks")
        .args(["/Query", "/TN", TASK_NAME])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn set_enabled(enable: bool) -> bool {
    let params = if enable {
        let Ok(exe) = std::env::current_exe() else {
            return false;
        };
        let exe_str = exe.display().to_string().replace('\'', "''");
        format!(
            "-NoProfile -WindowStyle Hidden -Command \"$a = New-ScheduledTaskAction -Execute '{}'; $t = New-ScheduledTaskTrigger -AtLogOn; $s = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit ([TimeSpan]::Zero); Register-ScheduledTask -TaskName '{}' -Action $a -Trigger $t -Settings $s -Force\"",
            exe_str, TASK_NAME
        )
    } else {
        format!(
            "-NoProfile -WindowStyle Hidden -Command \"Unregister-ScheduledTask -TaskName '{}' -Confirm:$false\"",
            TASK_NAME
        )
    };

    let verb = to_wide("runas");
    let file = to_wide("powershell.exe");
    let args = to_wide(&params);

    unsafe {
        let res = ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            args.as_ptr(),
            std::ptr::null(),
            SW_HIDE,
        );
        (res as isize) > 32
    }
}
