//! Search models and rerankers as ONNX networks via ONNX Runtime, static tables (Model2Vec)
//! and, through `fern`, models behind an OpenAI-compatible address.
//!
//! A model folder is either Neurogram's own export (model.onnx with the finished output
//! "ausgabe") or the files of any maker as published on Hugging Face. `Bauart` (modell.json in
//! the folder, written by the catalogue or derived from the maker's own files) says which file
//! to run, how one vector is made from the token vectors and which words go in front.
//!
//! GPU: DirectML (NVIDIA, AMD, Intel). DirectML is only fast for ONE input shape per
//! session (every other shape rebuilds its kernels on each run, ~200 ms), so on the GPU
//! each session gets a fixed shape (rows x tokens): inputs are padded/truncated to it.
//! Every session holds its own copy of the weights (~1.1 GB VRAM). Graph fusion stays off.
//! CPU: dynamic shapes, exact lengths.
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use anyhow::{Result, anyhow};
use serde::{Deserialize, Serialize};
use ort::session::Session;
use ort::session::builder::GraphOptimizationLevel;
use ort::value::Tensor;
use tokenizers::{EncodeInput, Encoding, Tokenizer, TruncationParams, TruncationStrategy};

pub const MAX_TOKEN: usize = 512;

/// How a model folder is built.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Bauart {
    /// Network for the graphics card (and for the processor if `cpu_datei` is missing).
    pub gpu_datei: String,
    /// Smaller network for processors (8-bit weights).
    pub cpu_datei: String,
    /// One vector from the token vectors: "mean", "cls" or "letztes" (last token). Not used
    /// when the network already returns one vector per text.
    pub pooling: String,
    /// Words some models want in front of a question and in front of a stored text.
    pub vorsatz_frage: String,
    pub vorsatz_text: String,
    pub max_token: usize,
    /// false: never on the graphics card (the network does not run there).
    pub gpu: bool,
}

impl Default for Bauart {
    fn default() -> Self {
        Self {
            gpu_datei: "model.onnx".into(),
            cpu_datei: "model_cpu.onnx".into(),
            pooling: "mean".into(),
            vorsatz_frage: String::new(),
            vorsatz_text: String::new(),
            max_token: MAX_TOKEN,
            gpu: true,
        }
    }
}

fn json_datei(p: PathBuf) -> Option<serde_json::Value> {
    serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok()
}

impl Bauart {
    /// modell.json if there is one, then the catalogue; otherwise read from what the maker shipped (a folder copied
    /// from Hugging Face: network in onnx/, pooling and prompts in the sentence-transformers files).
    pub fn lesen(ordner: &Path) -> Self {
        if let Some(b) = json_datei(ordner.join("modell.json")).and_then(|v| serde_json::from_value(v).ok()) {
            return b;
        }
        // a model from the catalogue: the catalogue knows how it is used
        if let Some(b) = ordner.file_name().and_then(|n| crate::katalog::bauart(&n.to_string_lossy())) {
            return b;
        }
        let mut b = Self::default();
        if !ordner.join(&b.gpu_datei).is_file() && !ordner.join(&b.cpu_datei).is_file() {
            for (gpu, cpu) in [("onnx/model.onnx", "onnx/model_quantized.onnx"), ("onnx/model_fp16.onnx", "onnx/model_quantized.onnx")] {
                if ordner.join(gpu).is_file() {
                    b.gpu_datei = gpu.into();
                    b.cpu_datei = cpu.into();
                    break;
                }
            }
        }
        if let Some(p) = json_datei(ordner.join("1_Pooling/config.json")) {
            if p["pooling_mode_cls_token"] == true {
                b.pooling = "cls".into();
            } else if p["pooling_mode_lasttoken"] == true {
                b.pooling = "letztes".into();
            }
        }
        if let Some(c) = json_datei(ordner.join("config_sentence_transformers.json")) {
            let wort = |k: &str| c["prompts"][k].as_str().map(str::to_string);
            b.vorsatz_frage = wort("query").unwrap_or_default();
            b.vorsatz_text = wort("document").or_else(|| wort("passage")).unwrap_or_default();
        }
        b
    }

