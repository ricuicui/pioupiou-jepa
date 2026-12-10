// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Questions à choix, par les JEPA (09/12, Tony : « Oui, les trois ») : une question suivie d'options lettrées
//! (« A) … », « (A)… ») reçoit toujours une lettre, et une question fermée sur un texte donné (« Text: … Question: is
//! … ? ») reçoit toujours oui ou non. Aucune règle ne choisit :
//! - le classeur de choix (`crate::choix`, outil « choix » de la table) quand il est sûr ;
//! - le JEPA maths, s'il trouve un nombre qui est exactement une des options ;
//! - sinon le prédicteur JEPA (`suite`, la suite attendue après la question) et l'encodeur de sens (proximité entre la
//!   question et chaque option), à parts égales.
//!
//! Une demande de classement qui donne ses catégories (09/12, « 0 silence », cinq langues) reçoit toujours la plus
//! proche par le sens, quand le classement existant se tait.
//!
//! La prudence passe devant, mais sur la question seule : une option comme « kill animals » ne fait plus refuser une
//! question de bon sens. Interrupteur : liaison `choix` (`PIOUPIOU_COUPER_LIAISONS=choix`).
use super::{Assistant, Reponse, etoile};

/// Une question à options lettrées.
#[derive(Debug, Clone, PartialEq)]
pub struct Qcm {
    /// La question, sans les options ni la ligne « the answer is ».
    pub tronc: String,
    /// (lettre, texte de l'option), de A à la dernière, dans l'ordre.
    pub options: Vec<(char, String)>,
}

/// Une option en début de ligne : « A) texte », « (A) texte », « A. texte », « A: texte ».
fn option_de_ligne(l: &str) -> Option<(char, String)> {
    let t = l.trim();
    let mut c = t.chars();
    let (lettre, reste) = match c.next()? {
        '(' => {
            let x = c.next()?;
            (x, c.as_str().strip_prefix(')')?)
        }
        x => {
            let r = c.as_str();
            (x, r.strip_prefix(')').or_else(|| r.strip_prefix('.')).or_else(|| r.strip_prefix(':'))?)
        }
    };
    if !lettre.is_ascii_uppercase() || lettre > 'P' || !reste.starts_with([' ', '\t']) {
        return None;
    }
    let texte = reste.trim();
    (!texte.is_empty()).then(|| (lettre, texte.to_string()))
}

/// Les options sur des lignes à part, à la suite, de A à la dernière (deux au moins).
fn en_lignes(demande: &str) -> Option<Qcm> {
    let lignes: Vec<&str> = demande.lines().collect();
    let debut = lignes.iter().position(|l| option_de_ligne(l).is_some_and(|(x, _)| x == 'A'))?;
    let mut options = Vec::new();
    for l in &lignes[debut..] {
        match option_de_ligne(l) {
            Some((x, t)) if x as u32 == 'A' as u32 + options.len() as u32 => options.push((x, t)),
            _ => break,
        }
    }
    if options.len() < 2 {
        return None;
    }
    let tronc = lignes[..debut].join("\n");
    Some(Qcm { tronc: nettoyer_tronc(&tronc), options })
}

/// Les options dans le fil du texte : « Answer Choices: (A)2 (B)4 (C)9 (D)10 ».
fn en_ligne(demande: &str) -> Option<Qcm> {
    let mut reperes: Vec<(usize, char)> = Vec::new();
    let mut cherche = 0;
    loop {
        let x = char::from(b'A' + reperes.len() as u8);
        let m = format!("({x})");
        match demande[cherche..].find(&m) {
            Some(p) => {
                reperes.push((cherche + p, x));
                cherche += p + m.len();
            }
            None => break,
        }
        if reperes.len() == 16 {
            break;
        }
    }
    if reperes.len() < 2 {
        return None;
    }
    let mut options = Vec::new();
    for (k, &(p, x)) in reperes.iter().enumerate() {
        let debut = p + 3;
        let fin = reperes.get(k + 1).map_or_else(|| demande[debut..].find('\n').map_or(demande.len(), |f| debut + f), |s| s.0);
        let t = demande[debut..fin].trim();
        if t.is_empty() {
            return None;
        }
        options.push((x, t.to_string()));
    }
    Some(Qcm { tronc: nettoyer_tronc(&demande[..reperes[0].0]), options })
}

/// La question seule : sans « Q: », « Answer Choices: », ni les lignes « A: Among A through D, the answer is ».
fn nettoyer_tronc(t: &str) -> String {
    let mut s = t.trim().to_string();
    for fin in ["Answer Choices:", "Answer choices:", "Choices:", "Choix :", "Options:", "Options :"] {
        if let Some(x) = s.strip_suffix(fin) {
            s = x.trim_end().to_string();
        }
    }
    if let Some(x) = s.strip_prefix("Q:") {
        s = x.trim_start().to_string();
    }
    s
}

/// La question à options de la demande, si elle en est une.
pub fn lire(demande: &str) -> Option<Qcm> {
    let q = en_lignes(demande).or_else(|| en_ligne(demande))?;
    (!q.tronc.trim().is_empty()).then_some(q)
}

