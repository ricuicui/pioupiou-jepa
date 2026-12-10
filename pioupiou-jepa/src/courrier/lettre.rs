// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! La lettre toujours écrite, avec tous les détails donnés (10/12, Tony : « Écrire un courrier 32,06 améliore »).
//!
//! À l'épreuve « Écrire un courrier » de jojo, 116 demandes sur 300 restaient sans lettre, une trentaine recevaient
//! « Voulez-vous ce modèle ? » et les autres perdaient un nom, une date, un montant ou un numéro. Ici :
//! - [`details`] relève ce que la demande donne, tel qu'il est écrit ;
//! - [`completer`] remet dans la lettre ce qui y manque : « À l'attention de… » et une ligne « Références : … » ;
//! - le choix du modèle est dans `appels.rs` (`lettre`). Rien n'est inventé : tout vient de la demande ou du modèle.

/// Ce que la demande donne, recopié tel quel.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Details {
    pub noms: Vec<String>,
    pub references: Vec<String>,
    pub dates: Vec<String>,
    pub montants: Vec<String>,
}

const MOIS: &[&str] = &[
    "janvier", "février", "fevrier", "mars", "avril", "mai", "juin", "juillet", "août", "aout", "septembre", "octobre", "novembre", "décembre", "decembre", "january", "february", "march", "april", "may", "june", "july",
    "august", "september", "october", "november", "december",
];
/// Ce qu'un numéro désigne (« dossier 33-912 », « policy no. A-5520 »).
const LIBELLES: &[&str] = &[
    "dossier", "contrat", "client", "cliente", "commande", "facture", "compte", "police", "devis", "bail", "référence", "reference", "réf", "ref", "numéro", "abonnement", "chèque", "sinistre", "adhérent", "allocataire",
    "file", "contract", "customer", "order", "invoice", "account", "policy", "quote", "lease", "number", "subscription", "cheque", "check", "claim", "member", "case", "booking", "réservation",
];
const NUMERO: &[&str] = &["n°", "no", "no.", "nº", "numéro", "number", "#", "num", "num."];
const CIVILITES: &[&str] = &["M.", "Mme", "Mlle", "Mr", "Mr.", "Mrs", "Mrs.", "Ms", "Ms.", "Dr", "Dr.", "Me", "Monsieur", "Madame"];
/// Noms communs qui ouvrent le nom d'un organisme (« la mairie de Rennes », « l'agence Immo Sud »).
const ORGANISMES: &[&str] = &[
    "société", "agence", "mairie", "banque", "école", "association", "clinique", "entreprise", "compagnie", "garage", "cabinet", "syndic", "restaurant", "hôtel", "lycée", "collège", "université", "boulangerie", "magasin",
    "fondation", "boutique", "pharmacie", "hôpital", "crèche", "club", "régie", "préfecture", "menuiserie", "fromagerie", "librairie", "résidence", "maison", "mutuelle", "caisse",
];
/// Et ceux qui le ferment, en anglais (« Orangeo Ltd », « Credit Nord bank »).
const ORGANISMES_EN: &[&str] = &["ltd", "ltd.", "inc", "inc.", "plc", "llc", "agency", "bank", "council", "school", "clinic", "company", "college", "university", "garage", "hospital", "association", "club", "foundation", "insurance"];

fn net(m: &str) -> &str {
    m.trim_matches(|c: char| matches!(c, ',' | ';' | ':' | '!' | '?' | '(' | ')' | '«' | '»' | '"' | '“' | '”')).trim_end_matches('.')
}
fn chiffre(m: &str) -> bool {
    m.chars().any(|c| c.is_ascii_digit())
}
fn maj(m: &str) -> bool {
    m.chars().next().is_some_and(char::is_uppercase)
}
/// Le mot finit-il un groupe (virgule, point…) ? « M. » et « no. » ne comptent pas.
fn coupe(m: &str) -> bool {
    m.ends_with([',', ';', ':', '!', '?', ')']) || m.ends_with('.') && !CIVILITES.contains(&m) && !NUMERO.contains(&m.to_lowercase().as_str())
}

