// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Traducteur français ↔ anglais de Pioupiou JEPA, pour son domaine : lettres, e-mails et
//! phrases de travail.
//!
//! 1. Une **mémoire bilingue** : chaque phrase connue existe en français et en anglais, avec
//!    ses champs (`{montant}`, `{date}`, `{client}`…).
//! 2. La phrase à traduire est reconnue dans la mémoire ; ses champs sont lus.
//! 3. Les champs sont **convertis** : « 1 240,50 € » ↔ « €1,240.50 », « 3 octobre » ↔
//!    « 3 October », « mardi 18 » ↔ « Tuesday 18 », « 14 h » ↔ « 2 pm », produits et lieux
//!    par dictionnaire ; les noms propres et les numéros restent tels quels.
//! 4. Une phrase inconnue n'est pas inventée : elle est rendue telle quelle, marquée.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use crate::jeu::{
    DESTINATAIRES_BI, JOURS_EN, JOURS_FR, LIEUX_BI, Langue, MODELES, MOIS_EN, MOIS_FR, MOTIFS_BI, PRODUITS_BI, ecrire_date,
    ecrire_heure, ecrire_montant, liste,
};

/// Marque d'une phrase que la mémoire ne connaît pas.
pub const NON_TRADUIT: &str = "(non traduit) ";

/// Phrases de pages et de travail, traduites à la main (en plus des lettres).
const PAIRES: &[(&str, &str)] = &[
    ("{client} est ouvert du lundi au vendredi, de {heure} à 19 h.", "{client} is open Monday to Friday, from {heure} to 7 pm."),
    ("La livraison est offerte à partir de {montant} d'achat, partout à {ville}.", "Delivery is free on orders over {montant} anywhere in {ville}."),
    ("Nos {produit} sont vendus {montant} l'unité et fabriqués à {ville}.", "Our {produit} cost {montant} each and are made in {ville}."),
    ("Le magasin sera fermé le {date} pour travaux.", "The shop will be closed on {date} for refurbishment."),
    ("Les commandes passées avant {heure} sont expédiées le jour même.", "Orders placed before {heure} are shipped the same day."),
    ("Le nouveau tarif de {montant} s'applique à partir du {date}.", "The new price of {montant} applies from {date}."),
    ("Un retour est possible sous {quantite} jours, sans frais.", "Returns are accepted within {quantite} days, free of charge."),
    ("L'abonnement annuel coûte {montant}, résiliable à tout moment.", "The annual subscription costs {montant} and can be cancelled at any time."),
    ("Le dossier doit être déposé avant le {date}, en ligne ou en mairie.", "Applications must be submitted before {date}, online or at the town hall."),
    ("Le stage dure {quantite} jours et coûte {montant} par personne.", "The course lasts {quantite} days and costs {montant} per person."),
    ("Le remboursement est versé sous {quantite} jours ouvrés après réception.", "Refunds are paid within {quantite} working days of receipt."),
    ("Une remise de {montant} est accordée aux clients inscrits avant le {date}.", "A discount of {montant} is given to customers who sign up before {date}."),
    ("La réunion de {jour} est décalée à {heure}.", "The {jour} meeting has been moved to {heure}."),
    ("Je serai absent jusqu'au {date}.", "I will be away until {date}."),
    ("Merci de régler la facture {facture} avant le {date}.", "Please pay invoice {facture} before {date}."),
    ("Votre commande de {quantite} {produit} a bien été expédiée.", "Your order of {quantite} {produit} has been shipped."),
    ("Le devis s'élève à {montant}.", "The quote comes to {montant}."),
    ("Rendez-vous confirmé {jour} à {heure}.", "Appointment confirmed for {jour} at {heure}."),
    ("Bienvenue sur notre site internet !", "Welcome to our website!"),
    ("Nous sommes ravis de vous accueillir.", "We are delighted to see you here."),
    ("N'hésitez pas à nous contacter pour plus d'informations.", "Do not hesitate to contact us for more information."),
    ("Votre satisfaction est notre priorité.", "Your satisfaction is our priority."),
    ("Merci de votre visite et à bientôt !", "Thank you for visiting, see you soon!"),
    ("Accueil", "Home"),
    ("Contact", "Contact us"),
    ("Mentions légales", "Legal notice"),
    ("Nous utilisons des cookies pour améliorer votre expérience.", "We use cookies to improve your experience."),
    ("Accepter tous les cookies", "Accept all cookies"),
    ("Refuser", "Reject"),
    ("© 2026 Tous droits réservés.", "© 2026 All rights reserved."),
    ("Politique de confidentialité", "Privacy policy"),
    ("Cordialement,", "Kind regards,"),
    ("Bien cordialement,", "Best regards,"),
    ("Bonjour,", "Hello,"),
    ("Merci beaucoup.", "Thank you very much."),
];

#[derive(Clone, Debug)]
enum Morceau {
    Texte(String),
    Champ(String),
}

fn morceaux(g: &str) -> Vec<Morceau> {
    let mut r = Vec::new();
    let mut reste = g;
    while let Some(d) = reste.find('{') {
        let Some(f) = reste[d..].find('}') else { break };
        if d > 0 {
            r.push(Morceau::Texte(reste[..d].to_string()));
        }
        r.push(Morceau::Champ(reste[d + 1..d + f].to_string()));
        reste = &reste[d + f + 1..];
    }
    if !reste.is_empty() {
        r.push(Morceau::Texte(reste.to_string()));
    }
    r
}

/// Fait correspondre une phrase à un gabarit ; renvoie les champs lus.
fn correspondre(m: &[Morceau], texte: &str) -> Option<BTreeMap<String, String>> {
    fn suite(m: &[Morceau], texte: &str, champs: &mut BTreeMap<String, String>) -> bool {
        match m.first() {
            None => texte.is_empty(),
            Some(Morceau::Texte(t)) => texte.starts_with(t.as_str()) && suite(&m[1..], &texte[t.len()..], champs),
            Some(Morceau::Champ(nom)) => match m.get(1) {
                // Dernier morceau : le champ prend tout le reste.
                None => {
                    if texte.trim().is_empty() {
                        return false;
                    }
                    champs.insert(nom.clone(), texte.to_string());
                    true
                }
                Some(Morceau::Texte(t)) => {
                    // Au moins un caractère pour le champ (« € » compte plusieurs octets).
                    let mut depart = texte.chars().next().map_or(1, char::len_utf8);
                    while let Some(i) = texte.get(depart..).and_then(|x| x.find(t.as_str())).map(|i| i + depart) {
                        let valeur = &texte[..i];
                        if !valeur.trim().is_empty() && champs.get(nom).is_none_or(|v| v == valeur) {
                            let avant = champs.clone();
                            champs.insert(nom.clone(), valeur.to_string());
                            if suite(&m[1..], &texte[i..], champs) {
                                return true;
                            }
                            *champs = avant;
                        }
                        depart = i + texte[i..].chars().next().map_or(1, char::len_utf8);
                    }
                    false
                }
                Some(Morceau::Champ(_)) => false,
            },
        }
    }
    let mut champs = BTreeMap::new();
    suite(m, texte, &mut champs).then_some(champs)
}