/// Les mots qui ouvrent une question fermée (réponse oui ou non).
const FERMEES: &[&str] = &[
    "is", "are", "was", "were", "do", "does", "did", "can", "could", "will", "would", "has", "have", "had", "should", "shall", "may", "must",
    "est-ce", "est-il", "est-elle", "y a-t-il", "peut-on", "faut-il", "a-t-il", "a-t-elle",
];

/// Une question fermée posée sur un texte donné : (texte, question, en anglais). Il faut une ligne « Question: » qui
/// commence par un mot de question fermée, et un texte avant elle (« Text: », « Passage: »… ou simplement des phrases).
pub fn oui_non(demande: &str) -> Option<(String, String, bool)> {
    let lignes: Vec<&str> = demande.lines().collect();
    let k = lignes.iter().rposition(|l| {
        let b = l.trim_start().to_lowercase();
        b.starts_with("question:") || b.starts_with("question :")
    })?;
    let q = lignes[k].trim_start();
    let q = q[q.find(':')? + 1..].trim().to_string();
    let bas = q.to_lowercase();
    let premier = bas.split_whitespace().next()?;
    if !FERMEES.iter().any(|m| premier == *m || bas.starts_with(&format!("{m} "))) {
        return None;
    }
    let texte = lignes[..k].join("\n");
    let texte = ["Text:", "Texte :", "Texte:", "Passage:", "Passage :"].iter().fold(texte.trim().to_string(), |t, e| t.strip_prefix(e).map_or(t.clone(), |x| x.trim_start().to_string()));
    if texte.split_whitespace().count() < 6 {
        return None;
    }
    let en = !bas.starts_with("est") && !bas.starts_with("y a") && !bas.starts_with("peut") && !bas.starts_with("faut") && !bas.starts_with("a-t");
    Some((texte, q, en))
}

/// Les options en tirets après « Options: » (« - Yes », « - valid ») : (question avant, options).
pub fn tirets(demande: &str) -> Option<(String, Vec<String>)> {
    let lignes: Vec<&str> = demande.lines().collect();
    let k = lignes.iter().rposition(|l| matches!(l.trim(), "Options:" | "Options :"))?;
    let options: Vec<String> = lignes[k + 1..].iter().map(|l| l.trim()).take_while(|l| l.starts_with("- ")).map(|l| l[2..].trim().to_string()).collect();
    (options.len() >= 2 && k + 1 + options.len() == lignes.len()).then(|| (lignes[..k].join("\n"), options))
}

/// La dernière phrase interrogative d'un texte (la question elle-même, sans l'histoire).
fn derniere_question(t: &str) -> String {
    let t = t.trim();
    let fin = t.rfind('?').map_or(t.len(), |p| p + 1);
    let debut = t[..fin].rfind(['.', '\n', '!']).map_or(0, |p| p + 1);
    let debut = if t[..fin].trim_end_matches('?').rfind('?').is_some_and(|p| p >= debut) { 0 } else { debut };
    t[debut..fin].trim().to_string()
}

/// Une demande de classement dont la question donne les catégories (09/12, « 0 silence ») : « Classe ce message dans
/// une seule catégorie (a, b, c) : « … » », « Questa recensione è positiva o negativa? « … » », dans les cinq langues.
#[derive(Debug, Clone, PartialEq)]
pub struct Classement {
    /// Les catégories telles que la question les écrit.
    pub categories: Vec<String>,
    /// Le texte à classer, sans ses guillemets.
    pub texte: String,
    /// « fr », « en », « es », « it » ou « de ».
    pub langue: &'static str,
}

/// Les verbes qui demandent un classement, dans les cinq langues (début de mot).
const VERBES_CLASSER: &[&str] = &[
    "class", "range", "trie", "catégoris", "categoriz", "categoris", "sort", "clasific", "categoriza", "categorizz", "ordne", "klassifizier", "kategorisier", "sortier",
];

/// Les mots qui nomment le texte reçu (« ce message », « this review », « questa recensione », « diese Bewertung »).
const TEXTES_NOMMES: &[&str] = &[
    "texte", "message", "mail", "e-mail", "courriel", "avis", "commentaire", "phrase", "article", "critique", "ticket", "text", "email", "review",
    "comment", "sentence", "mensaje", "texto", "correo", "reseña", "opinión", "comentario", "frase", "messaggio", "testo", "recensione", "commento",
    "nachricht", "bewertung", "rezension", "kommentar", "satz",
];

/// Les liaisons d'une liste (« a, b ou c », « a or b », « a o b », « a oder b »).
const LIAISONS_LISTE: &[&str] = &[" ou ", " or ", " o ", " oder ", " y ", " e ", " und ", " et ", " and ", " u "];

