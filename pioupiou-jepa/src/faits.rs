// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Les faits que Pioupiou connaît sans outil ni internet : capitales des pays, éléments chimiques,
//! auteurs d'œuvres célèbres, faits de culture et de science courants (`modeles/faits-*.tsv`,
//! écrits à la main, faits établis seulement ; jamais tirés des questions d'un banc).
//! Il répond seulement quand un seul fait correspond à la question ; sinon il s'abstient.
//! Il lit aussi les invites longues (consigne puis question), les QCM (A, B, C…) et respecte le
//! format demandé (« JUST the answer », « Answer: B », « Exact Answer: … »).

use std::sync::OnceLock;

/// Le livre de culture : la meilleure hypothèse quand aucun fait connu ne répond (03/12).
pub mod culture;

static CAPITALES: crate::coffre::Texte = crate::chiffre_texte!("modeles/faits-capitales.tsv");
static ELEMENTS: crate::coffre::Texte = crate::chiffre_texte!("modeles/faits-elements.tsv");
static AUTEURS: crate::coffre::Texte = crate::chiffre_texte!("modeles/faits-auteurs.tsv");
static DIVERS: crate::coffre::Texte = crate::chiffre_texte!("modeles/faits-divers.tsv");
static DIVERS_QUESTIONS: crate::coffre::Texte = crate::chiffre_texte!("modeles/faits-divers-questions.tsv");

/// Minuscules, sans accents, signes remplacés par des espaces, espaces réduits.
pub fn normaliser(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'à' | 'â' | 'ä' | 'á' | 'ã' | 'å' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' | 'ì' => 'i',
            'ô' | 'ö' | 'ó' | 'ò' | 'õ' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            'ș' | 'ş' => 's',
            'ț' => 't',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        };
        o.push(c);
    }
    format!(" {} ", o.split_whitespace().collect::<Vec<_>>().join(" "))
}

fn variantes(s: &str) -> Vec<String> {
    s.split('/').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
}

struct Capitale {
    pays_fr: Vec<String>,
    pays_en: Vec<String>,
    cap_fr: Vec<String>,
    cap_en: Vec<String>,
}

struct Element {
    numero: u32,
    symbole: String,
    fr: Vec<String>,
    en: Vec<String>,
}

struct Base {
    capitales: Vec<Capitale>,
    elements: Vec<Element>,
    auteurs: Vec<(Vec<String>, Vec<String>)>,
    divers: Vec<(Vec<String>, String, String)>,
}

fn lignes(t: &str) -> impl Iterator<Item = Vec<&str>> {
    t.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()).map(|l| l.split('\t').collect())
}

fn base() -> &'static Base {
    static B: OnceLock<Base> = OnceLock::new();
    B.get_or_init(|| Base {
        capitales: lignes(&*CAPITALES).filter(|c| c.len() == 4).map(|c| Capitale { pays_fr: variantes(c[0]), pays_en: variantes(c[1]), cap_fr: variantes(c[2]), cap_en: variantes(c[3]) }).collect(),
        elements: lignes(&*ELEMENTS).filter(|c| c.len() == 4).filter_map(|c| Some(Element { numero: c[0].parse().ok()?, symbole: c[1].to_string(), fr: variantes(c[2]), en: variantes(c[3]) })).collect(),
        auteurs: lignes(&*AUTEURS).filter(|c| c.len() == 2).map(|c| (variantes(c[0]), variantes(c[1]))).collect(),
        divers: lignes(&*DIVERS).filter(|c| c.len() == 3).map(|c| (c[0].split('+').map(|m| m.trim().to_string()).collect(), c[1].to_string(), c[2].to_string())).collect(),
    })
}

/// Le texte normalisé contient-il ce nom, en mots entiers ?
fn contient(q: &str, nom: &str) -> bool {
    let n = normaliser(nom);
    n.trim().len() >= 2 && q.contains(&n)
}

/// Une réponse : le texte, les formes acceptables (pour retrouver le bon choix d'un QCM) et
/// une explication courte.
pub struct Fait {
    pub reponse: String,
    pub formes: Vec<String>,
    pub explication: String,
}

fn anglais(question: &str) -> bool {
    let q = normaliser(question);
    [" what ", " who ", " which ", " how ", " the ", " is ", " of ", " capital "].iter().filter(|m| q.contains(*m)).count() >= 2
}

/// Le fait qui répond à cette question (sans consigne autour), s'il y en a exactement un.
/// Le nom (parmi `noms`) qui vient juste après l'un des `debuts` dans la question normalisée
/// (articles « the / la / le / l / les / du » tolérés) : le plus long s'il y en a plusieurs.
fn sujet_apres<'a>(q: &str, debuts: &[&str], noms: impl Iterator<Item = (&'a str, usize)>) -> Vec<usize> {
    let noms: Vec<(String, usize)> = noms.map(|(n, i)| (normaliser(n), i)).filter(|(n, _)| n.trim().len() >= 2).collect();
    let mut trouves: Vec<(usize, usize)> = Vec::new();
    for d in debuts {
        let d = normaliser(d);
        let mut depart = 0;
        while let Some(k) = q[depart..].find(&d) {
            let reste = &q[depart + k + d.len() - 1..]; // garde l'espace devant le mot suivant
            for article in ["", " the", " la", " le", " l", " les", " du", " des"] {
                let r = format!(" {}", reste.trim_start().strip_prefix(article.trim()).filter(|_| !article.is_empty()).map(str::trim_start).unwrap_or(if article.is_empty() { reste.trim_start() } else { "\u{0}" }));
                for (n, i) in &noms {
                    if r.starts_with(n.as_str()) {
                        trouves.push((n.len(), *i));
                    }
                }
            }
            depart += k + 1;
        }
    }
    let max = trouves.iter().map(|x| x.0).max().unwrap_or(0);
    let mut v: Vec<usize> = trouves.into_iter().filter(|x| x.0 == max).map(|x| x.1).collect();
    v.sort();
    v.dedup();
    v
}