struct Paire {
    fr: Vec<Morceau>,
    en: Vec<Morceau>,
    fr_brut: String,
    en_brut: String,
}

/// La mémoire bilingue : lettres (même alignement que le jeu d'entraînement), textes
/// d'exemple, phrases de pages et de travail.
fn memoire() -> &'static [Paire] {
    static M: OnceLock<Vec<Paire>> = OnceLock::new();
    M.get_or_init(|| {
        let mut p: Vec<(String, String)> = Vec::new();
        for m in MODELES {
            for (vf, ve) in m.corps_fr.iter().zip(m.corps_en) {
                for v in 0..vf.len().max(ve.len()) {
                    p.push((vf[v % vf.len()].to_string(), ve[v % ve.len()].to_string()));
                }
            }
        }
        for champ in ["texte", "chiffres"] {
            let (fr, en) = (liste(champ, Langue::Fr, false), liste(champ, Langue::En, false));
            let paires: Vec<(usize, usize)> = if champ == "texte" { (0..fr.len().min(en.len())).map(|i| (i, i)).collect() } else { vec![(0, 0), (1, 1), (2, 2), (4, 3), (5, 4), (6, 5)] };
            for (i, j) in paires {
                if let (Some(a), Some(b)) = (fr.get(i), en.get(j)) {
                    p.push((a.to_string(), b.to_string()));
                }
            }
        }
        p.extend(PAIRES.iter().map(|(a, b)| (a.to_string(), b.to_string())));
        p.into_iter().map(|(fr, en)| Paire { fr: morceaux(&fr), en: morceaux(&en), fr_brut: fr, en_brut: en }).collect()
    })
}

// ——— Conversion des champs ———

fn chiffres(s: &str) -> String {
    s.chars().filter(char::is_ascii_digit).collect()
}

fn convertir_montant(v: &str, vers: Langue) -> Option<String> {
    let t = v.trim();
    // Les centimes : deux chiffres après le séparateur décimal de la langue d'origine.
    let decimal = if t.contains('€') && t.trim_start().starts_with('€') { '.' } else { ',' };
    let (entier, centimes) = match t.rfind(decimal) {
        Some(i) if t[i + 1..].chars().take_while(char::is_ascii_digit).count() == 2 => (&t[..i], Some(chiffres(&t[i + 1..]).parse().ok()?)),
        _ => (t, None),
    };
    let euros: u64 = chiffres(entier).parse().ok()?;
    Some(ecrire_montant(euros, centimes, vers))
}

fn convertir_date(v: &str, de: Langue, vers: Langue) -> Option<String> {
    let mots: Vec<&str> = v.split_whitespace().collect();
    let (j, m) = (mots.first()?, mots.get(1)?);
    let jour: u64 = chiffres(j).parse().ok()?;
    let mois = if de == Langue::Fr { MOIS_FR } else { MOIS_EN };
    let i = mois.iter().position(|x| x.eq_ignore_ascii_case(m))?;
    Some(ecrire_date(jour, i, vers))
}

fn convertir_jour(v: &str, de: Langue, vers: Langue) -> Option<String> {
    let (nom, n) = v.split_once(' ')?;
    let (a, b) = if de == Langue::Fr { (JOURS_FR, JOURS_EN) } else { (JOURS_EN, JOURS_FR) };
    let i = a.iter().position(|x| x.eq_ignore_ascii_case(nom))?;
    let _ = vers;
    Some(format!("{} {n}", b[i]))
}

fn convertir_heure(v: &str, de: Langue, vers: Langue) -> Option<String> {
    let t = v.trim();
    let (h, demi) = if de == Langue::Fr {
        let h: u64 = chiffres(t.split('h').next()?).parse().ok()?;
        (h, t.contains("30"))
    } else {
        let pm = t.contains("pm");
        let base: u64 = chiffres(t.split([':', ' ']).next()?).parse().ok()?;
        let h = if pm && base < 12 { base + 12 } else { base };
        (h, t.contains(":30"))
    };
    Some(ecrire_heure(h, demi, vers))
}

fn par_dictionnaire(v: &str, de: Langue) -> Option<String> {
    for liste in [PRODUITS_BI, LIEUX_BI, MOTIFS_BI, DESTINATAIRES_BI] {
        for (fr, en) in liste {
            if de == Langue::Fr && v == *fr {
                return Some(en.to_string());
            }
            if de == Langue::En && v == *en {
                return Some(fr.to_string());
            }
        }
    }
    None
}

/// La civilité dans l'autre langue : « M. Martin » ↔ « Mr Martin », « Mme Leroy » ↔
/// « Ms Leroy » (« Mme » ne dit rien de la situation de famille, « Ms » non plus),
/// « Mlle » ↔ « Miss ». Le reste du nom ne change pas.
pub fn civilite(nom: &str, vers: Langue) -> String {
    let mots: Vec<&str> = nom.split(' ').collect();
    let mut r = Vec::with_capacity(mots.len());
    for (i, m) in mots.iter().enumerate() {
        // Seulement devant un nom (« M. Martin », pas « M. » seul en fin de texte).
        let devant_un_nom = mots.get(i + 1).is_some_and(|n| n.chars().next().is_some_and(char::is_uppercase));
        let nouveau = match (vers, *m) {
            (Langue::En, "M.") => "Mr",
            (Langue::En, "Mme" | "Mme.") => "Ms",
            (Langue::En, "Mlle" | "Mlle.") => "Miss",
            (Langue::Fr, "Mr" | "Mr.") => "M.",
            (Langue::Fr, "Mrs" | "Mrs." | "Ms" | "Ms.") => "Mme",
            (Langue::Fr, "Miss") => "Mlle",
            _ => m,
        };
        r.push(if devant_un_nom { nouveau } else { m });
    }
    r.join(" ")
}

/// La langue demandée pour une traduction (« anglais », « French ») ; `None` pour une
/// langue que Pioupiou ne traduit pas (allemand, espagnol…) : la demande va alors à l'IA,
/// plutôt que de répondre en anglais à « traduis en allemand ».
pub fn langue_cible(langue: &str) -> Option<Langue> {
    let l = langue.trim().to_lowercase();
    if l.starts_with("fran") || l.starts_with("french") {
        Some(Langue::Fr)
    } else if l.starts_with("angl") || l.starts_with("english") {
        Some(Langue::En)
    } else {
        None
    }
}

/// Ce que Pioupiou répond quand on lui demande une autre langue que le français ou l'anglais.
pub fn langue_non_prise(en: bool) -> String {
    (if en { "I translate between French and English: send me the sentence in one of these languages." } else { "Je traduis entre le français et l'anglais : envoie-moi la phrase dans l'une de ces deux langues." }).to_string()
}

