# Vitesse et consommation / Speed and energy

Même banc public de benchmark-ai-local (1 700 questions, `--parallele 1`), même Mac (Apple M6, 16 Go), le 11/12/2026. Puissance lue avec `powermetrics` (processeur + carte graphique intégrée). Chiffres mesurés seulement.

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

Same benchmark-ai-local public set (1,700 questions, `--parallele 1`), same Mac (Apple M6, 16 GB), 2026-12-11. Power read with `powermetrics` (CPU + integrated GPU). Measured figures only.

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