    fn gpu_pfad(&self, ordner: &Path) -> PathBuf {
        ordner.join(&self.gpu_datei)
    }

    /// 8-bit weights if shipped; full-size networks run far too slowly on processors.
    fn cpu_pfad(&self, ordner: &Path) -> PathBuf {
        let c = ordner.join(&self.cpu_datei);
        if c.is_file() { c } else { self.gpu_pfad(ordner) }
    }

    fn netz_da(&self, ordner: &Path) -> bool {
        self.gpu_pfad(ordner).is_file() || ordner.join(&self.cpu_datei).is_file()
    }
}

/// How hard a network may work the machine.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Takt {
    /// Processor threads; 0 = one per core.
    pub faeden: usize,
    /// Reading in rests after every portion, for this multiple of the time it took.
    pub pause: f32,
}

impl Takt {
    pub const VOLL: Self = Self { faeden: 0, pause: 0.0 };
    /// Reading in: one thread, and half of the time nothing at all.
    pub const HINTERGRUND: Self = Self { faeden: 1, pause: 1.0 };

    /// A question somebody waits for: a quarter of the cores, two at most.
    pub fn frage() -> Self {
        let kerne = std::thread::available_parallelism().map_or(2, |n| n.get());
        Self { faeden: (kerne / 4).clamp(1, 2), pause: 0.0 }
    }

    pub fn ruhe(&self, gerechnet: Duration, gpu: bool) -> Duration {
        // a graphics card goes to full power for every batch, so it gets twice the rest
        gerechnet.mul_f32(self.pause * if gpu { 2.0 } else { 1.0 }).min(Duration::from_secs(20))
    }
}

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

/// Built without DirectML (Linux, the server): there is no graphics card path.
#[cfg(not(feature = "directml"))]
fn gpu_sitzung(_datei: &Path, _zeilen: usize, _laenge: usize) -> Result<Session> {
    Err(anyhow!("Diese Ausgabe rechnet nur auf dem Prozessor."))
}

#[cfg(feature = "directml")]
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
    // own export names its sizes n x laenge, exports of other makers batch_size x sequence_length
    let b = o!(b.with_dimension_override("n", zeilen as i64));
    let b = o!(b.with_dimension_override("laenge", laenge as i64));
    let b = o!(b.with_dimension_override("batch_size", zeilen as i64));
    let b = o!(b.with_dimension_override("sequence_length", laenge as i64));
    let mut b = o!(b.with_execution_providers([ep]));
    Ok(o!(b.commit_from_file(datei)))
}

fn cpu_sitzung(datei: &Path, faeden: usize) -> Result<Session> {
    let b = o!(Session::builder(umgebung()?));
    // threads that wait for work sleep instead of running in circles
    let mut b = o!(b.with_config_entry("session.intra_op.allow_spinning", "0"));
    if faeden > 0 {
        b = o!(b.with_intra_threads(faeden));
    }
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
    /// Output values per row (1024 for bge-m3, 1 for a reranker).
    breite: usize,
    pub geraet: &'static str,
    bau: Bauart,
    /// Inputs this network asks for besides ids and mask.
    typ_ids: bool,
    pos_ids: bool,
    /// Name of the output to read.
    ausgang: String,
    /// Own export: the output is final (normalised vector, or confidence 0..1).
    eigen: bool,
}

