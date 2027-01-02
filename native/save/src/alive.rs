// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Whether another program of this computer still runs, by its number.

#[cfg(windows)]
pub fn is_alive(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ACCESS_DENIED, GetLastError, STILL_ACTIVE};
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

    // SAFETY: it only asks the system about a number, and what it opens is closed here.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            // It is there, of somebody else.
            return GetLastError() == ERROR_ACCESS_DENIED;
        }
        let mut code = 0;
        let known = GetExitCodeProcess(process, &raw mut code);
        CloseHandle(process);
        known != 0 && code == STILL_ACTIVE as u32
    }
}

#[cfg(unix)]
pub fn is_alive(pid: u32) -> bool {
    let Ok(pid) = libc::pid_t::try_from(pid) else { return false };
    // SAFETY: the signal 0 does nothing to the one that gets it.
    let there = pid > 0 && unsafe { libc::kill(pid, 0) } == 0;
    there || (pid > 0 && std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_program_runs_and_one_that_ended_does_not() {
        assert!(is_alive(std::process::id()));
        let mut ended = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--list")
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        ended.wait().unwrap();
        assert!(!is_alive(ended.id()));
    }
}
