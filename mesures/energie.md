# Vitesse et consommation / Speed and energy

Même banc public de benchmark-ai-local (1 700 questions, `--parallele 1`), même Mac (Apple M6), réseau coupé.
Puissance lue avec `powermetrics` (processeur + carte graphique intégrée, « Combined Power »).
Same public benchmark (1,700 questions, `--parallele 1`), same Mac (Apple M6), network off.
Power read with `powermetrics` (CPU + integrated GPU, "Combined Power").

| Mesure / Measure | Pioupiou JEPA 1.8 | Mistral 7B Instruct Q4_K_M (llama.cpp, Metal) | Écart / Ratio |
|---|---|---|---|
| Durée du banc / Bench time | 56 s | {LLM_DUREE} | {X_DUREE} |
| Questions par seconde / Questions per second | 30,4 | {LLM_QPS} | {X_QPS} |
| Puissance au repos / Idle power | 0,03 W | {LLM_REPOS} | |
| Puissance pendant le banc / Power during bench | 11,57 W | {LLM_W} | {X_W} |
| Énergie totale / Total energy | 646 J (0,18 Wh) | {LLM_J} | {X_J} |
| Énergie par question / Energy per question | 0,38 J | {LLM_JQ} | {X_JQ} |
| Mémoire / Memory | 2,5 Go | {LLM_MEM} | |
| Carte graphique / GPU | non / no | oui (Metal) / yes | |
| Indice au banc public / Public bench index | 64,7 / 100 | {LLM_INDICE} | |

Seuls les chiffres mesurés sont donnés. / Measured figures only.