impl Netz {
    /// `zeilen` x `laenge`: the fixed shape on the GPU (batch rows x tokens).
    pub fn laden(ordner: &Path, gpu: bool, zeilen: usize, laenge: usize, faeden: usize) -> Result<Self> {
        let bau = Bauart::lesen(ordner);
        let laenge = laenge.min(MAX_TOKEN).min(bau.max_token.max(8));
        let mut tok = Tokenizer::from_file(ordner.join("tokenizer.json")).map_err(|e| anyhow!("{e}"))?;
        tok.with_padding(None);
        tok.with_truncation(Some(TruncationParams {
            max_length: laenge,
            strategy: TruncationStrategy::LongestFirst,
            ..Default::default()
        }))
        .map_err(|e| anyhow!("{e}"))?;
        // XLM-R: pad id must be the real <pad> (1), position ids are derived from it.
        let pad_id = ["<pad>", "[PAD]", "<|endoftext|>"].iter().find_map(|t| tok.token_to_id(t)).unwrap_or(1) as i64;
        let (sitzung, gpu, geraet) = match (gpu && bau.gpu).then(|| gpu_sitzung(&bau.gpu_pfad(ordner), zeilen, laenge)) {
            Some(Ok(s)) => (s, true, "Grafikkarte"),
            Some(Err(e)) => {
                crate::pfade::melden(&format!("Grafikkarte nicht nutzbar, nehme den Prozessor: {e}"));
                (cpu_sitzung(&bau.cpu_pfad(ordner), faeden)?, false, "Prozessor")
            }
            None => (cpu_sitzung(&bau.cpu_pfad(ordner), faeden)?, false, "Prozessor"),
        };
        let ein: Vec<String> = sitzung.inputs().iter().map(|i| i.name().to_string()).collect();
        if let Some(fremd) = ein.iter().find(|n| !matches!(n.as_str(), "input_ids" | "attention_mask" | "token_type_ids" | "position_ids")) {
            return Err(anyhow!("Das Modell erwartet die Eingabe „{fremd}“, die Neurogram nicht kennt."));
        }
        let aus: Vec<String> = sitzung.outputs().iter().map(|o| o.name().to_string()).collect();
        let hat = |n: &str| aus.iter().any(|a| a == n);
        let eigen = hat("ausgabe");
        let ausgang = if eigen {
            "ausgabe".to_string()
        } else if hat("sentence_embedding") {
            "sentence_embedding".to_string()
        } else {
            aus.first().cloned().ok_or_else(|| anyhow!("Das Modell hat keine Ausgabe."))?
        };
        let mut netz = Self {
            sitzung: Mutex::new(sitzung),
            tok,
            pad_id,
            zeilen,
            laenge,
            gpu,
            breite: 0,
            geraet,
            bau,
            typ_ids: ein.iter().any(|n| n == "token_type_ids"),
            pos_ids: ein.iter().any(|n| n == "position_ids"),
            ausgang,
            eigen,
        };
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
        let mut ein = ort::inputs!["input_ids" => ids, "attention_mask" => maske];
        if self.typ_ids {
            ein.push(("token_type_ids".into(), Tensor::from_array(([zeilen, l], vec![0i64; zeilen * l]))?.into()));
        }
        if self.pos_ids {
            let pos: Vec<i64> = (0..zeilen).flat_map(|_| 0..l as i64).collect();
            ein.push(("position_ids".into(), Tensor::from_array(([zeilen, l], pos))?.into()));
        }
        let mut s = self.sitzung.lock().unwrap();
        let aus = s.run(ein)?;
        let wert = &aus[self.ausgang.as_str()];
        // 16-bit networks may also answer in 16-bit numbers
        let (form, daten): (Vec<usize>, Vec<f32>) = match wert.try_extract_tensor::<f32>() {
            Ok((f, d)) => (f.iter().map(|&x| x as usize).collect(), d.to_vec()),
            Err(_) => {
                let (f, d) = wert.try_extract_tensor::<half::f16>()?;
                (f.iter().map(|&x| x as usize).collect(), d.iter().map(|x| x.to_f32()).collect())
            }
        };
        if form.len() < 3 {
            return Ok(daten); // already one row per text
        }
        // one vector per token: make one per text
        let (tl, d) = (form[1], form[2]);
        let mut eins = vec![0f32; zeilen * d];
        for z in 0..zeilen {
            let echt = kod.get(z).unwrap_or(&kod[0]).get_ids().len().min(l).min(tl).max(1);
            let zeile = &daten[z * tl * d..(z + 1) * tl * d];
            let ziel = &mut eins[z * d..(z + 1) * d];
            match self.bau.pooling.as_str() {
                "cls" => ziel.copy_from_slice(&zeile[..d]),
                "letztes" => ziel.copy_from_slice(&zeile[(echt - 1) * d..echt * d]),
                _ => {
                    for t in zeile[..echt * d].chunks_exact(d) {
                        ziel.iter_mut().zip(t).for_each(|(a, b)| *a += b);
                    }
                    ziel.iter_mut().for_each(|a| *a /= echt as f32);
                }
            }
        }
        Ok(eins)
    }