/// Relève les détails de la demande.
pub fn details(demande: &str) -> Details {
    let t = demande.replace(['\u{a0}', '\u{202f}'], " ").replace('’', "'");
    let m: Vec<&str> = t.split_whitespace().collect();
    let bas: Vec<String> = m.iter().map(|x| net(x).to_lowercase()).collect();
    let mut pris = vec![false; m.len()];
    let mut d = Details::default();
    let groupe = |a: usize, b: usize| net(&m[a..b].join(" ")).to_string();

    // Montants : « 1 380 € », « €1,380 », « 560 euros ».
    for i in 0..m.len() {
        let x = net(m[i]);
        let devise = x.contains(['€', '$', '£']) || matches!(bas[i].as_str(), "euro" | "euros" | "dollars" | "pounds");
        if !devise || pris[i] {
            continue;
        }
        let mut a = i;
        while a > 0 && !coupe(m[a - 1]) && m[a - 1].chars().all(|c| c.is_ascii_digit() || matches!(c, ',' | '.')) && chiffre(m[a - 1]) && (a == i && !chiffre(x) || m[a].chars().take_while(char::is_ascii_digit).count() == 3) {
            a -= 1;
        }
        if (a..=i).any(|k| chiffre(m[k])) {
            d.montants.push(groupe(a, i + 1));
            pris[a..=i].fill(true);
        }
    }
    // Dates : « 1er février 2027 », « April 28, 2027 », « 12/12/2026 ».
    let jour = |x: &str| {
        let n: String = x.chars().take_while(char::is_ascii_digit).collect();
        (1..=2).contains(&n.len()) && matches!(&x[n.len()..], "" | "er" | "st" | "nd" | "rd" | "th")
    };
    let annee = |i: usize| bas.get(i).is_some_and(|x| x.len() == 4 && x.chars().all(|c| c.is_ascii_digit()) && (x.starts_with("19") || x.starts_with("20")));
    for i in 0..m.len() {
        let (a, mut b) = if MOIS.contains(&bas[i].as_str()) && i > 0 && jour(&bas[i - 1]) && !coupe(m[i - 1]) {
            (i - 1, i + 1)
        } else if MOIS.contains(&bas[i].as_str()) && bas.get(i + 1).is_some_and(|x| jour(x)) {
            (i, i + 2)
        } else if bas[i].matches('/').count() == 2 && bas[i].chars().all(|c| c.is_ascii_digit() || c == '/') {
            (i, i + 1)
        } else {
            continue;
        };
        if annee(b) && (!coupe(m[b - 1]) || m[b - 1].ends_with(',')) {
            b += 1;
        }
        if pris[a..b].iter().any(|p| *p) {
            continue;
        }
        d.dates.push(groupe(a, b));
        pris[a..b].fill(true);
    }
    // Numéros : « CT-48213 », « dossier 33-912 », « contrat n° 2026-0457 », « customer 908144 ».
    for i in 0..m.len() {
        let x = net(m[i]).trim_start_matches(['#', '°']);
        if pris[i] || !chiffre(x) {
            continue;
        }
        let colle = bas[i].starts_with("n°") || bas[i].starts_with('#');
        let code = x.chars().filter(char::is_ascii_digit).count() >= 2 && x.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '/' | '°')) && (x.contains('-') || x.chars().any(|c| c.is_ascii_uppercase()));
        let mut a = i;
        while a > 0 && NUMERO.contains(&m[a - 1].to_lowercase().as_str()) {
            a -= 1;
        }
        let nomme = a > 0 && LIBELLES.contains(&bas[a - 1].as_str()) && !coupe(m[a - 1]);
        if !(code || colle || a < i || nomme && x.chars().all(|c| c.is_ascii_digit())) {
            continue;
        }
        if nomme {
            a -= 1;
        }
        d.references.push(groupe(a, i + 1));
        pris[a..=i].fill(true);
    }
    // Noms : « M. Bernard Lefèvre », « la mairie de Rennes », « l'agence Immo Sud », « Orangeo Ltd », « à Sophie ».
    let suite = |mut b: usize| {
        while b < m.len() && b > 0 && !coupe(m[b - 1]) && !pris[b] && (maj(m[b]) || matches!(bas[b].as_str(), "de" | "du" | "des" | "la") && m.get(b + 1).is_some_and(|x| maj(x)) && !pris[b + 1]) {
            b += 1;
        }
        b
    };
    let mut i = 0;
    while i < m.len() {
        if pris[i] {
            i += 1;
            continue;
        }
        let commun = bas[i].trim_start_matches("l'").trim_start_matches("d'");
        let (mut a, mut b) = (i, i);
        if CIVILITES.contains(&m[i]) && m.get(i + 1).is_some_and(|x| maj(x)) {
            b = suite(i + 1);
        } else if ORGANISMES.contains(&commun) && !maj(m[i]) && !coupe(m[i]) {
            let z = suite(i + 1);
            let z = if z == i + 1 && m.get(i + 1).is_some_and(|x| x.starts_with("d'") && x[2..].starts_with(char::is_uppercase)) { suite(i + 2) } else { z };
            if z > i + 1 {
                b = z;
                if a > 0 && matches!(bas[a - 1].as_str(), "la" | "le") {
                    a -= 1;
                }
            }
        } else if maj(m[i]) && !MOIS.contains(&bas[i].as_str()) && (i > 0 && !m[i - 1].ends_with(['.', '!', '?', ':'])) {
            let mut z = suite(i + 1);
            let mut org = bas[i..z].iter().any(|x| ORGANISMES_EN.contains(&x.as_str()));
            if !coupe(m[z - 1]) && bas.get(z).is_some_and(|x| ORGANISMES_EN.contains(&x.as_str())) {
                z += 1;
                org = true;
            }
            let vers = matches!(bas[i - 1].as_str(), "à" | "to" | "chez" | "dear" | "bonjour" | "hello" | "with" | "from");
            if org || vers && m[i].chars().count() > 1 {
                b = z;
            }
        }
        if b > a {
            // Sans l'article de la contraction : « de l'agence » → « l'agence ».
            let n = groupe(a, b);
            let n = n.strip_prefix("d'").map_or(n.clone(), String::from);
            // « du garage Morin », « au cabinet Morin » : « le garage Morin ».
            let n = if a > 0 && matches!(bas[a - 1].as_str(), "du" | "au") && !maj(&n) { format!("le {n}") } else { n };
            if !d.noms.contains(&n) {
                d.noms.push(n);
            }
            i = b;
        } else {
            i += 1;
        }
    }
    d
}

