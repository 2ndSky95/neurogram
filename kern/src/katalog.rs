//! Catalogue of the models Neurogram can fetch by itself. One place for what the window shows
//! (maker, licence, size, strength) and for the download addresses; a model is only downloaded
//! when the user picks it.
//!
//! Three kinds: Neurogram's own exports (release on GitHub), static tables (Model2Vec) and
//! networks as their makers publish them on Hugging Face. For the last kind the entry also
//! says how the model is used (`Bauart`): which file, pooling, words in front.
use std::collections::BTreeMap;

use anyhow::{Result, anyhow, bail};
use serde::{Deserialize, Serialize};

use crate::listen::{adresse, name_ok, pfad_ok, repo_ok, summe_ok};

#[cfg(feature = "rechnen")]
use crate::modell::Bauart;

/// Release with Neurogram's own exports (asset name = "<model>.<file>").
const EIGEN_URL: &str = "https://github.com/2ndSky95/neurogram/releases/download/modelle-1";
pub const SORTIERER: &str = "bge-reranker-v2-m3";

#[derive(Serialize, Deserialize, Clone)]
pub struct Eintrag {
    /// Folder name under the models folder; "" = keyword search without a model.
    pub name: &'static str,
    pub titel: &'static str,
    pub hersteller: &'static str,
    /// "Neuronales Netz", "Wort-Tabelle" or "Stichwortsuche".
    pub bauweise: &'static str,
    pub text: &'static str,
    /// The same in English, for a model that came after this version and its translations.
    #[serde(default)]
    pub text_en: &'static str,
    pub sprache: &'static str,
    pub lizenz: &'static str,
    /// The licence allows use in a company.
    pub firmen: bool,
    /// Size of the network in million parameters (0 = none).
    pub parameter_mio: u32,
    /// Numbers per stored section (vector length).
    pub zahlen: u32,
    /// How well it finds things, 1..5 (own judgement from the public multilingual rankings).
    pub findet: u8,
    pub antwort: &'static str,
    /// Download in MB for the graphics card and for the processor variant.
    pub laden_mb: u32,
    pub laden_cpu_mb: u32,
    /// Memory in MB while loaded (graphics memory on a card, else main memory).
    pub speicher_mb: u32,
    /// Smallest machine it is meant for: "klein" (Raspberry Pi 5, old laptops), "mittel"
    /// (laptop, office PC), "gross" (PC with a graphics card).
    pub klasse: &'static str,
    pub empfohlen: bool,
    /// "suche" (search model) or "sortierer" (reranker).
    pub rolle: &'static str,
    #[serde(skip_serializing)]
    quelle: Quelle,
}

// without the computing part (the window's build) nobody reads how a network is used
#[cfg_attr(not(feature = "rechnen"), allow(dead_code))]
#[derive(Deserialize, Clone)]
#[serde(tag = "art", rename_all = "lowercase")]
enum Quelle {
    Keine,
    /// Own ONNX export in the Neurogram release: model.onnx (GPU) or model_cpu.onnx.
    Eigen { summen: BTreeMap<&'static str, &'static str> },
    /// Model2Vec table straight from Hugging Face (repository).
    Tabelle { repo: &'static str, revision: &'static str, summen: BTreeMap<&'static str, &'static str> },
    /// Network as published by its maker: repository, files for card and processor (path in
    /// the repository; kept under the plain file name), and how to use it.
    Netz {
        repo: &'static str,
        revision: &'static str,
        gpu: Vec<&'static str>,
        cpu: Vec<&'static str>,
        pooling: &'static str,
        frage: &'static str,
        text: &'static str,
        /// Path in the repository -> SHA-256.
        summen: BTreeMap<&'static str, &'static str>,
    },
}

/// One file of a model: its name in the model's folder, where it comes from, and its checksum.
pub struct Datei {
    pub name: String,
    pub url: String,
    pub summe: String,
}

/// The models of `listen/modelle.json`, see `listen.rs`.
pub fn alle() -> &'static [Eintrag] {
    &crate::listen::modelle().suche
}

pub fn eintrag(name: &str) -> Option<&'static Eintrag> {
    alle().iter().find(|e| e.name.eq_ignore_ascii_case(name))
}

fn kurz(pfad: &str) -> &str {
    pfad.rsplit('/').next().unwrap_or(pfad)
}

