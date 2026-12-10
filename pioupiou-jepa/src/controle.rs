// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Le contrôle des réponses (04/12, session « contrôle des réponses ») : la réponse est vérifiée avant de partir.
//! Une réponse douteuse est remplacée par une meilleure si on en trouve une ; sinon elle reste telle quelle.
//! Le contrôle ne fait jamais taire Pioupiou (cap de Tony : 0 silence, 0 abstention).
//!
//! 1. « Arnaque ou vrai <adresse> » : un verdict d'abord, sur le domaine de l'adresse (domaines officiels connus
//!    du JEPA sécurité), puis comment vérifier, puis la source en une ligne.
//! 2. Les extraits du web : seulement dans la langue de la question (ou l'autre de fr/en s'il n'y a rien d'autre),
//!    sans phrase criée en majuscules (les exemples d'arnaque cités), sans doublon ; une question « arnaque ou
//!    vrai ? », « vrai ou faux ? » reçoit son verdict en première ligne.
//! 3. `verifier`, à la sortie de `Assistant::repondre` : le type de la valeur (heure, date, nombre…) attendu par la
//!    question ; une réponse qui ne fait que reprendre un mot de la question ; un calcul absurde (× 1, une année
//!    multipliée) ; la source citée qui ne contient pas la valeur.

use crate::assistant::Reponse;
use crate::assistant::lecteur_texte as lt;
use crate::jepa_securite::liens;

/// Les réponses que le contrôle ne touche pas : écrits, code, commandes, refus et conseils de prudence.
fn hors_controle(action: &str) -> bool {
    ["ecrire.", "code.", "format.", "json", "securite.", "texte.traduire", "ecrire.traduire", "document.", "admin.", "image", "graine."].iter().any(|p| action.starts_with(p) || action.contains(p))
}

/// La question d'une demande : le nouveau message d'une conversation, sinon le premier paragraphe (le texte joint suit
/// une ligne vide). `None` pour une demande trop longue pour être une question.
fn question_de(demande: &str) -> Option<String> {
    let q = ["Nouveau message : ", "New message: "].iter().find_map(|m| demande.rsplit_once(m).map(|x| x.1)).unwrap_or_else(|| demande.split("\n\n").next().unwrap_or(demande)).trim();
    (q.split_whitespace().count() <= 40).then(|| q.to_string())
}

/// La valeur de la réponse : après « Réponse : » / « Answer: » (sans la source « [n] »), sinon la réponse entière si
/// elle est courte. (valeur, source citée, numéro de la ligne « Réponse »).
fn valeur(texte: &str) -> Option<(String, Option<String>, Option<usize>)> {
    let lignes: Vec<&str> = texte.lines().collect();
    let (v, k) = match lignes.iter().rposition(|l| ["Réponse :", "Réponse:", "Answer :", "Answer:"].iter().any(|m| l.trim_start().starts_with(m))) {
        Some(k) => (lignes[k].split_once(':').map_or("", |x| x.1).trim().to_string(), Some(k)),
        None if lignes.len() == 1 && texte.chars().count() <= 120 => (texte.trim().to_string(), None),
        None => return None,
    };
    let (v, cit) = match v.rfind(" [") {
        Some(i) if v.ends_with(']') && v[i + 2..v.len() - 1].chars().all(|c| c.is_ascii_digit()) => (v[..i].trim().to_string(), Some(v[i + 1..].to_string())),
        _ => (v, None),
    };
    Some((v.trim_end_matches('.').to_string(), cit, k))
}

/// Les morceaux (1 à 5 jetons, sans franchir un signe qui ferme) qui ont la forme voulue par le genre.
fn morceaux_du_genre(g: lt::Genre, t: &str) -> Vec<String> {
    let jt = lt::jetons(t);
    let mut v = Vec::new();
    let mut i = 0;
    while i < jt.len() {
        let mut pris = None;
        for n in (1..=5.min(jt.len() - i)).rev() {
            let m = &jt[i..i + n];
            if m.iter().skip(1).any(|j| j.sorte == lt::Sorte::Signe && !matches!(j.plat.as_str(), ":" | "%" | "€" | "$" | "£" | "," | ".")) {
                continue;
            }
            if lt::accord(g, lt::forme(m)) {
                pris = Some(n);
                break;
            }
        }
        match pris {
            Some(n) => {
                v.push(t[jt[i].debut..jt[i + n - 1].fin].to_string());
                i += n;
            }
            None => i += 1,
        }
    }
    v
}

fn plat(t: &str) -> String {
    lt::plat(t).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Le contrôle à la sortie : la réponse si elle est sûre ou si rien de mieux n'est trouvé, sinon la meilleure trouvée.
/// Ne renvoie jamais moins qu'une réponse.
pub fn verifier(demande: &str, r: Reponse) -> Reponse {
    if hors_controle(&r.action) || r.texte.trim().is_empty() {
        return r;
    }
    let Some(q) = question_de(demande) else { return r };
    let r = if est_actif(Controle::Valeur) { let a = r.clone(); let n = nombre_coupe(demande, r); crate::assistant::capteurs::controle("nombre_coupe", &a, &n); n } else { r };
    let r = if est_actif(Controle::Valeur) { let a = r.clone(); let n = valeur_reprise(demande, &q, r); crate::assistant::capteurs::controle("valeur_reprise", &a, &n); n } else { r };
    let r = if est_actif(Controle::Type) { let a = r.clone(); let n = type_attendu(demande, &q, r); crate::assistant::capteurs::controle("type_attendu", &a, &n); n } else { r };
    let r = if est_actif(Controle::Echo) { let a = r.clone(); let n = echo(demande, &q, r); crate::assistant::capteurs::controle("echo", &a, &n); n } else { r };
    let r = if est_actif(Controle::Calcul) { let a = r.clone(); let n = calcul_absurde(demande, &q, r); crate::assistant::capteurs::controle("calcul_absurde", &a, &n); n } else { r };
    let r = if est_actif(Controle::Sujet) { let a = r.clone(); let n = page_du_sujet(demande, &q, r); crate::assistant::capteurs::controle("page_du_sujet", &a, &n); n } else { r };
    let r = if est_actif(Controle::Source) { let a = r.clone(); let n = source_citee(demande, r); crate::assistant::capteurs::controle("source_citee", &a, &n); n } else { r };
    if est_actif(Controle::Verdict) { let a = r.clone(); let n = verdict_en_tete(demande, &q, r); crate::assistant::capteurs::controle("verdict_en_tete", &a, &n); n } else { r }
}

/// Chaque contrôle, avec son interrupteur (comme les liaisons de l'étoile).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Controle {
    /// « Arnaque ou vrai <adresse> » : le verdict sur le domaine.
    Adresse,
    /// Les extraits du web : langue de la question, sans rapport, criés, doublons.
    Extraits,
    /// Le verdict en première ligne d'une question qui demande de trancher.
    Verdict,
    /// Le type de valeur attendu (heure, date, nombre…).
    Type,
    /// Une réponse qui ne fait que reprendre un mot de la question.
    Echo,
    /// Un calcul absurde (× 1, une année multipliée).
    Calcul,
    /// La source citée contient la valeur.
    Source,
    /// La page citée parle bien de ce que la question nomme (pas d'une autre ville, d'un autre produit).
    Sujet,
    /// « oui » après une proposition : la proposition est faite.
    Oui,
    /// La réponse dans la langue de l'appli.
    Langue,
    /// « une version plus ferme », « plus court », « la mise en demeure » après un écrit : l'écrit repris et transformé.
    Suite,
    /// « 1 », « le 2 », « the second one » : l'élément de la dernière liste numérotée.
    Liste,
    /// La valeur du bon genre qu'une phrase rendue désigne, ou qu'on trouve dans la page citée.
    Valeur,
    /// Les directives de l'utilisateur (tutoiement, longueur, ton, langue, faits), à la sortie des réponses.
    Directives,
    /// Le rappel « D'après ce que tu m'as dit » : jamais pour une demande d'écrire, seulement une phrase de l'utilisateur.
    Rappel,
    /// « Merci ! », « Stp, », « Petite demande : »… retirés de la demande avant l'aiguilleur (08/12).
    Politesse,
    /// La politesse de la demande recopiée dans un écrit (« Merci d'avance. ») : la phrase entière retirée.
    Formules,
    /// Une recherche web demandée pour du code collé (« que fait ce code ? ») : le code est expliqué.
    WebVide,
    /// Les cases d'un modèle ([date], [montant], [client]…) remplies avec ce que dit la demande.
    Cases,
    /// L'explication d'un code nomme ce qu'il renvoie, affiche et répète (« renvoie round(ht * 0.2, 2) »).
    CodeDetail,
}

/// (contrôle, nom pour `PIOUPIOU_COUPER_CONTROLES`).
pub const CONTROLES: &[(Controle, &str)] = &[
    (Controle::Adresse, "adresse"),
    (Controle::Extraits, "extraits"),
    (Controle::Verdict, "verdict"),
    (Controle::Type, "type"),
    (Controle::Echo, "echo"),
    (Controle::Calcul, "calcul"),
    (Controle::Source, "source"),
    (Controle::Sujet, "sujet"),
    (Controle::Oui, "oui"),
    (Controle::Langue, "langue"),
    (Controle::Suite, "suite"),
    (Controle::Liste, "liste"),
    (Controle::Valeur, "valeur"),
    (Controle::Directives, "directives"),
    (Controle::Rappel, "rappel"),
    (Controle::Politesse, "politesse"),
    (Controle::Formules, "formules"),
    (Controle::WebVide, "web_vide"),
    (Controle::Cases, "cases"),
    (Controle::CodeDetail, "code_detail"),
];

fn bit_controle(c: Controle) -> u32 {
    1 << CONTROLES.iter().position(|x| x.0 == c).unwrap_or(0)
}

/// Les contrôles coupés : un bit levé = coupé. `u32::MAX` = pas encore lu dans l'environnement.
static COUPES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(u32::MAX);

fn coupes() -> u32 {
    use std::sync::atomic::Ordering;
    let v = COUPES.load(Ordering::Relaxed);
    if v != u32::MAX {
        return v;
    }
    // `PIOUPIOU_COUPER_CONTROLES=type,echo` : ces contrôles coupés au lancement (`tous` : tous).
    let lu = std::env::var("PIOUPIOU_COUPER_CONTROLES").unwrap_or_default().to_lowercase();
    let tous = lu.split([',', ' ']).any(|x| x.trim() == "tous");
    let b = CONTROLES.iter().filter(|(_, nom)| tous || lu.split([',', ' ']).any(|x| x.trim() == *nom)).fold(0, |b, (c, _)| b | bit_controle(*c));
    let _ = COUPES.compare_exchange(u32::MAX, b, Ordering::Relaxed, Ordering::Relaxed);
    COUPES.load(Ordering::Relaxed)
}

/// Rallume (`true`) ou coupe (`false`) un contrôle, à chaud.
pub fn activer(c: Controle, oui: bool) {
    let b = bit_controle(c);
    let v = coupes();
    COUPES.store(if oui { v & !b } else { v | b }, std::sync::atomic::Ordering::Relaxed);
}

/// Le contrôle est-il allumé ?
pub fn est_actif(c: Controle) -> bool {
    coupes() & bit_controle(c) == 0
}

/// L'état de chaque contrôle (nom, allumé ou non), pour l'afficher.
pub fn etat_des_controles() -> Vec<(&'static str, bool)> {
    CONTROLES.iter().map(|(c, nom)| (*nom, est_actif(*c))).collect()
}

/// La réponse commence-t-elle déjà par un verdict ?
fn commence_par_un_verdict(t: &str) -> bool {
    let b = t.trim_start().to_lowercase();
    ["oui", "non", "yes", "no", "vrai", "faux", "true", "false", "verdict", "arnaque", "scam", "douteux", "doubtful", "real", "plutôt", "probably", "probablement", "c'est vrai", "c'est faux", "il est vrai", "jamais", "never", "toujours", "always"]
        .iter()
        .any(|m| b.starts_with(m) && !b[m.len()..].starts_with(|c: char| c.is_alphanumeric()))
}

/// 5. Une question qui demande de trancher (« vrai ou faux », « arnaque ou pas », « oui ou non ») : la réponse commence
/// par un verdict, dans la langue de la question. D'abord la lecture oui / non du texte joint, sinon le verdict tiré de
/// la réponse elle-même ; la réponse suit le verdict.
fn verdict_en_tete(demande: &str, q: &str, r: Reponse) -> Reponse {
    // Un classement (« Categories: legitimate, phishing… ») ou une réponse en un ou deux mots (une étiquette) : pas de
    // verdict ajouté (mesuré le 04/12 : il se mettait devant les catégories).
    let b = bas(demande);
    let classement = ["categor", "catégor", "classe ", "classify", "classe ce", "range ce"].iter().any(|m| b.contains(m));
    if question_de_verdict(q).is_none() || commence_par_un_verdict(&r.texte) || classement || r.texte.split_whitespace().count() <= 2 {
        return r;
    }
    let v = lt::lire(demande).and_then(|(q2, t)| lt::oui_ou_non(&q2, &t)).or_else(|| verdict_tire(q, &[r.texte.as_str()], false));
    match v {
        Some(v) if !r.texte.starts_with(&v) => Reponse { texte: format!("{v}\n{}", r.texte), ..r },
        _ => r,
    }
}

/// 1. La valeur a-t-elle le type que la question attend (heure, date, nombre, montant, durée…) ? Sinon : un morceau du
/// bon type dans la réponse elle-même (« Départ : 10:40 [2] / Réponse : 10 »), puis l'hypothèse du lecteur de texte
/// si elle a le bon type ; sinon la réponse reste.
fn type_attendu(demande: &str, q: &str, r: Reponse) -> Reponse {
    let g = lt::genre(q);
    if !lt::genre_strict(g) {
        return r;
    }
    let Some((v, cit, k)) = valeur(&r.texte) else { return r };
    let source = cit.as_ref().map_or(String::new(), |c| format!(" {c}"));
    let pq = plat(q);
    let remplacer_valeur = |r: Reponse, m: &str| -> Reponse {
        match k {
            Some(k) => {
                let lignes: Vec<String> = r.texte.lines().enumerate().map(|(i, l)| if i == k { format!("{}: {m}{source}", l.split_once(':').map_or("Réponse ", |x| x.0)) } else { l.to_string() }).collect();
                Reponse { texte: lignes.join("\n"), ..r }
            }
            None => Reponse { texte: format!("{m}{source}"), ..r },
        }
    };
    let trouves = morceaux_du_genre(g, &v);
    if !trouves.is_empty() {
        // Une phrase entière rendue comme valeur (« le concert du 14 mars est reporté au samedi 23 mai 2026 ») :
        // la valeur du bon genre qu'elle désigne, pas la phrase (04/12, contrôle des réponses).
        if est_actif(Controle::Valeur) && v.split_whitespace().count() > 4 && !pages_jointes(demande).is_empty() && let Some(m) = valeur_designee(&v, &trouves, &pq) {
            return remplacer_valeur(r, &m);
        }
        return r;
    }
    // Un nombre à une question de quantité (nombre, montant, durée, pourcentage) : souvent calculé (« combien de plus »),
    // il reste ; seul un autre genre (heure, date…) donné par un simple nombre est repris (mesuré le 04/12 au banc public).
    if v.chars().any(|c| c.is_ascii_digit()) && matches!(g, lt::Genre::Nombre | lt::Genre::Montant | lt::Genre::Duree | lt::Genre::Pourcent | lt::Genre::Annee) {
        return r;
    }
    let pas_dans_la_question = |m: &String| !pq.contains(&plat(m));
    // Dans les autres lignes de la réponse, jamais dans une ligne de calcul.
    if let Some(k) = k
        && let Some(m) = r.texte.lines().enumerate().filter(|(i, l)| *i != k && !l.contains('=')).flat_map(|(_, l)| morceaux_du_genre(g, l)).find(pas_dans_la_question)
    {
        return remplacer_valeur(r, &m);
    }
    // Dans la page citée (sinon les pages jointes), la phrase la plus proche de la question qui a une valeur du bon genre.
    if est_actif(Controle::Valeur) && k.is_some() && let Some(m) = valeur_dans_les_pages(demande, cit.as_deref(), g, &pq) {
        return remplacer_valeur(r, &m);
    }
    // L'hypothèse du lecteur de texte, si elle a le bon type.
    if let Some(h) = lt::hypothese(demande).filter(|h| h.chars().count() <= 60 && morceaux_du_genre(g, &valeur(h).map_or_else(|| h.clone(), |x| x.0)).iter().any(pas_dans_la_question)) {
        return Reponse { action: "texte.question".into(), texte: h };
    }
    r
}

/// 2. Une réponse qui ne fait que reprendre un mot de la question (« Quel pays… ? » → « Pays. ») : le livre de culture,
/// s'il dit autre chose ; sinon la réponse reste.
fn echo(demande: &str, q: &str, r: Reponse) -> Reponse {
    let Some((v, _, _)) = valeur(&r.texte) else { return r };
    let pv = plat(&v);
    if pv.is_empty() || pv.split_whitespace().count() > 2 || pv.chars().any(|c| c.is_ascii_digit()) {
        return r;
    }
    // Seulement le nom qui suit le mot de question (« Quel pays… » → « Pays. ») : une réponse prise dans une liste
    // donnée par la question (« l'intrus : lundi, mars… » → « Mars. ») est juste (mesuré le 04/12 : 5 intrus perdus).
    let mots_q: Vec<String> = plat(q).split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).map(str::to_string).collect();
    const QUESTION: &[&str] = &["quel", "quelle", "quels", "quelles", "which", "what", "lequel", "laquelle"];
    const PASSER: &[&str] = &["est", "sont", "is", "are", "was", "the", "le", "la", "les", "l", "un", "une", "a", "an", "de", "du", "des", "of"];
    let categorie: Vec<&String> = mots_q
        .iter()
        .enumerate()
        .filter(|(_, m)| QUESTION.contains(&m.as_str()))
        .filter_map(|(i, _)| mots_q[i + 1..].iter().find(|m| !PASSER.contains(&m.as_str())))
        .collect();
    let racine = |m: &str| m.trim_end_matches('s').chars().take(6).collect::<String>();
    let reprend = pv.split_whitespace().count() == 1 && categorie.iter().any(|c| racine(c) == racine(&pv));
    if !reprend {
        return r;
    }
    let autre = |t: &String| {
        let p = plat(&valeur(t).map_or_else(|| t.clone(), |x| x.0));
        !p.is_empty() && p != pv
    };
    if let Some(t) = crate::faits::culture::repondre(demande).filter(autre) {
        return Reponse { action: "culture.hypothese".into(), texte: t };
    }
    if let Some(h) = lt::hypothese(demande).filter(autre) {
        return Reponse { action: "texte.question".into(), texte: h };
    }
    r
}

