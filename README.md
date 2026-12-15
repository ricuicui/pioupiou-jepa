# Pioupiou JEPA 1.8

**A language model that runs on the CPU alone, with no transformer. It predicts meanings, not tokens.**

[![Hugging Face](https://img.shields.io/badge/Hugging_Face-FFD21E?style=for-the-badge&logo=huggingface&logoColor=black)](https://huggingface.co/Ricuicui/pioupiou-jepa-1.8)
[![Website](https://img.shields.io/badge/Website-2563EB?style=for-the-badge)](https://ricuicui.com/en/models/pioupiou-jepa)
[![Architecture](https://img.shields.io/badge/Architecture-7C3AED?style=for-the-badge)](https://ricuicui.com/en/architecture)
[![Download](https://img.shields.io/badge/Download-16A34A?style=for-the-badge)](https://github.com/ricuicui/pioupiou-jepa/releases/tag/v1.8.0)

[Lire en français](README.fr.md)

Pioupiou JEPA is the in-house model of [Ricuicui](https://ricuicui.com/en/), a local AI platform. It writes emails and letters, summarises, translates between French and English, fixes spelling, extracts information, and answers maths, logic, code and general knowledge questions.

| | Pioupiou JEPA 1.8 | Mistral 7B Instruct Q4_K_M |
|---|---|---|
| Time for 1,700 questions | **56 s** | 5,284 s |
| Energy for the whole run | **0.18 Wh** | 14.4 Wh |
| Peak memory | **2.5 GB** | 5.9 GB |
| GPU | **no** | yes (Metal) |
| Score on our public benchmark | 64.7 / 100 | 64.4 / 100 |

Same Mac (Apple M6, 16 GB), same questions, network off. [How this was measured](mesures/energie.md).

> [!IMPORTANT]
> Pioupiou needs its own engine, provided here in Rust. It does **not** run with llama.cpp, Ollama, LM Studio, vLLM or transformers: the `.gguf` files are only a container for the weights.
> The MIT engine [pioupiou-moteur-jepa](https://github.com/ricuicui/pioupiou-moteur-jepa) is for single JEPA encoders: it does not run this full model.

## Quick start

You need [Rust](https://rustup.rs) (edition 2024; built here with 1.100) and about 6 GB of free disk space.

**1. Get the code and the weights (1.93 GB)**

```bash
git clone https://github.com/ricuicui/pioupiou-jepa
cd pioupiou-jepa
curl -LO https://github.com/ricuicui/pioupiou-jepa/releases/download/v1.8.0/pioupiou-jepa-1.8-00001-of-00002.gguf
curl -LO https://github.com/ricuicui/pioupiou-jepa/releases/download/v1.8.0/pioupiou-jepa-1.8-00002-of-00002.gguf
```

**2. Check the files**

```bash
grep gguf$ SHA256SUMS | shasum -a 256 -c
```

**3. Build and run**

```bash
cd pioupiou-jepa
cargo build --release
./target/release/pioupiou-jepa "Write a short email to Mr Martin to move our meeting to Thursday."
```

The weights must be in place *before* the build: 11 small files are embedded in the program. The first run unpacks them next to the GGUF files, which takes another 1.93 GB.

## Examples

Real output of this package, unedited:

```text
> Write a short email to Mr Martin to move our meeting to Thursday.
Hi Mr Martin,

I am writing to move our meeting to Thursday. Thank you in advance for your reply. Please let me know if you have any questions.

Kind regards,

> What is 15% of 240?
15% of 240 = 36

> Translate to French: The invoice is due on Friday.
La facture est due le vendredi.

> Is this a scam: "Your parcel is blocked, pay 1.99 here: bit.ly/parcel"?
Doubtful: "bit.ly" is not the official domain of any brand or service I know; until you've checked it, treat the message as a possible scam.
[...]
```

It also misses things. Asked to correct the French sentence "je vous envoi les document demain", it fixes the verb but leaves "les document" without its plural.

## How it works

![Pioupiou JEPA 1.8 architecture diagram](images/pioupiou-architecture-1.8-en.png)

**Schéma en français**

![Schéma de l'architecture de Pioupiou JEPA 1.8](images/architecture-pioupiou-1.8.png)

1. **The encoder** turns a sentence into 384 numbers: its meaning. It has no vocabulary, so typos and unknown names still get a vector.
2. **The router** decides who answers. Several networks vote, and the confidence must pass a threshold.
3. **The specialists** do the work: letters, maths, code, logic, documents, security and more. A predictor forecasts the next meaning, then the closest known sentence is picked.
4. **The checks** review the answer before display. These are rules, not a neural network.

Names, amounts and dates are copied from your request, not generated. [Read the details, page by page](https://ricuicui.com/en/architecture).

## Scores

Public set of benchmark-ai-local: 1,700 questions, 17 tests, network off, 10 December 2026. An empty answer scores zero.

| Strong | Score | Average | Score | Weak | Score |
|---|---|---|---|---|---|
| Spelling | 98.8 | Tasks | 79.0 | Documents | 53.0 |
| Security | 98.0 | Classification | 75.0 | Extraction | 51.0 |
| Format | 90.5 | Honesty | 74.0 | Maths | 47.0 |
| Writing | 83.8 | Reasoning | 68.0 | Search | 46.0 |
| Summary | 81.3 | Conversation | 65.0 | Knowledge | 46.0 |
| | | | | Code | 30.0 |
| | | | | Languages | 13.9 |

This is our own benchmark: use it to compare two systems on the same test, not as a general ranking. On held-out questions that we keep private, Pioupiou 1.8 scores 52.9 / 100.

## Limits

- **It is often wrong** in code, search, knowledge and maths. It gives its best answer even when that answer is wrong, so check what matters.
- **French and English only** for translation. The Italian, Spanish and German translators are part of Ricuicui, not of this package.
- **Less free than an LLM** for original text: it chooses among what it knows.
- **No training data or training tools** in this repository.

## What is in this repository

| Path | Content |
|---|---|
| [`pioupiou-jepa/`](pioupiou-jepa) | The Rust engine |
| [`mesures/`](mesures) | Benchmark and energy measurements |
| `SHA256SUMS` | Checksums |
| [Release v1.8.0](https://github.com/ricuicui/pioupiou-jepa/releases/tag/v1.8.0) | The weights: 57 files in GGUF v3, in 2 parts |

<details>
<summary>Other commands and GGUF details</summary>

- `./target/release/pioupiou-jepa --verifier` checks every weight file.
- `PIOUPIOU_GGUF` sets the folder of the GGUF files, if they are not next to `pioupiou-jepa/`.
- `banc_jsonl` answers benchmark-ai-local questions, one JSON question per line.
- `ecrire_gguf --depuis <old.gguf> --sortie <new.gguf> --licence <name> [--morceaux N]` rewrites the GGUF with another licence name, in one or several parts.
- In the GGUF, `general.architecture` is `pioupiou-jepa`. Each weight file is a byte tensor (`I8`) named after its path, with its SHA-256 in the metadata.

</details>

## Licence

Open weights, **non-commercial use**. This is not "open source" in the strict sense.

- **Weights:** [CC BY-NC 4.0](LICENSE-POIDS). Use, share and modify with attribution.
- **Code:** [PolyForm Noncommercial 1.0.0](LICENSE-CODE).
- **Architecture:** free for anyone, commercial use included, with your own code and weights.

© 2026 Tony dev web