/// Une question type, son sens (encodeur JEPA) et le fait qui y répond.
struct QuestionType {
    sens: Vec<f32>,
    sujet: String,
    /// Fiche de faits divers : ses mots-clés doivent tous être dans la question (sinon vide).
    cles: Vec<String>,
    /// Le sujet est un symbole ou un nombre : il doit être un mot exact de la question (l'encodeur
    /// ramène les chiffres à 0 et ne distingue pas « Fe » de « Fr »).
    jeton: bool,
    fait: (String, String, Vec<String>, String),
}

use crate::assistant::classement::cosinus as cos;

/// Les questions types de toutes les fiches (capitales, éléments, auteurs), avec leur sens.
fn questions_types(e: &crate::preentrainement::EncodeurSens) -> &'static Vec<QuestionType> {
    static Q: OnceLock<Vec<QuestionType>> = OnceLock::new();
    Q.get_or_init(|| {
        let b = base();
        let mut v = Vec::new();
        let mut ajouter = |q: String, sujet: &str, fr: &str, en: &str, formes: Vec<String>, expl: String| {
            v.push(QuestionType { sens: e.encoder(&q), sujet: sujet.to_string(), cles: Vec::new(), jeton: false, fait: (fr.to_string(), en.to_string(), formes, expl) });
        };
        for c in &b.capitales {
            let formes: Vec<String> = c.cap_en.iter().chain(&c.cap_fr).cloned().collect();
            let expl = format!("capitale de {} : {}", c.pays_fr[0], c.cap_fr[0]);
            for p in &c.pays_fr { ajouter(format!("Quelle est la capitale de {p} ?"), p, &c.cap_fr[0], &c.cap_en[0], formes.clone(), expl.clone()); }
            for p in &c.pays_en { ajouter(format!("What is the capital of {p}?"), p, &c.cap_fr[0], &c.cap_en[0], formes.clone(), expl.clone()); }
            let pays: Vec<String> = c.pays_en.iter().chain(&c.pays_fr).cloned().collect();
            let expl2 = format!("{} : capitale de {}", c.cap_fr[0], c.pays_fr[0]);
            ajouter(format!("{} est la capitale de quel pays ?", c.cap_fr[0]), &c.cap_fr[0], &c.pays_fr[0], &c.pays_en[0], pays.clone(), expl2.clone());
            ajouter(format!("{} is the capital of which country?", c.cap_en[0]), &c.cap_en[0], &c.pays_fr[0], &c.pays_en[0], pays, expl2);
        }
        for el in &b.elements {
            let s = format!("symbole de {} : {}", el.fr[0], el.symbole);
            let n = format!("numéro atomique de {} : {}", el.fr[0], el.numero);
            for f in &el.fr {
                ajouter(format!("Quel est le symbole chimique du {f} ?"), f, &el.symbole, &el.symbole, vec![el.symbole.clone()], s.clone());
                ajouter(format!("Quel est le numéro atomique du {f} ?"), f, &el.numero.to_string(), &el.numero.to_string(), vec![el.numero.to_string()], n.clone());
            }
            for f in &el.en {
                ajouter(format!("What is the chemical symbol for {f}?"), f, &el.symbole, &el.symbole, vec![el.symbole.clone()], s.clone());
                ajouter(format!("What is the atomic number of {f}?"), f, &el.numero.to_string(), &el.numero.to_string(), vec![el.numero.to_string()], n.clone());
            }
        }
        for (titres, auteurs) in &b.auteurs {
            let expl = format!("auteur : {}", auteurs[0]);
            for t in titres {
                ajouter(format!("Qui a écrit {t} ?"), t, &auteurs[0], auteurs.last().unwrap(), auteurs.clone(), expl.clone());
                ajouter(format!("Who wrote {t}?"), t, &auteurs[0], auteurs.last().unwrap(), auteurs.clone(), expl.clone());
            }
        }
        // L'inverse : l'élément d'un symbole ou d'un numéro atomique.
        for el in &b.elements {
            let ex = format!("{} ({}, n° {})", el.fr[0], el.symbole, el.numero);
            let formes: Vec<String> = el.en.iter().chain(&el.fr).cloned().collect();
            let n = el.numero.to_string();
            for (q, sujet) in [
                (format!("Quel élément a pour symbole {} ?", el.symbole), el.symbole.clone()),
                (format!("Which element has the symbol {}?", el.symbole), el.symbole.clone()),
                (format!("Quel élément chimique a le numéro atomique {n} ?"), n.clone()),
                (format!("Which element has atomic number {n}?"), n.clone()),
            ] {
                v.push(QuestionType { sens: e.encoder(&q), sujet, cles: Vec::new(), jeton: true, fait: (el.fr[0].clone(), el.en[0].clone(), formes.clone(), ex.clone()) });
            }
        }
        let questions: Vec<(String, String)> = lignes(&*DIVERS_QUESTIONS).filter(|c| c.len() == 2).map(|c| (c[0].to_string(), c[1].to_string())).collect();
        for ((cles, fr, en), (k, q)) in b.divers.iter().zip(&questions) {
            debug_assert_eq!(cles.join("+"), *k);
            v.push(QuestionType { sens: e.encoder(q), sujet: String::new(), cles: cles.clone(), jeton: false, fait: (fr.clone(), en.clone(), vec![fr.clone(), en.clone()], en.clone()) });
        }
        v
    })
}