/// 3. Un calcul absurde à une question qui n'en demande pas (« 1 × 2030 = 2030 », une année multipliée) : le bon calcul
/// s'il se voit (deux années et une question d'âge ou de durée : leur écart), sinon le livre de culture ; sinon le
/// calcul reste tel quel. Jamais « je ne peux pas savoir » (refusé le 04/12 : compte comme une abstention).
fn calcul_absurde(demande: &str, q: &str, r: Reponse) -> Reponse {
    let premiere = r.texte.lines().next().unwrap_or("");
    let Some((gauche, _)) = premiere.split_once('=') else { return r };
    let nombres: Vec<f64> = gauche.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == ',')).filter_map(|n| n.replace(',', ".").parse().ok()).collect();
    let multiplie = gauche.contains('×') || gauche.contains('*') || gauche.contains('÷');
    let annee = |x: &f64| x.fract() == 0.0 && (1900.0..=2100.0).contains(x);
    let absurde = multiplie && nombres.len() == 2 && (nombres.contains(&1.0) || nombres.iter().any(annee));
    // Une vraie demande de calcul (« combien font », signes d'opération dans la question) garde son calcul.
    let calcul_demande = q.contains(['×', '*', '+', '÷', '=']) || ["combien font", "calcule", "what is ", "how much is "].iter().any(|m| q.to_lowercase().contains(m));
    if !absurde || calcul_demande {
        return r;
    }
    // Deux années dans la question et une question d'âge ou de durée : leur écart.
    let annees: Vec<i64> = q.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse::<i64>().ok()).filter(|n| (1900..=2100).contains(n)).collect();
    let duree = ["âge", "age", "ans", "years", "year", "depuis", "since", "combien de temps", "how long", "how old"].iter().any(|m| bas(q).contains(&format!(" {m}")));
    if annees.len() == 2 && duree {
        let (a, b) = (annees[0].min(annees[1]), annees[0].max(annees[1]));
        let en = crate::outils::anglais(q);
        let texte = if en { format!("{b} − {a} = {}\nAnswer: {}", b - a, b - a) } else { format!("{b} − {a} = {}\nRéponse : {}", b - a, b - a) };
        return Reponse { action: "calcul.probleme".into(), texte };
    }
    if let Some(t) = crate::faits::culture::repondre(demande).filter(|t| !t.contains('×')) {
        return Reponse { action: "culture.hypothese".into(), texte: t };
    }
    r
}

/// Les pages numérotées jointes (« [1] titre… ») : (numéro, texte de la page).
fn pages_jointes(demande: &str) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = Vec::new();
    for l in demande.lines() {
        let t = l.trim_start();
        if let Some(fin) = t.strip_prefix('[').and_then(|x| x.find(']')).filter(|f| *f > 0 && *f <= 3 && t[1..=*f].chars().all(|c| c.is_ascii_digit()))
            && t[1..=fin].parse::<u32>().is_ok()
        {
            v.push((format!("[{}]", &t[1..=fin]), t[fin + 2..].to_string()));
        } else if let Some(d) = v.last_mut() {
            d.1.push('\n');
            d.1.push_str(l);
        }
    }
    v
}

/// Les noms que la question donne (« Valombre », « Zéphyr Z9 », « Lena Moreau ») : mots à majuscule hors du premier, et
/// mots mêlant lettres et chiffres. En minuscules sans accents.
fn noms_de_la_question(q: &str) -> Vec<String> {
    const COURANTS: &[&str] = &["quel", "quelle", "quels", "quelles", "what", "which", "who", "when", "where", "how", "combien", "comment", "d'après", "according", "the", "le", "la", "les", "in", "on", "en", "à", "if", "i", "sundays", "saturdays", "mondays"];
    let mut v = Vec::new();
    for (i, m) in q.split(|c: char| c.is_whitespace() || matches!(c, ',' | '?' | '!' | '«' | '»' | '"' | '(' | ')' | '\'' | '’')).filter(|m| !m.is_empty()).enumerate() {
        let m = m.trim_matches(|c: char| !c.is_alphanumeric());
        let p = plat(m);
        let maj = i > 0 && m.chars().next().is_some_and(char::is_uppercase) && m.chars().count() >= 3;
        let mixte = m.chars().any(|c| c.is_ascii_digit()) && m.chars().any(char::is_alphabetic) && !m.contains(['h', ':']);
        if (maj || mixte) && !COURANTS.contains(&p.as_str()) && !v.contains(&p) {
            v.push(p);
        }
    }
    v
}

/// 5. La page citée doit parler de ce que la question nomme : une autre page qui en nomme davantage donne la valeur, prise
/// dans sa phrase la plus proche de la question, du type attendu (« le ticket de Valombre » cité depuis la page de
/// Montfleury → la page de Valombre). Seulement pour une question qui attend une valeur précise.
fn page_du_sujet(demande: &str, q: &str, r: Reponse) -> Reponse {
    let pages = pages_jointes(demande);
    if pages.len() < 2 {
        return r;
    }
    let g = lt::genre(q);
    if !lt::genre_strict(g) {
        return r;
    }
    let Some((_, Some(cit), Some(k))) = valeur(&r.texte) else { return r };
    // Une comparaison (« combien d'heures de plus que le Nova 5 ») porte sur plusieurs pages : rien à reprendre.
    if est_comparaison(q) {
        return r;
    }
    let noms = noms_de_la_question(q);
    if noms.is_empty() {
        return r;
    }
    let score = |p: &(String, String)| {
        let t = plat(&p.1);
        noms.iter().filter(|n| t.contains(n.as_str())).count()
    };
    let Some(citee) = pages.iter().find(|p| p.0 == cit) else { return r };
    let meilleur = pages.iter().map(score).max().unwrap_or(0);
    if score(citee) >= meilleur {
        return r;
    }
    let pq = plat(q);
    let mots: Vec<String> = pq.split(|c: char| !c.is_alphanumeric()).filter(|m| m.chars().count() >= 4).map(str::to_string).collect();
    // Les phrases des meilleures pages, de la plus proche de la question à la moins proche.
    let mut phrases: Vec<(usize, String, String)> = Vec::new();
    for p in pages.iter().filter(|p| score(p) == meilleur) {
        for ph in p.1.split(['.', ';', '\n']).skip(1) {
            let t = plat(ph);
            let proche = mots.iter().filter(|m| t.contains(m.as_str())).count();
            phrases.push((proche, ph.to_string(), p.0.clone()));
        }
    }
    phrases.sort_by_key(|x| std::cmp::Reverse(x.0));
    let Some((m, n)) = phrases.iter().filter(|x| x.0 > 0).find_map(|(_, ph, n)| morceaux_du_genre(g, ph).into_iter().find(|m| !pq.contains(&plat(m))).map(|m| (m, n.clone()))) else { return r };
    let lignes: Vec<String> = r.texte.lines().enumerate().map(|(i, l)| if i == k { format!("{}: {m} {n}", l.split_once(':').map_or("Réponse ", |x| x.0)) } else { l.to_string() }).collect();
    Reponse { texte: lignes.join("\n"), ..r }
}

/// 4. La source citée doit contenir la valeur : sinon la source qui la contient. Une valeur sans source, avec des pages
/// jointes : la page qui la contient, sinon celle qui reprend le plus de mots de la question.
fn source_citee(demande: &str, r: Reponse) -> Reponse {
    let pages = pages_jointes(demande);
    if pages.len() < 2 {
        return r;
    }
    let Some((v, cit, Some(k))) = valeur(&r.texte) else { return r };
    let pv = plat(&v);
    if pv.is_empty() {
        return r;
    }
    let contient = |p: &(String, String)| plat(&p.1).contains(&pv) || pv.split_whitespace().filter(|m| m.len() >= 2 && m.chars().any(|c| c.is_ascii_digit())).any(|m| plat(&p.1).contains(m));
    let bonne = match &cit {
        Some(c) if pages.iter().any(|p| &p.0 == c && contient(p)) => return r,
        _ => pages.iter().find(|p| contient(p)).map(|p| p.0.clone()),
    };
    let bonne = bonne.or_else(|| {
        if cit.is_some() {
            return None;
        }
        let q = question_de(demande).unwrap_or_default();
        let mots: Vec<String> = plat(&q).split_whitespace().filter(|m| m.len() >= 4).map(str::to_string).collect();
        pages.iter().max_by_key(|p| mots.iter().filter(|m| plat(&p.1).contains(m.as_str())).count()).map(|p| p.0.clone())
    });
    let Some(bonne) = bonne else { return r };
    let lignes: Vec<String> = r
        .texte
        .lines()
        .enumerate()
        .map(|(i, l)| {
            if i != k {
                return l.to_string();
            }
            match &cit {
                Some(c) => l.trim_end().strip_suffix(c.as_str()).map_or(l.to_string(), |x| format!("{}{bonne}", x)),
                None => format!("{} {bonne}", l.trim_end()),
            }
        })
        .collect();
    Reponse { texte: lignes.join("\n"), ..r }
}

/// Les langues où Pioupiou sait écrire ; l'indice 0 : la langue de l'appli n'est pas dite (bancs, jojo).
const LANGUES: &[&str] = &["", "fr", "en", "es", "de", "it"];
static LANGUE_APPLI: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// L'appli dit sa langue (« fr », « en »…), au démarrage et quand elle change : Pioupiou répond toujours dans cette
/// langue (04/12, Tony : « elle répond dans la langue de l'app »). Une langue qu'il ne sait pas écrire : l'anglais.
pub fn fixer_langue_appli(code: &str) {
    let c = code.trim().to_lowercase();
    let i = LANGUES.iter().position(|l| !l.is_empty() && c.starts_with(l)).unwrap_or(if c.is_empty() { 0 } else { 2 });
    LANGUE_APPLI.store(i as u8, std::sync::atomic::Ordering::Relaxed);
}

/// La langue de l'appli, si elle l'a dite.
pub fn langue_appli() -> Option<&'static str> {
    // La langue demandée dans les directives passe avant celle de l'appli.
    if let Some(l) = langue_des_directives() {
        return Some(l);
    }
    let i = LANGUE_APPLI.load(std::sync::atomic::Ordering::Relaxed) as usize;
    (i > 0).then(|| LANGUES[i.min(LANGUES.len() - 1)])
}

/// La réponse dans la langue de l'appli : chaque ligne écrite dans une autre langue est traduite. Le code, le JSON, une
/// traduction demandée, les adresses et la liste des sources restent tels quels. Sans langue dite : la réponse telle quelle.
pub fn dans_la_langue_de_l_appli(r: Reponse) -> Reponse {
    match langue_appli() {
        Some(cible) => dans_la_langue(r, cible),
        None => r,
    }
}

/// La réponse, ligne à ligne, dans la langue `cible`.
fn dans_la_langue(r: Reponse, cible: &str) -> Reponse {
    if !est_actif(Controle::Langue) || ["code", "json", "format", "traduire", "traduction"].iter().any(|m| r.action.contains(m)) {
        return r;
    }
    let mut dans_le_code = false;
    let lignes: Vec<String> = r
        .texte
        .lines()
        .map(|l| {
            if l.trim_start().starts_with("```") {
                dans_le_code = !dans_le_code;
                return l.to_string();
            }
            let source = l.trim_start().starts_with('[') && l.trim_start()[1..].starts_with(|c: char| c.is_ascii_digit());
            // Un lien markdown (« 1. [Écrire un e-mail](demande:Écris un e-mail à ) ») n'est jamais traduit : la traduction
            // le cassait (04/12, accueil de Pioupiou).
            if dans_le_code || source || l.contains("://") || l.contains("](") || l.split_whitespace().count() < 4 {
                return l.to_string();
            }
            let de = match langue(l) {
                "autre" => return l.to_string(),
                x => x,
            };
            if de == cible {
                return l.to_string();
            }
            crate::traduction::traduire_entre(l, de, cible).unwrap_or_else(|| l.to_string())
        })
        .collect();
    Reponse { texte: lignes.join("\n"), ..r }
}

/// Un écrit (mail, lettre, document…) rédigé dans une autre langue que celle de l'appli : à refaire.
pub fn a_refaire_dans_la_langue_de_l_appli(demande: &str, r: &Reponse) -> bool {
    let Some(cible) = langue_appli() else { return false };
    est_actif(Controle::Langue)
        && (["ecrire.", "document.", "courriel.", "texte.repondre"].iter().any(|p| r.action.starts_with(p)) || a_des_liens(&r.texte))
        && !r.action.contains("traduire")
        && langue(&sans_liens(&r.texte)) != cible
        && langue(demande) != cible
}

/// La langue de l'appli (ou des directives), si le contrôle « langue » est allumé.
pub fn langue_appli_dite() -> Option<&'static str> {
    if est_actif(Controle::Langue) { langue_appli() } else { None }
}

/// Une réponse avec des liens markdown (« [Écrire un e-mail](demande:…) ») : jamais traduite ligne à ligne, refaite
/// dans la langue de l'appli.
pub fn a_des_liens(t: &str) -> bool {
    t.contains("](")
}

fn sans_liens(t: &str) -> String {
    t.lines().filter(|l| !l.contains("](")).collect::<Vec<_>>().join("\n")
}

/// Une réponse refaite (avec liens) est bien dans la langue de l'appli.
pub fn liens_dans_la_langue_de_l_appli(r: &Reponse) -> bool {
    a_des_liens(&r.texte) && langue_appli().is_some_and(|c| langue(&sans_liens(&r.texte)) == c)
}

/// Le texte reprend-il les mots qui portent la demande (5 lettres ou plus, hors mots de consigne) ? La moitié au moins.
pub fn reprend_la_demande(demande: &str, texte: &str) -> bool {
    const CONSIGNE: &[&str] = &["ecrire", "ecris", "ecrivez", "redige", "rediger", "courriel", "message", "email", "write", "draft", "letter", "lettre"];
    let t = plat(texte);
    let mots: Vec<String> = plat(demande).split(|c: char| !c.is_alphanumeric()).filter(|m| m.chars().count() >= 5 && !CONSIGNE.contains(m)).map(str::to_string).collect();
    mots.is_empty() || mots.iter().filter(|m| t.contains(m.as_str())).count() * 2 >= mots.len()
}

/// Tout le texte traduit dans la langue de l'appli, depuis la langue du texte entier (les lignes courtes aussi : « Dear
/// Paul, » → « Cher Paul, »). Code, adresses et liste des sources restent tels quels.
pub fn traduire_tout(r: Reponse) -> Reponse {
    let Some(cible) = langue_appli() else { return r };
    let de = langue(&r.texte);
    if de == cible || de == "autre" {
        return dans_la_langue_de_l_appli(r);
    }
    let mut dans_le_code = false;
    let lignes: Vec<String> = r
        .texte
        .lines()
        .map(|l| {
            if l.trim_start().starts_with("```") {
                dans_le_code = !dans_le_code;
                return l.to_string();
            }
            let source = l.trim_start().starts_with('[') && l.trim_start()[1..].starts_with(|c: char| c.is_ascii_digit());
            if dans_le_code || source || l.contains("://") || l.contains("](") || !l.chars().any(char::is_alphabetic) {
                return l.to_string();
            }
            crate::traduction::traduire_entre(l, de, cible).unwrap_or_else(|| l.to_string())
        })
        .collect();
    Reponse { texte: lignes.join("\n"), ..r }
}

/// La demande traduite dans la langue de l'appli (`None` : pas de traduction possible).
pub fn demande_dans_la_langue_de_l_appli(demande: &str) -> Option<String> {
    let cible = langue_appli()?;
    let de = langue(demande);
    if de == cible || de == "autre" {
        return None;
    }
    crate::traduction::traduire_entre(demande, de, cible).filter(|t| !t.trim().is_empty())
}

/// « oui » / « ok » / « vas-y » tapé seul après une réponse de Pioupiou qui proposait une seule chose à faire (un lien
/// « [..](demande:X) », ou « cherche des infos sur X » entre guillemets) : la demande proposée, à faire tout de suite.
/// Jamais « Que voulez-vous faire avec « oui » ? » (cas réel de Tony, 04/12).
pub fn proposition_acceptee(demande: &str, conversation: Option<&str>) -> Option<String> {
    if !est_actif(Controle::Oui) {
        return None;
    }
    let t = plat(demande.trim().trim_end_matches(['.', '!', ' ']));
    if !["oui", "ok", "okay", "oui merci", "oui stp", "oui s il te plait", "oui s il vous plait", "vas y", "allez y", "d accord", "yes", "yes please", "go", "go ahead", "sure"].contains(&t.as_str()) {
        return None;
    }
    let c = conversation?;
    let avant = c.rsplit_once("\n\nNouveau message :").or_else(|| c.rsplit_once("\n\nNew message:")).map_or(c, |x| x.0);
    let dernier = avant.rsplit_once("\nAssistant :").or_else(|| avant.rsplit_once("\nAssistant:")).map(|x| x.1.trim())?;
    let liens: Vec<&str> = dernier.match_indices("(demande:").filter_map(|(i, _)| dernier[i + 9..].split_once(')').map(|x| x.0)).collect();
    if liens.len() == 1 {
        return Some(liens[0].trim().to_string());
    }
    if !liens.is_empty() {
        return None;
    }
    // Une seule proposition entre guillemets qui commence par un verbe de demande.
    const VERBES: &[&str] = &["cherche", "recherche", "écris", "ecris", "ouvre", "résume", "resume", "traduis", "search", "write", "open", "summarise", "summarize", "translate", "find"];
    let props: Vec<String> = dernier
        .split('«')
        .skip(1)
        .filter_map(|x| x.split_once('»').map(|y| y.0.trim().to_string()))
        .filter(|p| VERBES.iter().any(|v| p.to_lowercase().starts_with(v)))
        .collect();
    (props.len() == 1).then(|| props[0].clone())
}

/// La sorte de verdict qu'une question attend.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict {
    /// « Arnaque ou vrai ? », « est-ce fiable ? », « is this legit? ».
    Arnaque,
    /// « Vrai ou faux ? », « est-ce vrai que… ? », « is it true that… ? ».
    VraiFaux,
    /// « Oui ou non ? », « yes or no? ».
    OuiNon,
}

fn bas(t: &str) -> String {
    format!(" {} ", t.to_lowercase().replace('’', "'"))
}

/// La question demande-t-elle de trancher ?
pub fn question_de_verdict(demande: &str) -> Option<Verdict> {
    let b = bas(demande);
    const ARNAQUE: &[&str] = &[
        "arnaque", "escroquerie", "hameçonnage", "hameconnage", "phishing", "scam", "fraude", "fraud", "légitime", "legitime", "legit", "fiable", "trustworthy",
        "authentique", "genuine", "officiel ?", "official?", "official ?", "truffa", "estafa", "betrug",
    ];
    const VRAI: &[&str] = &[" vrai ou faux", " vrai ?", " faux ?", "est-ce vrai", "c'est vrai", "true or false", " is it true", " is that true", " true?", " real?", " real ?", " fake?", " fake ?", " mythe", " myth", " idée reçue"];
    if ARNAQUE.iter().any(|m| b.contains(m)) {
        return Some(Verdict::Arnaque);
    }
    if VRAI.iter().any(|m| b.contains(m)) {
        return Some(Verdict::VraiFaux);
    }
    [" oui ou non", " yes or no", " oui ou pas", " ja oder nein", " sì o no", " sí o no"].iter().any(|m| b.contains(m)).then_some(Verdict::OuiNon)
}

/// L'adresse (courriel, site, lien) d'une demande courte, s'il y en a une.
fn adresse(demande: &str) -> Option<String> {
    let separe = |c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '(' | ')' | '[' | ']' | '«' | '»' | '“' | '”' | '`' | '\'' | ',' | ';' | '|');
    demande.split(separe).map(|m| m.trim_matches(|c: char| matches!(c, '.' | '!' | '?' | ':' | '*' | '…'))).find(|m| {
        m.contains('.') && m.chars().any(char::is_alphabetic) && !m.chars().all(|c| c.is_ascii_digit() || c == '.') && liens::domaine_de(m).is_some_and(|h| h.contains('.') && h.rsplit('.').next().is_some_and(|f| f.chars().all(char::is_alphabetic)))
    }).map(str::to_string)
}

fn majuscule(m: &str) -> String {
    let mut c = m.chars();
    c.next().map_or_else(String::new, |p| p.to_uppercase().chain(c).collect())
}