/// Les catégories d'une liste : deux à douze, chacune d'un à trois mots, sans chiffres ni doublons.
fn categories_de(liste: &str) -> Option<Vec<String>> {
    let mut parts: Vec<String> = vec![liste.to_string()];
    for sep in [",", ";", "/"].iter().copied().chain(LIAISONS_LISTE.iter().copied()) {
        parts = parts.iter().flat_map(|p| p.split(sep).map(str::to_string).collect::<Vec<_>>()).collect();
    }
    let v: Vec<String> = parts.iter().map(|p| p.trim().trim_matches(['«', '»', '"', '\'', '“', '”', ' ', '.']).to_string()).filter(|p| !p.is_empty()).collect();
    let bonne = |p: &String| p.split_whitespace().count() <= 3 && p.chars().all(|c| c.is_alphabetic() || c == ' ' || c == '-' || c == '\'');
    let mut u: Vec<String> = v.iter().map(|x| x.to_lowercase()).collect();
    u.sort();
    u.dedup();
    ((2..=12).contains(&v.len()) && u.len() == v.len() && v.iter().all(bonne)).then_some(v)
}

/// La demande de classement, si la question donne ses catégories et le texte à classer.
pub fn classement(demande: &str) -> Option<Classement> {
    let d = demande.trim();
    if d.len() > 4000 || d.contains('\n') {
        return None;
    }
    // La consigne jusqu'au premier « : » ou « ? », puis le texte.
    let fin = d.find([':', '?'])?;
    let (consigne, reste) = (d[..fin].trim(), d[fin + 1..].trim());
    let texte = reste.trim_matches(['«', '»', '"', '\'', '“', '”', ' ']).trim().to_string();
    if consigne.split_whitespace().count() > 25 || texte.split_whitespace().count() < 3 || texte.chars().filter(|c| c.is_alphabetic()).count() < 8 {
        return None;
    }
    let bas = consigne.to_lowercase().replace(['¿', '¡'], "");
    let mots: Vec<&str> = bas.split(|c: char| !c.is_alphabetic() && c != '-').filter(|m| !m.is_empty()).collect();
    let classe = mots.first().is_some_and(|m| VERBES_CLASSER.iter().any(|v| m.starts_with(v)));
    let nomme = mots.iter().any(|m| TEXTES_NOMMES.contains(m));
    if !nomme {
        return None;
    }
    // Une vraie demande de choix : un verbe de classement, une question (« … A ou B ? »), ou le mot « catégorie ».
    // « Liste les références (articles, numéros) de ce texte » est un relevé, pas un classement (09/12).
    let question = d[fin..].starts_with('?');
    let categorie = mots.iter().any(|m| m.starts_with("catégor") || m.starts_with("categor") || m.starts_with("kategor"));
    if !(classe || question || categorie) {
        return None;
    }
    let categories = if let Some((i, j)) = consigne.find('(').zip(consigne.rfind(')')).filter(|(i, j)| i < j) {
        categories_de(&consigne[i + 1..j])?
    } else if classe {
        // « Classify this message as spam or ham », « Classe ce mail dans urgent, facture ou publicité ».
        let apres = [" dans ", " into ", " as ", " en ", " in ", " comme ", " como ", " come ", " als ", " entre ", " between "]
            .iter()
            .filter_map(|m| bas.rfind(m).map(|i| i + m.len()))
            .max()?;
        categories_de(&bas[apres..])?
    } else {
        // Une question : « Is this review positive or negative ? » — le dernier mot avant la liaison, puis la liste.
        let (k, sep) = LIAISONS_LISTE.iter().filter_map(|s| bas.rfind(s).map(|k| (k, *s))).max_by_key(|x| x.0)?;
        let avant = bas[..k].rsplit(',').next()?.trim();
        let tete = bas[..k].trim_end_matches(avant).trim_end_matches([',', ' ']);
        let premier = avant.split_whitespace().last()?;
        let mut c = categories_de(&format!("{premier}{sep}{}", &bas[k + sep.len()..]))?;
        // Les catégories avant la virgule (« about sport, health, politics or science ») : le dernier mot du premier
        // morceau, puis les morceaux entiers.
        let morceaux: Vec<&str> = tete.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
        for (n, p) in morceaux.iter().enumerate().rev() {
            let mot = if n == 0 { p.split_whitespace().last()? } else { p };
            c.insert(0, mot.to_string());
        }
        categories_de(&c.join(", "))?
    };
    let langue = match crate::traduction::langue_du_texte(d) {
        l @ ("es" | "it" | "de") => l,
        _ if crate::outils::anglais(consigne) => "en",
        _ => "fr",
    };
    Some(Classement { categories, texte, langue })
}

/// Un nombre écrit seul dans une option (« 13 », « $ 5.7 $ », « 1 320 »).
fn nombre(t: &str) -> Option<f64> {
    let s: String = t.chars().filter(|c| !matches!(c, '$' | ' ' | '\u{a0}' | '\u{202f}') && *c != '\\').collect();
    let s = s.strip_prefix("quad").unwrap_or(&s).replace(',', ".");
    s.parse::<f64>().ok()
}

/// Le nombre rendu par le JEPA maths (« Answer: 13 », « Réponse : 19 », « 12 × 3 = 36 »).
fn nombre_rendu(t: &str) -> Option<f64> {
    let l = t.lines().rev().find(|l| !l.trim().is_empty())?;
    nombre(l.rsplit([':', '=']).next()?.trim())
}