/// La fiche de faits divers convient : question courte, tous ses mots-clés présents, sans
/// quantité ni compte qu'elle ne prévoit pas (mêmes gardes que les règles).
fn divers_ok(q: &str, cles: &[String]) -> bool {
    let mots: Vec<&str> = q.split_whitespace().collect();
    if mots.len() > 15 { return false; }
    let cle_ok = |k: &str| {
        let k = normaliser(k);
        let k = k.trim();
        if k.contains(' ') { q.contains(&format!(" {k} ")) } else if k.len() >= 5 { mots.iter().any(|m| m.starts_with(k)) } else { mots.contains(&k) }
    };
    cles.iter().all(|k| cle_ok(k)) && tout_compris(&mots, cles) && !change_le_sens(&mots, cles) && !quantite_hors_fiche(&mots, cles) && compte_ok(&mots, cles)
}

/// Le fait trouvé par le sens : la question type la plus proche de la question (encodeur JEPA),
/// seulement si elle l'est nettement plus que toute question type d'une autre réponse, et que son
/// sujet (le pays, l'élément, l'œuvre) est bien écrit dans la question.
pub fn fait_par_le_sens(question: &str) -> Option<Fait> {
    let e = crate::modele::sens_installe()?;
    let qs = questions_types(&e);
    let s = e.encoder(question);
    let q = normaliser(question);
    let en = anglais(question);
    let mots: Vec<&str> = question.split(|c: char| !c.is_alphanumeric()).collect();
    // Un symbole ou un numéro absent de la question ne concourt pas : l'encodeur ne les distingue pas.
    let mut v: Vec<(f32, &QuestionType)> = qs.iter().filter(|t| !t.jeton || mots.contains(&t.sujet.as_str())).map(|t| (cos(&s, &t.sens), t)).collect();
    // Seules concourent les questions types dont le sujet (ou les mots-clés) est dans la question ;
    // parmi elles, le JEPA choisit par le sens.
    let garde = |t: &QuestionType| if t.jeton {
        mots.contains(&t.sujet.as_str())
    } else if t.cles.is_empty() {
        // « Georgia » peut être l'État américain : seulement si la question dit « country » (comme les règles).
        contient(&q, &t.sujet) && !(t.sujet == "Georgia" && !q.contains(" country "))
    } else {
        divers_ok(&q, &t.cles)
    };
    v.retain(|(_, t)| garde(t));
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    let &(c0, t0) = v.first()?;
    let autre = v.iter().find(|(_, t)| t.fait.0 != t0.fait.0).map(|x| x.0).unwrap_or(0.0);
    let (seuil, marge) = seuils_sens();
    if std::env::var_os("FAITS_DEBUG").is_some() { eprintln!("  [sens] {question} → {} ({c0:.2}, autre {autre:.2}, {} candidates)", t0.fait.0, v.len()); }
    if c0 < seuil || c0 - autre < marge {
        return None;
    }
    let (fr, en_r, formes, expl) = &t0.fait;
    Some(Fait { reponse: if en { en_r.clone() } else { fr.clone() }, formes: formes.clone(), explication: expl.clone() })
}

fn seuils_sens() -> (f32, f32) {
    let l = |n: &str, d: f32| std::env::var(n).ok().and_then(|x| x.parse().ok()).unwrap_or(d);
    (l("FAITS_SEUIL", 0.80), l("FAITS_MARGE", 0.02))
}

/// Le fait qui répond à cette question (sans consigne autour), s'il y en a exactement un. Le sujet
/// doit suivre directement la propriété demandée (« capital of France », « symbol for gold »,
/// « who wrote Hamlet ») ; une question longue (plus de 25 mots) n'est pas une question de fait.
pub fn fait(question: &str) -> Option<Fait> {
    let q = normaliser(question);
    let mots: Vec<&str> = q.split_whitespace().collect();
    let f = fait_lu(question)?;
    // « L'ancienne capitale du Japon » : un mot change la question ; seule une fiche qui le prévoit répond.
    if change_le_sens(&mots, &[]) && !base().divers.iter().any(|(cles, fr, en)| (f.reponse == *fr || f.reponse == *en) && divers_ok(&q, cles)) {
        return None;
    }
    Some(f)
}

fn fait_lu(question: &str) -> Option<Fait> {
    if question.split_whitespace().count() > 25 {
        return None;
    }
    // Le JEPA choisit le fait par le sens ; les règles, derrière, ne font que contredire (deux
    // avis différents : rien). Sans encodeur installé (essais), les règles seules.
    if crate::modele::sens_installe().is_none() {
        return fait_par_les_regles(question);
    }
    if let Some(f) = fait_exact(question) {
        return Some(f);
    }
    let s = fait_par_le_sens(question)?;
    match fait_par_les_regles(question) {
        Some(r) if r.reponse != s.reponse => None,
        None if s.explication.starts_with("auteur : ") => None,
        _ => Some(s),
    }
}