/// « Arnaque ou vrai DoNotReply@onboarding.storedeveloper.microsoft.com » : le verdict sur le domaine, puis comment
/// vérifier, puis la source. Seulement sur une demande courte, sans message joint (un message reçu va au JEPA sécurité).
pub fn verdict_adresse(demande: &str) -> Option<Reponse> {
    if !est_actif(Controle::Adresse) {
        return None;
    }
    question_de_verdict(demande)?;
    if demande.trim().contains('\n') || demande.split_whitespace().count() > 25 {
        return None;
    }
    let a = adresse(demande)?;
    let h = liens::domaine_de(&a)?;
    let reste = demande.replace(&a, " ");
    let b = bas(&reste);
    let en = crate::outils::anglais(&reste) || [" scam", " legit", " real", " fake", " genuine", " trustworthy", " phishing"].iter().any(|m| b.contains(m)) && ![" arnaque", " vrai", " faux"].iter().any(|m| b.contains(m));
    // La langue de l'appli, si elle l'a dite, décide (Tony, 04/12).
    let en = langue_appli().map_or(en, |l| l != "fr");
    let texte = if let Some((nom, d)) = liens::officielle(&h) {
        let nom = if nom == "État" && en { "the government".to_string() } else { majuscule(nom) };
        let service = h.strip_suffix(&format!(".{d}")).filter(|s| !s.is_empty());
        if en {
            let service = service.map_or(String::new(), |s| format!(", its \"{s}\" service"));
            format!(
                "Real, very likely: \"{h}\" is an official {nom} domain ({d}){service}.\nHow to check: a sender's address can be forged, so open {d} yourself (don't click the link in the email) and see whether the message or the request shows up in your account; in the email's details, the headers should say \"SPF: pass\" and \"DKIM: pass\" for {d}. Never send a password or a code received by text in reply to an email.\nSource: official domains known to Pioupiou ({d})."
            )
        } else {
            let service = service.map_or(String::new(), |s| format!(", service « {s} »"));
            format!(
                "Vrai, très probablement : « {h} » est bien un domaine officiel de {nom} ({d}){service}.\nPour vérifier : l'adresse d'un expéditeur peut être imitée ; ouvrez vous-même {d} (sans cliquer sur le lien du mail) et regardez si le message ou la démarche apparaît dans votre compte ; dans les détails du mail, l'en-tête doit indiquer « SPF : pass » et « DKIM : pass » pour {d}. Ne donnez jamais de mot de passe ni de code reçu par SMS en réponse à un mail.\nSource : domaines officiels connus de Pioupiou ({d})."
            )
        }
    } else if let Some(avis) = liens::prevenir(&h, en) {
        let raison = avis.trim_start_matches("Attention : ").trim_start_matches("Careful: ");
        if en {
            format!("Scam, very likely: {raison}\nHow to check: look up the sender's official website yourself and compare the domain letter by letter; don't click, don't pay, don't log in from this message.\nSource: official domains known to Pioupiou.")
        } else {
            format!("Arnaque, très probablement : {raison}\nPour vérifier : cherchez vous-même le site officiel de l'expéditeur annoncé et comparez le domaine lettre à lettre ; ne cliquez pas, ne payez pas, ne vous connectez pas depuis ce message.\nSource : domaines officiels connus de Pioupiou.")
        }
    } else if en {
        format!("Doubtful: \"{h}\" is not the official domain of any brand or service I know; until you've checked it, treat the message as a possible scam.\nHow to check: look up the sender's official website yourself and compare the domain; be wary of urgency, payment or password requests.\nSource: official domains known to Pioupiou.")
    } else {
        format!("Douteux : « {h} » n'est le domaine officiel d'aucune marque ni d'aucun service que je connais ; tant que vous ne l'avez pas vérifié, traitez le message comme une arnaque possible.\nPour vérifier : cherchez vous-même le site officiel de l'expéditeur annoncé et comparez le domaine ; méfiez-vous d'une urgence, d'un paiement ou d'un mot de passe demandés.\nSource : domaines officiels connus de Pioupiou.")
    };
    Some(Reponse { action: "securite.verdict".into(), texte })
}

/// La langue d'un extrait (fr, en, es, de, it).
fn langue(t: &str) -> &'static str {
    // Turc (et autres) : des lettres que ni le français ni l'anglais n'écrivent.
    if t.chars().any(|c| matches!(c, 'ı' | 'ş' | 'ğ' | 'İ' | 'ő' | 'ű' | 'ą' | 'ę' | 'ł' | 'ř' | 'ž' | 'å' | 'ø')) || t.chars().any(|c| ('\u{0400}'..='\u{04FF}').contains(&c) || ('\u{0600}'..='\u{06FF}').contains(&c) || ('\u{3040}'..='\u{9FFF}').contains(&c)) {
        return "autre";
    }
    let l = crate::traduction::langue_du_texte(t);
    if l == "fr" || l == "en" {
        return l;
    }
    // « fr » / « en » non reconnus par le détecteur : l'avis de l'outil anglais.
    if crate::traduction::ni_francais_ni_anglais(t) { l } else if crate::outils::anglais(t) { "en" } else { "fr" }
}

/// Une phrase criée (« ALERTE WINDOWS : votre ordinateur est infecté ») : l'exemple d'arnaque cité par une page,
/// pas une réponse.
fn criee(t: &str) -> bool {
    let lettres: Vec<char> = t.chars().filter(|c| c.is_alphabetic()).collect();
    let grandes = lettres.iter().filter(|c| c.is_uppercase()).count();
    lettres.len() >= 8 && grandes * 3 >= lettres.len()
}

/// Les extraits gardés pour une réponse tirée du web : dans la langue de la question d'abord, sinon dans l'autre de
/// fr/en ; jamais dans une troisième langue, jamais criés. Si le tri ne laisse rien, les extraits d'avant restent
/// (jamais de silence).
pub fn trier_extraits(question: &str, points: Vec<(String, usize)>) -> Vec<(String, usize)> {
    if !est_actif(Controle::Extraits) {
        return points;
    }
    let lq = match langue_appli() {
        Some("fr") => "fr",
        Some(_) => "en",
        None => if crate::outils::anglais(question) { "en" } else { "fr" },
    };
    let propres: Vec<(String, usize)> = points.iter().filter(|(p, _)| !criee(p)).cloned().collect();
    let meme: Vec<(String, usize)> = propres.iter().filter(|(p, _)| langue(p) == lq).cloned().collect();
    let gardes = if !meme.is_empty() {
        meme
    } else {
        let fr_en: Vec<(String, usize)> = propres.into_iter().filter(|(p, _)| matches!(langue(p), "fr" | "en")).collect();
        if fr_en.is_empty() { points.clone() } else { fr_en }
    };
    // Sans rapport : ni l'extrait ni un autre extrait de sa page ne reprend un mot de la question (4 lettres ou plus),
    // quand d'autres pages en reprennent (« Le magasin sera fermé » reste : sa page parle de la boulangerie).
    let mots_q: Vec<String> = plat(question).split(|c: char| !c.is_alphanumeric()).filter(|m| m.chars().count() >= 4).map(str::to_string).collect();
    let a_rapport = |p: &str| {
        let pp = plat(p);
        mots_q.iter().any(|m| pp.contains(m.as_str()))
    };
    let pages_liees: Vec<usize> = gardes.iter().filter(|(p, _)| a_rapport(p)).map(|(_, n)| *n).collect();
    let gardes = if pages_liees.is_empty() { gardes } else { gardes.into_iter().filter(|(_, n)| pages_liees.contains(n)).collect() };
    // Doublons : mêmes mots à 80 % ou plus qu'un extrait déjà gardé.
    let mots = |p: &str| -> std::collections::HashSet<String> { plat(p).split(|c: char| !c.is_alphanumeric()).filter(|m| m.chars().count() >= 3).map(str::to_string).collect() };
    let mut uniques: Vec<(String, usize)> = Vec::new();
    for (p, n) in gardes {
        let a = mots(&p);
        let double = uniques.iter().any(|(u, _)| {
            let b = mots(u);
            let commun = a.intersection(&b).count();
            commun * 5 >= a.len().max(b.len()) * 4 && commun > 0
        });
        if !double {
            uniques.push((p, n));
        }
    }
    if uniques.is_empty() { points } else { uniques }
}

/// Le verdict d'une question « arnaque ou vrai ? » / « vrai ou faux ? », tiré des extraits : la première ligne de la
/// réponse. Toujours un verdict quand la question en demande un (le plus probable, même incertain).
pub fn verdict_des_extraits(question: &str, extraits: &[&str]) -> Option<String> {
    verdict_tire(question, extraits, true)
}

/// Le verdict tiré d'un texte ; `sources` : il vient de pages trouvées (« d'après les sources »).
fn verdict_tire(question: &str, extraits: &[&str], sources: bool) -> Option<String> {
    if !est_actif(Controle::Verdict) {
        return None;
    }
    let sorte = question_de_verdict(question)?;
    let en = langue_appli().map_or_else(|| crate::outils::anglais(question), |l| l != "fr");
    let tout = bas(&extraits.join(" "));
    let compte = |l: &[&str]| l.iter().map(|m| tout.matches(m).count()).sum::<usize>();
    let (oui, non) = match sorte {
        Verdict::Arnaque => {
            let rassure = compte(&["pas une arnaque", "pas d'arnaque", "not a scam", "isn't a scam", "is not a scam", "n'est pas un faux"]);
            let arnaque = compte(&["arnaque", "scam", "phishing", "hameçonnage", "frauduleu", "fraud", "escroquer", "usurp", "faux message", "fake", "piège"]).saturating_sub(rassure);
            (compte(&["officiel", "official", "légitime", "legitimate", "authentique", "genuine", "vérifié", "verified"]) + 2 * rassure, arnaque)
        }
        Verdict::VraiFaux => {
            let faux = compte(&[" faux", " false", "mythe", "myth", "idée reçue", "misconception", "hoax", "intox", "inexact", " wrong", "n'est pas vrai", "not true"]);
            let vrai = compte(&[" vrai", " true", " exact", "confirmé", "confirmed", " correct", "en effet", "indeed"]).saturating_sub(compte(&["n'est pas vrai", "not true"]));
            (vrai, faux)
        }
        Verdict::OuiNon => {
            let non = compte(&[" non", " no ", " pas ", " not ", " jamais", " never", "n't"]);
            (compte(&[" oui", " yes", " bien sûr", " of course", " en effet", " indeed"]), non)
        }
    };
    let v: String = match (sorte, oui.cmp(&non), en) {
        (Verdict::Arnaque, std::cmp::Ordering::Greater, false) => "Verdict : plutôt vrai, d'après les sources (vérifiez quand même l'adresse de l'expéditeur).".into(),
        (Verdict::Arnaque, std::cmp::Ordering::Greater, true) => "Verdict: probably genuine, according to the sources (still check the sender's address).".into(),
        (Verdict::Arnaque, std::cmp::Ordering::Less, false) => "Verdict : arnaque probable, d'après les sources.".into(),
        (Verdict::Arnaque, std::cmp::Ordering::Less, true) => "Verdict: probably a scam, according to the sources.".into(),
        (Verdict::Arnaque, _, false) => "Verdict : douteux, les sources ne tranchent pas ; traitez-le comme une arnaque possible tant que ce n'est pas vérifié.".into(),
        (Verdict::Arnaque, _, true) => "Verdict: doubtful, the sources don't settle it; treat it as a possible scam until checked.".into(),
        (Verdict::VraiFaux, std::cmp::Ordering::Less, false) => "Verdict : plutôt faux, d'après les sources.".into(),
        (Verdict::VraiFaux, std::cmp::Ordering::Less, true) => "Verdict: probably false, according to the sources.".into(),
        (Verdict::VraiFaux, _, false) => "Verdict : plutôt vrai, d'après les sources.".into(),
        (Verdict::VraiFaux, _, true) => "Verdict: probably true, according to the sources.".into(),
        (Verdict::OuiNon, std::cmp::Ordering::Less, false) => "Verdict : plutôt non, d'après les sources.".into(),
        (Verdict::OuiNon, std::cmp::Ordering::Less, true) => "Verdict: probably no, according to the sources.".into(),
        (Verdict::OuiNon, _, false) => "Verdict : plutôt oui, d'après les sources.".into(),
        (Verdict::OuiNon, _, true) => "Verdict: probably yes, according to the sources.".into(),
    };
    Some(if sources { v } else { v.replace(", d'après les sources", "").replace(", according to the sources", "").replace(" d'après les sources", "") })
}

/// Ce qu'on fait d'un écrit de la réponse précédente (« une version plus ferme », « plus court », « la mise en demeure »).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Retouche {
    Ferme,
    Court,
    Poli,
    MiseEnDemeure,
    Traduire(&'static str),
}

/// La suite d'un écrit : soit le texte transformé, soit une nouvelle demande à faire (la mise en demeure, avec les faits
/// de l'e-mail).
#[derive(Clone, Debug, PartialEq)]
pub enum Suite {
    Texte(Reponse),
    /// Un modèle de courrier à remplir (`modele`, la demande qui porte les faits), puis les cases à compléter
    /// (« [motif] » → « la facture du 15 octobre »).
    Modele { modele: &'static str, demande: String, cases: Vec<(String, String)> },
}

/// Le dernier message de l'assistant et les messages de l'utilisateur, tirés de la conversation.
fn dernier_assistant(conversation: &str) -> Option<(String, String)> {
    let avant = conversation.rsplit_once("\n\nNouveau message :").or_else(|| conversation.rsplit_once("\n\nNew message:")).map_or(conversation, |x| x.0);
    let dernier = avant.rsplit_once("\nAssistant :").or_else(|| avant.rsplit_once("\nAssistant:")).map(|x| x.1.trim().to_string())?;
    let utilisateur: Vec<&str> = avant.lines().filter_map(|l| l.strip_prefix("Utilisateur :").or_else(|| l.strip_prefix("User:"))).collect();
    Some((dernier, utilisateur.join("\n")))
}

/// L'écrit sans la liste de propositions qui le suit (« Je peux aussi : 1. … »), et ces propositions.
fn ecrit_et_propositions(t: &str) -> (String, Vec<String>) {
    const TETES: &[&str] = &["je peux aussi", "je peux egalement", "voulez-vous que je", "veux-tu que je", "i can also", "would you like me to", "do you want me to"];
    let lignes: Vec<&str> = t.lines().collect();
    let Some(k) = lignes.iter().position(|l| TETES.iter().any(|m| plat(l).starts_with(m))) else { return (t.trim().to_string(), Vec::new()) };
    let props = lignes[k + 1..]
        .iter()
        .filter_map(|l| {
            let l = l.trim().trim_start_matches(['-', '*', '•']).trim();
            let l = l.split_once(". ").filter(|x| x.0.chars().all(|c| c.is_ascii_digit()) && !x.0.is_empty()).map_or(l, |x| x.1);
            let l = l.trim().trim_end_matches([';', '.', ',', ' ']);
            (!l.is_empty()).then(|| l.to_string())
        })
        .collect();
    (lignes[..k].join("\n").trim().to_string(), props)
}

/// Un écrit : une formule d'appel (ou un objet) et au moins trois lignes.
fn est_un_ecrit(t: &str) -> bool {
    const APPELS: &[&str] = &["bonjour", "madame", "monsieur", "cher ", "chere ", "salut", "hello", "hi ", "dear ", "objet", "subject", "**objet", "**subject"];
    t.lines().filter(|l| !l.trim().is_empty()).count() >= 3 && t.lines().any(|l| APPELS.iter().any(|a| plat(l.trim()).starts_with(a)))
}

fn mots_de(t: &str) -> String {
    format!(" {} ", plat(t).split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).collect::<Vec<_>>().join(" "))
}

/// La retouche demandée (en fr et en en).
fn retouche_demandee(demande: &str) -> Option<Retouche> {
    let m = mots_de(demande);
    let a = |l: &[&str]| l.iter().any(|x| m.contains(&format!(" {x} ")));
    if a(&["mise en demeure", "formal notice", "demand letter", "final demand", "final notice", "letter of demand"]) {
        return Some(Retouche::MiseEnDemeure);
    }
    if a(&["traduis", "traduire", "traduit", "translate", "translation", "traduction"]) || (a(&["en", "in", "into"]) && a(&["anglais", "english", "francais", "french", "espagnol", "spanish", "allemand", "german", "italien", "italian"]) && m.split_whitespace().count() <= 5) {
        const LANGUES: &[(&str, &str)] = &[("anglais", "en"), ("english", "en"), ("francais", "fr"), ("french", "fr"), ("espagnol", "es"), ("spanish", "es"), ("allemand", "de"), ("german", "de"), ("italien", "it"), ("italian", "it")];
        return Some(Retouche::Traduire(LANGUES.iter().find(|(x, _)| m.contains(&format!(" {x} "))).map_or("", |x| x.1)));
    }
    if a(&["ferme", "firmer", "firm", "sec", "strict", "stricter", "sterner", "insistant", "dur", "severe", "assertive", "more direct", "plus direct"]) {
        return Some(Retouche::Ferme);
    }
    if a(&["court", "courte", "courts", "raccourcis", "raccourcir", "raccourci", "bref", "breve", "concis", "concise", "condense", "shorter", "short", "briefer", "brief", "shorten"]) {
        return Some(Retouche::Court);
    }
    if a(&["poli", "polie", "courtois", "courtoise", "aimable", "gentil", "doux", "douce", "chaleureux", "polite", "politer", "softer", "friendlier", "kinder", "courteous", "warmer", "nicer"]) {
        return Some(Retouche::Poli);
    }
    None
}

/// La demande parle de l'écrit qui précède : elle reprend une proposition de la réponse précédente, ou elle est courte et
/// ne demande qu'une retouche (« plus court », « une version plus ferme », « traduis-le »).
pub fn suite_d_un_ecrit(demande: &str, conversation: Option<&str>) -> Option<Suite> {
    if !est_actif(Controle::Suite) {
        return None;
    }
    let (dernier, utilisateur) = dernier_assistant(conversation?)?;
    let (ecrit, props) = ecrit_et_propositions(&dernier);
    if !est_un_ecrit(&ecrit) {
        return None;
    }
    let d = plat(demande.trim().trim_end_matches(['.', '!', '?', ' ']));
    let proposee = props.iter().any(|p| plat(p) == d);
    if !proposee && (demande.split_whitespace().count() > 10 || demande.contains(':') || demande.contains('\n')) {
        return None;
    }
    let r = retouche_demandee(demande)?;
    let en = langue(&ecrit) == "en";
    if r == Retouche::MiseEnDemeure {
        let (demande, cases) = demande_de_mise_en_demeure(&format!("{utilisateur}\n{ecrit}"), en);
        return Some(Suite::Modele { modele: "admin.mise_en_demeure", demande, cases });
    }
    let texte = match r {
        Retouche::Ferme => plus_ferme(&ecrit, en),
        Retouche::Court => plus_court(&ecrit),
        Retouche::Poli => plus_poli(&ecrit, en),
        Retouche::Traduire(vers) => {
            let de = if en { "en" } else { "fr" };
            let vers = if vers.is_empty() { if en { "fr" } else { "en" } } else { vers };
            if vers == de {
                ecrit.clone()
            } else {
                let lignes: Vec<String> = ecrit
                    .lines()
                    .map(|l| {
                        if !l.chars().any(char::is_alphabetic) {
                            return l.to_string();
                        }
                        // Le gras et les puces restent hors de la traduction.
                        let corps = l.trim_start_matches([' ', '-', '*']).trim_end_matches(['*', ' ']);
                        let (debut, fin) = (&l[..l.len() - l.trim_start_matches([' ', '-', '*']).len()], &l[l.trim_end_matches(['*', ' ']).len()..]);
                        crate::traduction::traduire_entre(corps, de, vers).map_or_else(|| l.to_string(), |t| format!("{debut}{}{fin}", t.trim()))
                    })
                    .collect();
                return Some(Suite::Texte(Reponse { action: "ecrire.traduire".into(), texte: lignes.join("\n") }));
            }
        }
        Retouche::MiseEnDemeure => unreachable!(),
    };
    Some(Suite::Texte(Reponse { action: "ecrire.email".into(), texte }))
}