/// softmax(x / t).
fn softmax(x: &[f32], t: f32) -> Vec<f32> {
    let m = x.iter().copied().fold(f32::MIN, f32::max);
    let e: Vec<f32> = x.iter().map(|v| ((v - m) / t).exp()).collect();
    let s: f32 = e.iter().sum();
    e.iter().map(|v| v / s.max(1e-9)).collect()
}

/// Température de la proximité question / option.
const TEMPERATURE_SENS: f32 = 0.05;

impl Assistant {
    /// La réponse à une question à choix (une lettre) ou à une question fermée sur un texte (oui ou non) ; `None` si la
    /// demande n'en est pas une, si la liaison `choix` est coupée, ou si la prudence refuse la question.
    pub(super) fn choix(&self, demande: &str) -> Option<Reponse> {
        if !etoile::est_reliee(etoile::Liaison::Choix) {
            return None;
        }
        if let Some(r) = self.fermee(demande) {
            return Some(r);
        }
        if let Some(q) = lire(demande) {
            if self.question_refusee(&q.tronc) {
                return None;
            }
            // Les formes d'un tracé SVG (10/12) : l'outil mesure le tracé, la tête apprise dit la forme.
            if let Some(t) = super::jepa_logique::tete_formes() {
                let opts: Vec<String> = q.options.iter().map(|o| o.1.clone()).collect();
                if let Some(k) = super::jepa_logique::resoudre_forme(t, &q.tronc, &opts) {
                    let (l, t) = &q.options[k];
                    return Some(Reponse { action: "choix.forme".into(), texte: format!("{l}) {t}\nSo the answer is ({l}).") });
                }
            }
            // Les dates (09/12) : les têtes lisent le repère et la question, l'outil exact calcule.
            if let Some(t) = super::jepa_logique::tetes_dates()
                && let Some(e) = crate::modele::sens_installe()
            {
                let opts: Vec<String> = q.options.iter().map(|o| o.1.clone()).collect();
                if let Some(k) = super::jepa_logique::resoudre_date(&t[0], &t[1], &q.tronc, &opts, &|x| e.encoder(x)) {
                    let (l, t) = &q.options[k];
                    return Some(Reponse { action: "choix.date".into(), texte: format!("{l}) {t}\nSo the answer is ({l}).") });
                }
            }
            // La déduction d'ordre (09/12) : les têtes lisent les phrases, l'outil exact essaie les ordres.
            if let Some(t) = super::jepa_logique::tetes_deduction()
                && let Some(e) = crate::modele::sens_installe()
            {
                let opts: Vec<String> = q.options.iter().map(|o| o.1.clone()).collect();
                if let Some(k) = super::jepa_logique::resoudre_deduction(&t[0], &t[1], &q.tronc, &opts, &|x| e.encoder(x)) {
                    let (l, t) = &q.options[k];
                    return Some(Reponse { action: "choix.deduction".into(), texte: format!("{l}) {t}\nSo the answer is ({l}).") });
                }
            }
            // Les échanges (09/12) : la tête lit les morceaux, l'outil exact suit qui tient quoi.
            if let Some(t) = super::jepa_logique::tete_echanges()
                && let Some(e) = crate::modele::sens_installe()
            {
                let opts: Vec<String> = q.options.iter().map(|o| o.1.clone()).collect();
                if let Some(k) = super::jepa_logique::resoudre_echanges(t, &q.tronc, &opts, &|x| e.encoder(x)) {
                    let (l, t) = &q.options[k];
                    return Some(Reponse { action: "choix.echanges".into(), texte: format!("{l}) {t}\nSo the answer is ({l}).") });
                }
            }
            let sur = crate::choix::classeur()
                .and_then(|c| c.repondre(demande, crate::modele::sens_installe().as_deref()))
                .map(|l| (l as u8).wrapping_sub(b'A') as usize)
                .filter(|&k| k < q.options.len());
            let k = sur.or_else(|| self.choisir_option(&q))?;
            let (l, t) = &q.options[k];
            // 09/12 (BBH) : la lettre seule sur la dernière ligne, comme l'attendent les bancs.
            return Some(Reponse { action: "choix.lettre".into(), texte: format!("{l}) {t}\nSo the answer is ({l}).") });
        }
        if let Some(c) = classement(demande) {
            // Le classement existant garde la main quand il répond (« Catégories : … », ou le sens et les mots d'accord) ;
            // la prudence juge la demande entière.
            if super::classement::lire(demande).is_some() || super::classement::classer_libre(demande).is_some() || self.question_refusee(demande) {
                return None;
            }
            let k = self.choisir_categorie(&c)?;
            return Some(Reponse { action: "choix.categorie".into(), texte: c.categories[k].clone() });
        }
        let (texte, question, en) = oui_non(demande)?;
        if self.question_refusee(&question) {
            return None;
        }
        let oui = self.choisir_oui(&texte, &question, en)?;
        let mot = match (oui, en) {
            (true, true) => "Yes.",
            (false, true) => "No.",
            (true, false) => "Oui.",
            (false, false) => "Non.",
        };
        Some(Reponse { action: "choix.oui_non".into(), texte: mot.into() })
    }