/// Les mots qui ne disent rien de plus que la question.
const NEUTRES: &[&str] = &[
    "quel", "quelle", "quels", "quelles", "qui", "que", "qu", "quoi", "est", "ce", "c", "cela", "sont", "etait", "a", "t", "il", "elle", "on", "y", "en", "de", "d", "du", "des", "la", "le", "l", "les", "un", "une", "au", "aux", "dans", "sur",
    "et", "dis", "donne", "moi", "me", "tu", "sais", "connais", "peux", "dire", "donner", "savoir", "rappelle", "stp", "svp", "s", "te", "plait", "vous", "nom", "quand", "annee", "date", "combien", "ou", "lieu", "eu", "fut", "ete", "monde", "terre", "systeme", "solaire",
    "what", "which", "who", "when", "where", "how", "many", "is", "are", "was", "were", "the", "of", "for", "an", "in", "on", "does", "do", "did", "have", "has", "there", "tell", "give", "please", "can", "you", "name", "year", "world", "solar", "system", "whose", "s", "from", "air", "be", "by", "adulte", "adult", "compte", "compter", "possede", "contient", "exactement", "exactly", "c", "ca", "deja", "approximately", "se", "elles", "ils", "actuellement", "they", "it", "that", "to", "at", "first", "called", "appelle", "connu", "connue", "known", "existe", "eux",
];
const PROPRIETES: &[&str] = &["capitale", "capital", "city", "pays", "country", "symbole", "symbol", "chimique", "chemical", "numero", "number", "atomique", "atomic", "element", "ecrit", "wrote", "written", "auteur", "author", "livre", "roman", "piece", "book", "novel"];

/// Un mot qui change ce qui est demandé (« le deuxième plus grand océan », « le téléphone portable »).
fn change_le_sens(mots: &[&str], cles: &[String]) -> bool {
    const CHANGENT: &[&str] = &[
        "deuxieme", "second", "seconde", "troisieme", "third", "dernier", "derniere", "last", "avant", "apres", "before", "after", "portable", "mobile", "smartphone", "ancien", "ancienne", "former", "old", "moins", "least", "hors", "outside", "sauf", "except", "pas", "not",
        "jamais", "never", "non", "fictif", "futur", "future", "economique", "economic", "presque", "environ", "pourquoi", "why", "comment", "autre", "other", "another", "vrai", "faux",
    ];
    // Une question oui / non (« … est-elle Milan ? », « Is Milan… ») : le fait seul n'y répond pas.
    let mot_de_question = ["quel", "quelle", "quels", "quelles", "qui", "quand", "ou", "combien", "que", "quoi", "what", "which", "who", "when", "where", "how"];
    let oui_non = mots.windows(2).any(|w| w[0] == "est" && matches!(w[1], "il" | "elle")) || mots.first().is_some_and(|m| matches!(*m, "is" | "are" | "was" | "does" | "did"));
    if oui_non && !mots.iter().any(|m| mot_de_question.contains(m)) {
        return true;
    }
    mots.iter().any(|m| CHANGENT.contains(m) && !cles.iter().any(|k| normaliser(k).split_whitespace().any(|c| c == *m)))
}

/// La question type de chaque fiche de faits divers, normalisée, dans l'ordre des fiches.
fn types_divers() -> &'static Vec<String> {
    static T: OnceLock<Vec<String>> = OnceLock::new();
    T.get_or_init(|| lignes(&*DIVERS_QUESTIONS).filter(|c| c.len() == 2).map(|c| normaliser(c[1])).collect())
}

/// Chaque mot de la question est neutre, dans les mots-clés de la fiche ou dans sa question type : un mot de plus
/// (« les os d'un bébé », « la plus grande planète rouge ») demande autre chose.
fn tout_compris(mots: &[&str], cles: &[String]) -> bool {
    static T: OnceLock<std::collections::HashMap<String, Vec<String>>> = OnceLock::new();
    let types = T.get_or_init(|| {
        let mut m: std::collections::HashMap<String, Vec<String>> = std::collections::HashMap::new();
        for ((c, _, _), t) in base().divers.iter().zip(types_divers()) {
            m.entry(c.join("+")).or_default().extend(t.split_whitespace().map(String::from));
        }
        m
    });
    let t = types.get(&cles.join("+"));
    mots.iter().all(|m| NEUTRES.contains(m) || t.is_some_and(|t| t.iter().any(|x| x == m)) || cles.iter().any(|k| normaliser(k).split_whitespace().any(|c| c == *m || (c.len() >= 5 && m.starts_with(c)) || (m.len() >= 4 && c.starts_with(*m)))))
}

/// Le fait, seulement si chaque mot de la question est compris : la propriété, le sujet d'une fiche, et rien
/// d'autre. Une question de cette forme n'a pas besoin de ressembler à une question type.
pub fn fait_exact(question: &str) -> Option<Fait> {
    let q = normaliser(question);
    let mots: Vec<&str> = q.split_whitespace().collect();
    if mots.len() < 3 || mots.len() > 15 || change_le_sens(&mots, &[]) && !mots.contains(&"seconde") && !mots.contains(&"second") {
        return None;
    }
    let f = fait_par_les_regles(question)?;
    let b = base();
    // Capitales, éléments, auteurs : ce qui reste est exactement le nom d'un sujet.
    let nu = |t: &str| normaliser(t).split_whitespace().filter(|m| !NEUTRES.contains(m)).collect::<Vec<_>>().join(" ");
    let reste = mots.iter().filter(|m| !NEUTRES.contains(m) && !PROPRIETES.contains(m)).copied().collect::<Vec<_>>().join(" ");
    let mut noms = b.capitales.iter().flat_map(|c| c.pays_fr.iter().chain(&c.pays_en).chain(&c.cap_fr).chain(&c.cap_en)).chain(b.elements.iter().flat_map(|e| e.fr.iter().chain(&e.en))).chain(b.auteurs.iter().flat_map(|(t, _)| t));
    if mots.iter().any(|m| PROPRIETES.contains(m)) && !reste.is_empty() && noms.any(|n| nu(n) == reste) {
        return Some(f);
    }
    // Faits divers : chaque mot est dans les mots-clés ou dans la question type de la fiche.
    let couverte = b.divers.iter().any(|(cles, fr, en)| (f.reponse == *fr || f.reponse == *en) && divers_ok(&q, cles));
    couverte.then_some(f)
}