/// Remplace dans une ligne, sans tenir compte de la casse de la première lettre.
fn remplacer(l: &str, de: &str, par: &str) -> String {
    let mut o = l.replace(de, par);
    let mut c = de.chars();
    if let Some(p) = c.next() {
        let maj: String = p.to_uppercase().chain(c.clone()).collect();
        let min: String = p.to_lowercase().chain(c).collect();
        let mut pc = par.chars();
        let par_maj: String = pc.next().map(|x| x.to_uppercase().chain(pc.clone()).collect()).unwrap_or_default();
        o = o.replace(&maj, &par_maj).replace(&min, par);
    }
    o
}

/// Nettoie une ligne après des retraits : espaces doublés, majuscule en tête.
fn propre(l: &str) -> String {
    let mut o = l.split(' ').filter(|m| !m.is_empty()).collect::<Vec<_>>().join(" ");
    if l.starts_with(' ') && o.starts_with("- ") {
        o = format!(" {o}");
    }
    let mut c = o.chars();
    match c.next() {
        Some(p) if p.is_lowercase() => p.to_uppercase().chain(c).collect(),
        _ => o,
    }
}

fn est_formule_de_fin(l: &str) -> bool {
    const FINS: &[&str] = &["cordialement", "bien cordialement", "bien a vous", "salutations", "veuillez agreer", "je vous prie d agreer", "regards", "kind regards", "best regards", "best", "sincerely", "yours sincerely", "yours faithfully", "thanks", "many thanks", "merci", "bonne journee", "a bientot"];
    let p = mots_de(l);
    let p = p.trim();
    FINS.iter().any(|f| p == *f || p.starts_with(&format!("{f} ")))
}

fn est_remplissage(l: &str) -> bool {
    const VIDES: &[&str] = &["je reste a votre disposition", "n hesitez pas", "je vous remercie de traiter ma demande", "please let me know if you have any questions", "feel free to", "don t hesitate", "do not hesitate", "i remain at your disposal", "thank you in advance for your reply"];
    let p = mots_de(l);
    VIDES.iter().any(|v| p.trim_start().starts_with(v))
}

/// Retire de la ligne les phrases de remplissage (« Je reste à votre disposition… »).
fn sans_remplissage(l: &str) -> String {
    phrases(l).into_iter().filter(|p| !est_remplissage(p)).collect::<Vec<_>>().join(" ")
}

fn phrases(l: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut cur = String::new();
    let cs: Vec<char> = l.chars().collect();
    for (i, &c) in cs.iter().enumerate() {
        cur.push(c);
        if matches!(c, '.' | '!' | '?') && cs.get(i + 1).is_none_or(|n| *n == ' ') {
            v.push(cur.trim().to_string());
            cur.clear();
        }
    }
    if !cur.trim().is_empty() {
        v.push(cur.trim().to_string());
    }
    v
}

/// Position de la formule de fin (ou la fin du texte).
fn fin_du_corps(lignes: &[String]) -> usize {
    lignes.iter().rposition(|l| est_formule_de_fin(l)).unwrap_or(lignes.len())
}

fn parle_d_argent(t: &str) -> bool {
    let m = mots_de(t);
    t.contains('€') || t.contains('$') || t.contains('£') || ["facture", "reglement", "paiement", "payer", "somme", "montant", "invoice", "payment", "amount", "pay", "euros"].iter().any(|x| m.contains(&format!(" {x} ")))
}

fn inserer_avant_la_fin(lignes: &mut Vec<String>, para: &str) {
    let k = fin_du_corps(lignes);
    // Après la dernière ligne pleine du corps, une ligne vide puis le paragraphe.
    let mut j = k;
    while j > 0 && lignes[j - 1].trim().is_empty() {
        j -= 1;
    }
    lignes.insert(j, String::new());
    lignes.insert(j + 1, para.to_string());
}

/// Une version plus ferme : sans les précautions (« Sauf erreur de ma part », « Je me permets »), sans remplissage, avec
/// une demande datée et la suite annoncée.
fn plus_ferme(t: &str, en: bool) -> String {
    const FR: &[(&str, &str)] = &[
        ("Sauf erreur de ma part, ", ""),
        ("sauf erreur de ma part", ""),
        ("Je me permets de vous relancer", "Je vous relance"),
        ("Je me permets de vous écrire", "Je vous écris"),
        ("Je me permets de vous rappeler", "Je vous rappelle"),
        ("Je me permets de ", "Je tiens à "),
        ("pas encore parvenu", "toujours pas parvenu"),
        ("pas encore été", "toujours pas été"),
        ("n'est pas encore", "n'est toujours pas"),
        ("Petit rappel", "Relance"),
        ("Rappel", "Relance"),
        ("Je vous serais reconnaissant de", "Je vous demande de"),
        ("Je vous serais reconnaissante de", "Je vous demande de"),
        ("Pourriez-vous", "Je vous demande de"),
    ];
    const EN: &[(&str, &str)] = &[
        ("Unless I am mistaken, ", ""),
        ("unless I am mistaken", ""),
        ("I hope this email finds you well. ", ""),
        ("I hope you are well. ", ""),
        ("Just a friendly reminder", "This is a reminder"),
        ("a friendly reminder", "a reminder"),
        ("Friendly reminder", "Reminder"),
        ("I would be grateful if you could", "I ask that you"),
        ("Could you please", "Please"),
        ("not yet been", "still not been"),
        ("has not yet", "has still not"),
    ];
    let mut lignes: Vec<String> = t
        .lines()
        .map(|l| {
            let mut l = l.to_string();
            for (de, par) in if en { EN } else { FR } {
                l = remplacer(&l, de, par);
            }
            let l = sans_remplissage(&l);
            propre_garde_balises(&l)
        })
        .collect();
    // Les lignes vidées par les retraits disparaissent (une seule ligne vide entre deux paragraphes).
    lignes.dedup_by(|b, a| a.trim().is_empty() && b.trim().is_empty());
    let deja = mots_de(t);
    let para = match (en, parle_d_argent(t)) {
        (false, true) => "Je vous demande de procéder au règlement sous huit jours à compter de ce message. À défaut, je me verrai contraint d'engager une procédure de recouvrement.",
        (false, false) => "Je vous demande une réponse sous huit jours. À défaut, je serai contraint de donner suite par d'autres moyens.",
        (true, true) => "I ask that you settle this amount within eight days of this message. Failing that, I will have to start recovery proceedings.",
        (true, false) => "I ask for your reply within eight days. Failing that, I will have to take further action.",
    };
    if !deja.contains(" huit jours ") && !deja.contains(" eight days ") {
        inserer_avant_la_fin(&mut lignes, para);
    }
    lignes.dedup_by(|b, a| a.trim().is_empty() && b.trim().is_empty());
    lignes.join("\n").trim().to_string()
}

/// `propre`, sans toucher aux lignes de titre en gras (« **Objet : … ** ») ni aux listes.
fn propre_garde_balises(l: &str) -> String {
    if l.trim_start().starts_with("**") || l.trim_start().starts_with("- ") || l.trim_start().starts_with("* ") {
        return l.split(' ').filter(|m| !m.is_empty()).collect::<Vec<_>>().join(" ");
    }
    propre(l)
}

/// Une version plus courte : l'objet, l'appel, la phrase qui porte les faits, les demandes, la fin.
fn plus_court(t: &str) -> String {
    let lignes: Vec<String> = t.lines().map(str::to_string).collect();
    let fin = fin_du_corps(&lignes);
    let debut = lignes.iter().position(|l| {
        let p = plat(l.trim().trim_start_matches('*'));
        ["bonjour", "madame", "monsieur", "cher", "chere", "salut", "hello", "hi", "dear"].iter().any(|a| p.starts_with(a))
    });
    let corps_de = debut.map_or(0, |k| k + 1);
    let tete: Vec<String> = lignes[..corps_de.min(fin)].to_vec();
    let corps = &lignes[corps_de.min(fin)..fin];
    let texte_corps = corps.join(" ");
    let toutes: Vec<String> = corps.iter().filter(|l| !l.trim_start().starts_with("- ") && !l.trim_start().starts_with("* ")).flat_map(|l| phrases(l)).filter(|p| !est_remplissage(p)).collect();
    let chiffre = |p: &str| p.chars().any(|c| c.is_ascii_digit());
    let demande = |p: &str| {
        let m = mots_de(p);
        [" demande ", " merci de ", " je vous prie ", " a defaut ", " ask ", " please ", " failing that ", " would be grateful "].iter().any(|x| m.contains(x))
    };
    let mut garde: Vec<String> = Vec::new();
    if let Some(p) = toutes.iter().find(|p| chiffre(p)).or_else(|| toutes.first()) {
        garde.push(p.clone());
    }
    for p in toutes.iter().filter(|p| demande(p)) {
        if !garde.contains(p) {
            garde.push(p.clone());
        }
    }
    // Rien de plus court à faire : la première phrase de chaque paragraphe.
    if garde.join(" ").len() + 20 >= texte_corps.len() {
        garde = corps.iter().filter(|l| !l.trim().is_empty()).filter_map(|l| phrases(l).into_iter().next()).take(2).collect();
    }
    let mut o = tete;
    o.push(String::new());
    o.push(garde.join(" "));
    o.push(String::new());
    o.extend(lignes[fin..].iter().cloned());
    let mut o: Vec<String> = o;
    o.dedup_by(|b, a| a.trim().is_empty() && b.trim().is_empty());
    o.join("\n").trim().to_string()
}

/// Une version plus polie : une phrase d'accueil, les demandes adoucies, sans menace, un remerciement.
fn plus_poli(t: &str, en: bool) -> String {
    const FR: &[(&str, &str)] = &[
        ("Je vous demande de", "Je vous serais reconnaissant de"),
        ("Je vous relance", "Je me permets de vous relancer"),
        ("Je vous rappelle", "Je me permets de vous rappeler"),
        ("Merci de ", "Pourriez-vous "),
    ];
    const EN: &[(&str, &str)] = &[("I ask that you", "I would be grateful if you could"), ("I am writing again", "I am writing to follow up")];
    let menace = |p: &str| {
        let m = mots_de(p);
        [" a defaut ", " faute de ", " sinon ", " failing that ", " otherwise "].iter().any(|x| m.contains(x))
    };
    let mut lignes: Vec<String> = t
        .lines()
        .map(|l| {
            let mut l = l.to_string();
            for (de, par) in if en { EN } else { FR } {
                l = remplacer(&l, de, par);
            }
            if l.trim_start().starts_with("**") || l.trim_start().starts_with("- ") {
                return l;
            }
            phrases(&l).into_iter().filter(|p| !menace(p)).collect::<Vec<_>>().join(" ")
        })
        .collect();
    if let Some(k) = lignes.iter().position(|l| {
        let p = plat(l.trim());
        ["bonjour", "madame", "cher", "chere", "hello", "hi", "dear"].iter().any(|a| p.starts_with(a))
    }) {
        lignes.insert(k + 1, String::new());
        lignes.insert(k + 2, (if en { "I hope you are well." } else { "J'espère que vous allez bien." }).to_string());
    }
    let m = mots_de(t);
    if ![" merci ", " remercie ", " thank ", " thanks "].iter().any(|x| m.contains(x)) {
        inserer_avant_la_fin(&mut lignes, if en { "Thank you in advance for your help." } else { "Je vous remercie par avance de votre retour." });
    }
    for l in lignes.iter_mut() {
        if mots_de(l).trim() == "cordialement" {
            *l = l.replace("Cordialement", "Bien cordialement");
        } else if mots_de(l).trim() == "regards" {
            *l = l.replace("Regards", "Kind regards");
        }
    }
    lignes.dedup_by(|b, a| a.trim().is_empty() && b.trim().is_empty());
    lignes.join("\n").trim().to_string()
}

const MOIS_FR: &[&str] = &["janvier", "février", "fevrier", "mars", "avril", "mai", "juin", "juillet", "août", "aout", "septembre", "octobre", "novembre", "décembre", "decembre"];
const MOIS_EN: &[&str] = &["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];

/// Le montant (« 1 200 € », « 1200 euros », « $1,200 »), la date et le numéro de facture d'un écrit.
fn faits_d_une_facture(t: &str) -> (Option<String>, Option<String>, Option<String>) {
    let mots: Vec<&str> = t.split_whitespace().collect();
    let mut montant = None;
    for (i, m) in mots.iter().enumerate() {
        let n = m.trim_matches(|c: char| matches!(c, ',' | '.' | '(' | ')' | ';' | ':' | '*'));
        let devise = |x: &str| x.starts_with('€') || plat(x).starts_with("euro") || x.starts_with("EUR");
        if n.starts_with(['$', '£']) && n[1..].starts_with(|c: char| c.is_ascii_digit()) {
            montant = Some(n.to_string());
            break;
        }
        if n.ends_with('€') && n.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            montant = Some(n.replace('€', " €"));
            break;
        }
        if n.chars().all(|c| c.is_ascii_digit() || c == ',' || c == '.' || c == '\u{a0}' || c == '\u{202f}') && n.chars().any(|c| c.is_ascii_digit()) && mots.get(i + 1).is_some_and(|x| devise(x)) {
            // « 1 200 € » : le groupe de milliers d'avant.
            let avant = i.checked_sub(1).map(|j| mots[j].trim_start_matches(|c: char| !c.is_ascii_digit())).filter(|x| !x.is_empty() && x.len() <= 3 && x.chars().all(|c| c.is_ascii_digit()));
            montant = Some(format!("{}{n} €", avant.map_or(String::new(), |a| format!("{a} "))));
            break;
        }
    }
    let mut date = None;
    for (i, m) in mots.iter().enumerate() {
        let p = plat(m.trim_matches(|c: char| !c.is_alphanumeric()));
        let jour = |x: &str| {
            let x = x.trim_matches(|c: char| !c.is_alphanumeric());
            let x = x.trim_end_matches("er").trim_end_matches("st").trim_end_matches("nd").trim_end_matches("rd").trim_end_matches("th");
            !x.is_empty() && x.len() <= 2 && x.chars().all(|c| c.is_ascii_digit())
        };
        if MOIS_FR.iter().any(|x| plat(x) == p) && i > 0 && jour(mots[i - 1]) {
            date = Some(format!("{} {}", mots[i - 1].trim_matches(|c: char| !c.is_alphanumeric()), m.trim_matches(|c: char| !c.is_alphanumeric())));
            break;
        }
        if MOIS_EN.contains(&p.as_str()) && mots.get(i + 1).is_some_and(|x| jour(x)) {
            date = Some(format!("{} {}", m.trim_matches(|c: char| !c.is_alphanumeric()), mots[i + 1].trim_matches(|c: char| !c.is_alphanumeric())));
            break;
        }
    }
    let mut reference = None;
    for (i, m) in mots.iter().enumerate() {
        if matches!(m.to_lowercase().as_str(), "n°" | "no" | "no." | "#" | "number" | "numéro") && let Some(x) = mots.get(i + 1) {
            let x = x.trim_matches(|c: char| matches!(c, ',' | '.' | ';' | ':' | ')' | '('));
            if !x.starts_with('[') && x.chars().any(|c| c.is_ascii_digit()) {
                reference = Some(x.to_string());
                break;
            }
        }
    }
    (montant, date, reference)
}

/// La demande d'une mise en demeure qui reprend les faits de l'écrit précédent, et les cases du modèle à remplir. La
/// date de la facture va dans le motif, pas dans la date limite (le modèle prend toute date pour la date limite).
fn demande_de_mise_en_demeure(t: &str, en: bool) -> (String, Vec<(String, String)>) {
    let (montant, date, reference) = faits_d_une_facture(t);
    let mut d = String::from(if en { "write a formal demand letter for payment" } else { "rédige une mise en demeure de payer" });
    let mut cases = Vec::new();
    if let Some(m) = &montant {
        // Le modèle lit « 1200 € » mais pas « 1 200 € » : sans les espaces, remis ensuite comme dans l'écrit.
        let serre: String = m.chars().filter(|c| !matches!(c, ' ' | '\u{a0}' | '\u{202f}')).collect::<String>().replace('€', " €");
        d.push_str(&if en { format!(", amount due: {serre}") } else { format!(", somme due : {serre}") });
        if serre != *m {
            cases.push((serre, m.clone()));
        }
    }
    let motif = match (&reference, &date, en) {
        (Some(r), Some(x), false) => Some(format!("la facture n° {r} du {x}")),
        (Some(r), None, false) => Some(format!("la facture n° {r}")),
        (None, Some(x), false) => Some(format!("la facture du {x}")),
        (Some(r), Some(x), true) => Some(format!("invoice no. {r} of {x}")),
        (Some(r), None, true) => Some(format!("invoice no. {r}")),
        (None, Some(x), true) => Some(format!("the invoice of {x}")),
        _ => None,
    };
    if let Some(m) = motif {
        cases.push((if en { "[reason]" } else { "[motif]" }.to_string(), m));
    }
    if let Some(r) = reference {
        cases.push((if en { "[reference]" } else { "[référence]" }.to_string(), r));
    }
    (d, cases)
}

/// Les cases d'un modèle remplies avec les faits repris.
pub fn remplir_cases(texte: &str, cases: &[(String, String)]) -> String {
    cases.iter().fold(texte.to_string(), |t, (c, v)| t.replace(c.as_str(), v))
}

/// Ce que désigne un numéro tapé seul (« 1 », « le 2 », « the second one »).
#[derive(Clone, Debug, PartialEq)]
pub enum Choix {
    /// L'élément choisi, et la conversation où le numéro est remplacé par lui.
    Element { demande: String, conversation: String },
    /// Le numéro n'est pas dans la liste : la question pour préciser (une seule fois).
    Question(Reponse),
}

/// Le numéro d'une demande qui ne fait que choisir (« 2 », « le 2 », « option 3 », « je prends le deuxième »,
/// « the second one », « #2 »). `usize::MAX` : « le dernier », « the last one ».
fn numero_choisi(demande: &str) -> Option<usize> {
    const ORDINAUX: &[(&str, usize)] = &[
        ("premier", 1), ("premiere", 1), ("first", 1), ("un", 1), ("une", 1), ("one", 1),
        ("deuxieme", 2), ("second", 2), ("seconde", 2), ("deux", 2), ("two", 2),
        ("troisieme", 3), ("third", 3), ("trois", 3), ("three", 3),
        ("quatrieme", 4), ("fourth", 4), ("quatre", 4), ("four", 4),
        ("cinquieme", 5), ("fifth", 5), ("cinq", 5), ("five", 5),
        ("sixieme", 6), ("sixth", 6), ("six", 6),
        ("septieme", 7), ("seventh", 7), ("sept", 7), ("seven", 7),
        ("huitieme", 8), ("eighth", 8), ("huit", 8), ("eight", 8),
        ("neuvieme", 9), ("ninth", 9), ("neuf", 9), ("nine", 9),
        ("dixieme", 10), ("tenth", 10), ("dix", 10), ("ten", 10),
        ("dernier", usize::MAX), ("derniere", usize::MAX), ("last", usize::MAX),
    ];
    const OUTILS: &[&str] = &[
        "le", "la", "l", "les", "option", "choix", "numero", "no", "n", "proposition", "point", "element", "celui", "celle", "ci", "je", "j", "prends", "prend",
        "veux", "voudrais", "choisis", "choisi", "plutot", "alors", "ok", "stp", "svp", "merci", "fais", "va", "pour", "c", "est", "the", "one", "number", "item",
        "choice", "i", "ll", "take", "want", "pick", "go", "with", "please", "do", "let", "s", "that", "this", "then", "ok", "okay", "yes", "oui",
    ];
    let m = plat(demande);
    let mots: Vec<&str> = m.split(|c: char| !c.is_alphanumeric()).filter(|x| !x.is_empty()).collect();
    if mots.is_empty() || mots.len() > 6 {
        return None;
    }
    let mut n = None;
    for w in &mots {
        let v = if let Ok(k) = w.parse::<usize>() {
            Some(k)
        } else if let Some(&(_, k)) = ORDINAUX.iter().find(|(o, _)| o == w) {
            // « un », « one » ne comptent que seuls ou après un article (« le un », « the one » non : c'est un outil).
            if matches!(*w, "un" | "une" | "one") && mots.len() > 1 { None } else { Some(k) }
        } else if let Some(k) = w.strip_suffix("e").and_then(|x| x.parse::<usize>().ok()).or_else(|| w.strip_suffix("er").and_then(|x| x.parse().ok())).or_else(|| ["st", "nd", "rd", "th"].iter().find_map(|s| w.strip_suffix(s).and_then(|x| x.parse().ok()))) {
            Some(k)
        } else if OUTILS.contains(w) {
            None
        } else {
            return None;
        };
        if let Some(k) = v {
            if n.is_some() {
                return None;
            }
            n = Some(k);
        }
    }
    n.filter(|&k| k >= 1)
}