    /// Runs inputs in length-sorted batches, returns outputs in input order.
    fn in_stapeln(&self, eingaben: Vec<EncodeInput>, breite: usize) -> Result<Vec<f32>> {
        let kod = self.tok.encode_batch(eingaben, true).map_err(|e| anyhow!("{e}"))?;
        let mut reihen: Vec<usize> = (0..kod.len()).collect();
        reihen.sort_by_key(|&i| kod[i].get_ids().len());
        let mut aus = vec![0f32; kod.len() * breite];
        // On the processor every row is padded to the longest of its batch: small batches of
        // texts of like length save a quarter of the work.
        let stapel = if self.gpu { self.zeilen } else { self.zeilen.min(4) }.max(1);
        for teil in reihen.chunks(stapel) {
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

    /// Longest text in tokens it reads without cutting it.
    pub fn laenge(&self) -> usize {
        self.laenge
    }

    /// Embedding of stored texts: one normalised vector per text.
    pub fn einbetten(&self, texte: &[String]) -> Result<Vec<Vec<f32>>> {
        self.vektoren(texte, &self.bau.vorsatz_text)
    }

    /// Embedding of a question (some models want other words in front than for stored texts).
    pub fn frage(&self, text: &str) -> Result<Vec<f32>> {
        Ok(self.vektoren(&[text.to_string()], &self.bau.vorsatz_frage)?.remove(0))
    }

    fn vektoren(&self, texte: &[String], vorsatz: &str) -> Result<Vec<Vec<f32>>> {
        let mit: Vec<String> = if vorsatz.is_empty() { vec![] } else { texte.iter().map(|t| format!("{vorsatz}{t}")).collect() };
        let ein: Vec<EncodeInput> = if vorsatz.is_empty() { texte } else { &mit }.iter().map(|t| t.as_str().into()).collect();
        let flach = self.in_stapeln(ein, self.breite)?;
        Ok(flach
            .chunks(self.breite)
            .map(|c| {
                let mut v = c.to_vec();
                if !self.eigen {
                    normieren(&mut v);
                }
                v
            })
            .collect())
    }

    /// Reranker: confidence 0..1 for each (question, text) pair.
    pub fn bewerten(&self, paare: &[(String, String)]) -> Result<Vec<f32>> {
        let ein: Vec<EncodeInput> = paare.iter().map(|(a, b)| (a.as_str(), b.as_str()).into()).collect();
        let mut sc = self.in_stapeln(ein, self.breite)?;
        if self.breite > 1 {
            sc = sc.chunks(self.breite).map(|c| c[c.len() - 1]).collect(); // two classes: the "fits" one
        }
        if !self.eigen {
            sc.iter_mut().for_each(|x| *x = 1.0 / (1.0 + (-*x).exp())); // raw score to 0..1
        }
        Ok(sc)
    }

}

pub fn normieren(v: &mut [f32]) {
    let l = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-9);
    v.iter_mut().for_each(|x| *x /= l);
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
    let bau = Bauart::lesen(ordner);
    bau.gpu && gpu_sitzung(&bau.gpu_pfad(ordner), 1, 8).is_ok()
}

/// A static table (Model2Vec)? Folders of other makers can hold model.safetensors next to the
/// network (the training weights), so a network in the folder wins.
pub fn ist_statisch(ordner: &Path) -> bool {
    ordner.join("model.safetensors").is_file() && !Bauart::lesen(ordner).netz_da(ordner)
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
                    normieren(&mut v);
                }
                v
            })
            .collect())
    }
}

