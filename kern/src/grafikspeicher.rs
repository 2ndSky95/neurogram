//! How much memory the graphics card has and how much of it this process holds.
//!
//! Windows only: DXGI knows both, for every maker's card. The models live in the service, so the
//! service has to ask; the windows would only see their own share. Elsewhere the search runs on
//! the processor and there is nothing to show.

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Stand {
    pub karte: String,
    pub gesamt_mb: u64,
    /// What Neurogram holds right now, not the other programs.
    pub eigen_mb: u64,
}

/// One card as the system describes it.
#[cfg_attr(not(windows), allow(dead_code))]
struct Karte {
    name: String,
    /// Memory on the card itself, and main memory it may borrow.
    fest_mb: u64,
    geteilt_mb: u64,
    eigen_mb: u64,
}

/// A card with less memory of its own is part of the processor and lives on main memory.
#[cfg_attr(not(windows), allow(dead_code))]
const EIGENER_SPEICHER_AB_MB: u64 = 512;

/// The card we use; while we use none, the one with the most memory of its own.
#[cfg_attr(not(windows), allow(dead_code))]
fn waehlen(karten: Vec<Karte>) -> Option<Stand> {
    let k = karten.into_iter().max_by_key(|k| (k.eigen_mb, k.fest_mb))?;
    let gesamt_mb = if k.fest_mb >= EIGENER_SPEICHER_AB_MB { k.fest_mb } else { k.fest_mb + k.geteilt_mb };
    Some(Stand { karte: k.name, gesamt_mb, eigen_mb: k.eigen_mb })
}

#[cfg(windows)]
pub fn lesen() -> Option<Stand> {
    waehlen(dxgi::karten())
}

#[cfg(not(windows))]
pub fn lesen() -> Option<Stand> {
    None
}

#[cfg(windows)]
mod dxgi {
    use super::Karte;
    use std::ffi::c_void;

    #[repr(C)]
    struct Guid(u32, u16, u16, [u8; 8]);

    /// DXGI_ADAPTER_DESC1
    #[repr(C)]
    struct Beschreibung {
        name: [u16; 128],
        hersteller: u32,
        geraet: u32,
        untersystem: u32,
        stand: u32,
        fest: usize,
        fest_system: usize,
        geteilt: usize,
        luid: [u32; 2],
        merker: u32,
    }

    /// DXGI_QUERY_VIDEO_MEMORY_INFO; `belegt` counts the calling process only.
    #[repr(C)]
    #[derive(Default)]
    struct Nutzung {
        budget: u64,
        belegt: u64,
        reservierbar: u64,
        reserviert: u64,
    }

    #[link(name = "dxgi")]
    unsafe extern "system" {
        fn CreateDXGIFactory1(iid: *const Guid, aus: *mut *mut c_void) -> i32;
    }

    const FABRIK: Guid = Guid(0x770aae78, 0xf26f, 0x4dba, [0xa8, 0x29, 0x25, 0x3c, 0x83, 0xd1, 0xb3, 0x87]);
    const ADAPTER3: Guid = Guid(0x645967a4, 0x1392, 0x4310, [0xa7, 0x98, 0x80, 0x53, 0xce, 0x3e, 0x93, 0xfd]);
    /// DXGI_ADAPTER_FLAG_SOFTWARE: Windows' stand-in without a real card.
    const NUR_SOFTWARE: u32 = 2;

    /// A COM object that is released when it goes out of scope.
    struct Objekt(*mut c_void);

    impl Objekt {
        /// Entry `nr` of the object's method table.
        unsafe fn methode(&self, nr: usize) -> *const c_void {
            unsafe { *(*(self.0 as *const *const *const c_void)).add(nr) }
        }
    }

    impl Drop for Objekt {
        fn drop(&mut self) {
            unsafe {
                let frei: unsafe extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(self.methode(2));
                frei(self.0);
            }
        }
    }

    pub fn karten() -> Vec<Karte> {
        let mut liste = Vec::new();
        unsafe {
            let mut roh = std::ptr::null_mut();
            if CreateDXGIFactory1(&FABRIK, &mut roh) < 0 || roh.is_null() {
                return liste;
            }
            let fabrik = Objekt(roh);
            // IDXGIFactory1::EnumAdapters1
            let nenne: unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32 = std::mem::transmute(fabrik.methode(12));
            for nr in 0.. {
                let mut roh = std::ptr::null_mut();
                if nenne(fabrik.0, nr, &mut roh) < 0 || roh.is_null() {
                    break;
                }
                let adapter = Objekt(roh);
                // IDXGIAdapter1::GetDesc1
                let beschreibe: unsafe extern "system" fn(*mut c_void, *mut Beschreibung) -> i32 = std::mem::transmute(adapter.methode(10));
                let mut b: Beschreibung = std::mem::zeroed();
                if beschreibe(adapter.0, &mut b) < 0 || b.merker & NUR_SOFTWARE != 0 {
                    continue;
                }
                let frage: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32 = std::mem::transmute(adapter.methode(0));
                let mut roh = std::ptr::null_mut();
                if frage(adapter.0, &ADAPTER3, &mut roh) < 0 || roh.is_null() {
                    continue; // before Windows 10
                }
                let adapter3 = Objekt(roh);
                // IDXGIAdapter3::QueryVideoMemoryInfo(node 0, segment 0 = the memory on the card)
                let messe: unsafe extern "system" fn(*mut c_void, u32, i32, *mut Nutzung) -> i32 = std::mem::transmute(adapter3.methode(14));
                let mut n = Nutzung::default();
                if messe(adapter3.0, 0, 0, &mut n) < 0 {
                    continue;
                }
                let ende = b.name.iter().position(|&c| c == 0).unwrap_or(b.name.len());
                liste.push(Karte {
                    name: String::from_utf16_lossy(&b.name[..ende]).trim().to_string(),
                    fest_mb: b.fest as u64 >> 20,
                    geteilt_mb: b.geteilt as u64 >> 20,
                    eigen_mb: n.belegt >> 20,
                });
            }
        }
        liste
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn karte(name: &str, fest_mb: u64, geteilt_mb: u64, eigen_mb: u64) -> Karte {
        Karte { name: name.into(), fest_mb, geteilt_mb, eigen_mb }
    }

    #[test]
    fn die_benutzte_karte_zaehlt() {
        // nothing in use: the big card
        let s = waehlen(vec![karte("klein", 128, 16000, 0), karte("gross", 12000, 16000, 0)]).unwrap();
        assert_eq!((s.karte.as_str(), s.gesamt_mb, s.eigen_mb), ("gross", 12000, 0));
        // the models sit on the other one: that one
        let s = waehlen(vec![karte("a", 8000, 16000, 2200), karte("b", 12000, 16000, 0)]).unwrap();
        assert_eq!((s.karte.as_str(), s.gesamt_mb, s.eigen_mb), ("a", 8000, 2200));
        // built into the processor: what it may borrow counts too
        assert_eq!(waehlen(vec![karte("intern", 128, 16000, 900)]).unwrap().gesamt_mb, 16128);
        assert!(waehlen(vec![]).is_none());
    }

    /// Whatever this PC has, asking must not crash, also many times in a row.
    #[test]
    fn fragen_geht_immer() {
        for _ in 0..20 {
            if let Some(s) = lesen() {
                assert!(s.gesamt_mb > 0 && s.eigen_mb <= s.gesamt_mb, "{s:?}");
            }
        }
        println!("{:?}", lesen());
    }
}