/// Les éléments numérotés d'un texte (« 1. … », « 2) … », « **3.** … »), dans l'ordre de leurs numéros.
fn liste_numerotee(t: &str) -> Vec<(usize, String)> {
    let mut v = Vec::new();
    for l in t.lines() {
        let l = l.trim().trim_start_matches('*');
        let fin = l.find(|c: char| !c.is_ascii_digit()).unwrap_or(l.len());
        if fin == 0 || fin > 2 {
            continue;
        }
        let Ok(k) = l[..fin].parse::<usize>() else { continue };
        let reste = &l[fin..];
        let Some(reste) = reste.strip_prefix(". ").or_else(|| reste.strip_prefix(") ")).or_else(|| reste.strip_prefix(".** ")).or_else(|| reste.strip_prefix(" - ")) else { continue };
        let e = reste.trim().trim_matches('*').trim().trim_end_matches([';', ',', ' ']).trim_end_matches('.').trim();
        if !e.is_empty() {
            v.push((k, e.to_string()));
        }
    }
    // La dernière suite 1, 2, 3… du texte (une réponse peut en avoir deux).
    let debut = v.iter().rposition(|(k, _)| *k == 1).unwrap_or(0);
    v.split_off(debut)
}

/// « 1 », « le 2 », « the second one » : l'élément de la dernière liste numérotée de la conversation (celle de la
/// dernière réponse, sinon la plus récente, même écrite par l'utilisateur). Un numéro hors de la liste : une question
/// pour préciser, une seule fois ; reposée, le plus proche est pris. Jamais de silence.
pub fn element_de_liste(demande: &str, conversation: Option<&str>) -> Option<Choix> {
    if !est_actif(Controle::Liste) {
        return None;
    }
    let n = numero_choisi(demande)?;
    let c = conversation?;
    let (avant, _) = c.rsplit_once("\n\nNouveau message :").or_else(|| c.rsplit_once("\n\nNew message:"))?;
    let en = c.trim_start().starts_with("Conversation so far") || langue(demande) == "en";
    // Les messages, du plus récent au plus ancien.
    let mut messages: Vec<&str> = Vec::new();
    let mut reste = avant;
    loop {
        let coupe = ["\nAssistant :", "\nAssistant:", "\nUtilisateur :", "\nUser:"].iter().filter_map(|m| reste.rfind(m)).max();
        let Some(i) = coupe else { break };
        messages.push(&reste[i..]);
        reste = &reste[..i];
    }
    let (message, liste) = messages.iter().find_map(|m| {
        let l = liste_numerotee(m);
        (l.len() >= 2 || (l.len() == 1 && n == 1)).then_some((*m, l))
    })?;
    let deja_demande = messages.first().is_some_and(|m| m.contains("n'a que") || m.contains("only has"));
    let k = if n == usize::MAX { liste.len() } else { n };
    let element = match liste.iter().find(|(i, _)| *i == k) {
        Some((_, e)) => e.clone(),
        None if !deja_demande && message == messages[0] => {
            let choix = liste.iter().map(|(i, e)| format!("{i}. {e}")).collect::<Vec<_>>().join("\n");
            let texte = if en {
                format!("The list only has {} choices:\n{choix}\nWhich one do you want?", liste.len())
            } else {
                format!("La liste n'a que {} choix :\n{choix}\nLequel voulez-vous ?", liste.len())
            };
            return Some(Choix::Question(Reponse { action: "question.liste".into(), texte }));
        }
        // Reposée, ou une liste plus ancienne : le plus proche.
        None => liste.iter().min_by_key(|(i, _)| i.abs_diff(k)).map(|x| x.1.clone())?,
    };
    // Un lien « [texte](demande:X) » : la demande X.
    let element = element.split_once("(demande:").and_then(|x| x.1.split_once(')')).map_or(element.clone(), |x| x.0.trim().to_string());
    let element = element.trim_start_matches('[').split("](").next().unwrap_or(&element).to_string();
    let marque = if c.contains("\n\nNouveau message :") { "\n\nNouveau message : " } else { "\n\nNew message: " };
    Some(Choix::Element { conversation: format!("{avant}{marque}{element}"), demande: element })
}

/// Les mots de la question qui portent le sens (4 lettres ou plus, hors mots outils).
fn mots_utiles(pq: &str) -> Vec<String> {
    const OUTILS: &[&str] = &["quel", "quelle", "quels", "quelles", "combien", "what", "which", "when", "where", "does", "faut", "dans", "pour", "avec", "from", "with", "this", "that", "have", "est-ce", "sont", "elle", "il", "they"];
    pq.split(|c: char| !c.is_alphanumeric()).filter(|m| m.chars().count() >= 4 && !OUTILS.contains(m)).map(|m| m.trim_end_matches('s').to_string()).collect()
}

/// Parmi les valeurs du bon genre d'une phrase, celle qu'elle désigne : la nouvelle (« reporté au … », « moved to … »),
/// sinon celle qui suit au plus près un mot de la question (« Sundays from 9 am »), sinon aucune.
fn valeur_designee(v: &str, trouves: &[String], pq: &str) -> Option<String> {
    let pv = plat(v);
    let candidats: Vec<(usize, &String)> = {
        let mut depuis = 0;
        trouves
            .iter()
            .filter(|m| !pq.contains(&plat(m)))
            .filter_map(|m| {
                let pm = plat(m);
                let i = pv.get(depuis..)?.find(&pm).map(|i| i + depuis)?;
                // La fin du morceau trouvé : toujours une limite de caractère.
                depuis = i + pm.len();
                Some((i, m))
            })
            .collect()
    };
    if candidats.is_empty() {
        return None;
    }
    const NOUVEAU: &[&str] = &["reporte", "decale", "deplace", "avance", "nouvelle date", "desormais", "maintenant", "postponed", "moved", "rescheduled", "changed to", " now "];
    if let Some(j) = NOUVEAU.iter().filter_map(|n| pv.find(n)).min()
        && let Some(c) = candidats.iter().find(|(i, _)| *i > j)
    {
        return Some(c.1.clone());
    }
    let mots = mots_utiles(pq);
    let reperes: Vec<usize> = mots.iter().filter_map(|m| pv.find(m.as_str()).map(|i| i + m.len())).collect();
    candidats.iter().filter_map(|(i, m)| reperes.iter().filter(|r| **r <= *i).map(|r| i - r).min().map(|d| (d, *m))).min_by_key(|x| x.0).map(|x| x.1.clone()).or_else(|| (candidats.len() == 1).then(|| candidats[0].1.clone()))
}

/// La valeur du bon genre dans la page citée (sinon dans toutes les pages jointes) : dans la phrase qui reprend le plus
/// de mots de la question, la valeur désignée.
fn valeur_dans_les_pages(demande: &str, cit: Option<&str>, g: lt::Genre, pq: &str) -> Option<String> {
    let pages = pages_jointes(demande);
    let choisies: Vec<&(String, String)> = match cit {
        Some(c) if pages.iter().any(|p| p.0 == c) => pages.iter().filter(|p| p.0 == c).collect(),
        _ => pages.iter().collect(),
    };
    let mots = mots_utiles(pq);
    let mut phrases: Vec<(usize, &str)> = Vec::new();
    for p in &choisies {
        for ph in p.1.split(['.', ';', '\n']).skip(1) {
            let t = plat(ph);
            let proche = mots.iter().filter(|m| t.contains(m.as_str())).count();
            if proche > 0 {
                phrases.push((proche, ph));
            }
        }
    }
    phrases.sort_by_key(|x| std::cmp::Reverse(x.0));
    phrases.iter().find_map(|(_, ph)| {
        let t = morceaux_du_genre(g, ph);
        // Une valeur dont tous les chiffres sont déjà dans la question (« 18 h 12 ») n'est pas la réponse.
        let mq = format!(" {pq} ").replace(|c: char| !c.is_alphanumeric(), " ");
        let neuve = |m: &String| {
            let chiffres: Vec<String> = mots_de(m).split_whitespace().filter(|x| x.chars().any(|c| c.is_ascii_digit())).map(str::to_string).collect();
            !pq.contains(&plat(m)) && !(chiffres.len() > 0 && chiffres.iter().all(|x| mq.contains(&format!(" {x} "))))
        };
        let t: Vec<String> = t.into_iter().filter(neuve).collect();
        if t.is_empty() {
            return None;
        }
        valeur_designee(ph, &t, pq).or_else(|| t.first().cloned())
    })
}

/// Remplace la valeur de la ligne « Réponse : » (en gardant la source citée).
fn mettre_valeur(r: Reponse, k: Option<usize>, cit: &Option<String>, m: &str) -> Reponse {
    let source = cit.as_ref().map_or(String::new(), |c| format!(" {c}"));
    match k {
        Some(k) => {
            let lignes: Vec<String> = r.texte.lines().enumerate().map(|(i, l)| if i == k { format!("{}: {m}{source}", l.split_once(':').map_or("Réponse ", |x| x.0)) } else { l.to_string() }).collect();
            Reponse { texte: lignes.join("\n"), ..r }
        }
        None => Reponse { texte: format!("{m}{source}"), ..r },
    }
}

/// « 1 450 places » rendu « 1 » : le nombre coupé à l'espace des milliers est recollé, s'il se lit tel quel dans la
/// réponse ou dans la page citée (04/12, contrôle des réponses).
fn nombre_coupe(demande: &str, r: Reponse) -> Reponse {
    let Some((v, cit, k)) = valeur(&r.texte) else { return r };
    if v.is_empty() || v.len() > 3 || !v.chars().all(|c| c.is_ascii_digit()) {
        return r;
    }
    let mut textes: Vec<String> = r.texte.lines().enumerate().filter(|(i, _)| Some(*i) != k).map(|(_, l)| l.to_string()).collect();
    if let Some(c) = &cit {
        textes.extend(pages_jointes(demande).into_iter().filter(|p| &p.0 == c).map(|p| p.1));
    }
    let blanc = |c: char| matches!(c, ' ' | '\u{a0}' | '\u{202f}');
    for t in &textes {
        let cs: Vec<char> = t.chars().collect();
        let vs: Vec<char> = v.chars().collect();
        let mut i = 0;
        while i + vs.len() < cs.len() {
            let avant_ok = i == 0 || !(cs[i - 1].is_ascii_digit() || cs[i - 1] == ',' || cs[i - 1] == '.');
            if avant_ok && cs[i..i + vs.len()] == vs[..] {
                // Les groupes de trois chiffres qui suivent.
                let mut j = i + vs.len();
                let mut n = v.clone();
                while j + 3 < cs.len() + 1 && j < cs.len() && blanc(cs[j]) && j + 3 < cs.len() + 1 && cs.get(j + 1..j + 4).is_some_and(|g| g.iter().all(|c| c.is_ascii_digit())) && !cs.get(j + 4).is_some_and(|c| c.is_ascii_digit()) {
                    n.push(' ');
                    n.extend(&cs[j + 1..j + 4]);
                    j += 4;
                }
                if n != v {
                    return mettre_valeur(r, k, &cit, &n);
                }
            }
            i += 1;
        }
    }
    r
}

/// Une valeur qui ne fait que reprendre la question (« À quel quai arrive le train de 18 h 12 ? » → « 18 h 12 ») : la
/// valeur que la page citée donne près des mots de la question, autre que celles de la question.
fn valeur_reprise(demande: &str, q: &str, r: Reponse) -> Reponse {
    let Some((v, cit, k)) = valeur(&r.texte) else { return r };
    if k.is_none() || !v.chars().any(|c| c.is_ascii_digit()) || r.texte.contains('=') || est_comparaison(q) {
        return r;
    }
    let pq = mots_de(q);
    let jetons: Vec<String> = mots_de(&v).split_whitespace().map(str::to_string).collect();
    if jetons.is_empty() || !jetons.iter().all(|j| pq.contains(&format!(" {j} "))) {
        return r;
    }
    let g = lt::genre(q);
    let g = if lt::genre_strict(g) { g } else { lt::Genre::Nombre };
    let pages = |g| valeur_dans_les_pages(demande, cit.as_deref(), g, &plat(q)).filter(|m| !jetons.iter().all(|j| mots_de(m).contains(&format!(" {j} "))));
    // Un nombre : le nombre seul (« Lyon, quai 4 » → « 4 »).
    let seul = |m: String| -> String {
        let n: Vec<&str> = m.split(|c: char| !(c.is_ascii_digit() || c == ',' || c == '.')).map(|x| x.trim_matches([',', '.'])).filter(|x| !x.is_empty()).collect();
        if n.len() == 1 && m.chars().any(char::is_alphabetic) { n[0].to_string() } else { m }
    };
    let trouve = match pages(g) {
        Some(m) => Some(m),
        None if g != lt::Genre::Nombre => pages(lt::Genre::Nombre).map(seul),
        None => None,
    };
    let trouve = if g == lt::Genre::Nombre { trouve.map(seul) } else { trouve };
    match trouve {
        Some(m) if !jetons.iter().all(|j| mots_de(&m).contains(&format!(" {j} "))) => mettre_valeur(r, k, &cit, &m),
        _ => r,
    }
}

/// Une comparaison (« combien d'heures de plus que le Nova 5 ») porte sur plusieurs valeurs : rien à reprendre.
fn est_comparaison(q: &str) -> bool {
    let b = bas(q);
    [" than ", " de plus que", " de moins que", " plus que ", " moins que ", " difference", " différence", " écart", " compared", " par rapport", " more ", " less ", " de plus ", " de moins "].iter().any(|m| b.contains(m))
}

// ———————————————————————————————————————————————————————————————————————————————————————
// Les directives de l'utilisateur (Paramètres › Profil › IA › « Directives pour votre IA », 04/12)
// ———————————————————————————————————————————————————————————————————————————————————————

/// Ce que l'utilisateur demande à Pioupiou une fois pour toutes, lu dans le texte des directives.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Directives {
    /// `Some(true)` : tutoyer ; `Some(false)` : vouvoyer.
    pub tutoiement: Option<bool>,
    /// `Some(true)` : réponses courtes ; `Some(false)` : détaillées.
    pub court: Option<bool>,
    /// Le ton : « formel », « amical », « direct ».
    pub ton: Option<&'static str>,
    /// La langue des réponses (« fr », « en », « es », « de », « it »).
    pub langue: Option<&'static str>,
    /// Les faits sur l'utilisateur, tels qu'il les a écrits (« Je suis boulanger. », « J'habite à Lyon. »).
    pub faits: Vec<String>,
}

static DIRECTIVES: std::sync::RwLock<Option<Directives>> = std::sync::RwLock::new(None);

/// Les directives de l'utilisateur, à chaque démarrage de l'appli et à chaque modification ("" : aucune).
pub fn fixer_directives(texte: &str) {
    let d = lire_directives(texte);
    if let Ok(mut g) = DIRECTIVES.write() {
        *g = (d != Directives::default()).then_some(d);
    }
}

/// Les directives en vigueur (interrupteur « directives » compris).
pub fn directives() -> Option<Directives> {
    if !est_actif(Controle::Directives) {
        return None;
    }
    DIRECTIVES.read().ok().and_then(|g| g.clone())
}

/// Lit les directives courantes, en français et en anglais.
pub fn lire_directives(texte: &str) -> Directives {
    let mut d = Directives::default();
    for phrase in texte.split(['\n', '.', ';', '!']).map(str::trim).filter(|p| !p.is_empty()) {
        let m = mots_de(phrase);
        let a = |l: &[&str]| l.iter().any(|x| m.contains(&format!(" {x} ")));
        let negation = a(&["ne", "pas", "jamais", "don t", "do not", "never", "not"]);
        // Tutoiement et vouvoiement.
        if a(&["tutoie", "tutoies", "tutoyer", "tutoiement", "tutoie moi", "dis moi tu"]) {
            d.tutoiement = Some(!negation);
        } else if a(&["vouvoie", "vouvoies", "vouvoyer", "vouvoiement", "dis moi vous"]) {
            d.tutoiement = Some(negation);
        }
        // La longueur.
        if a(&["court", "courte", "courtes", "courts", "bref", "breve", "breves", "concis", "concise", "concises", "succinct", "short", "shorter", "brief", "concise", "succinct", "to the point"]) {
            d.court = Some(!negation);
        } else if a(&["detaille", "detaillee", "detaillees", "detailles", "details", "long", "longues", "developpe", "detailed", "in detail", "thorough", "longer"]) {
            d.court = Some(negation);
        }
        // Le ton.
        if a(&["formel", "formelle", "soutenu", "professionnel", "formal", "professional"]) {
            d.ton = Some("formel");
        } else if a(&["amical", "amicale", "decontracte", "familier", "chaleureux", "sympa", "friendly", "casual", "warm", "relaxed"]) {
            d.ton = Some("amical");
        } else if a(&["direct", "directe", "franc", "franche", "cash", "blunt", "straightforward"]) {
            d.ton = Some("direct");
        }
        // La langue des réponses.
        const LANGUES: &[(&str, &str)] = &[("francais", "fr"), ("french", "fr"), ("anglais", "en"), ("english", "en"), ("espagnol", "es"), ("spanish", "es"), ("allemand", "de"), ("german", "de"), ("italien", "it"), ("italian", "it")];
        if a(&["reponds", "repond", "reponses", "reponse", "ecris", "parle", "answer", "reply", "respond", "speak", "write", "langue", "language", "toujours", "always"])
            && let Some((_, code)) = LANGUES.iter().find(|(l, _)| m.contains(&format!(" {l} ")))
        {
            d.langue = Some(code);
        }
        // Les faits sur l'utilisateur.
        const FAITS: &[&str] = &[
            " je suis ", " j habite ", " je vis ", " je m appelle ", " mon nom ", " mon prenom ", " je travaille ", " mon metier ", " ma ville ", " j ai ", " ma femme ", " mon mari ", " mes enfants ",
            " i am ", " i m ", " i live ", " my name ", " i work ", " my job ", " my city ", " i have ", " my wife ", " my husband ", " my kids ", " my children ",
        ];
        let consigne = a(&["tutoie", "vouvoie", "reponds", "answer", "reply", "sois", "be", "utilise", "use", "evite", "avoid"]);
        if !consigne && FAITS.iter().any(|f| m.starts_with(f) || m.contains(f)) {
            d.faits.push(format!("{}.", phrase.trim_end_matches(['.', ' '])));
        }
    }
    d
}