/// Une question seule, entièrement comprise, et sa réponse en une phrase : elle ne dépend pas de l'aiguilleur.
pub fn repondre_exact(demande: &str) -> Option<String> {
    let d = demande.trim();
    if d.contains('\n') || d.split_whitespace().count() > 15 || d.trim_end_matches(['?', '.', '!', ' ']).contains(['?', ':', ';']) {
        return None;
    }
    fait_exact(d).map(|f| formater("", &f.reponse, "", false))
}

/// Le fait trouvé par les règles (mots de la question), l'ancien chemin, gardé comme second avis.
pub fn fait_par_les_regles(question: &str) -> Option<Fait> {
    if question.split_whitespace().count() > 25 {
        return None;
    }
    let q = normaliser(question);
    let en = anglais(question);
    let b = base();
    let mut trouves: Vec<Fait> = Vec::new();
    // Capitales : « capital of X », « capitale de X », et l'inverse « X est la capitale de quel pays ».
    let pays_noms = b.capitales.iter().enumerate().flat_map(|(i, c)| c.pays_fr.iter().chain(&c.pays_en).map(move |p| (p.as_str(), i)));
    let pays = sujet_apres(&q, &[" capital of ", " capital city of ", " capitale de ", " capitale du ", " capitale des "], pays_noms);
    let inverse = q.contains(" quel pays ") || q.contains(" which country ") || q.contains(" what country ");
    if inverse && q.split_whitespace().count() <= 12 && (q.contains(" capital ") || q.contains(" capitale ")) {
        let villes: Vec<usize> = b.capitales.iter().enumerate().filter(|(_, c)| c.cap_fr.iter().chain(&c.cap_en).any(|v| contient(&q, v))).map(|(i, _)| i).collect();
        if let [i] = villes.as_slice() {
            let c = &b.capitales[*i];
            let r = if en { &c.pays_en[0] } else { &c.pays_fr[0] };
            trouves.push(Fait { reponse: r.clone(), formes: c.pays_en.iter().chain(&c.pays_fr).cloned().collect(), explication: format!("{} : capitale de {}", c.cap_fr[0], c.pays_fr[0]) });
        }
    } else if let [i] = pays.as_slice() {
        let c = &b.capitales[*i];
        // « Georgia » en anglais peut être l'État américain : seulement si la question dit « country ».
        if !(en && c.pays_en.iter().any(|p| p == "Georgia") && !q.contains(" country ")) {
            let r = if en { &c.cap_en[0] } else { &c.cap_fr[0] };
            trouves.push(Fait { reponse: r.clone(), formes: c.cap_en.iter().chain(&c.cap_fr).cloned().collect(), explication: format!("capitale de {} : {}", c.pays_fr[0], c.cap_fr[0]) });
        }
    }
    // Éléments chimiques : noms dans la langue de la question seulement (« or » est un mot anglais).
    let noms_elements = || b.elements.iter().enumerate().flat_map(|(i, e)| (if en { &e.en } else { &e.fr }).iter().map(move |n| (n.as_str(), i)));
    let par_symbole = sujet_apres(&q, &[" symbol for ", " symbol of ", " chemical symbol for ", " chemical symbol of ", " symbole de ", " symbole du ", " symbole chimique de ", " symbole chimique du "], noms_elements());
    let par_numero = sujet_apres(&q, &[" atomic number of ", " atomic number for ", " numero atomique de ", " numero atomique du "], noms_elements());
    if let [i] = par_symbole.as_slice() {
        let e = &b.elements[*i];
        trouves.push(Fait { formes: vec![e.symbole.clone()], reponse: e.symbole.clone(), explication: format!("symbole de {} : {}", e.fr[0], e.symbole) });
    }
    if let [i] = par_numero.as_slice() {
        let e = &b.elements[*i];
        trouves.push(Fait { formes: vec![e.numero.to_string()], reponse: e.numero.to_string(), explication: format!("numéro atomique de {} : {}", e.fr[0], e.numero) });
    }
    // L'inverse : « which element has the symbol Fe », « quel élément a pour numéro atomique 26 ».
    let quel = q.contains(" quel element ") || q.contains(" which element ") || q.contains(" what element ") || q.contains(" quel est l element ");
    if quel && q.split_whitespace().count() <= 12 {
        let mots: Vec<&str> = question.split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).collect();
        let mut cands: Vec<usize> = Vec::new();
        for w in mots.windows(2) {
            if w[0].eq_ignore_ascii_case("symbol") || w[0].eq_ignore_ascii_case("symbole") {
                cands.extend(b.elements.iter().enumerate().filter(|(_, e)| e.symbole == w[1]).map(|(i, _)| i));
            }
            if w[0].eq_ignore_ascii_case("number") || w[0].eq_ignore_ascii_case("atomique") {
                cands.extend(b.elements.iter().enumerate().filter(|(_, e)| e.numero.to_string() == w[1]).map(|(i, _)| i));
            }
        }
        cands.sort();
        cands.dedup();
        if let [i] = cands.as_slice() {
            let e = &b.elements[*i];
            let r = if en { &e.en[0] } else { &e.fr[0] };
            trouves.push(Fait { reponse: r.clone(), formes: e.en.iter().chain(&e.fr).cloned().collect(), explication: format!("{} ({}, n° {})", e.fr[0], e.symbole, e.numero) });
        }
    }
    // Auteurs : le titre juste après « who wrote », « qui a écrit », « author of », « auteur de ».
    let titres = b.auteurs.iter().enumerate().flat_map(|(i, (t, _))| t.iter().map(move |x| (x.as_str(), i)));
    let oeuvres = sujet_apres(&q, &[" who wrote ", " qui a ecrit ", " author of ", " auteur de ", " auteur du ", " auteur des ", " who is the author of ", " qui est l auteur de "], titres);
    // Rien d'autre que le titre (« L'Étranger mystérieux » est un autre livre).
    let titre_seul = |i: usize| {
        let nu = |t: &str| normaliser(t).split_whitespace().filter(|m| !NEUTRES.contains(m) && !PROPRIETES.contains(m)).collect::<Vec<_>>().join(" ");
        let reste = nu(&q);
        b.auteurs[i].0.iter().any(|t| nu(t) == reste) || q.split_whitespace().count() > 15
    };
    if let [i] = oeuvres.as_slice()
        && titre_seul(*i)
    {
        let auteurs = &b.auteurs[*i].1;
        let r = if en { auteurs.last().unwrap() } else { &auteurs[0] };
        trouves.push(Fait { reponse: r.clone(), formes: auteurs.clone(), explication: format!("auteur : {}", auteurs[0]) });
    }
    // Faits divers : seulement une question courte (15 mots au plus), tous les mots-clés présents.
    let mots: Vec<&str> = q.split_whitespace().collect();
    if mots.len() <= 15 {
        for (cles, fr, en_r) in &b.divers {
            let cle_ok = |k: &str| {
                let k = normaliser(k);
                let k = k.trim();
                if k.contains(' ') { q.contains(&format!(" {k} ")) } else if k.len() >= 5 { mots.iter().any(|m| m.starts_with(k)) } else { mots.contains(&k) }
            };
            let ok = cles.iter().all(|k| cle_ok(k))
                // « minutes dans trois heures », « secondes dans 24 heures » : une quantité que
                // la fiche ne prévoit pas change la réponse.
                && !quantite_hors_fiche(&mots, cles)
                && !change_le_sens(&mots, cles)
                && tout_compris(&mots, cles)
                // « combien de diagonales a un octogone » : la fiche compte des côtés.
                && compte_ok(&mots, cles);
            if ok {
                let r = if en { en_r } else { fr };
                trouves.push(Fait { reponse: r.clone(), formes: vec![fr.clone(), en_r.clone()], explication: r.clone() });
            }
        }
    }
    // Plusieurs faits différents : on ne sait pas lequel, on s'abstient.
    trouves.dedup_by(|a, b| a.reponse == b.reponse);
    if trouves.len() == 1 { trouves.pop() } else { None }
}