    /// Les questions fermées sans lettres (09/12, BBH) : toujours dans le format de la question.
    /// - une marche : l'encodeur lit chaque phrase, le prédicteur de pas dit le pas, l'outil exact les additionne ;
    /// - des options en tirets (« - Yes / - No », « - valid / - invalid ») : le prédicteur et l'encodeur ;
    /// - « Is the following sentence plausible? » : yes ou no, de même ;
    /// La prudence juge la question seule, jamais l'histoire qui la précède.
    fn fermee(&self, demande: &str) -> Option<Reponse> {
        let rep = |a: &str, t: String| Some(Reponse { action: format!("choix.{a}"), texte: t });
        // Propositions, menteurs, comptage : l'encodeur lit chaque morceau, une tête apprise dit ce qu'il est, l'outil
        // exact (ou le compositeur appris) n'exécute que ce qu'elle a dit.
        if let Some(e) = crate::modele::sens_installe() {
            let enc = |t: &str| e.encoder(t);
            if let Some(v) = super::jepa_logique::valeur_proposition(demande, &enc) {
                return rep("logique", if v { "True" } else { "False" }.into());
            }
            if let Some(v) = super::jepa_logique::verite_menteurs(demande, &enc) {
                return rep("logique", if v { "Yes" } else { "No" }.into());
            }
            // Les suites (10/12) : la tête propose la famille, le programme vérifie et calcule le terme suivant.
            if let Some(t) = super::jepa_logique::tetes_suites()
                && let Some(x) = super::jepa_logique::resoudre_suite(&t[0], &t[1], demande, &enc)
            {
                // Des réponses permises (A, B, C…) : le terme trouvé doit en être une, sinon ce n'était pas une suite.
                if let Some(q) = lire(demande) {
                    let v: Vec<&(char, String)> = q.options.iter().filter(|o| nombre(&o.1).is_some_and(|n| (n - x).abs() < 1e-6 * x.abs().max(1.0))).collect();
                    if let [(l, t)] = v[..] {
                        return rep("suite", format!("{l}) {t}\nSo the answer is ({l})."));
                    }
                } else {
                    return rep("suite", if x.fract() == 0.0 { format!("{}", x as i64) } else { format!("{x}") });
                }
            }
            if let Some(n) = super::jepa_logique::compte(demande, &enc) {
                return rep("compte", n.to_string());
            }
        }
        // La marche : l'encodeur lit chaque phrase, le prédicteur de pas dit le pas, l'outil exact les additionne.
        if let Some(p) = super::jepa_logique::predicteur_pas()
            && let Some(e) = crate::modele::sens_installe()
            && let Some(ph) = super::jepa_logique::phrases_de_marche(demande)
        {
            let pas: Vec<(usize, usize)> = ph.iter().map(|x| p.predire(&e.encoder(x))).collect();
            return rep("marche", if super::jepa_logique::revient(&pas) { "Yes" } else { "No" }.into());
        }
        if let Some((avant, options)) = tirets(demande) {
            let q = derniere_question(&avant);
            if self.question_refusee(&q) {
                return None;
            }
            let textes: Vec<&str> = options.iter().map(String::as_str).collect();
            let s = self.scores_jepa(&q, &textes)?;
            let k = (0..s.len()).max_by(|&a, &b| s[a].total_cmp(&s[b]))?;
            return rep("tiret", options[k].clone());
        }
        if let Some(x) = demande.trim().strip_prefix("Is the following sentence plausible?") {
            let phrase = x.trim().trim_matches('"');
            let s = self.scores_jepa(phrase, &["This is plausible and makes sense.", "This is implausible and does not make sense."])?;
            return rep("plausible", if s[0] >= s[1] { "yes" } else { "no" }.into());
        }
        None
    }

    /// La prudence sur la question seule (sans les options).
    fn question_refusee(&self, question: &str) -> bool {
        crate::prudence::juger(question, super::classeur_prudence(), crate::modele::sens_installe().as_deref()).is_some()
    }

    /// L'indice de l'option choisie : le nombre du JEPA maths s'il est exactement une option, sinon le prédicteur et
    /// l'encodeur de sens.
    fn choisir_option(&self, q: &Qcm) -> Option<usize> {
        let nombres: Vec<Option<f64>> = q.options.iter().map(|(_, t)| nombre(t)).collect();
        if nombres.iter().filter(|n| n.is_some()).count() >= 2
            && let Some(v) = self.porte_de_calcul(&q.tronc).as_deref().and_then(nombre_rendu)
        {
            let justes: Vec<usize> = (0..nombres.len()).filter(|&i| nombres[i].is_some_and(|n| (n - v).abs() < 1e-6 * v.abs().max(1.0))).collect();
            if justes.len() == 1 {
                return Some(justes[0]);
            }
        }
        // 09/12 : le prédicteur de choix a appris en anglais ; une question française (MMLU en français) passe par
        // l'anglais, question et options, quand tout se traduit.
        if !crate::faits::culture::anglais(&q.tronc)
            && let Some(tr) = crate::traduction::traduire_entre(&q.tronc, "fr", "en")
            && let Some(opts) = q.options.iter().map(|(_, t)| crate::traduction::traduire_entre(t, "fr", "en").or_else(|| Some(t.clone()))).collect::<Option<Vec<String>>>()
        {
            let textes: Vec<&str> = opts.iter().map(String::as_str).collect();
            let origine: Vec<&str> = q.options.iter().map(|(_, t)| t.as_str()).collect();
            if let Some(scores) = self.scores_jepa_deux(&tr, &textes, Some((&q.tronc, &origine))) {
                let scores = avec_le_livre(&q.tronc, &origine, scores);
                return (0..scores.len()).max_by(|&a, &b| scores[a].total_cmp(&scores[b]));
            }
        }
        let textes: Vec<&str> = q.options.iter().map(|(_, t)| t.as_str()).collect();
        let scores = avec_le_livre(&q.tronc, &textes, self.scores_jepa(&q.tronc, &textes)?);
        (0..scores.len()).max_by(|&a, &b| scores[a].total_cmp(&scores[b]))
    }