impl Eintrag {
    /// Files this model needs on this machine.
    pub fn dateien(&self, gpu: bool) -> Option<Vec<Datei>> {
        let (summen, pfade): (_, Vec<&str>) = match &self.quelle {
            Quelle::Keine => return None,
            Quelle::Eigen { summen } => (summen, vec![if gpu { "model.onnx" } else { "model_cpu.onnx" }, "tokenizer.json"]),
            Quelle::Tabelle { summen, .. } => (summen, vec!["model.safetensors", "tokenizer.json", "config.json"]),
            Quelle::Netz { summen, gpu: g, cpu: c, .. } => (summen, if gpu { g } else { c }.iter().copied().chain(["tokenizer.json"]).collect()),
        };
        let url = |d: &str| match &self.quelle {
            Quelle::Tabelle { repo, revision, .. } | Quelle::Netz { repo, revision, .. } => adresse(repo, revision, d),
            _ => format!("{EIGEN_URL}/{}.{d}", self.name),
        };
        // without a checksum nothing fits, so such a file is never kept
        Some(pfade.into_iter().map(|d| Datei { name: kurz(d).to_string(), url: url(d), summe: summen.get(d).copied().unwrap_or_default().to_string() }).collect())
    }

    /// May this entry be used? Every file needs a fixed address and a checksum.
    pub(crate) fn pruefen(&self) -> Result<()> {
        if matches!(self.quelle, Quelle::Keine) {
            return if self.name.is_empty() { Ok(()) } else { Err(anyhow!("quelle fehlt")) };
        }
        if !name_ok(self.name) || !["suche", "sortierer"].contains(&self.rolle) || !["klein", "mittel", "gross"].contains(&self.klasse) {
            bail!("name, rolle oder klasse passt nicht");
        }
        if let Quelle::Tabelle { repo, revision, .. } | Quelle::Netz { repo, revision, .. } = &self.quelle {
            if !repo_ok(repo, revision) {
                bail!("repo oder revision passt nicht");
            }
        }
        if let Quelle::Netz { gpu, cpu, pooling, .. } = &self.quelle {
            if gpu.is_empty() || cpu.is_empty() || !gpu.iter().chain(cpu).all(|d| pfad_ok(d)) || !["cls", "mean", ""].contains(pooling) {
                bail!("gpu, cpu oder pooling passt nicht");
            }
        }
        for d in [true, false].into_iter().flat_map(|g| self.dateien(g).unwrap_or_default()) {
            if !summe_ok(&d.summe) {
                bail!("Prüfsumme fehlt: {}", d.name);
            }
        }
        Ok(())
    }
}

/// Files a catalogue model needs on this machine.
pub fn dateien(name: &str, gpu: bool) -> Option<Vec<Datei>> {
    eintrag(name)?.dateien(gpu)
}

/// Names of all models that can be downloaded.
#[cfg(feature = "rechnen")]
pub fn namen() -> Vec<&'static str> {
    alle().iter().filter(|e| !matches!(e.quelle, Quelle::Keine)).map(|e| e.name).collect()
}

/// Fetches a catalogue model into `ordner/<name>` unless it is there already (the server does
/// this by itself; the window has its own download with a progress bar). Ok(true) = downloaded.
#[cfg(feature = "rechnen")]
pub fn holen(name: &str, gpu: bool, ordner: &std::path::Path, melden: &dyn Fn(&str)) -> anyhow::Result<bool> {
    let Some(dateien) = dateien(name, gpu) else {
        // not from the catalogue: an own folder, used as it is
        return Ok(false);
    };
    let ziel = ordner.join(name);
    if dateien.iter().all(|d| ziel.join(&d.name).is_file()) {
        return Ok(false);
    }
    for d in dateien {
        let datei = ziel.join(&d.name);
        if !datei.is_file() {
            melden(&format!("Lädt {name}: {}", d.name));
            crate::lernmodell::datei_holen(&d.url, &datei, &d.summe, &|_, _| {})?;
        }
    }
    Ok(true)
}

/// How a catalogue network of another maker is used (None: own export or not a network).
#[cfg(feature = "rechnen")]
pub fn bauart(name: &str) -> Option<Bauart> {
    match &eintrag(name)?.quelle {
        Quelle::Netz { gpu, cpu, pooling, frage, text, .. } => Some(Bauart {
            gpu_datei: kurz(gpu[0]).into(),
            cpu_datei: kurz(cpu[0]).into(),
            pooling: if pooling.is_empty() { "mean".into() } else { (*pooling).into() },
            vorsatz_frage: (*frage).into(),
            vorsatz_text: (*text).into(),
            ..Bauart::default()
        }),
        _ => None,
    }
}