fn simple(t: &str) -> String {
    t.to_lowercase().replace('’', "'").chars().filter(|c| c.is_alphanumeric()).collect()
}
/// Sans l'article de tête, pour comparer.
fn sans_article(n: &str) -> &str {
    ["la ", "le ", "les ", "l'", "the "].iter().find_map(|a| n.strip_prefix(a)).unwrap_or(n)
}
fn dedans(lettre: &str, x: &str) -> bool {
    // « M. Lefèvre » est bien dans « Bonjour Monsieur Lefèvre ».
    let x = x.split_once(' ').filter(|(c, _)| CIVILITES.contains(c)).map_or(x, |(_, nom)| nom);
    simple(lettre).contains(&simple(sans_article(x)))
}

/// « facture F-3307 » est dans « la facture n° F-3307 », pas dans « mon compte F-3307 ».
fn reference_dedans(lettre: &str, x: &str) -> bool {
    if dedans(lettre, x) {
        return true;
    }
    let Some(code) = x.split_whitespace().last() else { return true };
    let libelle = x.split_whitespace().next().unwrap_or("").to_lowercase();
    let m: Vec<&str> = lettre.split_whitespace().collect();
    m.iter().enumerate().any(|(i, y)| simple(y) == simple(code) && (!LIBELLES.contains(&libelle.as_str()) || m[i.saturating_sub(2)..i].iter().any(|z| simple(z) == libelle)))
}

/// Les détails de la demande qui ne sont pas dans la lettre.
pub fn manquants(demande: &str, lettre: &str) -> Details {
    let mut d = details(demande);
    d.references.retain(|x| !reference_dedans(lettre, x));
    for l in [&mut d.noms, &mut d.dates, &mut d.montants] {
        l.retain(|x| !dedans(lettre, x));
    }
    d
}

impl Details {
    pub fn vide(&self) -> bool {
        self.noms.is_empty() && self.references.is_empty() && self.dates.is_empty() && self.montants.is_empty()
    }
}

/// « À l'attention de la mairie », « du garage Dupont ».
fn attention(nom: &str, en: bool) -> String {
    if en {
        return format!("To: {nom}");
    }
    nom.strip_prefix("le ").map_or_else(|| format!("À l'attention de {nom}"), |r| format!("À l'attention du {r}"))
}