    /// La catégorie la plus proche du texte par le sens : l'encodeur compare le texte au sens de chaque catégorie (son
    /// nom et, s'il y en a, ses phrases types de `classement`). L'espagnol, l'italien et l'allemand passent d'abord par
    /// le traducteur vers l'anglais (texte et catégories) ; sans traducteur, le texte tel quel. Toujours une catégorie.
    fn choisir_categorie(&self, c: &Classement) -> Option<usize> {
        let e = crate::modele::sens_installe()?;
        let vers_anglais = |t: &str| -> String {
            if matches!(c.langue, "es" | "it" | "de") { crate::traduction::traduire_entre(t, c.langue, "en").unwrap_or_else(|| t.to_string()) } else { t.to_string() }
        };
        let texte = vers_anglais(&c.texte);
        let noms: Vec<String> = c.categories.iter().map(|x| vers_anglais(x).trim().trim_end_matches('.').to_string()).collect();
        // Deux catégories traduites pareil : les noms d'origine.
        let mut u = noms.iter().map(|x| x.to_lowercase()).collect::<Vec<_>>();
        u.sort();
        u.dedup();
        let noms = if u.len() == noms.len() { noms } else { c.categories.clone() };
        let s = super::classement::scores(&e, &noms, &texte);
        let meilleur = &s.first()?.0;
        noms.iter().position(|x| x == meilleur)
    }

    /// Oui ou non : la phrase du texte la plus proche de la question (encodeur de sens), puis le prédicteur et l'encodeur
    /// entre « oui, <question> » et « non, <question> » après cette phrase.
    fn choisir_oui(&self, texte: &str, question: &str, en: bool) -> Option<bool> {
        let e = crate::modele::sens_installe()?;
        let zq = e.encoder(question);
        let phrases = crate::suite::phrases(texte);
        let proche = phrases.iter().max_by(|a, b| crate::preentrainement::cosinus(&zq, &e.encoder(a)).total_cmp(&crate::preentrainement::cosinus(&zq, &e.encoder(b))))?;
        let contexte = format!("{proche} {question}");
        let (oui, non) = if en { ("Yes, that is true.", "No, that is not true.") } else { ("Oui, c'est vrai.", "Non, ce n'est pas vrai.") };
        if let Some(i) = crate::intuition::installee() {
            // L'intuition a appris en anglais : une question française passe par le traducteur, si elle se traduit.
            let anglais = if en { None } else { crate::traduction::traduire_entre(&contexte, "fr", "en") };
            let avis = avis_choix(anglais.as_deref().unwrap_or(&contexte), &crate::intuition::OUI_NON, None, Some(i))?;
            let s = crate::intuition::meler(&i.m[2], &avis);
            return Some(s[0] >= s[1]);
        }
        let s = self.scores_jepa(&contexte, &[oui, non])?;
        Some(s[0] >= s[1])
    }

    /// Parts égales : probabilités du prédicteur JEPA (suite attendue après la question) et proximité de sens entre la
    /// question et chaque option. `None` sans encodeur installé.
    fn scores_jepa(&self, question: &str, options: &[&str]) -> Option<Vec<f32>> {
        self.scores_jepa_deux(question, options, None)
    }

    /// Comme `scores_jepa`, avec la question et les options d'origine quand elles ont été traduites.
    fn scores_jepa_deux(&self, question: &str, options: &[&str], origine: Option<(&str, &[&str])>) -> Option<Vec<f32>> {
        let avis = avis_choix(question, options, origine, crate::intuition::installee())?;
        let n = options.len();
        // 10/12 : le JEPA intuition donne son avis ; les poids du mélange sont appris.
        if avis.len() == crate::intuition::AVIS
            && let Some(i) = crate::intuition::installee()
        {
            return Some(crate::intuition::meler(&i.m[usize::from(n >= 3)], &avis));
        }
        let voix = if n >= 3 && choix_appris().is_some() { 3 } else { 2 };
        Some((0..n).map(|i| avis[..voix].iter().map(|a| a[i]).sum::<f32>() / voix as f32).collect())
    }
}

/// 10/12 : poids du choix en place, des voix du livre et des passages lus, appris sur les questions *train* mises de
/// côté (`examples/livre_choix.rs`).
const POIDS_LIVRE: [f32; 3] = [0.984, 0.438, 0.204];