/// La consigne (sans le texte à traduire) nomme-t-elle une autre langue que le français ou
/// l'anglais (« en allemand », « into Spanish », « en español ») ?
pub fn autre_langue_nommee(consigne: &str) -> bool {
    if langue_de_consigne(consigne).is_some() {
        return true;
    }
    const AUTRES: &[&str] = &[
        "allemand", "espagnol", "italien", "portugais", "chinois", "mandarin", "japonais", "arabe", "russe", "néerlandais", "neerlandais", "polonais",
        "grec", "turc", "coréen", "coreen", "suédois", "suedois", "danois", "norvégien", "roumain", "hébreu", "hindi", "catalan", "breton", "german",
        "spanish", "italian", "portuguese", "chinese", "japanese", "arabic", "russian", "dutch", "polish", "greek", "turkish", "korean", "swedish",
        "danish", "norwegian", "romanian", "hebrew", "catalan", "español", "espanol", "deutsch", "italiano", "português",
    ];
    let bas = consigne.to_lowercase();
    bas.split(|c: char| !c.is_alphabetic()).any(|m| AUTRES.contains(&m))
}

/// La consigne, écrite dans une autre langue, demande-t-elle une langue ni française ni anglaise
/// (« Traduci in spagnolo », « Übersetze ins Deutsche ») ? Alors rien : ni traduction, ni refus.
pub fn consigne_etrangere(consigne: &str) -> bool {
    // Seulement les langues cibles autres que le français et l'anglais, nommées dans leur langue
    // ou en italien : « Traduci in inglese » reste à la réponse habituelle (« je ne traduis que… »).
    const MOTS: &[&str] = &[
        "spagnolo", "tedesco", "portoghese", "cinese", "giapponese", "russo", "olandese", "alemán", "aleman", "spanisch", "italienisch", "deutsche",
    ];
    let bas = consigne.to_lowercase();
    bas.split(|c: char| !c.is_alphabetic()).any(|m| MOTS.contains(&m))
}

/// Le texte est-il écrit dans une autre langue que le français ou l'anglais (espagnol,
/// italien, allemand, portugais) ? D'après les petits mots de chaque langue et quelques lettres
/// propres. Un mot commun au français ou à l'anglais et à une autre langue (« la », « de »)
/// ne compte pour personne ; un mot avec une majuscule au milieu de la phrase est un nom
/// propre et ne compte pas. Sans aucun mot français ni anglais, un seul mot d'une autre langue
/// suffit dans une phrase d'au moins 4 mots. Dans le doute : non.
pub fn ni_francais_ni_anglais(texte: &str) -> bool {
    ni_francais_ni_anglais_par_regles(texte) || langue_par_vocabulaire(texte).is_some()
}

/// La langue d'une demande courte d'après les vocabulaires des traducteurs (08/12) : « es », « de » ou « it »
/// quand ses mots sont plus connus de cette langue que du français et de l'anglais (rang < 30 000), ou, à égalité,
/// quand elle seule connaît certains de ses mots (« Converti 4321 euro in dollari », « Berechne 18 + 4 - 9 »).
/// Les noms propres (majuscule hors du premier mot) ne comptent pas.
pub fn langue_par_vocabulaire(texte: &str) -> Option<&'static str> {
    use crate::traducteur::{traducteur, vocabulaire_langue, Vocab, INCONNU};
    if !langues_0812() {
        return None;
    }
    const RANG: u32 = 30_000;
    // Un mot en tête de phrase (après « . : ! ? ¿ ¡ ») garde sa majuscule sans être un nom propre (« Urgente: Calcola »).
    let mut mots: Vec<String> = Vec::new();
    let (mut tete, mut mot) = (true, String::new());
    for c in texte.chars().chain(std::iter::once(' ')) {
        if c.is_alphabetic() || (c == '-' && !mot.is_empty()) {
            mot.push(c);
            continue;
        }
        if mot.chars().filter(|c| c.is_alphabetic()).count() >= 2 && (tete || !mot.starts_with(char::is_uppercase)) {
            mots.push(mot.trim_end_matches('-').to_lowercase());
        }
        if !mot.is_empty() {
            tete = false;
        }
        mot.clear();
        if matches!(c, '.' | ':' | '!' | '?' | '¿' | '¡') {
            tete = true;
        }
    }
    if mots.is_empty() {
        return None;
    }
    let score = |t: Option<&Vocab>| {
        t.map_or(0, |t| {
            mots.iter()
                .filter(|m| {
                    let i = t.id(m);
                    i != INCONNU && i < RANG
                })
                .count()
        })
    };
    let (fr, en) = (traducteur(true).map(|t| &t.source), traducteur(false).map(|t| &t.source));
    let connus = score(fr).max(score(en));
    if connus == mots.len() {
        return None;
    }
    let (mut meilleure, mut n) = (None, connus);
    for l in ["es", "de", "it"] {
        let s = score(vocabulaire_langue(l));
        if s > n {
            (meilleure, n) = (Some(l), s);
        }
    }
    if meilleure.is_some() {
        return meilleure;
    }
    // Égalité : la langue qui a des mots qu'aucun des deux vocabulaires français et anglais ne connaît (rang
    // compris), sans en connaître moins qu'eux ; un impératif allemand (« berechne ») se cherche aussi sous son
    // infinitif.
    let rare = |m: &str| [fr, en].iter().all(|t| t.is_none_or(|t| { let i = t.id(m); i == INCONNU || i >= RANG }));
    let mut choix: Option<(&'static str, usize, usize)> = None;
    let mut egal = false;
    for l in ["es", "de", "it"] {
        let Some(t) = vocabulaire_langue(l) else { continue };
        // Rang < 30 000 ici aussi : les vocabulaires es/de/it contiennent loin des mots anglais (« yogurts », « kitten »).
        let courant = |m: &str| {
            let i = t.id(m);
            i != INCONNU && i < RANG
        };
        let connu = |m: &str| courant(m) || (l == "de" && m.ends_with('e') && courant(&format!("{m}n")));
        // Un mot propre à la langue peut être rare chez elle aussi (« multipliziere ») : tout rang compte ici.
        let present = |m: &str| t.id(m) != INCONNU || (l == "de" && m.ends_with('e') && t.id(&format!("{m}n")) != INCONNU);
        let tous = mots.iter().filter(|m| connu(m)).count();
        let propres = mots.iter().filter(|m| present(m) && rare(m)).count();
        if propres == 0 || tous < connus {
            continue;
        }
        match choix {
            Some((_, p, a)) if (propres, tous) < (p, a) => {}
            Some((_, p, a)) if (propres, tous) == (p, a) => egal = true,
            _ => {
                choix = Some((l, propres, tous));
                egal = false;
            }
        }
    }
    choix.filter(|_| !egal).map(|c| c.0)
}

