// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! How much memory this process uses, to measure it.

/// Bytes of memory of the process: the most that it had at once, and what it has asked the system for now.
#[derive(Clone, Copy, Debug, Default)]
pub struct Usage {
    pub peak_resident: usize,
    pub resident: usize,
    pub committed: usize,
}

#[cfg(windows)]
pub fn usage() -> Usage {
    use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    let mut counters = PROCESS_MEMORY_COUNTERS {
        cb: size,
        ..Default::default()
    };
    // SAFETY: the system writes in a struct of ours, of the size that it is told.
    let done = unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, size) };
    if done == 0 {
        return Usage::default();
    }
    Usage {
        peak_resident: counters.PeakWorkingSetSize,
        resident: counters.WorkingSetSize,
        committed: counters.PagefileUsage,
    }
}

/// Only measured on Windows.
#[cfg(not(windows))]
pub fn usage() -> Usage {
    Usage::default()
}
