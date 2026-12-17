//! ONNX models (bge-m3 embedding, bge-reranker-v2-m3) via ONNX Runtime.
//!
//! GPU: DirectML (NVIDIA, AMD, Intel). DirectML is only fast for ONE input shape per
//! session (every other shape rebuilds its kernels on each run, ~200 ms), so on the GPU
//! each session gets a fixed shape (rows x tokens): inputs are padded/truncated to it.
//! Every session holds its own copy of the weights (~1.1 GB VRAM). Graph fusion stays off.
//! CPU: dynamic shapes, exact lengths.
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use anyhow::{Result, anyhow};
use ort::session::Session;
use ort::session::builder::GraphOptimizationLevel;
use ort::value::Tensor;
use tokenizers::{EncodeInput, Encoding, Tokenizer, TruncationParams, TruncationStrategy};

pub const MAX_TOKEN: usize = 512;

static UMGEBUNG: OnceLock<ort::environment::Environment> = OnceLock::new();

fn umgebung() -> Result<&'static ort::environment::Environment> {
    if let Some(u) = UMGEBUNG.get() {
        return Ok(u);
    }
    let u = ort::init().with_name("neurogram").build().map_err(|e| anyhow!("{e}"))?;
    Ok(UMGEBUNG.get_or_init(|| u))
}

macro_rules! o {
    ($e:expr) => {
        $e.map_err(|e| anyhow!("{e}"))?
    };
}

fn gpu_sitzung(datei: &Path, zeilen: usize, laenge: usize) -> Result<Session> {
    // HighPerformance picks the discrete GPU on laptops with two GPUs.
    let ep = ort::ep::DirectML::default()
        .with_performance_preference(ort::ep::directml::PerformancePreference::HighPerformance)
        .build()
        .error_on_failure();
    let b = o!(Session::builder(umgebung()?));
    let b = o!(b.with_optimization_level(GraphOptimizationLevel::Level3));
    let b = o!(b.with_memory_pattern(false));
    let b = o!(b.with_parallel_execution(false));
    // Fused DML graphs crash the device (TDR) as soon as a second session exists in the process.
    let b = o!(b.with_config_entry("ep.dml.disable_graph_fusion", "1"));
    let b = o!(b.with_dimension_override("n", zeilen as i64));
    let b = o!(b.with_dimension_override("laenge", laenge as i64));
    let mut b = o!(b.with_execution_providers([ep]));
    Ok(o!(b.commit_from_file(datei)))
}

/// CPU: int8 weights (model_cpu.onnx) if shipped; fp16 runs far too slowly on processors.
fn cpu_datei(ordner: &Path) -> std::path::PathBuf {
    let i8 = ordner.join("model_cpu.onnx");
    if i8.exists() { i8 } else { ordner.join("model.onnx") }
}

fn cpu_sitzung(datei: &Path) -> Result<Session> {
    let b = o!(Session::builder(umgebung()?));
    let mut b = o!(b.with_optimization_level(GraphOptimizationLevel::Level3));
    Ok(o!(b.commit_from_file(datei)))
}

pub struct Netz {
    sitzung: Mutex<Session>,
    tok: Tokenizer,
    pad_id: i64,
    /// GPU: fixed shape. CPU: `zeilen` = batch size, `laenge` = max tokens.
    zeilen: usize,
    laenge: usize,
    gpu: bool,
    /// Output values per row (1024 for bge-m3, 1 for the reranker).
    breite: usize,
    pub geraet: &'static str,
}

impl Netz {
    /// `zeilen` x `laenge`: the fixed shape on the GPU (batch rows x tokens).
    pub fn laden(ordner: &Path, gpu: bool, zeilen: usize, laenge: usize) -> Result<Self> {
        let laenge = laenge.min(MAX_TOKEN);
        let mut tok = Tokenizer::from_file(ordner.join("tokenizer.json")).map_err(|e| anyhow!("{e}"))?;
        tok.with_padding(None);
        tok.with_truncation(Some(TruncationParams {
            max_length: laenge,
            strategy: TruncationStrategy::LongestFirst,
            ..Default::default()
        }))
        .map_err(|e| anyhow!("{e}"))?;
        // XLM-R: pad id must be the real <pad> (1), position ids are derived from it.
        let pad_id = tok.token_to_id("<pad>").unwrap_or(1) as i64;
        let datei = ordner.join("model.onnx");
        let (sitzung, gpu, geraet) = match gpu.then(|| gpu_sitzung(&datei, zeilen, laenge)) {
            Some(Ok(s)) => (s, true, "Grafikkarte"),
            Some(Err(e)) => {
                crate::pfade::melden(&format!("Grafikkarte nicht nutzbar, nehme den Prozessor: {e}"));
                (cpu_sitzung(&cpu_datei(ordner))?, false, "Prozessor")
            }
            None => (cpu_sitzung(&cpu_datei(ordner))?, false, "Prozessor"),
        };
        let mut netz = Self { sitzung: Mutex::new(sitzung), tok, pad_id, zeilen, laenge, gpu, breite: 0, geraet };
        // First run builds the GPU kernels, so the first real request is fast; it also tells the width.
        let k = netz.tok.encode("start", true).map_err(|e| anyhow!("{e}"))?;
        let (z, l) = if gpu { (zeilen, laenge) } else { (1, k.get_ids().len()) };
        netz.breite = netz.rechnen(&[&k], z, l)?.len() / z;
        Ok(netz)
    }

