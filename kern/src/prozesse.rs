//! Running programs that belong to Neurogram: found by the file they were started from, so a
//! program of someone else that happens to have the same name is never touched.
use std::path::{Path, PathBuf};

pub struct Prozess {
    pub pid: u32,
    pub pfad: PathBuf,
    /// Its arguments, where the system tells them (not on Windows).
    pub argumente: Vec<String>,
}

impl Prozess {
    pub fn ist_ngr(&self) -> bool {
        self.pfad.file_stem().is_some_and(|n| n.eq_ignore_ascii_case("ngr"))
    }
}

/// Every process whose program file this user may see.
#[cfg(windows)]
pub fn alle() -> Vec<Prozess> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn K32EnumProcesses(pids: *mut u32, bytes: u32, belegt: *mut u32) -> i32;
        fn OpenProcess(recht: u32, erben: i32, pid: u32) -> isize;
        fn QueryFullProcessImageNameW(h: isize, art: u32, name: *mut u16, laenge: *mut u32) -> i32;
        fn CloseHandle(h: isize) -> i32;
    }
    const NUR_FRAGEN: u32 = 0x1000; // PROCESS_QUERY_LIMITED_INFORMATION
    let mut pids = vec![0u32; 16_384];
    let mut belegt = 0u32;
    // SAFETY: the buffers outlive the calls and their sizes are passed along; every handle is closed.
    unsafe {
        if K32EnumProcesses(pids.as_mut_ptr(), (pids.len() * 4) as u32, &mut belegt) == 0 {
            return Vec::new();
        }
        pids.truncate(belegt as usize / 4);
        pids.into_iter()
            .filter(|p| *p != 0)
            .filter_map(|pid| {
                let h = OpenProcess(NUR_FRAGEN, 0, pid);
                if h == 0 {
                    return None;
                }
                let mut name = [0u16; 1024];
                let mut n = name.len() as u32;
                let ok = QueryFullProcessImageNameW(h, 0, name.as_mut_ptr(), &mut n);
                CloseHandle(h);
                (ok != 0).then(|| Prozess { pid, pfad: PathBuf::from(String::from_utf16_lossy(&name[..n as usize])), argumente: Vec::new() })
            })
            .collect()
    }
}

#[cfg(target_os = "linux")]
pub fn alle() -> Vec<Prozess> {
    let Ok(ordner) = std::fs::read_dir("/proc") else { return Vec::new() };
    ordner
        .flatten()
        .filter_map(|e| {
            let pid = e.file_name().to_string_lossy().parse().ok()?;
            let pfad = std::fs::read_link(e.path().join("exe")).ok()?;
            // the file was replaced by an update while the program runs
            let pfad = match pfad.to_string_lossy().strip_suffix(" (deleted)") {
                Some(p) => PathBuf::from(p),
                None => pfad,
            };
            let argumente = std::fs::read(e.path().join("cmdline")).unwrap_or_default();
            let argumente = argumente.split(|b| *b == 0).skip(1).map(|a| String::from_utf8_lossy(a).into_owned()).collect();
            Some(Prozess { pid, pfad, argumente })
        })
        .collect()
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn alle() -> Vec<Prozess> {
    let ps = |was: &str| {
        let o = std::process::Command::new("/bin/ps").args(["-axww", "-o", was]).output().map(|o| o.stdout).unwrap_or_default();
        String::from_utf8_lossy(&o).lines().filter_map(|z| z.trim().split_once(' ').and_then(|(p, r)| Some((p.parse::<u32>().ok()?, r.trim().to_string())))).collect::<Vec<_>>()
    };
    // "comm" is the whole path here, "args" the same with the arguments behind it
    let args: std::collections::HashMap<u32, String> = ps("pid=,args=").into_iter().collect();
    ps("pid=,comm=")
        .into_iter()
        .map(|(pid, pfad)| {
            let argumente = args.get(&pid).and_then(|a| a.strip_prefix(&pfad)).unwrap_or("").split_whitespace().map(str::to_string).collect();
            Prozess { pid, pfad: PathBuf::from(pfad), argumente }
        })
        .collect()
}

/// Ends a process at once.
pub fn beenden(pid: u32) {
    let mut c = if cfg!(windows) { std::process::Command::new("taskkill") } else { std::process::Command::new("kill") };
    if cfg!(windows) { c.args(["/F", "/PID", &pid.to_string()]) } else { c.args(["-9", &pid.to_string()]) };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let _ = c.output();
}

/// Is this the same file? Links and, on Windows, upper and lower case do not matter.
pub fn gleiche_datei(a: &Path, b: &Path) -> bool {
    let echt = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf()).to_string_lossy().into_owned();
    let (a, b) = (echt(a), echt(b));
    if cfg!(windows) { a.trim_start_matches(r"\\?\").eq_ignore_ascii_case(b.trim_start_matches(r"\\?\")) } else { a == b }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eigener_prozess_mit_pfad() {
        let ich = std::env::current_exe().unwrap();
        let p = alle().into_iter().find(|p| p.pid == std::process::id()).expect("this test itself");
        assert!(gleiche_datei(&p.pfad, &ich), "{}", p.pfad.display());
        assert!(!p.ist_ngr());
    }

    #[test]
    fn fremder_prozess_wird_beendet() {
        let mut k = if cfg!(windows) { std::process::Command::new("ping").args(["-n", "60", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn() } else { std::process::Command::new("sleep").arg("60").spawn() }.unwrap();
        assert!(alle().iter().any(|p| p.pid == k.id()));
        beenden(k.id());
        assert!(!k.wait().unwrap().success());
    }
}