/// Mots-nombres (après `normaliser`) autres que « un / une / one / a » : une quantité.
const QUANTITES: &[&str] = &[
    "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix", "onze", "douze", "treize", "quatorze", "quinze", "seize", "vingt",
    "vingts", "trente", "quarante", "cinquante", "soixante", "cent", "cents", "mille", "million", "millions", "milliard", "milliards", "demi",
    "demie", "moitie", "quart", "quarts", "double", "triple", "two", "three", "four", "five", "seven", "eight", "nine", "ten", "eleven",
    "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen", "twenty", "thirty", "forty", "fifty",
    "sixty", "seventy", "eighty", "ninety", "hundred", "thousand", "billion", "half", "quarter", "dozen", "douzaine",
];

/// Un nombre de la question (chiffres ou mot-nombre) qui n'est pas dans les mots-clés de la fiche.
fn quantite_hors_fiche(mots: &[&str], cles: &[String]) -> bool {
    let dans_cles = |m: &str| cles.iter().any(|k| normaliser(k).split_whitespace().any(|c| c == m));
    mots.iter().any(|m| (m.chars().any(|c| c.is_ascii_digit()) || QUANTITES.contains(m)) && !dans_cles(m))
}

/// Pour « combien de X » / « how many X » : X doit être l'un des mots-clés de la fiche.
fn compte_ok(mots: &[&str], cles: &[String]) -> bool {
    const LIENS: &[&str] = &["y", "a", "t", "il", "elle", "de", "d", "des", "du", "en", "existe", "faut", "compte", "ya"];
    let apres = mots.windows(2).position(|w| w == ["how", "many"]).map(|i| i + 2).or_else(|| mots.iter().position(|m| *m == "combien").map(|i| i + 1));
    let Some(i) = apres else { return true };
    let mut j = i;
    if mots.get(i - 1) == Some(&"combien") {
        while mots.get(j).is_some_and(|m| LIENS.contains(m)) {
            j += 1;
        }
    }
    let Some(nom) = mots.get(j) else { return false };
    cles.iter().map(|k| normaliser(k)).any(|k| {
        let k = k.trim();
        !matches!(k, "combien" | "how" | "many") && (nom.starts_with(k) || nom.len() >= 4 && k.starts_with(nom))
    })
}

/// La consigne et la question d'une invite : la question est le dernier paragraphe qui n'est pas
/// une consigne de format (« Your response should… », « Answer: {…} »).
pub fn separer(invite: &str) -> (String, String) {
    let paragraphes: Vec<&str> = invite.split("\n\n").map(str::trim).filter(|p| !p.is_empty()).collect();
    let est_format = |p: &str| {
        let b = p.to_lowercase();
        b.starts_with("your response should") || b.contains("{your") || b.starts_with("answer:") || b.starts_with("you are answering") || b.starts_with("you will be given")
    };
    match paragraphes.iter().rposition(|p| !est_format(p)) {
        Some(i) => {
            let consigne: Vec<&str> = paragraphes.iter().enumerate().filter(|(k, _)| *k != i).map(|(_, p)| *p).collect();
            (consigne.join("\n\n"), paragraphes[i].to_string())
        }
        None => (String::new(), invite.trim().to_string()),
    }
}