/// Remet dans la lettre les détails qui y manquent : le destinataire sous l'objet, puis « Références : … ».
pub fn completer(demande: &str, lettre: &str, en: bool) -> String {
    let d = manquants(demande, lettre);
    if d.vide() {
        return lettre.to_string();
    }
    let mut ajout: Vec<String> = d.noms.iter().take(1).map(|n| attention(n, en)).collect();
    let reste: Vec<String> = d.references.iter().chain(&d.dates).chain(&d.montants).chain(d.noms.iter().skip(1)).cloned().collect();
    if !reste.is_empty() {
        ajout.push(format!("{}{}", if en { "References: " } else { "Références : " }, reste.join(", ")));
    }
    // Après l'objet s'il y en a un ; sinon avant la salutation ; jamais avant le titre « … (modèle à compléter) : ».
    let lignes: Vec<&str> = lettre.lines().collect();
    let objet = lignes.iter().position(|l| ["objet", "subject"].iter().any(|o| l.trim_start().to_lowercase().starts_with(o)));
    let titre = lignes.first().is_some_and(|l| l.ends_with(':') && lignes.get(1).is_some_and(|x| x.is_empty()));
    let i = objet.map_or(if titre { 2 } else { 0 }, |o| o + 1);
    let mut r: Vec<String> = lignes[..i].iter().map(|l| l.to_string()).collect();
    r.extend(ajout);
    if lignes.get(i).is_some_and(|l| !l.trim().is_empty()) {
        r.push(String::new());
    }
    r.extend(lignes[i..].iter().map(|l| l.to_string()));
    r.join("\n")
}

/// Un e-mail collé, avec ou sans consigne devant : une salutation et une formule de fin.
pub fn mail_colle(demande: &str) -> bool {
    let b = demande.to_lowercase();
    let un = |l: &[&str]| l.iter().any(|x| b.contains(x));
    b.split_whitespace().count() >= 15
        && un(&["bonjour", "madame,", "monsieur,", "hello,", "hello ", "dear ", "hi "])
        && un(&["cordialement", "merci", "bien à vous", "salutations", "regards", "thank you", "thanks", "sincerely", "bonne journée"])
        // « Résume ce mail : … », « traduis… » demandent autre chose qu'une réponse.
        && (["objet", "subject", "réponds", "répondre", "accepte", "décline", "refuse", "confirme", "reply", "respond", "answer", "accept", "decline", "politely", "poliment", "confirm"].iter().any(|x| b.trim_start().starts_with(x)))
}

/// La demande nomme-t-elle un écrit à envoyer, ou demande-t-elle d'écrire à quelqu'un ?
pub fn demande_un_courrier(demande: &str) -> bool {
    let m: Vec<String> = demande.to_lowercase().split(|c: char| !c.is_alphanumeric() && c != '-').filter(|x| !x.is_empty()).map(String::from).collect();
    m.iter().any(|x| {
        ["lettre", "courrier", "mail", "e-mail", "email", "courriel", "message", "letter", "préavis", "réclamation", "résiliation", "attestation", "invitation", "déclaration", "write", "draft", "rédige", "rédiger", "écris", "ecris", "écrire", "écrivez"].contains(&x.as_str())
    })
}

/// « Souhaite la bienvenue à… », « Warn my customers… » : quelque chose à dire à quelqu'un.
pub fn a_dire_a_quelqu_un(demande: &str) -> bool {
    let premier: String = demande.trim().to_lowercase().chars().take_while(|c| c.is_alphabetic()).collect();
    [
        "souhaite", "souhaiter", "préviens", "prévenir", "annonce", "annoncer", "remercie", "remercier", "félicite", "féliciter", "invite", "inviter", "informe", "informer", "avertis", "avertir", "relance", "relancer",
        "réponds", "demande", "demander", "warn", "tell", "thank", "congratulate", "wish", "inform", "announce", "notify", "welcome", "remind", "ask", "reply",
    ]
    .contains(&premier.as_str())
}

/// Mots qui demandent d'écrire, sans dire de quoi.
const OUTILS: &[&str] = &[
    "write", "draft", "letter", "email", "e-mail", "mail", "message", "note", "short", "quick", "please", "help", "need", "prepare", "send", "their", "they", "them", "that", "this", "with", "from", "have", "what",
    "écris", "ecris", "écrire", "rédige", "rédiger", "lettre", "courrier", "courriel", "petit", "petite", "court", "courte", "prépare", "pour", "avec", "dans", "leur", "leurs", "elle", "cette", "faut", "besoin", "faire",
    "envoyer", "envoie", "dire", "demander", "about", "been", "would", "could", "should", "saying", "telling", "asking",
];