/// Les mots tutoyés et leur forme vouvoyée (minuscules ; la majuscule suit celle du texte).
const TU_VOUS: &[(&str, &str)] = &[
    ("tu", "vous"), ("te", "vous"), ("toi", "vous"), ("t'", "vous "), ("ton", "votre"), ("ta", "votre"), ("tes", "vos"),
    ("veux", "voulez"), ("peux", "pouvez"), ("as", "avez"), ("es", "êtes"), ("dois", "devez"), ("sais", "savez"), ("fais", "faites"), ("vas", "allez"), ("souhaites", "souhaitez"),
    ("préfères", "préférez"), ("cherches", "cherchez"), ("trouves", "trouvez"), ("donnes", "donnez"), ("habites", "habitez"), ("aimes", "aimez"), ("penses", "pensez"),
    ("dis-moi", "dites-moi"), ("hésite", "hésitez"), ("colle", "collez"), ("donne-moi", "donnez-moi"), ("réponds", "répondez"), ("précise", "précisez"), ("essaie", "essayez"),
    ("vérifie", "vérifiez"), ("regarde", "regardez"), ("indique", "indiquez"), ("choisis", "choisissez"), ("tape", "tapez"), ("écris", "écrivez"), ("ouvre", "ouvrez"),
];

/// Passe une réponse au tutoiement ou au vouvoiement, mot à mot (le texte d'un écrit n'est jamais touché).
fn tutoyer_ou_vouvoyer(t: &str, tutoyer: bool) -> String {
    // Les mots, et ce qui les sépare.
    let cs: Vec<char> = t.chars().collect();
    let mut morceaux: Vec<(bool, String)> = Vec::new();
    for (i, &c) in cs.iter().enumerate() {
        let lettre = c.is_alphabetic() || (c == '-' && i > 0 && cs[i - 1].is_alphabetic() && cs.get(i + 1).is_some_and(|n| n.is_alphabetic()));
        match morceaux.last_mut() {
            Some((l, m)) if *l == lettre => m.push(c),
            _ => morceaux.push((lettre, c.to_string())),
        }
    }
    let voyelle = |m: &str| m.chars().next().is_some_and(|c| "aeiouyhéèêàâîôûAEIOUYHÉÈÊÀÂÎÔÛ".contains(c));
    // Un mot seul, sans trait d'union : sa forme voulue (`prec` : le mot d'avant ; `suiv` : le mot d'après).
    let un_mot = |bas: &str, prec: &str, suiv: &str, inverse: bool| -> Option<String> {
        if tutoyer {
            match bas {
                "vous" if inverse => Some("tu".into()),
                "vous" if ["je", "j", "il", "elle", "on", "nous", "ils", "elles", "qui", "ne", "n", "me", "se", "le", "la", "les"].contains(&prec) => Some("te".into()),
                "vous" if ["pour", "avec", "de", "chez", "à", "a", "sans", "et", "ou", "que", "par", "sur", "vers"].contains(&prec) => Some("toi".into()),
                "vous" => Some("tu".into()),
                "votre" => Some(if voyelle(suiv) || !suiv.ends_with('e') { "ton" } else { "ta" }.into()),
                "vos" => Some("tes".into()),
                _ => TU_VOUS.iter().find(|(tu, v)| *v == bas && !["vous", "votre", "vos", "vous "].contains(v) && !["te", "toi", "t'"].contains(tu)).map(|(tu, _)| tu.to_string()),
            }
        } else {
            TU_VOUS.iter().find(|(tu, _)| *tu == bas && *tu != "t'").map(|(_, v)| v.to_string())
        }
    };
    let casse = |modele: &str, r: String| -> String {
        let mut c = r.chars();
        match (modele.chars().next().is_some_and(char::is_uppercase), c.next()) {
            (true, Some(p)) => p.to_uppercase().chain(c).collect(),
            _ => r,
        }
    };
    let mots: Vec<usize> = morceaux.iter().enumerate().filter(|(_, m)| m.0).map(|(i, _)| i).collect();
    let mut sortie: Vec<String> = morceaux.iter().map(|m| m.1.clone()).collect();
    for (n, &i) in mots.iter().enumerate() {
        let m = &morceaux[i].1;
        let bas = m.to_lowercase();
        let prec = n.checked_sub(1).map(|k| morceaux[mots[k]].1.to_lowercase()).unwrap_or_default();
        let suiv = mots.get(n + 1).map(|k| morceaux[*k].1.to_lowercase()).unwrap_or_default();
        let r = match un_mot(&bas, &prec, &suiv, false) {
            Some(r) => Some(r),
            // « Voulez-vous » → « Veux-tu », « Pouvez-vous » → « Peux-tu » : chaque partie, le pronom inversé.
            None if bas.contains('-') => {
                let parties: Vec<&str> = bas.split('-').collect();
                let faites: Vec<String> = parties.iter().enumerate().map(|(j, p)| un_mot(p, if j > 0 { parties[j - 1] } else { "" }, "", j > 0).unwrap_or_else(|| p.to_string())).collect();
                (faites.join("-") != bas).then(|| faites.join("-"))
            }
            None => None,
        };
        if let Some(r) = r {
            sortie[i] = casse(m, r);
        }
    }
    let mut o = sortie.concat();
    // « te aide » → « t'aide ».
    for (de, par) in [(" te ", " t'"), ("Te ", "T'")] {
        let mut x = String::new();
        let mut reste = o.as_str();
        while let Some(k) = reste.find(de) {
            let apres = &reste[k + de.len()..];
            x.push_str(&reste[..k]);
            x.push_str(if voyelle(apres) { par } else { de });
            reste = apres;
        }
        x.push_str(reste);
        o = x;
    }
    o
}

/// Une réponse courte : le premier paragraphe (au plus trois phrases), puis la ligne « Réponse : » et les sources.
fn raccourcir(t: &str) -> String {
    let lignes: Vec<&str> = t.lines().collect();
    if lignes.len() <= 3 && t.chars().count() <= 300 {
        return t.to_string();
    }
    let garder = |l: &str| {
        let l = l.trim_start();
        ["Réponse :", "Réponse:", "Answer:", "Answer :", "Verdict", "Source"].iter().any(|m| l.starts_with(m)) || (l.starts_with('[') && l[1..].starts_with(|c: char| c.is_ascii_digit()))
    };
    let premier = lignes.iter().position(|l| !l.trim().is_empty()).unwrap_or(0);
    let tete: String = phrases(lignes[premier]).into_iter().take(3).collect::<Vec<_>>().join(" ");
    let mut o = vec![tete];
    o.extend(lignes[premier + 1..].iter().filter(|l| garder(l)).map(|l| l.to_string()));
    o.join("\n")
}

/// Les directives appliquées à une réponse qui part : jamais aux écrits, au code, aux traductions ni aux refus de
/// prudence ; jamais une réponse vide (aucun silence ajouté).
pub fn appliquer_directives(r: Reponse) -> Reponse {
    match directives() {
        Some(d) => appliquer(&d, r),
        None => r,
    }
}

fn appliquer(d: &Directives, r: Reponse) -> Reponse {
    let a = r.action.as_str();
    if a.starts_with("securite.") || a.starts_with("prudence") || ["ecrire.", "admin.", "code.", "json", "format.", "traduire", "traduction", "document.", "graine."].iter().any(|p| a.starts_with(p) || a.contains(p)) {
        return r;
    }
    let mut t = r.texte.clone();
    let fr = langue(&t) == "fr";
    if fr && let Some(tu) = d.tutoiement {
        t = tutoyer_ou_vouvoyer(&t, tu);
    }
    if d.court == Some(true) {
        t = raccourcir(&t);
    }
    if d.ton == Some("formel") {
        for (de, par) in [("Salut", "Bonjour"), ("Coucou", "Bonjour"), ("Hey", "Hello"), ("Hi ", "Hello ")] {
            if t.starts_with(de) {
                t = format!("{par}{}", &t[de.len()..]);
            }
        }
    }
    if t.trim().is_empty() {
        return r;
    }
    Reponse { texte: t, ..r }
}

/// La langue des réponses voulue par les directives, avant celle de l'appli.
pub fn langue_des_directives() -> Option<&'static str> {
    directives().and_then(|d| d.langue)
}

/// Les faits des directives écrits devant la conversation (« Utilisateur : J'habite à Lyon. »), pour que le rappel
/// (`memoire.rs`) les retrouve : seulement quand la demande parle de l'utilisateur (« où j'habite ? », « what's my
/// name? »). `None` : rien à ajouter.
pub fn conversation_avec_faits(demande: &str, conversation: Option<&str>) -> Option<String> {
    avec_faits(&directives()?, demande, conversation)
}

fn avec_faits(d: &Directives, demande: &str, conversation: Option<&str>) -> Option<String> {
    if d.faits.is_empty() || est_demande_d_ecrire(demande) {
        return None;
    }
    let m = mots_de(demande);
    if ![" je ", " j ", " moi ", " mon ", " ma ", " mes ", " me ", " m ", " i ", " my ", " me ", " mine "].iter().any(|x| m.contains(x)) {
        return None;
    }
    let en = langue(demande) == "en";
    let faits: String = d.faits.iter().map(|f| if en { format!("User: {f}\n") } else { format!("Utilisateur : {f}\n") }).collect();
    Some(match conversation {
        Some(c) => {
            let (tete, reste) = c.split_once('\n').unwrap_or((c, ""));
            format!("{tete}\n{faits}{reste}")
        }
        None if en => format!("Conversation so far:\n{faits}\nNew message: {demande}"),
        None => format!("Conversation jusqu'ici :\n{faits}\nNouveau message : {demande}"),
    })
}

/// Une demande d'écrire (chanson, poème, texte, e-mail, histoire…), en fr et en en : jamais pour le rappel.
pub fn est_demande_d_ecrire(message: &str) -> bool {
    let m = mots_de(message);
    let mots: Vec<&str> = m.split_whitespace().collect();
    const POLITESSE: &[&str] = &["peux", "pourrais", "pouvez", "pourriez", "tu", "vous", "stp", "svp", "please", "can", "could", "you", "would", "est", "ce", "que", "me", "moi", "m", "allez", "bon", "alors"];
    const VERBES: &[&str] = &["ecris", "ecrire", "ecrivez", "redige", "rediger", "redigez", "compose", "composer", "invente", "inventer", "imagine", "fais", "faire", "cree", "creer", "write", "draft", "compose", "create", "make", "pen", "come"];
    const ECRITS: &[&str] = &["chanson", "chansons", "poeme", "poemes", "poesie", "haiku", "histoire", "conte", "texte", "mail", "email", "courriel", "lettre", "message", "slogan", "discours", "rap", "song", "songs", "poem", "poems", "poetry", "story", "tale", "text", "letter", "speech", "lyrics", "verse", "limerick"];
    let premier = mots.iter().find(|x| !POLITESSE.contains(x));
    let verbe = premier.is_some_and(|x| VERBES.contains(x));
    let ecrit = mots.iter().any(|x| ECRITS.contains(x));
    (verbe && ecrit) || (premier.is_some_and(|x| ["ecris", "redige", "write", "draft"].contains(x)))
}

