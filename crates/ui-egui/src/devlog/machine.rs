//! Rechner und Speicherverbrauch für das Protokoll.

/// Arbeitsspeicher, den Mindfrei gerade belegt, in Bytes; auf dem Mac wie in der Aktivitätsanzeige.
pub(crate) fn memory() -> Option<u64> {
    #[cfg(target_os = "linux")]
    {
        let text = std::fs::read_to_string("/proc/self/status").ok()?;
        let kb = text.lines().find_map(|l| l.strip_prefix("VmRSS:"))?.trim().trim_end_matches("kB").trim();
        kb.parse::<u64>().ok().map(|k| k * 1024)
    }
    #[cfg(target_os = "macos")]
    #[allow(unsafe_code)]
    {
        let mut info = std::mem::MaybeUninit::<libc::rusage_info_v4>::zeroed();
        // SAFETY: die Struktur passt zur angegebenen Fassung und lebt bis nach dem Aufruf; genullt ist sie gültig.
        unsafe {
            let ok = libc::proc_pid_rusage(libc::getpid(), libc::RUSAGE_INFO_V4, info.as_mut_ptr().cast()) == 0;
            ok.then(|| info.assume_init().ri_phys_footprint)
        }
    }
    #[cfg(windows)]
    #[allow(unsafe_code)]
    {
        use windows_sys::Win32::System::{ProcessStatus::*, Threading::GetCurrentProcess};
        let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        let mut m = PROCESS_MEMORY_COUNTERS { cb: size, ..Default::default() };
        // SAFETY: `m` ist so groß wie angegeben; der eigene Prozess braucht kein Schließen.
        let ok = unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut m, size) } != 0;
        ok.then_some(m.WorkingSetSize as u64)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    None
}

/// Fassung des Betriebssystems.
pub(super) fn system() -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        let text = std::fs::read_to_string("/etc/os-release").ok()?;
        text.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=")).map(|n| n.trim_matches('"').to_string())
    }
    #[cfg(target_os = "macos")]
    return Some(format!("macOS {}", objc2_foundation::NSProcessInfo::processInfo().operatingSystemVersionString()));
    #[cfg(windows)]
    #[allow(unsafe_code)]
    {
        #[repr(C)]
        struct Version {
            size: u32,
            major: u32,
            minor: u32,
            build: u32,
            platform: u32,
            pack: [u16; 128],
        }
        #[link(name = "ntdll")]
        extern "system" {
            fn RtlGetVersion(v: *mut Version) -> i32;
        }
        let mut v = Version { size: size_of::<Version>() as u32, major: 0, minor: 0, build: 0, platform: 0, pack: [0; 128] };
        // SAFETY: entspricht OSVERSIONINFOW, die Größe steht darin.
        let ok = unsafe { RtlGetVersion(&mut v) } == 0;
        // Windows 11 nennt sich selbst 10.0 und ist nur an der Buildnummer zu erkennen
        ok.then(|| format!("Windows {} ({}.{}.{})", if v.build >= 22000 { 11 } else { v.major }, v.major, v.minor, v.build))
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    None
}