/// Interrupteur des améliorations es/de/it du 08/12 (détection par vocabulaire, noms propres, signes et
/// infinitifs recopiés, demande muette refaite en anglais) : `PIOUPIOU_SANS_LANGUES_0812=1` les coupe.
pub fn langues_0812() -> bool {
    static A: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *A.get_or_init(|| std::env::var_os("PIOUPIOU_SANS_LANGUES_0812").is_none())
}

fn ni_francais_ni_anglais_par_regles(texte: &str) -> bool {
    const FR: &[&str] = &[
        "le", "la", "les", "des", "du", "de", "et", "est", "une", "un", "que", "qui", "pas", "pour", "dans", "sur", "avec", "je", "vous", "nous", "il",
        "elle", "ce", "cette", "mais", "très", "au", "aux", "ne", "sont", "ont", "été", "en", "son", "sa", "ses", "mon", "ma", "tout", "à", "où", "merci",
        "se", "si", "par", "plus", "ou", "leur", "y", "on", "lui", "nos", "vos", "mes", "tes", "ces",
    ];
    const EN: &[&str] = &[
        "the", "and", "is", "are", "of", "to", "a", "in", "that", "it", "for", "with", "you", "i", "this", "be", "was", "have", "not", "on", "at", "my",
        "your", "please", "we", "they", "will", "can", "do", "from", "by", "an", "as", "its", "or", "but", "he", "she", "his", "her", "has", "had",
        "were", "been", "more", "much", "all",
    ];
    const ES: &[&str] = &[
        "el", "la", "los", "las", "y", "es", "está", "están", "una", "un", "por", "para", "pero", "muy", "con", "del", "de", "que", "qué", "cómo", "dónde",
        "hay", "gracias", "también", "porque", "cuando", "este", "esta", "lo", "en", "no", "se", "su", "mi", "yo", "favor", "estación", "al", "como",
        "ella", "ellos", "usted", "estoy", "soy", "eres", "mis", "tus",
    ];
    const IT: &[&str] = &[
        "il", "la", "gli", "della", "dello", "delle", "degli", "nel", "nella", "è", "sono", "che", "per", "perché", "molto", "questo", "questa", "ho",
        "grazie", "dove", "sul", "sulla", "tutto", "anche", "non", "una", "un", "di", "del", "con", "lunedì", "piacere", "al", "alla", "ai", "mia", "mio",
        "mie", "miei", "tuo", "tua", "suo", "io", "sei", "siamo", "sto", "e", "come",
    ];
    const DE: &[&str] = &[
        "der", "die", "das", "und", "ist", "nicht", "ein", "eine", "einen", "ich", "sie", "wir", "mit", "für", "auf", "zu", "den", "dem", "bitte",
        "danke", "wo", "sind", "haben", "auch", "sehr", "heute", "möchte", "es", "in", "von", "im", "bin", "du", "er", "mein", "meine", "aber", "oder",
        "wie", "kein", "nach",
    ];
    const PT: &[&str] = &[
        "o", "os", "as", "uma", "um", "não", "você", "obrigado", "obrigada", "muito", "são", "com", "para", "em", "de", "que", "do", "da", "é", "e", "ao",
        "na", "no", "meu", "minha", "eu", "ele", "ela", "está",
    ];
    let autres = [ES, IT, DE, PT];
    let mots: Vec<String> = texte
        .split(|c: char| !c.is_alphabetic())
        .filter(|m| !m.is_empty())
        .enumerate()
        .filter(|(i, m)| *i == 0 || !m.starts_with(char::is_uppercase))
        .map(|(_, m)| m.to_lowercase())
        .collect();
    let bas = texte.to_lowercase();
    let lettres = |l: &[char]| bas.chars().filter(|c| l.contains(c)).count();
    let a_soi = |l: &[&str], hors: &[&[&str]]| mots.iter().filter(|m| l.contains(&m.as_str()) && !hors.iter().any(|h| h.contains(&m.as_str()))).count();
    let connues = a_soi(FR, &autres).max(a_soi(EN, &autres));
    let compte = |l: &[&str]| a_soi(l, &[FR, EN]);
    let autres = (compte(ES) + lettres(&['ñ', '¿', '¡'])).max(compte(IT) + lettres(&['ì', 'ò'])).max(compte(DE) + lettres(&['ß', 'ä', 'ö', 'ü'])).max(compte(PT) + lettres(&['ã', 'õ']));
    (autres >= 2 && autres > connues) || (connues == 0 && autres >= 1 && mots.len() >= 4)
}

/// Un champ dans l'autre langue (sinon recopié tel quel : noms, numéros, villes ; la
/// civilité devant un nom est traduite).
pub fn convertir(champ: &str, v: &str, de: Langue, vers: Langue) -> String {
    let r = match champ {
        "montant" => convertir_montant(v, vers),
        "date" => convertir_date(v, de, vers),
        "jour" => convertir_jour(v, de, vers),
        "heure" => convertir_heure(v, de, vers),
        "produit" | "lieu" | "motif" | "destinataire" => par_dictionnaire(v, de),
        _ => None,
    };
    r.unwrap_or_else(|| civilite(v, vers))
}

fn remplir(m: &[Morceau], champs: &BTreeMap<String, String>) -> String {
    m.iter().map(|x| match x {
        Morceau::Texte(t) => t.clone(),
        Morceau::Champ(c) => champs.get(c).cloned().unwrap_or_else(|| format!("{{{c}}}")),
    }).collect()
}

/// Une phrase traduite.
#[derive(Clone, Debug, PartialEq)]
pub struct Traduite {
    pub source: String,
    pub sortie: String,
    pub connue: bool,
    /// Le gabarit reconnu (côté source) et les champs convertis.
    pub gabarit: Option<String>,
    pub champs: BTreeMap<String, String>,
    /// Traduite par le traducteur statistique (traducteur.rs) : utile, pas garantie.
    pub approchee: bool,
}