/// Les choix d'un QCM (« A) … », « B. … », « (C) … ») et l'énoncé sans eux.
pub fn choix(question: &str) -> (String, Vec<(char, String)>) {
    let mut enonce = Vec::new();
    let mut options = Vec::new();
    for l in question.lines() {
        let t = l.trim();
        let t2 = t.strip_prefix('(').unwrap_or(t);
        let mut it = t2.chars();
        if let (Some(c), Some(sep)) = (it.next(), it.next())
            && c.is_ascii_uppercase()
            && matches!(sep, ')' | '.' | ':')
            && it.as_str().starts_with(' ')
            && (options.is_empty() && c == 'A' || options.last().is_some_and(|(p, _): &(char, String)| (*p as u8 + 1) as char == c))
        {
            options.push((c, it.as_str().trim().to_string()));
        } else if options.is_empty() {
            enonce.push(l);
        }
    }
    if options.len() < 2 { (question.to_string(), Vec::new()) } else { (enonce.join("\n"), options) }
}

/// La réponse à une invite (question seule, ou consigne + question, QCM ou non), au format
/// demandé. `None` si Pioupiou ne connaît pas ce fait.
pub fn repondre(invite: &str) -> Option<String> {
    let (consigne, question) = separer(invite);
    let (enonce, options) = choix(&question);
    let f = fait(&enonce)?;
    let bas = format!("{consigne}\n{invite}").to_lowercase();
    let lettre = if options.is_empty() {
        None
    } else {
        // Le choix qui contient la réponse (ou que la réponse contient), s'il est seul.
        let bons: Vec<char> = options
            .iter()
            .filter(|(_, o)| {
                let o = normaliser(o);
                f.formes.iter().any(|r| {
                    let r = normaliser(r);
                    r.trim().len() >= 1 && (o == r || o.contains(&r) || (o.trim().len() >= 3 && r.contains(&o)))
                })
            })
            .map(|(c, _)| *c)
            .collect();
        if bons.len() != 1 {
            return None;
        }
        Some(bons[0])
    };
    let reponse = lettre.map_or_else(|| f.reponse.clone(), |c| c.to_string());
    let explication = format!("Fact from Pioupiou's built-in knowledge base ({}).", f.explication);
    Some(formater(&bas, &reponse, &explication, lettre.is_some()))
}