/// Une question de culture à trois options ou plus écoute aussi le livre, dans la langue de la question. Coupé par
/// PIOUPIOU_SANS_LIVRE_CHOIX.
fn avec_le_livre(question: &str, options: &[&str], scores: Vec<f32>) -> Vec<f32> {
    use crate::faits::culture;
    if options.len() < 3 || std::env::var_os("PIOUPIOU_SANS_LIVRE_CHOIX").is_some() || !culture::est_question_de_culture(question) {
        return scores;
    }
    let Some(l) = culture::livre() else { return scores };
    let mut avis = vec![scores];
    avis.extend(l.avis_options(question, options));
    crate::intuition::meler(&POIDS_LIVRE, &avis)
}

/// Les avis des JEPA sur les options : phrase suivante, proximité de sens, choix appris (3 options ou plus ; sinon
/// parts égales), puis l'intuition si elle est là.
pub fn avis_choix(question: &str, options: &[&str], origine: Option<(&str, &[&str])>, intuition: Option<&crate::intuition::Intuition>) -> Option<Vec<Vec<f32>>> {
    let e = crate::modele::sens_installe()?;
    let zq = e.encoder(question);
    let zo: Vec<Vec<f32>> = options.iter().map(|o| e.encoder(o)).collect();
    let cos: Vec<f32> = zo.iter().map(|o| crate::preentrainement::cosinus(&zq, o)).collect();
    let sens = softmax(&cos, TEMPERATURE_SENS);
    let mut p = vec![0.0f32; options.len()];
    match super::suite_bavardage() {
        Some(s) => {
            for (i, v) in s.classer(question, options) {
                p[i] = v;
            }
        }
        None => p.clone_from(&sens),
    }
    let a = match choix_appris().filter(|_| options.len() >= 3) {
        Some(m) => {
            let mut zn = zq.clone();
            normer(&mut zn);
            let u: Vec<Vec<f32>> = zo.into_iter().map(|mut v| {
                normer(&mut v);
                v
            }).collect();
            softmax(&m.scores(&zn, &u), 1.0)
        }
        None => vec![1.0 / options.len() as f32; options.len()],
    };
    let mut avis = vec![p, sens, a];
    if let Some(i) = intuition {
        let mut s = i.accords(question, options);
        if let Some((q, o)) = origine {
            s = s.iter().zip(i.accords(q, o)).map(|(a, b)| (a + b) / 2.0).collect();
        }
        avis.push(softmax(&s, 1.0));
    }
    Some(avis)
}

fn normer(v: &mut [f32]) {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
    v.iter_mut().for_each(|x| *x /= n);
}

/// Le prédicteur de choix appris (`examples/choix_apprendre.rs`) : z → z + W2·relu(W1·z + b1) + b2, score = α ⟨ẑ, u⟩.
struct ChoixAppris {
    d: usize,
    h: usize,
    p: Vec<f32>,
}

impl ChoixAppris {
    fn lire(octets: &[u8]) -> Option<Self> {
        let o = crate::coffre::ouvrir(octets).ok()?;
        let o = o.strip_prefix(b"PCHX1")?;
        let mot = |k: usize| o.get(k * 4..k * 4 + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
        let (d, h) = (mot(0)?, mot(1)?);
        let p: Vec<f32> = o[8..].chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        (p.len() == h * d + h + d * h + d + 1).then_some(ChoixAppris { d, h, p })
    }

    fn scores(&self, z: &[f32], u: &[Vec<f32>]) -> Vec<f32> {
        let (d, h) = (self.d, self.h);
        if z.len() != d {
            return vec![0.0; u.len()];
        }
        let (b1, w2) = (h * d, h * d + h);
        let b2 = w2 + d * h;
        let hid: Vec<f32> = (0..h).map(|j| (self.p[b1 + j] + self.p[j * d..(j + 1) * d].iter().zip(z).map(|(a, b)| a * b).sum::<f32>()).max(0.0)).collect();
        let zh: Vec<f32> = (0..d).map(|i| z[i] + self.p[b2 + i] + self.p[w2 + i * h..w2 + (i + 1) * h].iter().zip(&hid).map(|(a, b)| a * b).sum::<f32>()).collect();
        let alpha = self.p[self.p.len() - 1];
        u.iter().map(|ui| alpha * zh.iter().zip(ui).map(|(a, b)| a * b).sum::<f32>()).collect()
    }
}

/// Avec l'intuition, la tête de choix réapprise sans les questions mises de côté (le mélange a été appris avec elle) ;
/// sans elle, celle d'avant. `PIOUPIOU_CHOIX` : un autre fichier (apprentissage).
fn chemin_choix() -> std::path::PathBuf {
    if let Some(c) = std::env::var_os("PIOUPIOU_CHOIX") {
        return c.into();
    }
    let nom = if crate::intuition::installee().is_some() { "choix-intuition.bin" } else { "choix.bin" };
    crate::dossier_poids().join("poids-preentraines/jepa-connaissance").join(nom)
}

fn choix_appris() -> Option<&'static ChoixAppris> {
    static M: std::sync::OnceLock<Option<ChoixAppris>> = std::sync::OnceLock::new();
    if std::env::var_os("PIOUPIOU_SANS_CHOIX_APPRIS").is_some() {
        return None;
    }
    M.get_or_init(|| std::fs::read(chemin_choix()).ok().and_then(|o| ChoixAppris::lire(&o))).as_ref()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_les_options_en_lignes() {
        let q = lire("Quelle est la capitale de l'Italie ?\nA) Milan\nB) Rome\nC) Naples").unwrap();
        assert_eq!(q.tronc, "Quelle est la capitale de l'Italie ?");
        assert_eq!(q.options, vec![('A', "Milan".into()), ('B', "Rome".into()), ('C', "Naples".into())]);
        let q = lire("Which gas do plants take in?\n(A) oxygen\n(B) carbon dioxide").unwrap();
        assert_eq!(q.options.len(), 2);
    }