/// Traduit une phrase vers `vers`.
pub fn traduire_phrase(phrase: &str, vers: Langue) -> Traduite {
    let de = if vers == Langue::En { Langue::Fr } else { Langue::En };
    let phrase = phrase.trim();
    // Le gabarit le plus précis l'emporte (le plus de texte fixe).
    let mut meilleure: Option<(&Paire, BTreeMap<String, String>, usize)> = None;
    for p in memoire() {
        let src = if de == Langue::Fr { &p.fr } else { &p.en };
        if let Some(c) = correspondre(src, phrase) {
            let fixe: usize = src.iter().map(|m| if let Morceau::Texte(t) = m { t.len() } else { 0 }).sum();
            if meilleure.as_ref().is_none_or(|(_, _, f)| fixe > *f) {
                meilleure = Some((p, c, fixe));
            }
        }
    }
    match meilleure {
        Some((p, champs, _)) => {
            let convertis: BTreeMap<String, String> = champs.iter().map(|(k, v)| (k.clone(), convertir(k, v, de, vers))).collect();
            let cible = if vers == Langue::En { &p.en } else { &p.fr };
            Traduite {
                source: phrase.to_string(),
                sortie: remplir(cible, &convertis),
                connue: true,
                gabarit: Some(if de == Langue::Fr { p.fr_brut.clone() } else { p.en_brut.clone() }),
                champs: convertis,
                approchee: false,
            }
        }
        // Inconnue de la mémoire : le traducteur statistique, s'il est appris ; sinon « (non traduit) ».
        None => match crate::traducteur::traducteur(vers == Langue::En).map(|t| t.traduire(phrase)).filter(|t| !t.trim().is_empty() && t.trim() != phrase) {
            Some(sortie) => Traduite { source: phrase.to_string(), sortie, connue: false, gabarit: None, champs: BTreeMap::new(), approchee: true },
            None => Traduite { source: phrase.to_string(), sortie: format!("{NON_TRADUIT}{phrase}"), connue: false, gabarit: None, champs: BTreeMap::new(), approchee: false },
        },
    }
}

/// Les traductions acceptables d'une phrase reconnue : toutes les variantes de la mémoire
/// associées au même gabarit source, remplies avec `champs` (ex. « Dear X, » et « Hello X, »).
pub fn variantes(gabarit_source: &str, de: Langue, champs: &BTreeMap<String, String>) -> Vec<String> {
    memoire()
        .iter()
        .filter(|p| (if de == Langue::Fr { &p.fr_brut } else { &p.en_brut }) == gabarit_source)
        .map(|p| remplir(if de == Langue::Fr { &p.en } else { &p.fr }, champs))
        .collect()
}

/// Les débuts d'une consigne de traduction (« Translate into French », « how do you say this
/// in French », « traduis en anglais »).
const CONSIGNES: &[&str] = &[
    "tradui", "translate", "peux-tu traduire", "tu peux traduire", "pouvez-vous traduire", "pourriez-vous traduire", "can you translate", "could you translate", "please translate",
    "how do you say", "how would you say", "how to say", "comment dit-on", "comment on dit", "comment est-ce qu'on dit", "comment est-ce que tu dis", "comment tu dis", "comment dis-tu",
    "en anglais", "en français", "en francais", "in english", "in french", "que veut dire", "que signifie", "qu'est-ce que veut dire", "what does", "what is this in",
    "traduce", "traducir", "traduci", "tradurre", "übersetz", "ubersetz",
];

/// Les formules ajoutées par la personne après le texte cité (« « … » Merci ! »).
const FORMULES: &[&str] = &[
    "merci", "merci beaucoup", "merci d'avance", "c'est urgent", "pour ce soir si possible", "pour ce soir", "si possible", "par ce soir si possible", "stp", "svp",
    "s'il te plaît", "s'il vous plaît", "thanks", "thank you", "thanks a lot", "thank you very much", "thanks in advance", "it's urgent", "by tonight if possible", "if possible",
    "please", "asap", "grâce", "for this evening if possible", "for this evening", "tonight if possible", "dès que possible", "des que possible", "as soon as possible",
    "merci bien", "thanks so much", "thank you so much",
    // 08/12 : espagnol, allemand, italien.
    "gracias", "muchas gracias", "es urgente", "por favor", "danke", "danke schön", "vielen dank", "es ist dringend", "bitte", "grazie", "grazie mille",
    "è urgente", "per favore",
];

fn est_formule(t: &str) -> bool {
    let t = t.trim().trim_matches(|c: char| c.is_ascii_punctuation() || c.is_whitespace() || matches!(c, '’' | '¡' | '¿')).to_lowercase().replace('’', "'");
    t.is_empty() || FORMULES.contains(&t.as_str())
}

/// Le texte à traduire, sans ce qui appartient à la demande : la consigne restée devant
/// (« Urgent: Translate into French: … », « Hi, how do you say this in French: … »), les
/// guillemets qui l'entourent et la formule ajoutée après eux (« « … » Merci ! »). Un texte
/// qui n'a pas cette forme est rendu tel quel.
pub fn texte_seul(texte: &str) -> &str {
    let mut reste = texte.trim();
    while let Some((avant, apres)) = reste.split_once(':') {
        let a = avant.trim().to_lowercase();
        // La consigne : le dernier morceau après une virgule ou un point (« Hi, how do you… »).
        let dernier = a.rsplit([',', '.', '!', '?']).next().unwrap_or("").trim();
        let ouvre = |x: &str| CONSIGNES.iter().any(|c| x.starts_with(c));
        let apres_bas = apres.trim_start().to_lowercase();
        // « Urgent: Translate into French: … » : une formule courte devant la consigne.
        let formule_devant = a.split_whitespace().count() <= 3 && ouvre(&apres_bas);
        if !apres.chars().any(char::is_alphabetic) || a.split_whitespace().count() > 14 || !(ouvre(dernier) || formule_devant) {
            break;
        }
        reste = apres.trim();
    }
    // Entre guillemets : seulement ce qu'ils entourent, si ce qui suit n'est qu'une formule.
    for (o, f) in [('«', '»'), ('"', '"'), ('“', '”'), ('„', '“'), ('„', '”')] {
        if let Some(r) = reste.strip_prefix(o)
            && let Some(i) = r.rfind(f)
            && r[..i].chars().any(char::is_alphabetic)
            && est_formule(&r[i + f.len_utf8()..])
        {
            return r[..i].trim();
        }
    }
    sans_formule_finale(reste)
}

/// Sans les formules ajoutées après le texte (« … 3 pm. It's urgent. », « … Merci ! C'est
/// urgent. ») : seulement pour une demande, où elles s'adressent à Pioupiou.
fn sans_formule_finale(texte: &str) -> &str {
    let mut reste = texte.trim();
    while let Some(i) = reste.trim_end_matches(['.', '!', '?', ' ']).rfind(['.', '!', '?']) {
        if !est_formule(&reste[i + 1..]) || !reste[..i].chars().any(char::is_alphabetic) {
            break;
        }
        reste = reste[..=i].trim();
    }
    reste
}

/// Traduit un texte (plusieurs phrases, une par ligne ou à la suite) vers `vers`.
pub fn traduire(texte: &str, vers: Langue) -> Vec<Traduite> {
    // Une ligne coupée au milieu d'une phrase (« votre\ncommande ») est recollée avant d'être
    // traduite : sinon chaque moitié serait traduite seule.
    crate::resumeur::phrases_du_texte(texte).iter().map(|p| traduire_phrase(p, vers)).collect()
}