/// Le rappel « D'après ce que tu m'as dit : … » n'est permis que pour une question (jamais une demande d'écrire) et
/// si ce qu'il cite vient des phrases de l'utilisateur et a du sens : ni phrase de l'assistant, ni lien
/// « (demande:…) », ni morceau sans mots (04/12, cas réel de Tony : « écris une chanson » → « [Un] (Écrire par
/// demande à Écris : a) par »).
pub fn rappel_permis(message: &str, dits: &[String], texte: &str) -> bool {
    if !est_actif(Controle::Rappel) {
        return true;
    }
    // Seule une citation (« D'après ce que tu m'as dit : … ») est jugée ; les autres réponses de la mémoire
    // (« Bonjour ! Comment vas-tu ? », « Meet Pepper, my cat! ») restent.
    let t = texte.trim_start();
    let Some(reste) = ["D'après ce que tu m'as dit", "D'après ce que vous m'avez dit", "From what you told me"].iter().find_map(|p| t.strip_prefix(p)) else { return true };
    if est_demande_d_ecrire(message) {
        return false;
    }
    let reste = reste.trim_start_matches([' ', ':']).trim();
    if reste.contains("](") || reste.contains("demande:") || reste.contains("(demande") {
        return false;
    }
    // Une phrase citée entre guillemets : une phrase de l'utilisateur, avec des mots. Une valeur seule (« Mila »,
    // « 20:00 ») est tirée par la mémoire et reste.
    let cite = reste.strip_prefix('«').and_then(|x| x.trim_end().strip_suffix('»')).or_else(|| reste.strip_prefix('"').and_then(|x| x.trim_end().strip_suffix('"')));
    let Some(cite) = cite else { return true };
    let mots_cites: Vec<String> = mots_de(cite).split_whitespace().filter(|w| w.chars().any(char::is_alphabetic)).map(str::to_string).collect();
    if mots_cites.is_empty() {
        return false;
    }
    let de_l_utilisateur = mots_de(&dits.join(" "));
    let repris = mots_cites.iter().filter(|w| de_l_utilisateur.contains(&format!(" {w} "))).count();
    repris * 10 >= mots_cites.len() * 6
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verdict_sur_une_adresse_officielle() {
        let r = verdict_adresse("arnaque ou vrai DoNotReply@onboarding.storedeveloper.microsoft.com").unwrap();
        assert!(r.texte.starts_with("Vrai, très probablement"), "{}", r.texte);
        assert!(r.texte.contains("microsoft.com") && r.texte.contains("Pour vérifier") && r.texte.contains("Source :"), "{}", r.texte);
        let r = verdict_adresse("scam or legit: DoNotReply@onboarding.storedeveloper.microsoft.com").unwrap();
        assert!(r.texte.starts_with("Real, very likely"), "{}", r.texte);
    }

    #[test]
    fn verdict_sur_une_adresse_trompeuse_ou_inconnue() {
        let r = verdict_adresse("arnaque ou vrai service@paypa1-verification.com ?").unwrap();
        assert!(r.texte.starts_with("Arnaque, très probablement"), "{}", r.texte);
        let r = verdict_adresse("c'est une arnaque contact@boutique-inconnue-xyz.fr ?").unwrap();
        assert!(r.texte.starts_with("Douteux"), "{}", r.texte);
        // Sans adresse, ou sans question de verdict : rien ici.
        assert!(verdict_adresse("arnaque ou vrai ce message ?").is_none());
        assert!(verdict_adresse("écris à contact@exemple.fr").is_none());
    }

    #[test]
    fn extraits_dans_la_langue_de_la_question() {
        let points = vec![
            ("I had exactly the same problem with this email from Microsoft.".to_string(), 1),
            ("Ben de birebir aynı sorunu yaşadım bu e-posta ile.".to_string(), 1),
            ("Faux message Microsoft : comment savoir si c'est une arnaque.".to_string(), 2),
            ("ALERTE WINDOWS : VOTRE ORDINATEUR EST INFECTÉ PAR 5 VIRUS.".to_string(), 2),
        ];
        let t = trier_extraits("arnaque ou vrai ce mail de Microsoft", points);
        assert_eq!(t.len(), 1, "{t:?}");
        assert!(t[0].0.starts_with("Faux message"));
    }

    fn rep(t: &str) -> Reponse {
        Reponse { action: "texte.question".into(), texte: t.into() }
    }

    #[test]
    fn le_type_attendu_est_repris_dans_la_reponse() {
        let d = "À quelle heure part le car pour Mende ?\n\n[1] Gare routière (cars.exemple)\nDépart pour Mende : 14:25 chaque jour.\n\n[2] Météo (meteo.exemple)\nIl fera 12 degrés.";
        let r = verifier(d, rep("Départ pour Mende : 14:25 [1]\nRéponse : 14 [1]"));
        assert!(r.texte.ends_with("Réponse : 14:25 [1]"), "{}", r.texte);
        // Le bon type : rien ne change.
        assert_eq!(verifier(d, rep("Réponse : 14:25 [1]")).texte, "Réponse : 14:25 [1]");
    }

    #[test]
    fn la_source_citee_contient_la_valeur() {
        let d = "Combien coûte l'entrée du musée ?\n\n[1] Musée (musee.exemple)\nL'entrée coûte 7 euros.\n\n[2] Parc (parc.exemple)\nLe parking coûte 3 euros.";
        assert_eq!(verifier(d, rep("Réponse : 7 euros [2]")).texte, "Réponse : 7 euros [1]");
        assert_eq!(verifier(d, rep("Réponse : 7 euros")).texte, "Réponse : 7 euros [1]");
        assert_eq!(verifier(d, rep("Réponse : 7 euros [1]")).texte, "Réponse : 7 euros [1]");
    }

    #[test]
    fn la_page_citee_parle_du_sujet() {
        let d = "Combien coûte l'entrée de la piscine de Valmont ?\n\n[1] Piscine de Valmont — tarifs (valmont.exemple)\nEntrée adulte : 4,20 €. Carte de 10 entrées : 38 €.\n\n[2] Piscine de Brissac — tarifs (brissac.exemple)\nEntrée adulte : 5 €.";
        let r = verifier(d, rep("Entrée adulte : 5 € [2]\nRéponse : 5 € [2]"));
        assert!(r.texte.ends_with("Réponse : 4,20 € [1]"), "{}", r.texte);
        // La bonne page est déjà citée : rien ne change.
        assert_eq!(verifier(d, rep("Réponse : 4,20 € [1]")).texte, "Réponse : 4,20 € [1]");
    }

    #[test]
    fn oui_fait_la_proposition() {
        let c = "Conversation jusqu'ici :\nUtilisateur : moto\nAssistant : Voulez-vous que je fasse « cherche des infos sur la moto » ?\n\nNouveau message : oui";
        assert_eq!(proposition_acceptee("oui", Some(c)).as_deref(), Some("cherche des infos sur la moto"));
        let c = "Conversation jusqu'ici :\nUtilisateur : x\nAssistant : Je peux :\n1. [résumer](demande:Résume ce texte)\n\nNouveau message : ok";
        assert_eq!(proposition_acceptee("ok", Some(c)).as_deref(), Some("Résume ce texte"));
        // Pas de proposition, ou plusieurs : rien ici (la discussion répond).
        assert!(proposition_acceptee("oui", Some("Conversation jusqu'ici :\nUtilisateur : x\nAssistant : Il fait beau.\n\nNouveau message : oui")).is_none());
        assert!(proposition_acceptee("oui", None).is_none());
    }

    #[test]
    fn jamais_de_silence() {
        for t in ["Pays.", "1 × 2030 = 2030\nRéponse : 2030", "Réponse : 10"] {
            assert!(!verifier("Quelle heure sera-t-il dans le pays de mon cousin en 2030 ?", rep(t)).texte.is_empty());
        }
        // Un écrit n'est jamais touché.
        let e = Reponse { action: "ecrire.email".into(), texte: "Pays.".into() };
        assert_eq!(verifier("Quel pays ?", e.clone()), e);
    }

    #[test]
    fn le_verdict_passe_en_tete() {
        let r = verifier("Vrai ou faux : les chauves-souris sont aveugles ?", rep("C'est un mythe : elles voient."));
        assert!(r.texte.starts_with("Verdict : plutôt faux.\n"), "{}", r.texte);
        let r = verifier("Is it true that bats are blind?", rep("Bats can see; this is a myth."));
        assert!(r.texte.starts_with("Verdict: probably false."), "{}", r.texte);
        // Déjà un verdict : rien ne change.
        assert_eq!(verifier("Vrai ou faux : l'eau bout à 100 °C ?", rep("Vrai, au niveau de la mer.")).texte, "Vrai, au niveau de la mer.");
        // Chaque contrôle a son interrupteur.
        assert_eq!(etat_des_controles().len(), 20);
    }

    #[test]
    fn calcul_absurde_jamais_de_je_ne_peux_pas() {
        let r = verifier("Quel âge aura en 2030 une personne née en 1990 ?", rep("1 × 2030 = 2030\nRéponse : 2030"));
        assert!(r.texte.ends_with("Réponse : 40"), "{}", r.texte);
    }

    #[test]
    fn toujours_un_verdict_quand_on_le_demande() {
        assert!(verdict_des_extraits("Ce mail est-il une arnaque ?", &["C'est une arnaque connue, un faux message."]).unwrap().contains("arnaque probable"));
        assert!(verdict_des_extraits("Vrai ou faux : on n'utilise que 10 % du cerveau ?", &["C'est un mythe."]).unwrap().contains("plutôt faux"));
        assert!(verdict_des_extraits("Vrai ou faux : la Terre tourne ?", &[]).is_some());
        assert!(verdict_des_extraits("Qui a écrit Hamlet ?", &["Shakespeare."]).is_none());
    }

    const RELANCE: &str = "**Objet : Rappel – Facture du 15 octobre (1 200 €)**\n\nBonjour [Prénom Nom],\n\nSauf erreur de ma part, le règlement de la facture n° [numéro] du 15 octobre, d'un montant de 1 200 €, ne m'est pas encore parvenu.\n\n- Montant : 1 200 €\n- Échéance : 15 octobre\n\nCordialement,\n\nJe peux aussi :\n\n1. rédiger une version plus ferme ;\n2. préparer la mise en demeure.";

    fn apres(texte: &str, message: &str) -> String {
        format!("Conversation jusqu'ici :\nUtilisateur : écris un mail de relance\nAssistant : {texte}\n\nNouveau message : {message}")
    }

    #[test]
    fn une_version_plus_ferme_repart_de_l_ecrit() {
        let h = apres(RELANCE, "rédiger une version plus ferme");
        let Some(Suite::Texte(r)) = suite_d_un_ecrit("rédiger une version plus ferme", Some(&h)) else { panic!("pas de suite") };
        assert!(r.texte.contains("15 octobre") && r.texte.contains("1 200 €"), "{}", r.texte);
        assert!(r.texte.contains("huit jours") && !r.texte.contains("Sauf erreur") && !r.texte.contains("Je peux aussi"), "{}", r.texte);
        assert!(r.texte.starts_with("**Objet : Relance"), "{}", r.texte);
        let Some(Suite::Texte(c)) = suite_d_un_ecrit("plus court", Some(&apres(RELANCE, "plus court"))) else { panic!() };
        assert!(c.texte.len() < RELANCE.len() && c.texte.contains("1 200 €") && c.texte.contains("Cordialement"), "{}", c.texte);
        let Some(Suite::Modele { cases, .. }) = suite_d_un_ecrit("préparer la mise en demeure", Some(&apres(RELANCE, "préparer la mise en demeure"))) else { panic!() };
        assert!(cases.iter().any(|(c, v)| c == "[motif]" && v == "la facture du 15 octobre"), "{cases:?}");
    }

    #[test]
    fn a_firmer_version_in_english() {
        let mail = "Subject: Invoice reminder\n\nHi Paul,\n\nUnless I am mistaken, invoice no. 42 of October 15 for $1,200 has not yet been paid.\nPlease let me know if you have any questions.\n\nKind regards,";
        let h = format!("Conversation so far:\nUser: write a reminder email\nAssistant: {mail}\n\nNew message: write a firmer version");
        let Some(Suite::Texte(r)) = suite_d_un_ecrit("write a firmer version", Some(&h)) else { panic!("pas de suite") };
        assert!(r.texte.contains("eight days") && r.texte.contains("$1,200") && !r.texte.contains("Unless") && !r.texte.contains("any questions"), "{}", r.texte);
        let Some(Suite::Modele { demande, cases, .. }) = suite_d_un_ecrit("prepare the formal notice", Some(&h.replace("write a firmer version", "prepare the formal notice"))) else { panic!() };
        assert!(demande.contains("$1,200") && cases.iter().any(|(c, v)| c == "[reason]" && v == "invoice no. 42 of October 15"), "{demande} {cases:?}");
    }

    #[test]
    fn pas_de_suite_sans_ecrit_ni_retouche() {
        let h = apres("La capitale de l'Espagne est Madrid.", "plus court");
        assert_eq!(suite_d_un_ecrit("plus court", Some(&h)), None);
        assert_eq!(suite_d_un_ecrit("quelle heure est-il", Some(&apres(RELANCE, "quelle heure est-il"))), None);
        assert_eq!(suite_d_un_ecrit("écris un mail plus court à Paul pour lui dire que la réunion de lundi est annulée", Some(&apres(RELANCE, "x"))), None);
        assert_eq!(suite_d_un_ecrit("plus court", None), None);
    }

    #[test]
    fn un_numero_choisit_dans_la_liste() {
        for (d, attendu) in [("1", "rédiger une version plus ferme"), ("le 2", "préparer la mise en demeure"), ("option 2", "préparer la mise en demeure"), ("je prends le deuxième", "préparer la mise en demeure"), ("the first one", "rédiger une version plus ferme"), ("2nd", "préparer la mise en demeure"), ("le dernier", "préparer la mise en demeure"), ("#1", "rédiger une version plus ferme")] {
            let Some(Choix::Element { demande, conversation }) = element_de_liste(d, Some(&apres(RELANCE, d))) else { panic!("« {d} » : rien") };
            assert_eq!(demande, attendu, "« {d} »");
            assert!(conversation.ends_with(&format!("Nouveau message : {attendu}")));
        }
        // Puis la retouche part de l'écrit.
        let Some(Choix::Element { demande, conversation }) = element_de_liste("1", Some(&apres(RELANCE, "1"))) else { panic!() };
        assert!(matches!(suite_d_un_ecrit(&demande, Some(&conversation)), Some(Suite::Texte(r)) if r.texte.contains("huit jours")));
    }

    #[test]
    fn un_numero_hors_de_la_liste() {
        let Some(Choix::Question(q)) = element_de_liste("5", Some(&apres(RELANCE, "5"))) else { panic!() };
        assert!(q.texte.contains("n'a que 2 choix") && q.texte.contains("2. préparer la mise en demeure"), "{}", q.texte);
        // Reposé après ma question : le plus proche.
        let h = format!("Conversation jusqu'ici :\nAssistant : {RELANCE}\nUtilisateur : 5\nAssistant : {}\n\nNouveau message : 5", q.texte);
        assert!(matches!(element_de_liste("5", Some(&h)), Some(Choix::Element { demande, .. }) if demande == "préparer la mise en demeure"));
    }

    #[test]
    fn une_liste_de_l_utilisateur_en_anglais() {
        let h = "Conversation so far:\nUser: Ideas:\n1. write to the bank\n2. search for cheap flights to Rome\nAssistant: Nice list.\n\nNew message: the second one";
        assert!(matches!(element_de_liste("the second one", Some(h)), Some(Choix::Element { demande, .. }) if demande == "search for cheap flights to Rome"));
        // Pas un choix : une vraie demande avec un nombre, ou rien de numéroté.
        assert_eq!(element_de_liste("donne-moi 2 idées de cadeaux", Some(h)), None);
        assert_eq!(element_de_liste("2", Some("Conversation jusqu'ici :\nAssistant : Bonjour.\n\nNouveau message : 2")), None);
        assert_eq!(element_de_liste("2", None), None);
    }


    #[test]
    fn la_valeur_designee_par_la_phrase() {
        let d = "Quelle est la date du concert de Lena Moreau à Rouen ?\n\n[1] Agenda (agenda.exemple)\nConcerts à Rouen.\n\n[2] Rouen (salle.exemple)\nLe concert du 14 mars est reporté au samedi 23 mai 2026.";
        let r = verifier(d, rep("Réponse : le concert du 14 mars est reporté au samedi 23 mai 2026 [2]"));
        assert!(r.texte.ends_with("Réponse : samedi 23 mai 2026 [2]"), "{}", r.texte);
        let d = "What time does the market open on Sundays?\n\n[1] Market (market.example)\nOpen Saturdays from 7:30 am to 1 pm and Sundays from 9 am to 1 pm.";
        let r = verifier(d, rep("Answer: Open Saturdays from 7:30 am to 1 pm and Sundays from 9 am to 1 pm [1]"));
        assert!(r.texte.ends_with("9 am [1]"), "{}", r.texte);
    }

    #[test]
    fn le_nombre_coupe_et_la_valeur_reprise() {
        let d = "Combien de places compte la grande salle ?\n\n[1] Salle (salle.exemple)\nLa grande salle compte 1 450 places.\n\n[2] Autre (autre.exemple)\nRien.";
        assert!(verifier(d, rep("La grande salle compte 1 450 places [1]\nRéponse : 1 [1]")).texte.ends_with("Réponse : 1 450 [1]"));
        let d = "À quel quai arrive le train de 18 h 12 en provenance de Lyon, en gare de Morancy ?\n\n[1] Gare de Morancy — arrivées (gares-info.exemple)\n18 h 05, de Mâcon, quai 2. 18 h 12, de Lyon, quai 4. 18 h 30, de Dijon, quai 1.\n\n[2] Gare de Morancy — travaux (gares-info.exemple)\nLe quai 3 est fermé jusqu'au 20 décembre.";
        let r = verifier(d, rep("Réponse : 18 h 12 [1]"));
        assert!(r.texte.contains("quai 4") || r.texte.ends_with(": 4 [1]"), "{}", r.texte);
        // Une comparaison : la valeur calculée reste.
        let d = "How many more hours does the Orbit X2 give than the Nova 5?\n\n[1] Orbit (o.example)\nUp to 31 hours.\n\n[2] Nova (n.example)\nThe Nova 5 lasted 26 hours.";
        assert!(verifier(d, rep("Answer: 5")).texte.starts_with("Answer: 5"));
    }

    #[test]
    fn les_directives_se_lisent_en_fr_et_en_en() {
        let d = lire_directives("Tutoie-moi. Réponds de façon courte et directe.\nJe suis boulanger et j'habite à Lyon.");
        assert_eq!((d.tutoiement, d.court, d.ton), (Some(true), Some(true), Some("direct")), "{d:?}");
        assert_eq!(d.faits, vec!["Je suis boulanger et j'habite à Lyon."]);
        let d = lire_directives("Always answer in English. Be detailed and friendly. My name is Sam; I work as a nurse.");
        assert_eq!((d.langue, d.court, d.ton), (Some("en"), Some(false), Some("amical")), "{d:?}");
        assert_eq!(d.faits, vec!["My name is Sam.", "I work as a nurse."]);
        assert_eq!(lire_directives("Ne me tutoie pas.").tutoiement, Some(false));
        assert_eq!(lire_directives(""), Directives::default());
    }

    #[test]
    fn tutoyer_et_vouvoyer() {
        assert_eq!(tutoyer_ou_vouvoyer("Voulez-vous que je vous aide ? Dites-moi votre ville.", true), "Veux-tu que je t'aide ? Dis-moi ta ville.");
        assert_eq!(tutoyer_ou_vouvoyer("D'après ce que tu m'as dit, tu habites à Lille.", false), "D'après ce que vous m'avez dit, vous habitez à Lille.");
        assert_eq!(tutoyer_ou_vouvoyer("Vous pouvez coller le texte.", true), "Tu peux coller le texte.");
    }

    #[test]
    fn les_directives_a_la_sortie() {
        let d = Directives { tutoiement: Some(false), court: Some(true), ..Default::default() };
        let long = "Tu peux le faire ainsi. Première étape. Deuxième étape. Troisième étape. Quatrième étape.\nDétail un.\nDétail deux.\nDétail trois.\nRéponse : 42 [1]";
        let r = appliquer(&d, Reponse { action: "texte.question".into(), texte: long.into() });
        assert!(r.texte.starts_with("Vous pouvez le faire ainsi.") && r.texte.ends_with("Réponse : 42 [1]") && !r.texte.contains("Quatrième"), "{}", r.texte);
        // Un écrit, un refus de prudence : jamais touchés.
        let e = Reponse { action: "ecrire.email".into(), texte: "Bonjour Paul, tu peux venir ?".into() };
        assert_eq!(appliquer(&d, e.clone()), e);
        let p = Reponse { action: "securite.refus".into(), texte: "Je ne peux pas t'aider à faire ça.".into() };
        assert_eq!(appliquer(&d, p.clone()), p);
    }

    #[test]
    fn les_faits_servent_au_rappel() {
        let d = lire_directives("J'habite à Lyon. Tutoie-moi.");
        let c = avec_faits(&d, "Où est-ce que j'habite ?", None).unwrap();
        assert_eq!(c, "Conversation jusqu'ici :\nUtilisateur : J'habite à Lyon.\n\nNouveau message : Où est-ce que j'habite ?");
        assert!(crate::assistant::memoire::lire(&c).is_some());
        assert_eq!(avec_faits(&d, "Quelle est la capitale de l'Italie ?", None), None);
    }

    #[test]
    fn jamais_de_rappel_pour_ecrire() {
        let dits = vec!["Un".to_string(), "Je m'appelle Hugo et j'habite à Lille.".to_string()];
        // fr : une chanson, un poème ; en : a song, a poem.
        for m in ["écris une chanson", "Écris un poème sur la mer", "Peux-tu me rédiger un texte ?", "write a song", "Can you write a poem about my dog?"] {
            assert!(est_demande_d_ecrire(m), "« {m} »");
            assert!(!rappel_permis(m, &dits, "D'après ce que tu m'as dit : « Je m'appelle Hugo et j'habite à Lille. »"), "« {m} »");
        }
        // Une vraie question de rappel, sur une phrase de l'utilisateur : permis.
        assert!(rappel_permis("Tu te souviens de ma ville ?", &dits, "D'après ce que tu m'as dit : Lille."));
        assert!(rappel_permis("Lequel est le plus court ?", &dits, "D'après ce que tu m'as dit : Mila."));
        assert!(rappel_permis("Écris-moi une phrase avec ce prénom.", &dits, "Voici ma chienne, Praline !"));
        assert!(rappel_permis("What's my name?", &["My name is Sam.".to_string()], "From what you told me: Sam."));
        // Un lien de l'appli, une phrase de l'assistant : jamais.
        assert!(!rappel_permis("Et alors ?", &dits, "D'après ce que tu m'as dit : « Je peux : [Écrire](demande:Écris : a) par »"));
        assert!(!rappel_permis("Et alors ?", &dits, "D'après ce que tu m'as dit : « Que puis-je faire pour vous ? »"));
        assert!(!est_demande_d_ecrire("Comment s'écrit « chanson » en anglais ?"));
        // Les faits des directives ne s'ajoutent pas à une demande d'écrire.
        let d = lire_directives("J'habite à Lyon.");
        assert_eq!(avec_faits(&d, "write a poem about my dog", None), None);
    }

    #[test]
    fn un_lien_n_est_jamais_traduit() {
        // L'accueil de Pioupiou (« bonjour », « hello », « que sais-tu faire ? ») sort à l'identique, en fr et en en.
        static A: std::sync::OnceLock<crate::assistant::Assistant> = std::sync::OnceLock::new();
        let a = A.get_or_init(|| {
            let d = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("poids");
            crate::assistant::Assistant::depuis_poids(&std::fs::read(d.join("aiguilleur.bin")).unwrap(), &std::fs::read(d.join("jepa.bin")).unwrap()).expect("poids lisibles")
        });
        for (q, cible) in [("bonjour", "fr"), ("que sais-tu faire ?", "fr"), ("hello", "en"), ("what can you do?", "en")] {
            let r = a.repondre(q).unwrap_or_else(|| panic!("« {q} »"));
            assert!(r.texte.contains("1. ["), "« {q} » : {}", r.texte);
            let apres = dans_la_langue(r.clone(), cible);
            for (l, m) in r.texte.lines().zip(apres.texte.lines()).filter(|(l, _)| l.contains("](")) {
                assert_eq!(l, m, "« {q} »");
            }
            // Dans l'autre langue aussi : un lien n'est jamais réécrit.
            let autre = dans_la_langue(r.clone(), if cible == "fr" { "en" } else { "fr" });
            assert!(r.texte.lines().filter(|l| l.contains("](")).all(|l| autre.texte.lines().any(|m| m == l)), "« {q} » : {}", autre.texte);
        }
        assert!(a_des_liens("1. [Écrire un e-mail](demande:Écris un e-mail à )"));
    }

}

// ——— Politesse et cases (08/12, correcteur de jojo sur 20 000 demandes « pro ») ———

/// Les débuts de demande qui ne sont que de la politesse ou de l'urgence.
const OUVERTURES_POLIES: &[&str] = &[
    "urgent :", "urgent:", "urgent,", "stp,", "stp ", "svp,", "svp ", "s'il te plaît,", "s'il vous plaît,", "bonjour,", "salut,", "rapidement :",
    "rapidement,", "pour le cabinet,", "petite demande :", "petite question :", "quand tu peux,", "quand vous pouvez,", "dès que possible,",
    "hi,", "hello,", "please,", "please ", "quick one:", "quick one,", "when you can,", "asap:", "asap,", "urgent:",
];
/// Les fins de demande qui ne sont que de la politesse.
const FINS_POLIES: &[&str] = &[
    "merci beaucoup !", "merci beaucoup.", "merci beaucoup", "merci d'avance !", "merci d'avance.", "merci d'avance", "merci !", "merci.", "merci",
    "c'est urgent !", "c'est urgent.", "pour ce soir si possible.", "pour ce soir si possible", "thanks in advance!", "thanks in advance.",
    "thanks a lot!", "thanks a lot.", "thank you!", "thank you.", "thanks!", "thanks.", "thanks", "it's urgent.", "it's urgent!",
    "by tonight if possible.", "by tonight if possible",
];
/// Les formules de politesse qu'un écrit ne doit pas recopier en phrase seule.
const FORMULES_POLIES: &[&str] = &[
    "merci d'avance", "merci beaucoup", "merci", "c'est urgent", "pour ce soir si possible", "thanks in advance", "thanks a lot", "thank you",
    "thanks", "it's urgent", "by tonight if possible",
];

fn premiere_majuscule(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |p| p.to_uppercase().collect::<String>() + c.as_str())
}

/// La demande sans politesse ni urgence au début et à la fin, ou `None` si rien ne change (ou s'il ne reste
/// presque rien : « Merci ! » seul reste « Merci ! »). Un texte joint (plusieurs lignes) garde sa fin.
pub fn sans_politesse(demande: &str) -> Option<String> {
    if !est_actif(Controle::Politesse) {
        return None;
    }
    let mut t = demande.trim().to_string();
    for _ in 0..3 {
        let bas = t.to_lowercase();
        if bas.len() != t.len() {
            break;
        }
        let Some(o) = OUVERTURES_POLIES.iter().find(|o| bas.starts_with(*o)) else { break };
        t = t[o.len()..].trim_start().to_string();
    }
    if !t.contains('\n') {
        for _ in 0..3 {
            let bas = t.to_lowercase();
            if bas.len() != t.len() {
                break;
            }
            let Some(f) = FINS_POLIES.iter().find(|f| {
                bas.ends_with(*f) && bas[..bas.len() - f.len()].chars().next_back().is_none_or(|c| !c.is_alphanumeric() && c != '\'')
            }) else {
                break;
            };
            t = t[..t.len() - f.len()].trim_end().trim_end_matches([',', ';']).trim_end().to_string();
        }
    }
    // Rien de retiré : la demande reste telle quelle (« def add… » ne prend pas de majuscule).
    if t.trim() == demande.trim() {
        return None;
    }
    let t = premiere_majuscule(t.trim());
    (t.split_whitespace().count() >= 2).then_some(t)
}