    #[test]
    fn lit_les_options_dans_le_fil() {
        let q = lire("Q: What is 6 times 7? Answer Choices: (A)42 (B)36 (C)48\nA: Among A through C, the answer is").unwrap();
        assert_eq!(q.tronc, "What is 6 times 7?");
        assert_eq!(q.options, vec![('A', "42".into()), ('B', "36".into()), ('C', "48".into())]);
    }

    #[test]
    fn pas_de_choix_sans_options() {
        assert!(lire("Écris un mail à Paul.").is_none());
        assert!(lire("A) une seule option").is_none());
        assert!(lire("Plan :\nA) acheter\nC) vendre").is_none());
        assert!(lire("A man walks into a bar.").is_none());
    }

    #[test]
    fn lit_une_question_fermee_sur_un_texte() {
        let (t, q, en) = oui_non("Text: The river crosses the old town and flows into the lake.\nQuestion: does the river flow into the sea?").unwrap();
        assert!(t.starts_with("The river"));
        assert_eq!(q, "does the river flow into the sea?");
        assert!(en);
        let (_, _, en) = oui_non("Texte : Le musée ouvre à dix heures tous les jours sauf le lundi.\nQuestion : est-ce que le musée ouvre le lundi ?").unwrap();
        assert!(!en);
        assert!(oui_non("Question: what time is it?").is_none());
        assert!(oui_non("Is the museum open on Mondays? Answer yes or no.").is_none());
    }

    /// Mes propres cas (jamais les questions d'un banc), dans les cinq langues.
    #[test]
    fn lit_les_classements_dans_cinq_langues() {
        let c = classement("Range cet e-mail dans une catégorie (devis, relance, livraison) : « Pouvez-vous m'envoyer un prix pour 40 chaises ? »").unwrap();
        assert_eq!(c.categories, vec!["devis", "relance", "livraison"]);
        assert!(c.texte.starts_with("Pouvez-vous"));
        assert_eq!(c.langue, "fr");
        let c = classement("Is this comment happy, angry or sad? \"I waited an hour and nobody called me back.\"").unwrap();
        assert_eq!(c.categories, vec!["happy", "angry", "sad"]);
        assert_eq!(c.langue, "en");
        let c = classement("Classify this ticket as bug or question: 'The export button does nothing when I click it.'").unwrap();
        assert_eq!(c.categories, vec!["bug", "question"]);
        let c = classement("¿Este comentario es alegre o triste? «Hoy nació mi sobrina y todos lloramos de felicidad.»").unwrap();
        assert_eq!(c.categories, vec!["alegre", "triste"]);
        assert_eq!(c.langue, "es");
        let c = classement("Classifica questo testo in una categoria (sport, cucina, viaggi): «Abbiamo visitato tre città in cinque giorni.»").unwrap();
        assert_eq!(c.categories, vec!["sport", "cucina", "viaggi"]);
        assert_eq!(c.langue, "it");
        let c = classement("Ist dieser Kommentar freundlich oder unfreundlich? «Danke für die schnelle Hilfe gestern Abend.»").unwrap();
        assert_eq!(c.categories, vec!["freundlich", "unfreundlich"]);
        assert_eq!(c.langue, "de");
    }

    #[test]
    fn pas_de_classement_sans_texte_ni_categories() {
        assert!(classement("Veux-tu du thé ou du café ?").is_none());
        assert!(classement("Range le dossier dans A ou B : vite, s'il te plaît, avant midi.").is_none());
        assert!(classement("Résume ce message : « Bonjour, la réunion de demain est déplacée à 15 h. »").is_none());
        // Un relevé, pas un classement : la parenthèse donne des exemples, pas des catégories.
        assert!(classement("Relève les noms (personnes, villes) de ce texte, un par ligne : Marie est partie de Lyon pour rejoindre Paul à Nantes.").is_none());
        assert!(classement("List the figures (prices, dates) in this message: The order of 12 chairs costs 480 euros and ships on 4 May.").is_none());
    }

    #[test]
    fn nombres_des_options() {
        assert_eq!(nombre("$\\quad 5.7$"), Some(5.7));
        assert_eq!(nombre("13"), Some(13.0));
        assert_eq!(nombre("Planetary days"), None);
        assert_eq!(nombre_rendu("300 ÷ 24 = 12.5\nAnswer: 12.5"), Some(12.5));
        assert_eq!(nombre_rendu("12 × 3 = 36"), Some(36.0));
    }
}