/// Une demande de traduction entre le français et l'anglais à laquelle rien n'a répondu
/// (« Petite demande : Que veut dire en français : « … » ? ») : la traduction, même approchée
/// (03/12, Tony : « 0 abstention partout »). `None` si ce n'est pas une telle demande, si une
/// autre langue est nommée ou si le texte n'est ni français ni anglais.
pub fn traduire_la_demande(demande: &str) -> Option<String> {
    let texte = texte_seul(demande);
    if texte.len() == demande.trim().len() || !texte.chars().any(char::is_alphabetic) {
        return None;
    }
    let consigne = demande.replacen(texte, " ", 1);
    let bas = consigne.to_lowercase();
    if !CONSIGNES.iter().any(|c| bas.contains(c)) || crate::code::est_demande_de_code(&consigne) {
        return None;
    }
    if autre_langue_nommee(&consigne) || consigne_etrangere(&consigne) || ni_francais_ni_anglais(texte) {
        return traduire_autre_langue(&consigne, texte);
    }
    let vers = if ["anglais", "english"].iter().any(|m| bas.contains(m)) {
        Langue::En
    } else if ["français", "francais", "french"].iter().any(|m| bas.contains(m)) {
        Langue::Fr
    } else if crate::outils::anglais(texte) {
        Langue::Fr
    } else {
        Langue::En
    };
    let t: Vec<String> = traduire(texte, vers).into_iter().map(|x| x.sortie).filter(|x| !x.trim().is_empty()).collect();
    (!t.is_empty()).then(|| t.join("\n"))
}

/// La demande est-elle une demande de traduction (« Traduis… », « Traduce al inglés… », « en
/// anglais »…) ?
pub fn demande_de_traduction(demande: &str) -> bool {
    let bas = demande.to_lowercase();
    CONSIGNES.iter().any(|c| bas.contains(c)) || langue_de_consigne(demande).is_some()
}

/// La langue que la consigne demande (« en espagnol », « into German », « al inglés »,
/// « in francese », « ins Französische ») : « fr », « en », « es », « de » ou « it ».
pub fn langue_nommee(consigne: &str) -> Option<&'static str> {
    const NOMS: &[(&str, &[&str])] = &[
        ("es", &["espagnol", "spanish", "español", "espanol", "castellano", "spagnolo", "spanisch", "spanische"]),
        ("de", &["allemand", "german", "deutsch", "deutsche", "alemán", "aleman", "tedesco"]),
        ("it", &["italien", "italian", "italiano", "italienisch", "italienische"]),
        ("fr", &["français", "francais", "french", "francés", "frances", "francese", "französisch", "französische", "franzosisch"]),
        ("en", &["anglais", "english", "inglés", "ingles", "inglese", "englisch", "englische"]),
    ];
    let bas = consigne.to_lowercase();
    let mots: Vec<&str> = bas.split(|c: char| !c.is_alphabetic()).filter(|m| !m.is_empty()).collect();
    NOMS.iter().find(|(_, noms)| mots.iter().any(|m| noms.contains(m))).map(|x| x.0)
}

/// La langue dans laquelle la consigne est écrite, si c'est l'espagnol, l'italien ou l'allemand
/// (« Traduce al inglés », « Traduci in francese », « Übersetze ins Englische »).
pub fn langue_de_consigne(consigne: &str) -> Option<&'static str> {
    let bas = consigne.to_lowercase();
    let mots: Vec<&str> = bas.split(|c: char| !c.is_alphabetic()).filter(|m| !m.is_empty()).collect();
    if mots.iter().any(|m| matches!(*m, "traduce" | "traducir" | "traduzca" | "tradúceme" | "traduceme")) {
        Some("es")
    } else if mots.iter().any(|m| matches!(*m, "traduci" | "tradurre" | "traduca" | "traducimi")) {
        Some("it")
    } else if mots.iter().any(|m| m.starts_with("übersetz") || m.starts_with("ubersetz")) {
        Some("de")
    } else {
        None
    }
}

/// La langue d'un texte : « es », « de » ou « it » d'après leurs petits mots, sinon « en » ou « fr ».
pub fn langue_du_texte(texte: &str) -> &'static str {
    if let Some(l) = langue_par_vocabulaire(texte) {
        return l;
    }
    if ni_francais_ni_anglais_par_regles(texte) {
        let bas = texte.to_lowercase();
        let mots: Vec<&str> = bas.split(|c: char| !c.is_alphabetic()).filter(|m| !m.is_empty()).collect();
        let compte = |l: &[&str], lettres: &[char]| mots.iter().filter(|m| l.contains(m)).count() + bas.chars().filter(|c| lettres.contains(c)).count() * 2;
        let es = compte(&["el", "los", "las", "y", "es", "está", "del", "por", "para", "muy", "con", "una", "hay", "pero", "mi", "su", "que", "en", "lo", "al"], &['ñ', '¿', '¡', 'á', 'í', 'ó', 'ú']);
        let de = compte(&["der", "die", "das", "und", "ist", "nicht", "ein", "eine", "ich", "wir", "mit", "für", "auf", "zu", "den", "dem", "bis", "im", "sie", "es"], &['ß', 'ä', 'ö', 'ü']);
        let it = compte(&["il", "gli", "della", "nel", "è", "sono", "che", "per", "non", "di", "del", "con", "una", "mia", "mio", "sul", "alla", "al", "e", "ho"], &['ì', 'ò', 'è', 'à']);
        if es >= de && es >= it {
            return "es";
        }
        return if de >= it { "de" } else { "it" };
    }
    if crate::outils::anglais(texte) { "en" } else { "fr" }
}

