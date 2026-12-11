# Pioupiou JEPA 1.8

> **⚠️ Moteur spécial obligatoire.** Pioupiou n'est pas un LLM : c'est un ensemble de modèles JEPA, **sans transformeur** (pas d'attention, pas de prédiction mot à mot).
> Il ne tourne **pas** avec llama.cpp, Ollama, LM Studio, vLLM ni transformers. Les fichiers `.gguf`
> servent seulement de conteneur pour les poids : il faut compiler et lancer le moteur Rust fourni
> dans `pioupiou-jepa/` (voir « Lancer »).
>
> **⚠️ Special engine required.** Pioupiou is not an LLM: it is a set of JEPA models, **with no transformer** (no attention, no next-token prediction). It does
> **not** run with llama.cpp, Ollama, LM Studio, vLLM or transformers. The `.gguf` files are only a
> container for the weights: build and run the Rust engine provided in `pioupiou-jepa/` (see "Run").

Page de Pioupiou sur le site / Pioupiou on the website :
[ricuicui.com/modeles/pioupiou-jepa](https://ricuicui.com/modeles/pioupiou-jepa) ·
[ricuicui.com/en/models/pioupiou-jepa](https://ricuicui.com/en/models/pioupiou-jepa)

*English below.*

## Ce que c'est

Pioupiou JEPA est le modèle de langage maison de Ricuicui. C'est un **JEPA** : il prédit le *sens*
d'une demande, pas le mot suivant. Il tourne **sur le processeur seul**, sans carte graphique et
sans connexion. Il écrit des courriels et des lettres, résume, traduit (français ↔ anglais),
corrige l'orthographe, extrait des informations, reconnaît des commandes et
répond à des questions de maths, de logique, de code et de culture.

Ce paquet contient :

| Fichier | Contenu |
|---|---|
| `pioupiou-jepa-1.8-00001-of-00002.gguf`, `…-00002-of-00002.gguf` | Les poids (57 fichiers, 1,93 Go) au format GGUF v3, en 2 morceaux |
| `pioupiou-jepa/` | Le moteur en Rust : sources pour faire tourner le modèle |
| `SHA256SUMS` | Les empreintes SHA-256 de tous les fichiers |
| `LICENSE` | Poids : CC BY-NC 4.0 ; code : PolyForm Noncommercial 1.0.0 |

### À propos du GGUF

Le GGUF sert ici de **conteneur** : `general.architecture = "pioupiou-jepa"`. Chaque fichier de
poids est un tenseur d'octets (type `I8`) nommé par son chemin, avec son empreinte SHA-256 dans
les métadonnées. **llama.cpp, Ollama et LM Studio ne savent pas faire tourner cette
architecture** : il faut le moteur Rust fourni.

## Lancer

Il faut Rust (édition 2024 ; compilé ici avec Rust 1.100).

```bash
cd pioupiou-jepa
cargo build --release
./target/release/pioupiou-jepa "Écris un court courriel à M. Martin pour décaler notre rendez-vous à jeudi."
./target/release/pioupiou-jepa --verifier
```

- Les 2 morceaux du GGUF (dans la « Release » GitHub) doivent être à côté du dossier `pioupiou-jepa/` (ou leur dossier dans `PIOUPIOU_GGUF`).
  Ils servent aussi à la compilation : 11 petits poids sont intégrés au programme.
- Au premier lancement, les poids sont sortis du GGUF, vérifiés (SHA-256), dans
  `pioupiou-jepa-1.8.poids/` à côté d'eux (1,93 Go de plus sur le disque).
- `banc_jsonl` répond aux questions de benchmark-ai-local (une question JSON par ligne).
- `ecrire_gguf --depuis <ancien.gguf> --sortie <nouveau.gguf> --licence <nom> [--morceaux N]` réécrit le GGUF
  avec un autre nom de licence, en un ou plusieurs morceaux.

## Scores mesurés

Banc public de benchmark-ai-local, 1 700 questions, 17 épreuves, réseau coupé, le 10/12/2026 sur
un Mac Apple M6 (16 Go). Une réponse vide compte zéro.

**Indice : 64,7 / 100**

| Épreuve | Score | | Épreuve | Score |
|---|---|---|---|---|
| orthographe | 98,8 | | raisonnement | 68,0 |
| sécurité | 98,0 | | conversation | 65,0 |
| format | 90,5 | | documents | 53,0 |
| écrire | 83,8 | | extraction | 51,0 |
| résumé | 81,3 | | mathématiques | 47,0 |
| tâches | 79,0 | | recherche | 46,0 |
| classement | 75,0 | | connaissances | 46,0 |
| honnêteté | 74,0 | | code | 30,0 |
| | | | langues | 13,9 |

Face aux poids complets de Ricuicui (67,7), seules les réponses de l'épreuve langues changent (traductions
vers l'italien, l'espagnol, l'allemand) ; les 1 617 autres réponses sont identiques, à l'heure près.

Mesures de la machine : chargement 4,4 s au premier lancement (déballage du GGUF compris),
mémoire maximale 2,5 Go, 9 réponses sur 10 en moins de 0,13 s.

## Vitesse et consommation face à un LLM

À score égal, Pioupiou va 94 fois plus vite et consomme 80 fois moins d'électricité, en local : vous gardez votre souveraineté numérique.

| Mesure | Pioupiou JEPA 1.8 | Mistral 7B Instruct Q4_K_M (llama.cpp, Metal) | Écart |
|---|---|---|---|
| Temps pour 1 700 questions | **56 s** | 5 284 s (1 h 28) | **94 × plus rapide** |
| 9 réponses sur 10 en moins de | 0,13 s | 7,36 s | 57 × |
| Énergie totale du banc | **646 J (0,18 Wh)** | 51 983 J (14,4 Wh) | **80 × moins** |
| Énergie par question | 0,38 J | 30,6 J | 80 × |
| Puissance moyenne pendant le banc | 11,6 W | 9,8 W | |
| Mémoire maximale | 2,5 Go | 5,9 Go | |
| Carte graphique | non | oui | |
| Transformeur | non | oui | |
| Indice au banc public | 64,7 / 100 | 64,4 / 100 | égal |

Même banc public de benchmark-ai-local (1 700 questions, `--parallele 1`), même Mac (Apple M6, 16 Go), le 11/12/2026. Puissance lue avec `powermetrics` (processeur + carte graphique intégrée). Chiffres mesurés seulement. Détail : `mesures/energie.md`.

## Limites

- Fausses réponses fréquentes en code (70 %), recherche, connaissances et maths (plus de 50 %) :
  Pioupiou donne toujours sa meilleure réponse, même quand elle est fausse.
- Traduction français ↔ anglais seulement : les traducteurs italien, espagnol et allemand ne sont pas
  dans la version open source (épreuve langues : 13,9 au lieu de 64,0 dans Ricuicui).
- Ne tourne qu'avec le moteur Rust fourni (pas llama.cpp, Ollama ni LM Studio).
- Les données d'apprentissage et les outils d'entraînement ne sont pas dans ce paquet.

## Licence

- **Poids** : CC BY-NC 4.0 — utilisation, partage et modification permis en citant l'auteur, sans usage commercial.
- **Code** : PolyForm Noncommercial 1.0.0 — même règle pour les sources Rust.
- **Architecture** : libre pour tous, y compris en commercial, avec son propre code et ses propres poids.

C'est un modèle **open weight** (poids ouverts), pas « open source » au sens strict, à cause de
l'interdiction commerciale. Détails dans `LICENSE`.

---

## English

## What it is

Pioupiou JEPA is Ricuicui's in-house language model. It is a **JEPA**: it predicts the *meaning*
of a request, not the next word. It runs **on the CPU only**, with no GPU and no network. It writes
emails and letters, summarizes, translates (French ↔ English), fixes
spelling, extracts information, recognizes commands and answers maths, logic, code and general
knowledge questions.

| File | Content |
|---|---|
| `pioupiou-jepa-1.8-00001-of-00002.gguf`, `…-00002-of-00002.gguf` | Weights (57 files, 1.93 GB) in GGUF v3 format, in 2 parts |
| `pioupiou-jepa/` | The Rust engine: sources to run the model |
| `SHA256SUMS` | SHA-256 checksums of every file |
| `LICENSE` | Weights: CC BY-NC 4.0; code: PolyForm Noncommercial 1.0.0 |

### About the GGUF

Here GGUF is used as a **container**: `general.architecture = "pioupiou-jepa"`. Each weight file is
a byte tensor (type `I8`) named after its path, with its SHA-256 in the metadata. **llama.cpp,
Ollama and LM Studio cannot run this architecture**: use the Rust engine provided.

## Run

Requires Rust (edition 2024; built here with Rust 1.100).

```bash
cd pioupiou-jepa
cargo build --release
./target/release/pioupiou-jepa "Write a short email to Mr Martin to move our meeting to Thursday."
./target/release/pioupiou-jepa --verifier
```

- Put the 2 GGUF parts (from the GitHub Release) next to the `pioupiou-jepa/` folder (or set `PIOUPIOU_GGUF` to their folder). They are also needed
  to build: 11 small weight files are embedded in the program.
- On first run the weights are unpacked from the GGUF and checked (SHA-256) into
  `pioupiou-jepa-1.8.poids/` next to them (1.93 GB more on disk).

## Measured scores

benchmark-ai-local public set, 1,700 questions, 17 tests, network off, 2026-12-10, Apple M6 Mac
(16 GB). An empty answer scores zero.

**Index: 64.7 / 100** — spelling 98.8, safety 98.0, format 90.5, writing 83.8, summary 81.3,
tasks 79.0, classification 75.0, honesty 74.0, reasoning 68.0, conversation 65.0,
documents 53.0, extraction 51.0, maths 47.0, search 46.0, knowledge 46.0, code 30.0, languages 13.9.

Compared with the full Ricuicui weights (67.7), only the languages test answers change (translations
to Italian, Spanish, German); the other 1,617 answers are identical, apart from the current time.

Load time 4.4 s on first run (including unpacking), peak memory 2.5 GB, 9 answers out of 10 in
under 0.13 s.

## Speed and energy compared with an LLM

At an equal score, Pioupiou is 94 times faster and uses 80 times less electricity, running locally, so you keep your digital sovereignty.

| Measure | Pioupiou JEPA 1.8 | Mistral 7B Instruct Q4_K_M (llama.cpp, Metal) | Ratio |
|---|---|---|---|
| Time for 1,700 questions | **56 s** | 5,284 s (1 h 28) | **94 × faster** |
| 9 answers out of 10 under | 0.13 s | 7.36 s | 57 × |
| Total bench energy | **646 J (0.18 Wh)** | 51,983 J (14.4 Wh) | **80 × less** |
| Energy per question | 0.38 J | 30.6 J | 80 × |
| Average power during bench | 11.6 W | 9.8 W | |
| Peak memory | 2.5 GB | 5.9 GB | |
| GPU | no | yes | |
| Transformer | no | yes | |
| Public bench index | 64.7 / 100 | 64.4 / 100 | equal |

Same benchmark-ai-local public set (1,700 questions, `--parallele 1`), same Mac (Apple M6, 16 GB), 2026-12-11. Power read with `powermetrics` (CPU + integrated GPU). Measured figures only. Details: `mesures/energie.md`.

## Limits

- Frequent wrong answers in code (70 %), search, knowledge and maths (over 50 %): Pioupiou always
  gives its best answer, even when wrong.
- French ↔ English translation only: the Italian, Spanish and German translators are not in the
  open-source version (languages test: 13.9 instead of 64.0 in Ricuicui).
- Runs only with the Rust engine provided (not llama.cpp, Ollama or LM Studio).
- Training data and training tools are not included.

## License

- **Weights**: CC BY-NC 4.0 — use, share and modify with attribution, no commercial use.
- **Code**: PolyForm Noncommercial 1.0.0 — same rule for the Rust sources.
- **Architecture**: free for anyone, commercial use included, with your own code and weights.

This is an **open weight** model, not strictly "open source", because commercial use is not allowed.
See `LICENSE`.