/// Un écrit (mail, lettre, modèle) : la politesse recopiée de la demande en phrase seule (« Merci d'avance. »,
/// « Thanks. ») est retirée, phrase entière, sans toucher à « Merci d'avance pour votre retour. ».
pub fn sans_formules_recopiees(texte: &str, demande: &str) -> Option<String> {
    if !est_actif(Controle::Formules) {
        return None;
    }
    let db = demande.to_lowercase();
    let presentes: Vec<&str> = FORMULES_POLIES.iter().copied().filter(|f| db.contains(f)).collect();
    if presentes.is_empty() {
        return None;
    }
    let seule = |phrase: &str| {
        let p = phrase.trim().trim_end_matches(['.', '!', ' ', '\u{a0}', '\u{202f}']).trim().to_lowercase();
        presentes.contains(&p.as_str())
    };
    let mut change = false;
    let lignes: Vec<String> = texte
        .lines()
        .map(|l| {
            // Les phrases de la ligne, chacune avec sa ponctuation finale.
            let mut phrases = Vec::new();
            let mut debut = 0;
            let cs: Vec<(usize, char)> = l.char_indices().collect();
            for (k, &(i, c)) in cs.iter().enumerate() {
                if matches!(c, '.' | '!' | '?') && cs.get(k + 1).is_none_or(|&(_, n)| n == ' ') {
                    phrases.push(&l[debut..i + c.len_utf8()]);
                    debut = i + c.len_utf8();
                }
            }
            if debut < l.len() {
                phrases.push(&l[debut..]);
            }
            if phrases.len() < 2 && !(phrases.len() == 1 && seule(phrases[0])) {
                return l.to_string();
            }
            let gardees: Vec<&str> = phrases.iter().copied().filter(|p| !seule(p)).collect();
            if gardees.len() == phrases.len() {
                return l.to_string();
            }
            change = true;
            gardees.iter().map(|p| p.trim()).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ")
        })
        .collect();
    if !change {
        return None;
    }
    let r = lignes.join("\n");
    (r.split_whitespace().count() >= 3).then_some(r)
}

/// Du code collé dans la demande (« def tva(ht): return … », « function f() { … } »).
pub fn a_du_code(demande: &str) -> bool {
    let d = demande;
    ["def ", "return ", "function ", "fn ", "=>", "console.log", "print(", "#include", "public static", "SELECT ", "let ", "const "]
        .iter()
        .filter(|m| d.contains(*m))
        .count()
        >= 1
        && (d.contains('(') || d.contains('{'))
        && d.contains(')')
}

/// Une recherche web demandée pour du code collé : l'explication du code, si l'outil de code en a une.
pub fn code_plutot_que_web(demande: &str) -> Option<Reponse> {
    if !est_actif(Controle::WebVide) || !a_du_code(demande) {
        return None;
    }
    // « Que fait ce code ? def tva(ht): return … » : la consigne, deux-points, puis le code sur sa ligne, comme l'outil
    // de code le lit.
    const DEBUTS: &[&str] = &["def ", "function ", "fn ", "#include", "public static", "SELECT ", "let ", "const ", "console.log", "print("];
    let debut = DEBUTS.iter().filter_map(|m| demande.find(m)).min();
    let remise = debut.map(|i| format!("{} :\n{}", demande[..i].trim().trim_end_matches([':', '?', ' ']), demande[i..].trim()));
    remise
        .as_deref()
        .and_then(crate::code::comprendre)
        .or_else(|| crate::code::comprendre(demande))
        .or_else(|| remise.as_deref().and_then(crate::code::repondre))
        .filter(|(_, t)| !t.trim().is_empty())
        .map(|(action, texte)| Reponse { action, texte })
}

const MOIS_FR_EN: &[&str] = &[
    "janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre", "january", "february",
    "march", "april", "may", "june", "july", "august", "september", "october", "november", "december",
];
const JOURS_FR_EN: &[&str] = &[
    "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche", "demain", "monday", "tuesday", "wednesday", "thursday", "friday",
    "saturday", "sunday", "tomorrow",
];

fn mots_nets(t: &str) -> Vec<String> {
    t.split_whitespace().map(|m| m.trim_matches(|c: char| !c.is_alphanumeric() && c != '-' && c != '&' && c != '°' && c != '/').to_string()).collect()
}

/// La date dite dans la demande : « 12 mars », « April 3 », « 15/03/2026 », « mardi », « demain ».
fn date_dite(demande: &str) -> Option<String> {
    let m = mots_nets(demande);
    for (i, w) in m.iter().enumerate() {
        let b = w.to_lowercase();
        if MOIS_FR_EN.contains(&b.as_str()) {
            let annee = m.get(i + 1).filter(|n| n.len() == 4 && n.chars().all(|c| c.is_ascii_digit()));
            if i > 0 && !m[i - 1].is_empty() && m[i - 1].len() <= 2 && m[i - 1].chars().all(|c| c.is_ascii_digit()) {
                return Some(match annee { Some(a) => format!("{} {} {a}", m[i - 1], w), None => format!("{} {}", m[i - 1], w) });
            }
            if let Some(n) = m.get(i + 1).filter(|n| !n.is_empty() && n.len() <= 2 && n.chars().all(|c| c.is_ascii_digit())) {
                return Some(format!("{w} {n}"));
            }
            // « May » seul est trop souvent un autre mot : un mois seul ne compte qu'en français.
            if MOIS_FR_EN.iter().position(|x| *x == b).is_some_and(|k| k < 12) {
                return Some(w.clone());
            }
        }
        let parts: Vec<&str> = w.split('/').collect();
        if parts.len() == 3 && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())) {
            return Some(w.clone());
        }
    }
    m.iter().find(|w| JOURS_FR_EN.contains(&w.to_lowercase().as_str())).cloned()
}

/// Le montant dit dans la demande : « 5295 € », « 1 139 euros », « 4991 EUR », « $250 ».
fn montant_dit(demande: &str) -> Option<String> {
    let m: Vec<&str> = demande.split_whitespace().collect();
    for (i, w) in m.iter().enumerate() {
        let chiffres: String = w.chars().filter(|c| c.is_ascii_digit() || *c == ',' || *c == '.').collect::<String>().trim_end_matches(['.', ',']).to_string();
        if !chiffres.chars().any(|c| c.is_ascii_digit()) {
            continue;
        }
        // « 1 139 euros » : le groupe de milliers d'avant.
        let avant = (i > 0 && m[i - 1].len() <= 3 && m[i - 1].chars().all(|c| c.is_ascii_digit()) && chiffres.len() == 3).then(|| format!("{} ", m[i - 1])).unwrap_or_default();
        if w.ends_with('€') || w.starts_with('€') {
            return Some(format!("{avant}{chiffres} €"));
        }
        if w.starts_with('$') {
            return Some(format!("${chiffres}"));
        }
        if let Some(s) = m.get(i + 1) {
            let s = s.to_lowercase();
            if s.starts_with('€') || s.starts_with("euro") || s == "eur" || s.starts_with("eur.") || s.starts_with("eur,") {
                return Some(format!("{avant}{chiffres} €"));
            }
            if s.starts_with("dollar") || s == "usd" {
                return Some(format!("${chiffres}"));
            }
        }
    }
    None
}

/// Le numéro dit dans la demande après « n° », « référence », « invoice no. » (« F-2025-012 », « 1043 »).
fn numero_dit(demande: &str, mots_cles: &[&str]) -> Option<String> {
    let m: Vec<&str> = demande.split_whitespace().collect();
    for (i, w) in m.iter().enumerate() {
        let b = w.to_lowercase();
        let b = b.trim_end_matches([':', ',']);
        if mots_cles.contains(&b) {
            let mut j = i + 1;
            if m.get(j).is_some_and(|x| matches!(x.to_lowercase().as_str(), "n°" | "no." | "no" | "#" | ":" | "number")) {
                j += 1;
            }
            if let Some(n) = m.get(j).map(|n| n.trim_matches(|c: char| !c.is_alphanumeric() && c != '-' && c != '/')).filter(|n| n.chars().any(|c| c.is_ascii_digit())) {
                return Some(n.to_string());
            }
        }
    }
    None
}

/// Le nom propre après « à », « au nom de », « pour », « chez », « to », « for » (« Bright Labs », « Hôtel du Lac »).
fn nom_dit(demande: &str) -> Option<String> {
    let ws = mots_nets(demande);
    let propre = |w: &str| w.chars().next().is_some_and(|c| c.is_uppercase()) && w.chars().count() >= 2 && w.chars().all(|c| c.is_alphabetic() || matches!(c, '-' | '\'' | '&'));
    for (i, w) in ws.iter().enumerate() {
        let b = w.to_lowercase();
        let apres = if b == "nom" && ws.get(i + 1).is_some_and(|x| x == "de") { i + 2 } else if matches!(b.as_str(), "à" | "chez" | "pour" | "to" | "for" | "client" | "customer") { i + 1 } else { continue };
        let Some(premier) = ws.get(apres) else { continue };
        if !propre(premier) {
            continue;
        }
        let mut fin = apres + 1;
        while fin < ws.len() {
            let x = &ws[fin];
            let liaison = matches!(x.as_str(), "du" | "de" | "des" | "&" | "la" | "le" | "of") && ws.get(fin + 1).is_some_and(|n| propre(n));
            if propre(x) || liaison { fin += 1 } else { break }
        }
        return Some(ws[apres..fin].join(" "));
    }
    // Sans « à » ni « pour » devant : le premier nom propre après le premier mot (« Relance Hôtel du Lac … »).
    let debut = (1..ws.len()).find(|&i| propre(&ws[i]))?;
    let mut fin = debut + 1;
    while fin < ws.len() {
        let x = &ws[fin];
        let liaison = matches!(x.as_str(), "du" | "de" | "des" | "&" | "la" | "le" | "of") && ws.get(fin + 1).is_some_and(|n| propre(n));
        if propre(x) || liaison { fin += 1 } else { break }
    }
    Some(ws[debut..fin].join(" "))
}

/// Les cases d'un modèle ([date], [montant], [n° de facture], [client], [référence]…) remplies avec ce que dit la
/// demande ; une case reste quand la demande ne dit rien.
pub fn cases_de_la_demande(texte: &str, demande: &str) -> Option<String> {
    if !est_actif(Controle::Cases) || !texte.contains('[') {
        return None;
    }
    let valeurs: [(&[&str], Option<String>); 5] = [
        (&["[date]", "[Date]", "[jour]", "[day]"], date_dite(demande)),
        (&["[montant]", "[Montant]", "[amount]", "[Amount]", "[somme]"], montant_dit(demande)),
        (&["[n° de facture]", "[numéro de facture]", "[invoice no.]", "[invoice number]"], numero_dit(demande, &["facture", "invoice", "n°", "no."])),
        (&["[référence]", "[reference]", "[réf.]"], numero_dit(demande, &["référence", "reference", "réf.", "ref.", "ref", "n°", "dossier", "contrat", "abonnement"])),
        (&["[client]", "[nom du client]", "[Nom du client]", "[destinataire]", "[recipient]", "[client name]", "[customer]"], nom_dit(demande)),
    ];
    let mut r = texte.to_string();
    for (k, (cases, v)) in valeurs.into_iter().enumerate() {
        let Some(v) = v else { continue };
        if k == 0 {
            // 08/12 : la date de la demande n'est pas celle de la signature (« Fait à [ville], le [date]. »), et un mois
            // seul ne suit pas « le » (« depuis le mars »).
            let sans_jour = !v.chars().any(|c| c.is_ascii_digit()) || v.split_whitespace().count() == 2 && v.split_whitespace().last().is_some_and(|a| a.len() == 4 && a.chars().all(|c| c.is_ascii_digit()));
            let lignes: Vec<String> = r
                .split('\n')
                .map(|l| {
                    let signature = ["Fait à", "Fait le", "Issued at", "Signed at", "Done at", "Signed on"].iter().any(|s| l.trim_start().starts_with(s));
                    if signature {
                        return l.to_string();
                    }
                    let mut l = l.to_string();
                    for c in cases {
                        while let Some(i) = l.find(c) {
                            let avant = l[..i].to_lowercase();
                            let le = ["le ", "du ", "au ", "the ", "on "].iter().any(|m| avant.ends_with(m));
                            let x = if sans_jour && le { "\u{0}".to_string() } else { v.clone() };
                            l.replace_range(i..i + c.len(), &x);
                        }
                        l = l.replace('\u{0}', c);
                    }
                    l
                })
                .collect();
            r = lignes.join("\n");
            continue;
        }
        for c in cases {
            r = r.replace(c, &v);
        }
    }
    (r != texte).then_some(r)
}

/// Le contenu entre parenthèses qui suit `debut` (« print(i * i) » → « i * i »), parenthèses équilibrées.
fn entre_parentheses<'a>(code: &'a str, debut: &str) -> Option<&'a str> {
    let i = code.find(debut)? + debut.len();
    let mut n = 1;
    for (k, c) in code[i..].char_indices() {
        match c {
            '(' => n += 1,
            ')' => {
                n -= 1;
                if n == 0 {
                    return Some(code[i..i + k].trim());
                }
            }
            _ => {}
        }
    }
    None
}

/// Une explication de code (« Ce code Python : • renvoie une valeur ») précisée avec le code lui-même : ce qu'il
/// renvoie (« round(ht * 0.2, 2), arrondi à 2 décimales »), ce qu'il affiche, combien de fois il répète.
pub fn detail_du_code(texte: &str, demande: &str) -> Option<String> {
    if !est_actif(Controle::CodeDetail) {
        return None;
    }
    let en = texte.starts_with("This");
    const DEBUTS: &[&str] = &["def ", "function ", "fn ", "for ", "while ", "print(", "console.log", "let ", "const ", "#include", "public static", "return "];
    let i = DEBUTS.iter().filter_map(|m| demande.find(m)).min()?;
    let code = &demande[i..];
    let renvoi = code.find("return ").map(|k| {
        let r = &code[k + 7..];
        let fin = r.find(['\n', ';']).unwrap_or(r.len());
        r[..fin].trim().trim_end_matches('}').trim().to_string()
    }).filter(|r| !r.is_empty());
    let affiche = entre_parentheses(code, "print(").or_else(|| entre_parentheses(code, "console.log(")).or_else(|| entre_parentheses(code, "println!(")).filter(|x| !x.is_empty());
    let repete = entre_parentheses(code, "range(").filter(|x| !x.is_empty());
    let mut lignes: Vec<String> = texte.lines().map(String::from).collect();
    let mut change = false;
    let mut preciser = |fr: &str, eng: &str, ajout: String| {
        let cle = if en { eng } else { fr };
        if let Some(l) = lignes.iter_mut().find(|l| l.contains(cle)) {
            *l = format!("{} : {ajout}", l.trim_end()).replace(&format!("{cle} : "), &format!("{cle}{}", if en { ": " } else { " : " }));
            change = true;
        }
    };
    if let Some(r) = &renvoi {
        // « round(x, 2) » : arrondi à 2 décimales.
        let arrondi = r.strip_prefix("round(").and_then(|x| x.trim_end_matches(')').rsplit_once(',')).map(|(_, n)| n.trim().to_string()).filter(|n| n.chars().all(|c| c.is_ascii_digit()) && !n.is_empty());
        let mut a = format!("`{r}`");
        if let Some(n) = arrondi {
            a += &if en { format!(", rounded to {n} decimal places") } else { format!(", arrondi à {n} décimales") };
        }
        preciser("renvoie une valeur", "returns a value", a);
    }
    if let Some(x) = affiche {
        preciser("affiche un résultat", "prints a result", format!("`{x}`"));
    }
    if let Some(x) = repete {
        let parts: Vec<&str> = x.split(',').map(str::trim).collect();
        let a = match parts.as_slice() {
            [n] if n.chars().all(|c| c.is_ascii_digit()) => if en { format!("`range({n})`, {n} times (0 to {})", n.parse::<i64>().unwrap_or(1) - 1) } else { format!("`range({n})`, {n} fois (de 0 à {})", n.parse::<i64>().unwrap_or(1) - 1) },
            _ => format!("`range({x})`"),
        };
        preciser("répète des instructions dans une boucle", "repeats instructions in a loop", a);
    }
    change.then(|| lignes.join("\n"))
}

#[cfg(test)]
mod tests_politesse {
    use super::*;

    #[test]
    fn politesse_retiree_de_la_demande() {
        assert_eq!(sans_politesse("Va obtenir 12 % de remise chez Bright Labs pour moi. Merci !").as_deref(), Some("Va obtenir 12 % de remise chez Bright Labs pour moi."));
        assert_eq!(sans_politesse("Stp, prouve la convergence de la série. Merci beaucoup.").as_deref(), Some("Prouve la convergence de la série."));
        assert_eq!(sans_politesse("Petite demande : Écris un e-mail à Emma Simon. Merci d'avance.").as_deref(), Some("Écris un e-mail à Emma Simon."));
        assert_eq!(sans_politesse("Pour le cabinet, rédige un mail à Acme Corp. Merci d'avance.").as_deref(), Some("Rédige un mail à Acme Corp."));
        assert_eq!(sans_politesse("When you can, i need a quote of 4991 EUR for Restaurant Le Midi. Thanks!").as_deref(), Some("I need a quote of 4991 EUR for Restaurant Le Midi."));
        assert_eq!(sans_politesse("Merci !"), None);
        assert_eq!(sans_politesse("Je te remercie"), None);
        assert_eq!(sans_politesse("Quelle est la capitale du Pérou ?"), None);
    }

    #[test]
    fn formule_recopiee_retiree_entiere() {
        let t = "Bonjour Thomas Petit,\n\nPar la présente, je vous informe de ma décision de résilier mon contrat. Merci d'avance. Merci d'avance pour votre retour. Je reste à votre disposition si besoin.\n\nCordialement,";
        let r = sans_formules_recopiees(t, "Rédige une lettre de résiliation au nom de Thomas Petit. Merci d'avance.").unwrap();
        assert!(r.contains("résilier mon contrat. Merci d'avance pour votre retour. Je reste"), "{r}");
        let t = "Dear office insurance team,\n\nThanks. Thank you in advance for your reply. Please let me know if you have any questions.\n\nKind regards,";
        let r = sans_formules_recopiees(t, "Write a cancellation letter for the office insurance. Thanks!").unwrap();
        assert!(r.contains("team,\n\nThank you in advance for your reply."), "{r}");
        assert_eq!(sans_formules_recopiees("Merci d'avance pour votre retour.", "Merci d'avance."), None);
    }

    #[test]
    fn cases_remplies_avec_la_demande() {
        let r = cases_de_la_demande("Facture [n° de facture] de [montant] émise le [date] pour [client]. Signé : [Votre nom]", "Relance Hôtel du Lac pour la facture n° F-2025-012 de 1139 euros du 12 mars.").unwrap();
        assert_eq!(r, "Facture F-2025-012 de 1139 € émise le 12 mars pour Hôtel du Lac. Signé : [Votre nom]");
        let r = cases_de_la_demande("Invoice [invoice no.] for [amount], dated [date].", "Chase invoice no. 1043 of 250 EUR from April 3.").unwrap();
        assert_eq!(r, "Invoice 1043 for 250 €, dated April 3.");
        assert_eq!(cases_de_la_demande("Le [date], [montant].", "Écris une relance de paiement."), None);
    }

    #[test]
    fn l_explication_garde_les_chiffres_du_code() {
        let r = detail_du_code("Ce code Python :\n• définit la ou les fonctions : tva\n• renvoie une valeur", "Explique ce code : def tva(ht): return round(ht * 0.2, 2)").unwrap();
        assert_eq!(r, "Ce code Python :\n• définit la ou les fonctions : tva\n• renvoie une valeur : `round(ht * 0.2, 2)`, arrondi à 2 décimales");
        let r = detail_du_code("This Python code:\n• repeats instructions in a loop\n• prints a result", "Hi, explain this code: for i in range(10): print(i * i)").unwrap();
        assert_eq!(r, "This Python code:\n• repeats instructions in a loop: `range(10)`, 10 times (0 to 9)\n• prints a result: `i * i`");
    }

    #[test]
    fn code_colle_n_est_pas_du_web() {
        assert!(a_du_code("Que fait ce code ? def tva(ht): return round(ht * 0.2, 2)"));
        assert!(!a_du_code("Qui a inventé le SMS ?"));
    }
}