/// Traduit `texte` de la langue `de` vers `vers` (« fr », « en », « es », « de », « it ») : par
/// l'anglais pour le français ↔ espagnol, allemand ou italien. `None` si un traducteur manque.
pub fn traduire_entre(texte: &str, de: &str, vers: &str) -> Option<String> {
    if de == vers {
        return None;
    }
    let lignes = |t: &str, f: &dyn Fn(&str) -> Option<String>, vers_anglais: bool| -> Option<String> {
        // Un court préfixe avant « : » (« Dringend: », « Urgente: ») se traduit à part : collé, il déplaçait la phrase
        // (« Urgently add the client: Pharmacie Roux ») (08/12).
        // Un court préfixe avant « : » ou « , » (« Dringend: », « Cuando puedas, ») se traduit à part, le signe remis
        // après : collé, il déplaçait la phrase (« Urgently add the client: Pharmacie Roux ») (08/12).
        fn coupe(p: &str) -> Vec<(String, &'static str)> {
            for sep in [":", ","] {
                if let Some((a, b)) = p.split_once(&format!("{sep} ") as &str)
                    && langues_0812()
                    && (1..=4).contains(&a.split_whitespace().count())
                    && b.split_whitespace().count() >= 3
                {
                    let mut v = vec![(a.to_string(), sep)];
                    v.extend(coupe(b));
                    return v;
                }
            }
            vec![(p.to_string(), "")]
        }
        let r: Option<Vec<String>> = crate::resumeur::phrases_du_texte(t).iter().flat_map(|p| if vers_anglais { coupe(p) } else { vec![(p.to_string(), "")] }).map(|(p, sep)| f(&p).map(|x| format!("{}{sep}", x.trim_end_matches([',', ':', ' '])))).collect();
        r.map(|v| v.join(" ")).filter(|x| !x.trim().is_empty())
    };
    // La majuscule de tête de chaque phrase (« ¿Puedes… » → « Pouvez-vous… »).
    let majuscule = |t: String| -> String {
        let mut r = String::with_capacity(t.len());
        let mut debut = true;
        for c in t.chars() {
            if debut && c.is_alphabetic() {
                r.extend(c.to_uppercase());
                debut = false;
            } else {
                if matches!(c, '.' | '?' | '!') {
                    debut = true;
                } else if c.is_alphanumeric() {
                    debut = false;
                }
                r.push(c);
            }
        }
        r
    };
    let joindre = |v: Vec<Traduite>| -> Option<String> {
        let t: Vec<String> = v.into_iter().map(|x| x.sortie.trim_start_matches(NON_TRADUIT).to_string()).filter(|x| !x.trim().is_empty()).collect();
        (!t.is_empty()).then(|| t.join(" "))
    };
    let anglais = match de {
        "en" => texte.to_string(),
        "fr" => joindre(traduire(texte, Langue::En))?,
        l => {
            let t = crate::traducteur::traducteur_langue(l, true)?;
            lignes(texte, &|p| Some(t.traduire_simple(p)), true)?
        }
    };
    let fin = match vers {
        "en" => Some(anglais),
        "fr" => joindre(traduire(&anglais, Langue::Fr)),
        l => {
            let t = crate::traducteur::traducteur_langue(l, false)?;
            lignes(&anglais, &|p| Some(t.traduire_simple(p)), false)
        }
    };
    fin.map(majuscule)
}

/// Une traduction où l'espagnol, l'allemand ou l'italien est la langue du texte ou celle demandée
/// (« Traduis en espagnol : … », « Traduce al francés: … ») ; `None` sinon, ou si le traducteur
/// de cette langue n'est pas là. Sans langue nommée : le français pour une consigne française,
/// l'anglais sinon.
pub fn traduire_autre_langue(consigne: &str, texte: &str) -> Option<String> {
    // Une autre langue nommée (portugais, chinois…) : pas une traduction dans la mauvaise langue.
    if langue_nommee(consigne).is_none() && langue_de_consigne(consigne).is_none() && autre_langue_nommee(consigne) {
        return None;
    }
    let du_texte = langue_du_texte(texte);
    let vers = langue_nommee(consigne).unwrap_or(if crate::outils::anglais(consigne) || !["es", "de", "it"].contains(&du_texte) { "en" } else { "fr" });
    // Une consigne espagnole, italienne ou allemande vers le français ou l'anglais : le texte est
    // dans la langue de la consigne (« Traduci in francese: Abbiamo comprato… »).
    let de = match langue_de_consigne(consigne) {
        Some(l) if (vers == "fr" || vers == "en") && l != vers => l,
        _ => du_texte,
    };
    traduire_entre(texte, de, vers)
}

