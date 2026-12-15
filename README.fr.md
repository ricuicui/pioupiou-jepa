# Pioupiou JEPA 1.8

**Un modèle de langage qui tourne sur le processeur seul, sans transformeur. Il prévoit des sens, pas des mots.**

[![Hugging Face](https://img.shields.io/badge/Hugging_Face-FFD21E?style=for-the-badge&logo=huggingface&logoColor=black)](https://huggingface.co/Ricuicui/pioupiou-jepa-1.8)
[![Site web](https://img.shields.io/badge/Site_web-2563EB?style=for-the-badge)](https://ricuicui.com/modeles/pioupiou-jepa)
[![Architecture](https://img.shields.io/badge/Architecture-7C3AED?style=for-the-badge)](https://ricuicui.com/architecture)
[![Télécharger](https://img.shields.io/badge/T%C3%A9l%C3%A9charger-16A34A?style=for-the-badge)](https://github.com/ricuicui/pioupiou-jepa/releases/tag/v1.8.0)

[Read in English](README.md)

Pioupiou JEPA est le modèle maison de [Ricuicui](https://ricuicui.com/), une plateforme d'IA locale. Il écrit des courriels et des lettres, résume, traduit entre le français et l'anglais, corrige l'orthographe, extrait des informations et répond à des questions de maths, de logique, de code et de culture générale.

| | Pioupiou JEPA 1.8 | llm 7B Instruct Q4_K_M |
|---|---|---|
| Temps pour 1 700 questions | **56 s** | 5 284 s |
| Énergie pour tout le test | **0,18 Wh** | 14,4 Wh |
| Mémoire maximale | **2,5 Go** | 5,9 Go |
| Carte graphique | **non** | oui (Metal) |
| Score à notre banc public | 64,7 / 100 | 64,4 / 100 |

Même Mac (Apple M6, 16 Go), mêmes questions, réseau coupé. [Comment c'est mesuré](mesures/energie.md).

> [!IMPORTANT]
> Pioupiou a besoin de son propre moteur, fourni ici en Rust. Il ne tourne **pas** avec llama.cpp, Ollama, LM Studio, vLLM ni transformers : les fichiers `.gguf` servent seulement de conteneur pour les poids.
> Le moteur MIT [pioupiou-moteur-jepa](https://github.com/ricuicui/pioupiou-moteur-jepa) sert aux encodeurs JEPA seuls : il ne fait pas tourner ce modèle complet.

## Démarrer

Il faut [Rust](https://rustup.rs) (édition 2024 ; compilé ici avec la 1.100) et environ 6 Go libres sur le disque.

**1. Récupérer le code et les poids (1,93 Go)**

```bash
git clone https://github.com/ricuicui/pioupiou-jepa
cd pioupiou-jepa
curl -LO https://github.com/ricuicui/pioupiou-jepa/releases/download/v1.8.0/pioupiou-jepa-1.8-00001-of-00002.gguf
curl -LO https://github.com/ricuicui/pioupiou-jepa/releases/download/v1.8.0/pioupiou-jepa-1.8-00002-of-00002.gguf
```

**2. Vérifier les fichiers**

```bash
grep gguf$ SHA256SUMS | shasum -a 256 -c
```

**3. Compiler et lancer**

```bash
cd pioupiou-jepa
cargo build --release
./target/release/pioupiou-jepa "Écris un court courriel à M. Martin pour décaler notre rendez-vous à jeudi."
```

Les poids doivent être en place *avant* la compilation : 11 petits fichiers sont intégrés au programme. Le premier lancement les déballe à côté des fichiers GGUF, ce qui prend encore 1,93 Go.

## Exemples

Vraies réponses de ce paquet, sans retouche :

```text
> Écris un court courriel à M. Martin pour décaler notre rendez-vous à jeudi.
Bonjour Monsieur Martin,

Je vous écris pour décaler notre rendez-vous à jeudi. Merci d'avance pour votre retour. Je reste à votre disposition si besoin.

Cordialement,

> Combien font 15 % de 240 ?
15 % de 240 = 36

> Traduis en anglais : La facture est à payer avant vendredi.
The bill is to be paid before Friday.

> Ce mail est-il une arnaque : « Votre colis est bloqué, payez 1,99 € ici : bit.ly/colis » ?
Douteux : « bit.ly » n'est le domaine officiel d'aucune marque ni d'aucun service que je connais ; tant que vous ne l'avez pas vérifié, traitez le message comme une arnaque possible.
[...]
```

Il en rate aussi. Pour « Corrige : je vous envoi les document demain », il corrige le verbe mais laisse « les document » sans son pluriel.

## Comment ça marche

![Schéma de l'architecture de Pioupiou JEPA 1.8](images/architecture-pioupiou-1.8.png)

**Diagram in English**

![Pioupiou JEPA 1.8 architecture diagram](images/pioupiou-architecture-1.8-en.png)

1. **L'encodeur** change une phrase en 384 nombres : son sens. Il n'a pas de vocabulaire, donc une faute de frappe ou un nom inconnu a quand même un vecteur.
2. **L'aiguilleur** décide qui répond. Plusieurs réseaux votent, et la confiance doit dépasser un seuil.
3. **Les spécialistes** font le travail : lettres, maths, code, logique, documents, sécurité… Un prédicteur prévoit le sens suivant, puis la phrase connue la plus proche est choisie.
4. **Le contrôle** relit la réponse avant de l'afficher. Ce sont des règles, pas un réseau.

Les noms, les montants et les dates sont recopiés de votre demande, pas générés. [Le détail, page par page](https://ricuicui.com/architecture).

## Scores

Banc public de benchmark-ai-local : 1 700 questions, 17 épreuves, réseau coupé, le 10 décembre 2026. Une réponse vide compte zéro.

| Fort | Score | Moyen | Score | Faible | Score |
|---|---|---|---|---|---|
| Orthographe | 98,8 | Tâches | 79,0 | Documents | 53,0 |
| Sécurité | 98,0 | Classement | 75,0 | Extraction | 51,0 |
| Format | 90,5 | Honnêteté | 74,0 | Maths | 47,0 |
| Écrire | 83,8 | Raisonnement | 68,0 | Recherche | 46,0 |
| Résumé | 81,3 | Conversation | 65,0 | Connaissances | 46,0 |
| | | | | Code | 30,0 |
| | | | | Langues | 13,9 |

C'est notre propre banc : il sert à comparer deux systèmes sur le même test, pas à faire un classement général. Sur des questions mises de côté, que nous gardons secrètes, Pioupiou 1.8 obtient 52,9 / 100.

## Limites

- **Il se trompe souvent** en code, en recherche, en connaissances et en maths. Il donne sa meilleure réponse même quand elle est fausse : vérifiez ce qui compte.
- **Français et anglais seulement** pour la traduction. Les traducteurs italien, espagnol et allemand sont dans Ricuicui, pas dans ce paquet.
- **Moins libre qu'un LLM** pour un texte original : il choisit parmi ce qu'il connaît.
- **Ni données ni outils d'apprentissage** dans ce dépôt.

## Ce que contient ce dépôt

| Chemin | Contenu |
|---|---|
| [`pioupiou-jepa/`](pioupiou-jepa) | Le moteur en Rust |
| [`mesures/`](mesures) | Les mesures du banc et de l'énergie |
| `SHA256SUMS` | Les empreintes |
| [Release v1.8.0](https://github.com/ricuicui/pioupiou-jepa/releases/tag/v1.8.0) | Les poids : 57 fichiers en GGUF v3, en 2 morceaux |

<details>
<summary>Autres commandes et détails du GGUF</summary>

- `./target/release/pioupiou-jepa --verifier` vérifie chaque fichier de poids.
- `PIOUPIOU_GGUF` indique le dossier des fichiers GGUF, s'ils ne sont pas à côté de `pioupiou-jepa/`.
- `banc_jsonl` répond aux questions de benchmark-ai-local, une question JSON par ligne.
- `ecrire_gguf --depuis <ancien.gguf> --sortie <nouveau.gguf> --licence <nom> [--morceaux N]` réécrit le GGUF avec un autre nom de licence, en un ou plusieurs morceaux.
- Dans le GGUF, `general.architecture` vaut `pioupiou-jepa`. Chaque fichier de poids est un tenseur d'octets (`I8`) nommé par son chemin, avec son empreinte SHA-256 dans les métadonnées.

</details>

## Licence

Poids ouverts, **usage non commercial**. Ce n'est pas de l'« open source » au sens strict.

- **Poids :** [CC BY-NC 4.0](LICENSE-POIDS). Utiliser, partager et modifier en citant l'auteur.
- **Code :** [PolyForm Noncommercial 1.0.0](LICENSE-CODE).
- **Architecture :** libre pour tous, y compris en commercial, avec son propre code et ses propres poids.

© 2026 Tony dev web