/// Une lettre qui ne dit presque rien de la demande : une phrase coupée (« You are warmly invited to. »), ou moins de la
/// moitié des mots utiles de la demande, hors verbes d'écriture, noms et détails.
pub fn creux(demande: &str, lettre: &str) -> bool {
    let l = format!(" {} ", lettre.to_lowercase());
    if [" to. ", " about of ", " ask you. ", " of. ", " for. ", " de. ", " à. ", " pour. ", " que. "].iter().any(|x| l.contains(x)) {
        return true;
    }
    let utiles = mots_utiles(demande, OUTILS);
    let dits = utiles.iter().filter(|m| l.contains(&m.chars().take(5).collect::<String>())).count();
    !utiles.is_empty() && dits * 2 < utiles.len()
}

fn mots_utiles(demande: &str, outils: &[&str]) -> Vec<String> {
    let d = details(demande);
    let pris: String = d.noms.iter().chain(&d.dates).chain(&d.references).chain(&d.montants).map(|x| x.to_lowercase() + " ").collect();
    demande.to_lowercase().split(|c: char| !c.is_alphanumeric() && c != '-').filter(|m| m.chars().count() >= 4 && !chiffre(m) && !outils.contains(m) && !pris.contains(*m)).map(String::from).collect()
}

/// « Écris un mail à Sophie. » : à qui, et rien d'autre. Le nom.
pub fn sans_sujet(demande: &str) -> Option<String> {
    let d = details(demande);
    let [nom] = d.noms.as_slice() else { return None };
    (d.references.is_empty() && d.dates.is_empty() && d.montants.is_empty() && mots_utiles(demande, OUTILS).is_empty()).then(|| nom.clone())
}

/// Une question qui ne demande pas d'écrire (« Qu'est-ce qu'une lettre recommandée ? »).
pub fn simple_question(demande: &str) -> bool {
    let b = demande.to_lowercase();
    b.trim_end().ends_with('?') && !mail_colle(demande) && !["écri", "ecri", "rédig", "redig", "faire la", "faire le", "faire un", "prépar", "annonc", "répond", "dire", "write", "draft", "reply", "tell", "say", "prepare", "help me"].iter().any(|x| b.contains(x))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(t: &str) -> Details {
        details(t)
    }

    #[test]
    fn details_lus_tels_quels() {
        let x = d("Conteste auprès du garage Morin la facture F-3307 de 2 415 € du 9 mai 2025");
        assert_eq!(x.noms, ["le garage Morin"]);
        assert_eq!(x.references, ["facture F-3307"]);
        assert_eq!(x.montants, ["2 415 €"]);
        assert_eq!(x.dates, ["9 mai 2025"]);
        let x = d("Write to Harbour Lane clinic about invoice no. 71-204, $1,950 due on June 7, 2025.");
        assert_eq!(x.noms, ["Harbour Lane clinic"]);
        assert_eq!(x.references, ["invoice no. 71-204"]);
        assert_eq!(x.montants, ["$1,950"]);
        assert_eq!(x.dates, ["June 7, 2025"]);
        assert_eq!(d("Lettre à Mme Odile Garnier et à la boulangerie Petit").noms, ["Mme Odile Garnier", "la boulangerie Petit"]);
        assert_eq!(d("Je pars en vacances demain").noms, Vec::<String>::new());
    }

    #[test]
    fn ce_qui_n_est_pas_une_lettre() {
        assert!(simple_question("Qu'est-ce qu'une lettre recommandée ?"));
        assert!(!simple_question("Tu peux faire la lettre ?"));
        assert!(!mail_colle("Résume ce mail : Objet : Réunion. Bonjour, la réunion de lundi est déplacée au 9 mai en salle B, merci de confirmer. Cordialement, Paul"));
        assert_eq!(sans_sujet("Écris un mail à Sophie.").as_deref(), Some("Sophie"));
        assert_eq!(sans_sujet("Écris un mail à Sophie pour annuler le dîner."), None);
    }

    #[test]
    fn rien_ne_se_perd() {
        let lettre = "Report (modèle à compléter) :\n\nObjet : Report du rendez-vous\nMadame, Monsieur,\nJe souhaite reporter notre rendez-vous.";
        let demande = "Lettre à la clinique Sainte-Anne pour reporter le rendez-vous du 9 mai 2025, dossier 44-120";
        let t = completer(demande, lettre, false);
        assert!(t.contains("À l'attention de la clinique Sainte-Anne\nRéférences : dossier 44-120, 9 mai 2025\n\nMadame"), "{t}");
        assert!(manquants(demande, &t).vide(), "{t}");
        assert_eq!(completer(demande, &t, false), t, "une seule fois");
    }
}