/// Traduit le texte d'une demande (« Translate into French: … Merci ! ») : sans la consigne,
/// les guillemets ni les formules ajoutées (`texte_seul`). Un texte sélectionné ou joint se
/// traduit avec `traduire`, en entier.
pub fn traduire_demande(texte: &str, vers: Langue) -> Vec<Traduite> {
    traduire(texte_seul(texte), vers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn consigne_guillemets_et_formules_retires() {
        let cas = [
            ("Urgent: Translate into French: \"The museum opens at 9 am.\"", "The museum opens at 9 am."),
            ("Hi, how do you say this in French: The museum opens at 9 am. It's urgent.", "The museum opens at 9 am."),
            ("« Le musée ouvre à 9 h. » Merci !", "Le musée ouvre à 9 h."),
            ("\"The museum opens at 9 am.\" By tonight if possible.", "The museum opens at 9 am."),
            ("Vite : traduis en anglais : « Le musée ouvre à 9 h. » C'est urgent.", "Le musée ouvre à 9 h."),
            ("Comment est-ce que tu dis cela en français : le musée ouvre à 9 h.", "le musée ouvre à 9 h."),
        ];
        for (d, t) in cas {
            assert_eq!(texte_seul(d), t, "{d}");
        }
        // La formule ajoutée après le texte, sans guillemets.
        for (d, t) in [
            ("Nous avons reçu votre paiement. Merci !", "Nous avons reçu votre paiement."),
            ("The museum opens at 9 am. Thanks in advance. It's urgent.", "The museum opens at 9 am."),
            ("Le musée ouvre à 9 h. Par ce soir si possible.", "Le musée ouvre à 9 h."),
            ("Le musée ouvre à 9 h, merci.", "Le musée ouvre à 9 h, merci."),
            ("Merci !", "Merci !"),
        ] {
            assert_eq!(texte_seul(d), t, "{d}");
        }
        // Rien à retirer : le texte reste entier.
        for d in ["« Bonjour », dit-il en entrant.", "Objet : la traduction du catalogue.", "Le prix de la traduction : 300 euros.", "Merci pour votre commande, à bientôt.", "Note: the museum opens at 9 am."] {
            assert_eq!(texte_seul(d), d, "{d}");
        }
    }

    #[test]
    fn champs_convertis() {
        assert_eq!(convertir("montant", "1 240,50 €", Langue::Fr, Langue::En), "€1,240.50");
        assert_eq!(convertir("montant", "€1,240", Langue::En, Langue::Fr), "1 240 €");
        assert_eq!(convertir("date", "1er octobre", Langue::Fr, Langue::En), "1 October");
        assert_eq!(convertir("date", "3 May", Langue::En, Langue::Fr), "3 mai");
        assert_eq!(convertir("jour", "mardi 18", Langue::Fr, Langue::En), "Tuesday 18");
        assert_eq!(convertir("heure", "14 h", Langue::Fr, Langue::En), "2 pm");
        assert_eq!(convertir("heure", "9:30 am", Langue::En, Langue::Fr), "9 h 30");
        assert_eq!(convertir("produit", "chaises", Langue::Fr, Langue::En), "chairs");
        assert_eq!(convertir("client", "Boulangerie Durand", Langue::Fr, Langue::En), "Boulangerie Durand");
    }

    /// Défaut corrigé : « Dear M. Mercier » / « Hello Mme Rousseau » en anglais, « Bonjour
    /// Mr Hughes » en français : la civilité se traduit.
    #[test]
    fn civilites_traduites() {
        assert_eq!(convertir("client", "M. Martin", Langue::Fr, Langue::En), "Mr Martin");
        assert_eq!(convertir("personne", "Mme Rousseau", Langue::Fr, Langue::En), "Ms Rousseau");
        assert_eq!(convertir("destinataire", "Mr Hughes", Langue::En, Langue::Fr), "M. Hughes");
        assert_eq!(convertir("client", "Mrs Patel", Langue::En, Langue::Fr), "Mme Patel");
        assert_eq!(civilite("Julie Bernard", Langue::En), "Julie Bernard");
        let t = traduire_phrase("Bonjour M. Mercier,", Langue::En);
        assert!(t.connue && t.sortie.ends_with(" Mr Mercier,"), "{}", t.sortie);
    }

    /// Cohérence : chaque phrase fixe de la mémoire (sans champ) fait l'aller-retour
    /// français → anglais → français sans changer de sens (on retombe sur la phrase ou une
    /// de ses variantes).
    #[test]
    fn aller_retour() {
        let mut essais = 0;
        for p in memoire().iter().filter(|p| !p.fr_brut.contains('{')) {
            let en = traduire_phrase(&p.fr_brut, Langue::En);
            assert!(en.connue, "{}", p.fr_brut);
            let fr = traduire_phrase(&en.sortie, Langue::Fr);
            let variantes_fr = variantes(en.gabarit.as_deref().unwrap_or(""), Langue::En, &BTreeMap::new());
            let ok = fr.sortie == p.fr_brut || variantes_fr.contains(&p.fr_brut) || traduire_phrase(&fr.sortie, Langue::En).sortie == en.sortie;
            assert!(ok, "« {} » → « {} » → « {} »", p.fr_brut, en.sortie, fr.sortie);
            essais += 1;
        }
        assert!(essais > 20, "{essais}");
    }

    /// Ajout : les langues que Pioupiou ne traduit pas sont reconnues (l'assistant les laisse
    /// à l'IA au lieu de répondre en anglais).
    #[test]
    fn langues_cibles() {
        assert_eq!(langue_cible("anglais"), Some(Langue::En));
        assert_eq!(langue_cible("French"), Some(Langue::Fr));
        assert_eq!(langue_cible("allemand"), None);
        assert_eq!(langue_cible("Spanish"), None);
    }

    /// Les autres langues, dans la consigne ou dans le texte : Pioupiou le dit au lieu de
    /// traduire de travers.
    #[test]
    fn autres_langues() {
        assert!(autre_langue_nommee("Traduis en allemand"));
        assert!(autre_langue_nommee("Translate into Spanish"));
        assert!(!autre_langue_nommee("Traduis en anglais"));
        assert!(!autre_langue_nommee("Traduis"));
        for t in ["¿Dónde está la estación de tren?", "Il museo è chiuso il lunedì.", "Ich möchte einen Tee, bitte.", "Não sei onde está o meu livro, você sabe?", "Domani vado al mercato con mia madre."] {
            assert!(ni_francais_ni_anglais(t), "{t}");
        }
        for t in [
            "Le musée est fermé le lundi.",
            "The museum is closed on Mondays.",
            "Il est en retard, il arrive.",
            "Mme Muñoz viendra à la réunion.",
            "Merci pour votre message, je reviens vers vous demain.",
            "Die Hard is a film.",
            "Bonjour",
            "La majeure partie de la vie de la famille hébraïque se déroulait en plein air.",
            "Nouri Al Maliki veut une guerre mondiale contre Al-Qaida.",
            "Il est venu avec Carlos Del Monte et Mia Farrow.",
        ] {
            assert!(!ni_francais_ni_anglais(t), "{t}");
        }
    }

    #[test]
    fn lettre_traduite() {
        let t = traduire("Bonjour M. Martin,\nSauf erreur de notre part, la facture F-118 d'un montant de 1 240 €, émise le 3 octobre, reste impayée à ce jour.\nCordialement,", Langue::En);
        let s: Vec<&str> = t.iter().map(|x| x.sortie.as_str()).collect();
        assert_eq!(s[1], "According to our records, invoice F-118 for €1,240, issued on 3 October, is still unpaid.");
        assert!(t.iter().all(|x| x.connue), "{s:?}");
        let t = traduire("Nous avons bien reçu votre\ncommande et nous vous en remercions.\nCordialement,", Langue::En);
        assert_eq!(t.len(), 2, "la phrase coupée est recollée");
        let r = traduire_phrase("This is a reminder that invoice F-9 dated 2 May, for €80.50, has not yet been settled.", Langue::Fr);
        assert_eq!(r.sortie, "Nous nous permettons de vous rappeler que la facture F-9 du 2 mai, d'un montant de 80,50 €, n'a pas encore été réglée.");
    }

    #[test]
    fn phrase_inconnue_marquee() {
        let r = traduire_phrase("Le chat dort sur le canapé.", Langue::En);
        assert!(!r.connue);
        // Sans traducteur appris : « (non traduit) » ; avec : une traduction approchée.
        assert!(r.sortie.starts_with(NON_TRADUIT) || r.approchee, "{r:?}");
    }

    #[test]
    fn rattrapage_ni_code_ni_autre_langue() {
        assert!(traduire_la_demande("Traduis ce code en Go : for i in range(10): print(i * i) Merci !").is_none());
        assert!(traduire_la_demande("Translate this Python script into Rust: print(1)").is_none());
        assert!(traduire_la_demande("Traduis en portugais : Le jardin est fermé.").is_none());
        assert!(traduire_la_demande("Bonjour, comment vas-tu ?").is_none());
    }

    #[test]
    fn langue_nommee_et_langue_du_texte() {
        assert_eq!(langue_nommee("Traduis en espagnol :"), Some("es"));
        assert_eq!(langue_nommee("Übersetze ins Englische:"), Some("en"));
        assert_eq!(langue_nommee("Traduci in francese:"), Some("fr"));
        assert_eq!(langue_nommee("Translate into German:"), Some("de"));
        assert_eq!(langue_nommee("Traduis :"), None);
        assert_eq!(langue_de_consigne("Traduci in francese:"), Some("it"));
        assert_eq!(langue_de_consigne("Übersetze ins Englische:"), Some("de"));
        assert_eq!(langue_de_consigne("Traduis en espagnol :"), None);
        assert_eq!(langue_du_texte("¿Dónde está la estación de tren?"), "es");
        assert_eq!(langue_du_texte("Ich möchte einen Tee, bitte."), "de");
        assert_eq!(langue_du_texte("Il museo è chiuso il lunedì."), "it");
        assert_eq!(langue_du_texte("The museum is closed on Mondays."), "en");
        assert_eq!(langue_du_texte("Le musée est fermé le lundi."), "fr");
        // Phrases courtes inventées (08/12) : départagées par les mots propres à une langue.
        assert_eq!(langue_du_texte("Trasforma 250 euro in sterline."), "it");
        assert_eq!(langue_du_texte("Multipliziere 7 mit 8."), "de");
        assert_eq!(langue_du_texte("Calcule 7 fois 8."), "fr");
        assert_eq!(langue_du_texte("Multiply 7 by 8."), "en");
        assert!(!langue_non_prise(false).contains("ne sais") && !langue_non_prise(true).contains("can only"));
    }
}