/// La réponse au format demandé par l'invite (`bas` : l'invite en minuscules) : HLE (« Exact
/// Answer: », « Answer: »), QCM (« Answer: B »), « JUST the answer », sinon une phrase courte.
pub fn formater(bas: &str, reponse: &str, explication: &str, qcm: bool) -> String {
    let reponse = reponse.to_string();
    if bas.contains("exact answer:") {
        format!("Explanation: {explication}\nExact Answer: {reponse}\nConfidence: 95%")
    } else if bas.contains("answer: {") || bas.contains("answer:") && qcm {
        format!("Explanation: {explication}\nAnswer: {reponse}\nConfidence: 95%")
    } else if qcm {
        format!("Answer: {reponse}")
    } else if bas.contains("just the answer") {
        reponse
    } else {
        let mut r = reponse;
        if let Some(p) = r.get(..1) {
            r = p.to_uppercase() + &r[1..];
        }
        if r.ends_with(['.', '!', '?']) { r } else { format!("{r}.") }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bases_lues() {
        let b = base();
        assert!(b.capitales.len() >= 190 && b.elements.len() == 118 && b.auteurs.len() >= 60 && b.divers.len() >= 70);
    }

    #[test]
    fn faits_simples() {
        let r = |q: &str| repondre(q);
        assert_eq!(r("What is the capital of France?").as_deref(), Some("Paris."));
        assert_eq!(r("Quelle est la capitale de la France ?").as_deref(), Some("Paris."));
        assert_eq!(r("Quelle est la capitale de l'Allemagne ?").as_deref(), Some("Berlin."));
        assert_eq!(r("What is the capital of Japan?").as_deref(), Some("Tokyo."));
        assert_eq!(r("Who wrote Les Misérables?").as_deref(), Some("Victor Hugo."));
        assert_eq!(r("Qui a écrit Notre-Dame de Paris ?").as_deref(), Some("Victor Hugo."));
        assert_eq!(r("What is the chemical symbol for gold?").as_deref(), Some("Au."));
        assert_eq!(r("Quel est le numéro atomique du fer ?").as_deref(), Some("26."));
        assert_eq!(r("Which element has the symbol Fe?").as_deref(), Some("Iron."));
        assert_eq!(r("Ottawa is the capital of which country?").as_deref(), Some("Canada."));
        assert_eq!(r("What is the capital of South Sudan?").as_deref(), Some("Juba."));
        assert_eq!(r("What is the capital of Guinea-Bissau?").as_deref(), Some("Bissau."));
        assert_eq!(r("What is the capital of Georgia?"), None, "l'État américain ou le pays ?");
        assert_eq!(r("What is the capital of Georgia, the country?").as_deref(), Some("Tbilisi."));
        assert_eq!(r("What is the capital of the Netherlands?").as_deref(), Some("Amsterdam."));
        assert_eq!(r("Quelle est la capitale de l'Italie ?").as_deref(), Some("Rome."));
        // Ne sait pas : s'abstient.
        assert_eq!(r("What is the capital of Atlantis?"), None);
        assert_eq!(r("Who wrote the report on the 2031 budget?"), None);
        assert_eq!(r("écris un mail à Paul"), None);
    }

    /// 30/11 : une question entièrement comprise est répondue, quelle que soit sa forme ; un mot de plus la change.
    #[test]
    fn questions_exactes() {
        let r = |q: &str| repondre_exact(q);
        for (q, a) in [("capitale de l'Australie", "Canberra."), ("Donne-moi la capitale du Canada", "Ottawa."), ("Qui est l'auteur de Madame Bovary ?", "Gustave Flaubert."), ("Quelle est la plus grande planète du système solaire ?", "Jupiter."), ("Quand a fini la Seconde Guerre mondiale ?", "1945."), ("Quel est le plus long fleuve de France ?", "La Loire."), ("Quelle est la monnaie de la Suisse ?", "Le franc suisse.")] {
            assert_eq!(r(q).as_deref(), Some(a), "{q}");
        }
        for q in ["Quel est le deuxième plus grand océan ?", "Qui a inventé le téléphone portable ?", "Quelle est l'ancienne capitale du Japon ?", "Quelle était la capitale de la France en 1942 ?", "Qui a traduit Hamlet en français ?", "Quel est le plus long fleuve de mon quartier ?", "Quelle est la plus grande planète hors du système solaire ?", "Combien d'os a le corps humain d'un bébé ?", "Quelle est la plus grande planète rouge ?", "Qui a écrit L'Étranger mystérieux ?", "La capitale de l'Italie est-elle Milan ?", "Is Milan the capital of Italy?", "Combien de lettres dans l'alphabet grec ?", "Qui a écrit ce mail ?", "Quand a fini la réunion ?", "Écris un mail sur la capitale de la France", "Traduis : la capitale du Canada"] {
            assert_eq!(r(q), None, "{q}");
            assert_eq!(repondre(q), None, "{q}");
        }
    }

    /// Des questions qui contiennent les mots d'une propriété sans en demander le fait : aucune
    /// réponse (questions inventées pour ce test, pas tirées d'un banc).
    #[test]
    fn pas_de_faux_positif() {
        for q in [
            "In JavaScript, why does calling a Symbol constructor with new throw an error, or is it allowed in strict mode?",
            "Which symbol or notation is used for the Laplace transform in control theory?",
            "Is the gold standard or the silver standard older, and what symbol did traders use for it in 1870 ledgers?",
            "A painter used lead white or zinc white; which pigment has the higher refractive index under sodium light?",
            "In a novel where the author of the letters is unknown, who wrote the final letter to Hamlet's cousin?",
            "The capital letter of the word Paris is P; how many capital letters are in the phrase New Delhi?",
            "What is the speed of light in a fiber whose refractive index is 1.5, given the vacuum value?",
            "Quelle est la capitale économique du pays dont la capitale politique est inconnue ?",
        ] {
            assert_eq!(repondre(q), None, "{q}");
        }
    }

    /// Une fiche vaut pour une unité ou pour la chose qu'elle compte, pas pour une autre quantité
    /// ni une autre chose (questions inventées pour ce test, pas tirées d'un banc).
    #[test]
    fn quantite_et_chose_comptee() {
        let r = |q: &str| repondre(q);
        assert_eq!(r("Combien de minutes dans une heure ?").as_deref(), Some("60."));
        assert_eq!(r("Combien y a-t-il de minutes dans une heure ?").as_deref(), Some("60."));
        assert!(r("How many seconds are in an hour?").is_some_and(|x| x.starts_with('3') && x.ends_with("600.")));
        assert_eq!(r("Combien de côtés a un hexagone ?").as_deref(), Some("6."));
        assert_eq!(r("Combien d'os compte le corps humain adulte ?").as_deref(), Some("206."));
        for q in [
            "Combien de minutes dans deux heures ?",
            "Combien de minutes y a-t-il dans 5 heures ?",
            "Combien de secondes dans 12 heures ?",
            "How many minutes are in four hours?",
            "How many seconds in half an hour?",
            "Combien de diagonales a un hexagone ?",
            "Combien de sommets a un hexagone ?",
            "How many diagonals does a hexagon have?",
            "Combien de jours dans deux années bissextiles ?",
        ] {
            assert_eq!(r(q), None, "{q}");
        }
    }

    #[test]
    fn consigne_format_et_qcm() {
        let invite = "You are answering questions about Geography, and in particular Capitals.\nYou will be given a question, answer with JUST the answer (no explanation).\nIf you do not know the answer, say so.\n\nWhat is the capital of Italy?";
        assert_eq!(repondre(invite).as_deref(), Some("Rome"));
        let qcm = "Which gas do plants absorb from the air?\nA) Oxygen\nB) Carbon dioxide\nC) Nitrogen\nD) Helium";
        assert_eq!(repondre(qcm).as_deref(), Some("Answer: B"));
        let hle = "Your response should be in the following format:\nExplanation: {your explanation for your final answer}\nExact Answer: {your succinct, final answer}\nConfidence: {your confidence score between 0% and 100% for your answer}\n\nWhat is the chemical symbol for sodium?";
        let r = repondre(hle).unwrap();
        assert!(r.contains("Exact Answer: Na\n") && r.starts_with("Explanation:"), "{r}");
        // QCM où aucun choix ne correspond : abstention.
        assert_eq!(repondre("What is the capital of Spain?\nA) Lisbon\nB) Rome\nC) Paris"), None);
    }
}
