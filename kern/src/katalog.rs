//! Catalogue of the models Neurogram can fetch by itself. One place for what the window shows
//! (maker, licence, size, strength) and for the download addresses; a model is only downloaded
//! when the user picks it.
//!
//! Three kinds: Neurogram's own exports (release on GitHub), static tables (Model2Vec) and
//! networks as their makers publish them on Hugging Face. For the last kind the entry also
//! says how the model is used (`Bauart`): which file, pooling, words in front.
use serde::Serialize;

#[cfg(feature = "rechnen")]
use crate::modell::Bauart;

/// Release with Neurogram's own exports (asset name = "<model>.<file>").
const EIGEN_URL: &str = "https://github.com/2ndSky95/neurogram/releases/download/modelle-1";
pub const SORTIERER: &str = "bge-reranker-v2-m3";

#[derive(Serialize, Clone, Copy)]
pub struct Eintrag {
    /// Folder name under the models folder; "" = keyword search without a model.
    pub name: &'static str,
    pub titel: &'static str,
    pub hersteller: &'static str,
    /// "Neuronales Netz", "Wort-Tabelle" or "Stichwortsuche".
    pub bauweise: &'static str,
    pub text: &'static str,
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
    #[serde(skip)]
    quelle: Quelle,
}

// without the computing part (the window's build) nobody reads how a network is used
#[cfg_attr(not(feature = "rechnen"), allow(dead_code))]
#[derive(Clone, Copy)]
enum Quelle {
    Keine,
    /// Own ONNX export in the Neurogram release: model.onnx (GPU) or model_cpu.onnx.
    Eigen,
    /// Model2Vec table straight from Hugging Face (repository).
    Tabelle(&'static str),
    /// Network as published by its maker: repository, files for card and processor (path in
    /// the repository; kept under the plain file name), and how to use it.
    Netz { repo: &'static str, gpu: &'static [&'static str], cpu: &'static [&'static str], pooling: &'static str, frage: &'static str, text: &'static str },
}

const QWEN_FRAGE: &str = "Instruct: Given a web search query, retrieve relevant passages that answer the query\nQuery:";

pub const KATALOG: &[Eintrag] = &[
    Eintrag {
        name: "bge-m3",
        titel: "BGE-M3",
        hersteller: "BAAI",
        bauweise: "Neuronales Netz",
        text: "Der bewährte Allrounder: versteht Bedeutung, „Sicherung“ findet auch „Backup“.",
        sprache: "über 100 Sprachen",
        lizenz: "MIT",
        firmen: true,
        parameter_mio: 568,
        zahlen: 1024,
        findet: 4,
        antwort: "ca. 1 s",
        laden_mb: 1100,
        laden_cpu_mb: 570,
        speicher_mb: 1100,
        klasse: "mittel",
        empfohlen: true,
        rolle: "suche",
        quelle: Quelle::Eigen,
    },
    Eintrag {
        name: "qwen3-embedding-0.6b",
        titel: "Qwen3 Embedding 0.6B",
        hersteller: "Alibaba",
        bauweise: "Neuronales Netz",
        text: "Neuere Bauart auf Basis eines Sprachmodells. In den Ranglisten vor BGE-M3, braucht aber mehr Rechenzeit.",
        sprache: "über 100 Sprachen",
        lizenz: "Apache 2.0",
        firmen: true,
        parameter_mio: 596,
        zahlen: 1024,
        findet: 5,
        antwort: "ca. 1 s",
        laden_mb: 1210,
        laden_cpu_mb: 625,
        speicher_mb: 1400,
        klasse: "gross",
        empfohlen: false,
        rolle: "suche",
        quelle: Quelle::Netz {
            repo: "onnx-community/Qwen3-Embedding-0.6B-ONNX",
            gpu: &["onnx/model_fp16.onnx", "onnx/model_fp16.onnx_data"],
            cpu: &["onnx/model_quantized.onnx"],
            pooling: "letztes",
            frage: QWEN_FRAGE,
            text: "",
        },
    },
    Eintrag {
        name: "arctic-embed-l-v2",
        titel: "Arctic Embed L 2.0",
        hersteller: "Snowflake",
        bauweise: "Neuronales Netz",
        text: "Auf das Wiederfinden von Textstellen getrimmt, gleiche Größe wie BGE-M3.",
        sprache: "über 70 Sprachen",
        lizenz: "Apache 2.0",
        firmen: true,
        parameter_mio: 568,
        zahlen: 1024,
        findet: 5,
        antwort: "ca. 1 s",
        laden_mb: 1150,
        laden_cpu_mb: 590,
        speicher_mb: 1200,
        klasse: "mittel",
        empfohlen: false,
        rolle: "suche",
        quelle: Quelle::Netz {
            repo: "Snowflake/snowflake-arctic-embed-l-v2.0",
            gpu: &["onnx/model_fp16.onnx"],
            cpu: &["onnx/model_quantized.onnx"],
            pooling: "cls",
            frage: "query: ",
            text: "",
        },
    },
    Eintrag {
        name: "embeddinggemma-300m",
        titel: "EmbeddingGemma 300M",
        hersteller: "Google",
        bauweise: "Neuronales Netz",
        text: "Für Geräte mit wenig Speicher gebaut und in seiner Größe sehr treffsicher.",
        sprache: "über 100 Sprachen",
        lizenz: "Gemma",
        firmen: true,
        parameter_mio: 308,
        zahlen: 768,
        findet: 4,
        antwort: "ca. 0,5 s",
        laden_mb: 1260,
        laden_cpu_mb: 330,
        speicher_mb: 1300,
        klasse: "mittel",
        empfohlen: false,
        rolle: "suche",
        quelle: Quelle::Netz {
            repo: "onnx-community/embeddinggemma-300m-ONNX",
            gpu: &["onnx/model.onnx", "onnx/model.onnx_data"],
            cpu: &["onnx/model_quantized.onnx", "onnx/model_quantized.onnx_data"],
            pooling: "mean",
            frage: "task: search result | query: ",
            text: "title: none | text: ",
        },
    },
    Eintrag {
        name: "arctic-embed-m-v2",
        titel: "Arctic Embed M 2.0",
        hersteller: "Snowflake",
        bauweise: "Neuronales Netz",
        text: "Halb so groß wie BGE-M3 und fast so treffsicher. Gut neben anderen Programmen.",
        sprache: "über 70 Sprachen",
        lizenz: "Apache 2.0",
        firmen: true,
        parameter_mio: 305,
        zahlen: 768,
        findet: 4,
        antwort: "ca. 0,5 s",
        laden_mb: 630,
        laden_cpu_mb: 330,
        speicher_mb: 700,
        klasse: "mittel",
        empfohlen: false,
        rolle: "suche",
        quelle: Quelle::Netz {
            repo: "Snowflake/snowflake-arctic-embed-m-v2.0",
            gpu: &["onnx/model_fp16.onnx"],
            cpu: &["onnx/model_quantized.onnx"],
            pooling: "cls",
            frage: "query: ",
            text: "",
        },
    },
    Eintrag {
        name: "granite-embedding-278m",
        titel: "Granite Embedding 278M",
        hersteller: "IBM",
        bauweise: "Neuronales Netz",
        text: "Für Firmen gedacht: nur mit Daten trainiert, deren Nutzung geklärt ist.",
        sprache: "12 Sprachen, auch Deutsch",
        lizenz: "Apache 2.0",
        firmen: true,
        parameter_mio: 278,
        zahlen: 768,
        findet: 3,
        antwort: "ca. 0,5 s",
        laden_mb: 1120,
        laden_cpu_mb: 1120,
        speicher_mb: 1200,
        klasse: "mittel",
        empfohlen: false,
        rolle: "suche",
        quelle: Quelle::Netz { repo: "ibm-granite/granite-embedding-278m-multilingual", gpu: &["model.onnx"], cpu: &["model.onnx"], pooling: "cls", frage: "", text: "" },
    },
    Eintrag {
        name: "multilingual-e5-small",
        titel: "Multilingual E5 Small",
        hersteller: "Microsoft",
        bauweise: "Neuronales Netz",
        text: "Das kleine Netz für schwache Rechner: versteht Bedeutung und braucht kaum Speicher.",
        sprache: "über 90 Sprachen",
        lizenz: "MIT",
        firmen: true,
        parameter_mio: 118,
        zahlen: 384,
        findet: 3,
        antwort: "ca. 0,2 s",
        laden_mb: 255,
        laden_cpu_mb: 135,
        speicher_mb: 300,
        klasse: "klein",
        empfohlen: false,
        rolle: "suche",
        quelle: Quelle::Netz {
            repo: "Xenova/multilingual-e5-small",
            gpu: &["onnx/model_fp16.onnx"],
            cpu: &["onnx/model_quantized.onnx"],
            pooling: "mean",
            frage: "query: ",
            text: "passage: ",
        },
    },
    Eintrag {
        name: "granite-embedding-107m",
        titel: "Granite Embedding 107M",
        hersteller: "IBM",
        bauweise: "Neuronales Netz",
        text: "Die kleine Ausgabe für Firmen, läuft auch ohne Grafikkarte flott.",
        sprache: "12 Sprachen, auch Deutsch",
        lizenz: "Apache 2.0",
        firmen: true,
        parameter_mio: 107,
        zahlen: 384,
        findet: 3,
        antwort: "ca. 0,2 s",
        laden_mb: 440,
        laden_cpu_mb: 440,
        speicher_mb: 500,
        klasse: "klein",
        empfohlen: false,
        rolle: "suche",
        quelle: Quelle::Netz { repo: "ibm-granite/granite-embedding-107m-multilingual", gpu: &["model.onnx"], cpu: &["model.onnx"], pooling: "cls", frage: "", text: "" },
    },
    Eintrag {
        name: "potion-multilingual-128M",
        titel: "Potion Multilingual",
        hersteller: "MinishLab",
        bauweise: "Wort-Tabelle",
        text: "Schlägt Wörter nach, statt zu rechnen. Sehr schnell, findet etwas weniger.",
        sprache: "über 100 Sprachen",
        lizenz: "MIT",
        firmen: true,
        parameter_mio: 128,
        zahlen: 256,
        findet: 2,
        antwort: "unter 0,1 s",
        laden_mb: 530,
        laden_cpu_mb: 530,
        speicher_mb: 300,
        klasse: "klein",
        empfohlen: false,
        rolle: "suche",
        quelle: Quelle::Tabelle("minishlab/potion-multilingual-128M"),
    },
    Eintrag {
        name: "potion-retrieval-32M",
        titel: "Potion Retrieval",
        hersteller: "MinishLab",
        bauweise: "Wort-Tabelle",
        text: "Auf das Wiederfinden von Textstellen trainiert. Klein und schnell.",
        sprache: "nur Englisch",
        lizenz: "MIT",
        firmen: true,
        parameter_mio: 32,
        zahlen: 512,
        findet: 2,
        antwort: "unter 0,1 s",
        laden_mb: 131,
        laden_cpu_mb: 131,
        speicher_mb: 80,
        klasse: "klein",
        empfohlen: false,
        rolle: "suche",
        quelle: Quelle::Tabelle("minishlab/potion-retrieval-32M"),
    },
    Eintrag {
        name: "potion-base-8M",
        titel: "Potion Mini",
        hersteller: "MinishLab",
        bauweise: "Wort-Tabelle",
        text: "Das kleinste Modell, für sehr schwache Rechner.",
        sprache: "nur Englisch",
        lizenz: "MIT",
        firmen: true,
        parameter_mio: 8,
        zahlen: 256,
        findet: 1,
        antwort: "unter 0,1 s",
        laden_mb: 31,
        laden_cpu_mb: 31,
        speicher_mb: 20,
        klasse: "klein",
        empfohlen: false,
        rolle: "suche",
        quelle: Quelle::Tabelle("minishlab/potion-base-8M"),
    },
    Eintrag {
        name: "",
        titel: "Ohne Modell",
        hersteller: "Neurogram",
        bauweise: "Stichwortsuche",
        text: "Findet nur Stellen mit den gleichen Wörtern. Nichts zu laden.",
        sprache: "jede Sprache",
        lizenz: "",
        firmen: true,
        parameter_mio: 0,
        zahlen: 0,
        findet: 1,
        antwort: "sofort",
        laden_mb: 0,
        laden_cpu_mb: 0,
        speicher_mb: 0,
        klasse: "klein",
        empfohlen: false,
        rolle: "suche",
        quelle: Quelle::Keine,
    },
    Eintrag {
        name: SORTIERER,
        titel: "BGE Reranker v2 M3",
        hersteller: "BAAI",
        bauweise: "Neuronales Netz",
        text: "Der gründliche Nachsortierer: liest Frage und Fundstelle zusammen.",
        sprache: "über 100 Sprachen",
        lizenz: "Apache 2.0",
        firmen: true,
        parameter_mio: 568,
        zahlen: 0,
        findet: 5,
        antwort: "+0,5 s",
        laden_mb: 1100,
        laden_cpu_mb: 570,
        speicher_mb: 1100,
        klasse: "mittel",
        empfohlen: true,
        rolle: "sortierer",
        quelle: Quelle::Eigen,
    },
    Eintrag {
        name: "gte-reranker-base",
        titel: "GTE Reranker Base",
        hersteller: "Alibaba",
        bauweise: "Neuronales Netz",
        text: "Halb so groß und etwa doppelt so schnell, etwas weniger gründlich.",
        sprache: "über 70 Sprachen",
        lizenz: "Apache 2.0",
        firmen: true,
        parameter_mio: 306,
        zahlen: 0,
        findet: 4,
        antwort: "+0,25 s",
        laden_mb: 650,
        laden_cpu_mb: 360,
        speicher_mb: 700,
        klasse: "mittel",
        empfohlen: false,
        rolle: "sortierer",
        quelle: Quelle::Netz {
            repo: "onnx-community/gte-multilingual-reranker-base",
            gpu: &["onnx/model_fp16.onnx"],
            cpu: &["onnx/model_quantized.onnx"],
            pooling: "",
            frage: "",
            text: "",
        },
    },
];

pub fn eintrag(name: &str) -> Option<&'static Eintrag> {
    KATALOG.iter().find(|e| e.name.eq_ignore_ascii_case(name))
}

fn kurz(pfad: &str) -> &str {
    pfad.rsplit('/').next().unwrap_or(pfad)
}

/// Files a catalogue model needs on this machine: (file name in the model folder, address).
pub fn dateien(name: &str, gpu: bool) -> Option<Vec<(String, String)>> {
    match eintrag(name)?.quelle {
        Quelle::Keine => None,
        Quelle::Eigen => {
            let netz = if gpu { "model.onnx" } else { "model_cpu.onnx" };
            Some([netz, "tokenizer.json"].iter().map(|d| (d.to_string(), format!("{EIGEN_URL}/{name}.{d}"))).collect())
        }
        Quelle::Tabelle(repo) => Some(
            ["model.safetensors", "tokenizer.json", "config.json"]
                .iter()
                .map(|d| (d.to_string(), format!("https://huggingface.co/{repo}/resolve/main/{d}")))
                .collect(),
        ),
        Quelle::Netz { repo, gpu: g, cpu: c, .. } => {
            Some(if gpu { g } else { c }.iter().chain(&["tokenizer.json"]).map(|d| (kurz(d).to_string(), format!("https://huggingface.co/{repo}/resolve/main/{d}"))).collect())
        }
    }
}

/// Names of all models that can be downloaded.
#[cfg(feature = "rechnen")]
pub fn namen() -> Vec<&'static str> {
    KATALOG.iter().filter(|e| !matches!(e.quelle, Quelle::Keine)).map(|e| e.name).collect()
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
    if dateien.iter().all(|(n, _)| ziel.join(n).is_file()) {
        return Ok(false);
    }
    std::fs::create_dir_all(&ziel)?;
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(3600))).build().into();
    for (n, url) in dateien {
        let datei = ziel.join(&n);
        if datei.is_file() {
            continue;
        }
        melden(&format!("Lädt {name}: {n}"));
        // into a part file first, so a broken download never looks like a model
        let teil = ziel.join(format!("{n}.teil"));
        let mut aus = std::fs::File::create(&teil)?;
        std::io::copy(&mut agent.get(&url).call()?.into_body().into_reader(), &mut aus)?;
        drop(aus);
        std::fs::rename(&teil, &datei)?;
    }
    Ok(true)
}

/// How a catalogue network of another maker is used (None: own export or not a network).
#[cfg(feature = "rechnen")]
pub fn bauart(name: &str) -> Option<Bauart> {
    match eintrag(name)?.quelle {
        Quelle::Netz { gpu, cpu, pooling, frage, text, .. } => Some(Bauart {
            gpu_datei: kurz(gpu[0]).into(),
            cpu_datei: kurz(cpu[0]).into(),
            pooling: if pooling.is_empty() { "mean".into() } else { pooling.into() },
            vorsatz_frage: frage.into(),
            vorsatz_text: text.into(),
            ..Bauart::default()
        }),
        _ => None,
    }
}