    /// One run with `zeilen` rows of length `l` (missing rows repeat the first input).
    fn rechnen(&self, kod: &[&Encoding], zeilen: usize, l: usize) -> Result<Vec<f32>> {
        let mut ids = Vec::with_capacity(zeilen * l);
        let mut maske = Vec::with_capacity(zeilen * l);
        for z in 0..zeilen {
            let k = kod.get(z).unwrap_or(&kod[0]);
            let echt = k.get_ids().len().min(l);
            ids.extend(k.get_ids()[..echt].iter().map(|&x| x as i64));
            ids.extend(std::iter::repeat_n(self.pad_id, l - echt));
            maske.extend(std::iter::repeat_n(1i64, echt));
            maske.extend(std::iter::repeat_n(0i64, l - echt));
        }
        let ids = Tensor::from_array(([zeilen, l], ids))?;
        let maske = Tensor::from_array(([zeilen, l], maske))?;
        let mut s = self.sitzung.lock().unwrap();
        let aus = s.run(ort::inputs!["input_ids" => ids, "attention_mask" => maske])?;
        let (_, daten) = aus["ausgabe"].try_extract_tensor::<f32>()?;
        Ok(daten.to_vec())
    }

    /// Runs inputs in length-sorted batches, returns outputs in input order.
    fn in_stapeln(&self, eingaben: Vec<EncodeInput>, breite: usize) -> Result<Vec<f32>> {
        let kod = self.tok.encode_batch(eingaben, true).map_err(|e| anyhow!("{e}"))?;
        let mut reihen: Vec<usize> = (0..kod.len()).collect();
        reihen.sort_by_key(|&i| kod[i].get_ids().len());
        let mut aus = vec![0f32; kod.len() * breite];
        for teil in reihen.chunks(self.zeilen.max(1)) {
            let (zeilen, l) = if self.gpu {
                (self.zeilen, self.laenge)
            } else {
                (teil.len(), teil.iter().map(|&i| kod[i].get_ids().len()).max().unwrap_or(1).max(1))
            };
            let k: Vec<&Encoding> = teil.iter().map(|&i| &kod[i]).collect();
            let erg = self.rechnen(&k, zeilen, l)?;
            for (j, &i) in teil.iter().enumerate() {
                aus[i * breite..(i + 1) * breite].copy_from_slice(&erg[j * breite..(j + 1) * breite]);
            }
        }
        Ok(aus)
    }

    pub fn gpu(&self) -> bool {
        self.gpu
    }

    /// Embedding: one normalised vector per text.
    pub fn einbetten(&self, texte: &[String]) -> Result<Vec<Vec<f32>>> {
        let ein: Vec<EncodeInput> = texte.iter().map(|t| t.as_str().into()).collect();
        let flach = self.in_stapeln(ein, self.breite)?;
        Ok(flach.chunks(self.breite).map(|c| c.to_vec()).collect())
    }

    /// Reranker: confidence 0..1 for each (question, text) pair.
    pub fn bewerten(&self, paare: &[(String, String)]) -> Result<Vec<f32>> {
        let ein: Vec<EncodeInput> = paare.iter().map(|(a, b)| (a.as_str(), b.as_str()).into()).collect();
        self.in_stapeln(ein, 1)
    }

}

/// Token counts of many texts (no truncation), to sort chunks into shape groups.
pub fn token_laengen<'a>(ordner: &Path, texte: impl Iterator<Item = &'a str>) -> Result<Vec<usize>> {
    let mut tok = Tokenizer::from_file(ordner.join("tokenizer.json")).map_err(|e| anyhow!("{e}"))?;
    tok.with_padding(None);
    tok.with_truncation(None).map_err(|e| anyhow!("{e}"))?;
    let ein: Vec<EncodeInput> = texte.map(Into::into).collect();
    let kod = tok.encode_batch(ein, true).map_err(|e| anyhow!("{e}"))?;
    Ok(kod.iter().map(|k| k.get_ids().len()).collect())
}

/// Is a usable graphics card there? (tries a tiny DirectML session on the given model)
pub fn gpu_da(ordner: &Path) -> bool {
    gpu_sitzung(&ordner.join("model.onnx"), 1, 8).is_ok()
}

// --- static embeddings (Model2Vec: one stored vector per token, averaged) -------------

/// Model2Vec model: tokenizer.json + model.safetensors. No neural network runs at query
/// time, so it is fast on any processor.
pub struct Statisch {
    tok: Tokenizer,
    matrix: Vec<half::f16>,
    dim: usize,
    normal: bool,
}

