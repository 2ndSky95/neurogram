"""Export the two models to ONNX (fp16) for the Rust program and check they match the originals.

Run with the Python of the old program (it has torch + sentence-transformers):
  ..\gedaechtnis\.venv\Scripts\python.exe werkzeug\onnx_export.py
Output: modelle\bge-m3\{model.onnx, tokenizer.json}, modelle\bge-reranker-v2-m3\{model.onnx, tokenizer.json}
"""
import os
import shutil
import sys
from pathlib import Path

import numpy as np
import torch

QUELLE = Path(__file__).resolve().parents[2] / "gedaechtnis" / "modelle"
ZIEL = Path(__file__).resolve().parents[1] / "modelle"
OPSET = 17


class Einbettung(torch.nn.Module):
    """bge-m3 dense: CLS token of the last layer, L2-normalised (same as sentence-transformers)."""

    def __init__(self, m):
        super().__init__()
        self.m = m

    def forward(self, input_ids, attention_mask):
        h = self.m(input_ids=input_ids, attention_mask=attention_mask).last_hidden_state[:, 0]
        return torch.nn.functional.normalize(h.float(), dim=-1)


class Sortierer(torch.nn.Module):
    """Cross-encoder: one logit -> sigmoid score 0..1 (same as CrossEncoder.predict)."""

    def __init__(self, m):
        super().__init__()
        self.m = m

    def forward(self, input_ids, attention_mask):
        return torch.sigmoid(self.m(input_ids=input_ids, attention_mask=attention_mask).logits.float()[:, 0])


NUR_CPU = "--nur-cpu" in sys.argv


def exportieren(name, huelle, automodel):
    from transformers import AutoTokenizer
    quelle = QUELLE / name
    ziel = ZIEL / name
    ziel.mkdir(parents=True, exist_ok=True)
    tok = AutoTokenizer.from_pretrained(quelle)
    # Export in fp32 on the CPU (no GPU-only kernels in the graph), then convert the weights to fp16.
    # eager attention exports the plain MatMul/Softmax pattern that the optimizer can fuse.
    m = automodel.from_pretrained(quelle, dtype=torch.float32, attn_implementation="eager").eval()
    netz = huelle(m)
    bsp = tok(["Hallo Welt", "Ein etwas längerer Beispielsatz für den Export"], padding=True, return_tensors="pt")
    roh = ziel / "roh"
    roh.mkdir(exist_ok=True)
    pfad = ziel / "model.onnx"
    torch.onnx.export(
        netz, (bsp["input_ids"], bsp["attention_mask"]), str(roh / "model.onnx"),
        input_names=["input_ids", "attention_mask"], output_names=["ausgabe"],
        dynamic_axes={"input_ids": {0: "n", 1: "laenge"}, "attention_mask": {0: "n", 1: "laenge"}, "ausgabe": {0: "n"}},
        opset_version=OPSET, dynamo=False,
    )
    # CPU variant: int8 weights straight from the raw fp32 graph (fp16 is unusably slow on processors;
    # running the optimizer on the 2.2 GB fp32 graph needs >15 GB RAM). ORT fuses at load time on the CPU.
    from onnxruntime.quantization import QuantType, quantize_dynamic
    quantize_dynamic(str(roh / "model.onnx"), str(ziel / "model_cpu.onnx"), weight_type=QuantType.QInt8,
                     use_external_data_format=False)
    print(name, "CPU-Variante:", round((ziel / "model_cpu.onnx").stat().st_size / 1e9, 2), "GB", flush=True)
    if NUR_CPU:
        shutil.rmtree(roh)
        return tok
    # Fuse attention / layer norm / gelu (fewer, bigger GPU kernels), then fp16 weights.
    from onnxruntime.transformers.optimizer import optimize_model
    o = optimize_model(str(roh / "model.onnx"), model_type="bert", num_heads=16, hidden_size=1024, opt_level=0, use_gpu=True)
    print(name, {k: v for k, v in o.get_fused_operator_statistics().items() if v}, flush=True)
    o.convert_float_to_float16(keep_io_types=True)
    o.save_model_to_file(str(pfad), use_external_data_format=False)
    shutil.rmtree(roh)
    shutil.copy(quelle / "tokenizer.json", ziel / "tokenizer.json")
    groesse = sum(f.stat().st_size for f in ziel.iterdir()) / 1e9
    print(f"{name}: {groesse:.2f} GB -> {ziel}", flush=True)
    return tok


def pruefen():
    import onnxruntime as ort
    from sentence_transformers import CrossEncoder, SentenceTransformer
    from transformers import AutoTokenizer
    texte = ["Auf welchem Server läuft die Datenbank?", "Die Datenbank läuft auf dem Server im Keller.",
             "warum ist der himmel blau", "Rezept für Apfelkuchen"]
    st = SentenceTransformer(str(QUELLE / "bge-m3"), device="cuda"); st.half()
    soll = st.encode(texte, normalize_embeddings=True)
    tok = AutoTokenizer.from_pretrained(QUELLE / "bge-m3")
    s = ort.InferenceSession(str(ZIEL / "bge-m3" / "model.onnx"), providers=["CPUExecutionProvider"])
    e = tok(texte, padding=True, return_tensors="np")
    ist = s.run(None, {"input_ids": e["input_ids"].astype(np.int64), "attention_mask": e["attention_mask"].astype(np.int64)})[0]
    print("Einbettung, Übereinstimmung (Kosinus):", np.round((soll * ist).sum(1), 4))

    paare = [(texte[0], texte[1]), (texte[0], texte[2]), (texte[3], texte[1])]
    ce = CrossEncoder(str(QUELLE / "bge-reranker-v2-m3"), device="cuda"); ce.model.half()
    soll = ce.predict(paare)
    tok = AutoTokenizer.from_pretrained(QUELLE / "bge-reranker-v2-m3")
    s = ort.InferenceSession(str(ZIEL / "bge-reranker-v2-m3" / "model.onnx"), providers=["CPUExecutionProvider"])
    e = tok([a for a, _ in paare], [b for _, b in paare], padding=True, truncation=True, max_length=512, return_tensors="np")
    ist = s.run(None, {"input_ids": e["input_ids"].astype(np.int64), "attention_mask": e["attention_mask"].astype(np.int64)})[0]
    print("Nachsortierer soll:", np.round(soll, 3), "ist:", np.round(ist, 3))


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    os.environ["HF_HUB_OFFLINE"] = "1"
    from transformers import AutoModel, AutoModelForSequenceClassification
    if NUR_CPU:
        exportieren("bge-m3", Einbettung, AutoModel)
        exportieren("bge-reranker-v2-m3", Sortierer, AutoModelForSequenceClassification)
        sys.exit(0)
    if "--nur-pruefen" not in sys.argv:
        exportieren("bge-m3", Einbettung, AutoModel)
        exportieren("bge-reranker-v2-m3", Sortierer, AutoModelForSequenceClassification)
    pruefen()