/// The search model in use: a neural network (ONNX), a static table (Model2Vec) or a model
/// behind an address (another program on this machine, or a provider).
pub enum Einbetter {
    Netz(Netz),
    Statisch(Statisch),
    Fern(crate::fern::Fern),
}

impl Einbetter {
    /// A model folder: static table or network.
    pub fn laden(ordner: &Path, gpu: bool, faeden: usize) -> Result<Self> {
        if ist_statisch(ordner) {
            Ok(Self::Statisch(Statisch::laden(ordner)?))
        } else {
            Ok(Self::Netz(Netz::laden(ordner, gpu, 1, if gpu { 256 } else { MAX_TOKEN }, faeden)?))
        }
    }

    /// The search model the settings name; None = keywords only.
    pub fn fuer(e: &crate::pfade::Einstellungen) -> Result<Option<Self>> {
        if e.suchmodell.is_empty() {
            Ok(None)
        } else if e.suchmodell == crate::pfade::FERN {
            let a = e.such_anbieter.as_ref().ok_or_else(|| anyhow!("Keine Schnittstelle eingetragen."))?;
            Ok(Some(Self::Fern(crate::fern::Fern::neu(a)?)))
        } else {
            let takt = if e.volle_leistung() { Takt::VOLL } else { Takt::frage() };
            Ok(Some(Self::laden(&e.modelle().join(&e.suchmodell), e.grafikkarte, takt.faeden)?))
        }
    }

    /// Vectors of stored texts.
    pub fn einbetten(&self, texte: &[String]) -> Result<Vec<Vec<f32>>> {
        match self {
            Self::Netz(n) => n.einbetten(texte),
            Self::Statisch(s) => s.einbetten(texte),
            Self::Fern(f) => f.einbetten(texte, false),
        }
    }

    /// Vector of a question.
    pub fn frage(&self, text: &str) -> Result<Vec<f32>> {
        match self {
            Self::Netz(n) => n.frage(text),
            Self::Statisch(s) => Ok(s.einbetten(&[text.to_string()])?.remove(0)),
            Self::Fern(f) => Ok(f.einbetten(&[text.to_string()], true)?.remove(0)),
        }
    }

    pub fn geraet(&self) -> &'static str {
        match self {
            Self::Netz(n) => n.geraet,
            Self::Statisch(_) => "Prozessor",
            Self::Fern(_) => "Schnittstelle",
        }
    }

    pub fn netz(&self) -> Option<&Netz> {
        match self {
            Self::Netz(n) => Some(n),
            _ => None,
        }
    }
}

/// What kind of model a folder holds, for the window: "netz", "statisch", "sortierer" or None.
pub fn art(ordner: &Path) -> Option<&'static str> {
    if !ordner.join("tokenizer.json").is_file() {
        return None;
    }
    let name = ordner.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    if ist_statisch(ordner) {
        Some("statisch")
    } else if Bauart::lesen(ordner).netz_da(ordner) {
        let sortierer = crate::katalog::eintrag(&name).is_some_and(|k| k.rolle == "sortierer") || name.contains("rerank");
        Some(if sortierer { "sortierer" } else { "netz" })
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leise_laesst_dem_rechner_luft() {
        assert!((1..=2).contains(&Takt::frage().faeden));
        let s = Duration::from_secs(1);
        assert_eq!(Takt::VOLL.ruhe(s, true), Duration::ZERO);
        assert_eq!(Takt::HINTERGRUND.ruhe(s, false), s);
        assert_eq!(Takt::HINTERGRUND.ruhe(s, true), 2 * s);
        // a machine that was asleep in between does not rest for hours afterwards
        assert_eq!(Takt::HINTERGRUND.ruhe(3600 * s, false), 20 * s);
    }
}