impl Statisch {
    pub fn laden(ordner: &Path) -> Result<Self> {
        let mut tok = Tokenizer::from_file(ordner.join("tokenizer.json")).map_err(|e| anyhow!("{e}"))?;
        tok.with_padding(None);
        tok.with_truncation(Some(TruncationParams { max_length: 512, ..Default::default() })).map_err(|e| anyhow!("{e}"))?;
        let b = std::fs::read(ordner.join("model.safetensors"))?;
        let n = u64::from_le_bytes(b[..8].try_into()?) as usize;
        let kopf: serde_json::Value = serde_json::from_slice(&b[8..8 + n])?;
        let t = kopf
            .as_object()
            .and_then(|o| o.get("embeddings").or_else(|| o.iter().find(|(k, _)| *k != "__metadata__").map(|(_, v)| v)))
            .ok_or_else(|| anyhow!("model.safetensors: keine Tabelle"))?;
        let dim = t["shape"][1].as_u64().unwrap_or(0) as usize;
        let (von, bis) = (t["data_offsets"][0].as_u64().unwrap_or(0) as usize, t["data_offsets"][1].as_u64().unwrap_or(0) as usize);
        let daten = &b[8 + n + von..8 + n + bis];
        let matrix: Vec<half::f16> = match t["dtype"].as_str() {
            Some("F32") => daten.chunks_exact(4).map(|c| half::f16::from_f32(f32::from_le_bytes([c[0], c[1], c[2], c[3]]))).collect(),
            Some("F16") => daten.chunks_exact(2).map(|c| half::f16::from_le_bytes([c[0], c[1]])).collect(),
            d => return Err(anyhow!("model.safetensors: Zahlenformat {d:?} nicht unterstützt")),
        };
        let normal = std::fs::read_to_string(ordner.join("config.json"))
            .ok()
            .and_then(|c| serde_json::from_str::<serde_json::Value>(&c).ok())
            .and_then(|c| c["normalize"].as_bool())
            .unwrap_or(true);
        if dim == 0 {
            return Err(anyhow!("model.safetensors: unbekannte Breite"));
        }
        Ok(Self { tok, matrix, dim, normal })
    }

    pub fn einbetten(&self, texte: &[String]) -> Result<Vec<Vec<f32>>> {
        let ein: Vec<EncodeInput> = texte.iter().map(|t| t.as_str().into()).collect();
        let kod = self.tok.encode_batch(ein, false).map_err(|e| anyhow!("{e}"))?;
        let zeilen = self.matrix.len() / self.dim;
        Ok(kod
            .iter()
            .map(|k| {
                let mut v = vec![0f32; self.dim];
                let mut n = 0;
                for &id in k.get_ids() {
                    let id = id as usize;
                    if id < zeilen {
                        for (a, b) in v.iter_mut().zip(&self.matrix[id * self.dim..(id + 1) * self.dim]) {
                            *a += b.to_f32();
                        }
                        n += 1;
                    }
                }
                if n > 0 {
                    v.iter_mut().for_each(|x| *x /= n as f32);
                }
                if self.normal {
                    let l = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-9);
                    v.iter_mut().for_each(|x| *x /= l);
                }
                v
            })
            .collect())
    }
}

/// The search model in use: a neural network (ONNX) or a static table (Model2Vec).
pub enum Einbetter {
    Netz(Netz),
    Statisch(Statisch),
}

impl Einbetter {
    /// Folder with model.safetensors = static, with model.onnx = network.
    pub fn laden(ordner: &Path, gpu: bool) -> Result<Self> {
        if ordner.join("model.safetensors").is_file() {
            Ok(Self::Statisch(Statisch::laden(ordner)?))
        } else {
            Ok(Self::Netz(Netz::laden(ordner, gpu, 1, 256)?))
        }
    }

    pub fn einbetten(&self, texte: &[String]) -> Result<Vec<Vec<f32>>> {
        match self {
            Self::Netz(n) => n.einbetten(texte),
            Self::Statisch(s) => s.einbetten(texte),
        }
    }

    pub fn geraet(&self) -> &'static str {
        match self {
            Self::Netz(n) => n.geraet,
            Self::Statisch(_) => "Prozessor",
        }
    }

    pub fn netz(&self) -> Option<&Netz> {
        match self {
            Self::Netz(n) => Some(n),
            Self::Statisch(_) => None,
        }
    }
}

/// What kind of model a folder holds, for the window: "netz", "statisch", "sortierer" or None.
pub fn art(ordner: &Path) -> Option<&'static str> {
    if !ordner.join("tokenizer.json").is_file() {
        return None;
    }
    if ordner.join("model.safetensors").is_file() {
        Some("statisch")
    } else if ordner.join("model.onnx").is_file() || ordner.join("model_cpu.onnx").is_file() {
        Some(if ordner.to_string_lossy().contains("reranker") { "sortierer" } else { "netz" })
    } else {
        None
    }
}
