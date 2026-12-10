// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Les demandes dites au micro ou depuis le téléphone, en français et en anglais (01/12, demande de Tony) :
//! « euh, dis Pioupiou monte le son », « okay pioupiou could you, um, open a new tab ».
//!
//! - Le JEPA lit d'abord la demande telle quelle ; la demande nettoyée n'est lue qu'ensuite (`appels.rs`).
//! - Seul ce qui ne dit rien est retiré : l'appel à Pioupiou, les hésitations, un mot dit deux fois de suite. Le « : »
//!   qu'on ne dicte pas est remis après une consigne connue, « 50 pour cent » devient « 50 % ».
//! - Rien n'est touché après « : », un retour à la ligne ou des guillemets.

const APPELS: &[&str] = &["dis", "hé", "hey", "eh", "ok", "okay", "bonjour", "salut", "hello", "hi", "coucou", "bonsoir"];
/// Une hésitation, où qu'elle soit.
const HESITATIONS: &[&str] = &["euh", "heu", "euhh", "hum", "hmm", "mmh", "uh", "uhm", "um", "erm"];
/// Une hésitation seulement suivie d'une virgule (« bon, ouvre », pas « bon de livraison »).
const AVEC_VIRGULE: &[&str] = &["bah", "ben", "er", "tu vois", "tu sais", "you know", "i mean"];
/// Les mêmes, seulement en tête (« c'est bon, j'ai fini », « to the right, please » gardent leur sens).
const EN_TETE: &[&str] = &["bon", "alors", "ok", "okay", "so", "well", "right", "enfin", "voilà"];
/// « Pioupiou peut-il… », « Pioupiou est-il… » : on parle de lui, pas à lui.
const PARLE_DE_LUI: &[&str] = &["est", "peut", "a", "sait", "fait", "marche", "is", "does", "has", "will", "was", "works", "jepa"];
/// Dits deux fois de suite sans être une erreur.
const DOUBLES: &[&str] = &["nous", "vous", "très", "bien", "oui", "non", "si", "yes", "no", "very", "bye", "had", "that", "is", "so", "ha", "toc", "knock", "blah", "bla"];
/// (tournure, ce qui reste)
const DETOURS: &[(&str, &str)] = &[
    ("est-ce que tu peux", "tu peux"), ("est-ce que tu pourrais", "tu peux"), ("est-ce que vous pouvez", "tu peux"), ("j'aimerais que tu me fasses ça", ""), ("je voudrais que tu me fasses ça", ""),
    ("i'd like you to", ""), ("i would like you to", ""), ("i want you to", ""), ("i need you to", ""), ("can you please", "can you"), ("could you please", "could you"),
];
/// Une consigne qui porte sur le texte dit après elle.
const CONSIGNES: &[&str] = &[
    "comment on dit ça en anglais", "comment on dit ça en français", "comment dit-on en anglais", "comment dit-on en français", "comment on dit en anglais", "traduis en anglais", "traduis en français",
    "traduis-moi en anglais", "traduis ça en anglais", "traduis ce texte en anglais", "résume ce texte", "corrige ce texte", "ça fait combien de mots", "how do you say in french", "how do you say in english",
    "translate into french", "translate into english", "translate to french", "translate to english", "translate this into french", "translate this to french", "summarise this text", "summarize this text",
    "correct this text", "how many words is this",
];

fn plat(m: &str) -> String {
    m.to_lowercase().replace('’', "'")
}

/// Le mot sans sa ponctuation finale.
fn nu(m: &str) -> String {
    plat(m.trim_end_matches([',', '.', '…', '!', '?']))
}

fn virgule(m: &str) -> bool {
    m.ends_with([',', '…'])
}

/// La demande nettoyée ; `None` si rien n'est à retirer.
pub fn nettoyer(demande: &str) -> Option<String> {
    let net = demande.trim();
    let fin = net.find([':', '\n', '«', '"', '“', '`', '(']).unwrap_or(net.len());
    let (consigne, suite) = net.split_at(fin);
    let avant: Vec<&str> = consigne.split_whitespace().collect();
    if avant.is_empty() || avant.len() > 60 {
        return None;
    }
    let mut m: Vec<String> = avant.iter().map(|x| x.to_string()).collect();
    // Les hésitations du début, l'appel, puis les hésitations encore.
    hesitations(&mut m);
    if let Some(i) = m.iter().take(4).position(|x| matches!(nu(x).as_str(), "pioupiou" | "pioupiou,"))
        && m[..i].iter().all(|x| APPELS.contains(&nu(x).as_str()))
        && m.get(i + 1).is_some_and(|x| !PARLE_DE_LUI.contains(&nu(x).as_str()) && !plat(x).contains("-il") && !plat(x).contains("-elle"))
    {
        m.drain(..=i);
        for p in [&["s'il", "te", "plaît"][..], &["s'il", "te", "plait"], &["s'il", "vous", "plaît"], &["please"], &["stp"]] {
            if m.len() > p.len() && m.iter().zip(p).all(|(a, b)| nu(a) == *b) {
                m.drain(..p.len());
                break;
            }
        }
        hesitations(&mut m);
    }
    for (d, r) in DETOURS {
        let n = d.split(' ').count();
        if m.len() > n && m[..n].iter().map(|x| plat(x)).collect::<Vec<_>>().join(" ") == *d {
            m.drain(..n);
            if !r.is_empty() {
                m.insert(0, r.to_string());
            }
            break;
        }
    }
    // Un mot dit deux fois de suite (ni nombre, ni nom propre).
    let mut i = 1;
    while i < m.len() {
        let (a, b) = (m[i - 1].clone(), m[i].clone());
        let mot = a.chars().count() >= 2 && a.chars().all(|c| c.is_alphabetic() || c == '\'' || c == '-') && a.chars().next().is_some_and(char::is_lowercase);
        if mot && plat(&a) == nu(&b) && !DOUBLES.contains(&nu(&b).as_str()) {
            m.remove(i - 1);
        } else {
            i += 1;
        }
    }
    pour_cent(&mut m);
    if m.is_empty() {
        return None;
    }
    let mut r = m.join(" ");
    if suite.is_empty() {
        // Le « : » qu'on ne dicte pas.
        let bas = plat(&r);
        if let Some(c) = CONSIGNES.iter().filter(|c| bas.starts_with(**c) && bas[c.len()..].starts_with(' ')).max_by_key(|c| c.len())
            && r.is_char_boundary(c.len())
            && bas.len() == r.len()
            && r[c.len()..].split_whitespace().count() >= 2
            && r[c.len()..].trim_start().starts_with(char::is_alphabetic)
            && ![" au fil", " cette ", " ce ", " la page", " le site", " le texte", " ma ", " mes ", " mon ", " this ", " the page", " the site", " the text", " my ", " et ", " and ", " pendant", " while"].iter().any(|x| bas[c.len()..].starts_with(x))
        {
            r = format!("{} :{}", &r[..c.len()], &r[c.len()..]);
        }
    } else {
        let colle = suite.starts_with(':') && !consigne.ends_with(' ');
        r = format!("{r}{}{suite}", if colle { "" } else { " " });
    }
    let avant = format!("{}{}{suite}", avant.join(" "), if suite.is_empty() || suite.starts_with(':') && !consigne.ends_with(' ') { "" } else { " " });
    (r != avant).then_some(r)
}

fn hesitations(m: &mut Vec<String>) {
    let mut i = 0;
    while i < m.len() {
        if HESITATIONS.contains(&nu(&m[i]).as_str()) && m.len() > 1 {
            m.remove(i);
            continue;
        }
        let deux = m.get(i + 1).map(|x| format!("{} {}", nu(&m[i]), nu(x)));
        if deux.as_deref().is_some_and(|d| AVEC_VIRGULE.contains(&d)) && virgule(&m[i + 1]) && m.len() > 2 {
            m.drain(i..i + 2);
            continue;
        }
        // « Ben, » peut être un prénom : seulement en minuscules, ou en tête.
        let n = nu(&m[i]);
        if (AVEC_VIRGULE.contains(&n.as_str()) || i == 0 && EN_TETE.contains(&n.as_str())) && virgule(&m[i]) && m.len() > 1 && (i == 0 || m[i].chars().all(|c| !c.is_uppercase())) {
            m.remove(i);
            continue;
        }
        i += 1;
    }
}

/// « 50 pour cent » → « 50 % » ; « 5 percent », « 5percent » → « 5 % ».
fn pour_cent(m: &mut Vec<String>) {
    let nombre = |x: &str| x.chars().next().is_some_and(|c| c.is_ascii_digit()) && x.chars().all(|c| c.is_ascii_digit() || c == ',' || c == '.');
    let mut i = 0;
    while i < m.len() {
        if i + 2 < m.len() + 1 && nombre(&m[i]) {
            if m.len() > i + 2 && plat(&m[i + 1]) == "pour" && nu(&m[i + 2]) == "cent" {
                m.drain(i + 1..i + 3);
                m.insert(i + 1, "%".into());
            } else if m.len() > i + 1 && nu(&m[i + 1]) == "percent" {
                m[i + 1] = "%".into();
            }
        } else if let Some(x) = m[i].strip_suffix("percent").map(str::to_string)
            && nombre(&x)
        {
            m[i] = format!("{x}%");
        }
        i += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seul_ce_qui_ne_dit_rien_est_retire() {
        for (d, r) in [
            ("Euh, dis Pioupiou monte le son", "monte le son"),
            ("ok pioupiou est-ce que tu peux ouvrir un nouvel onglet", "tu peux ouvrir un nouvel onglet"),
            ("Bon, passe euh, en grand écran.", "passe en grand écran."),
            ("hey pioupiou could you um open a new tab", "could you open a new tab"),
            ("So, turn the you know, volume up", "turn the volume up"),
            ("prépare un mail mail à mme rousseau", "prépare un mail à mme rousseau"),
            ("applique une remise de 50 pour cent sur 6210 €", "applique une remise de 50 % sur 6210 €"),
            ("take 5percent off €60", "take 5% off €60"),
            ("traduis en anglais je serai absent lundi", "traduis en anglais : je serai absent lundi"),
            ("pioupiou s'il te plaît écris un mail à Julie : je suis, euh, en retard", "écris un mail à Julie : je suis, euh, en retard"),
        ] {
            assert_eq!(nettoyer(d).as_deref(), Some(r), "{d}");
        }
        for d in ["Bon de livraison BL-3307", "Écris un mail à Ben, mon voisin", "Nous nous voyons lundi", "C'est bon, j'ai fini", "Tab to the right, please", "Pioupiou peut-il tourner sans internet ?", "Traduis en anglais au fil de l'appel.", "Monte le son", "Qui est Pioupiou ?", "Combien font 2 2", "Alors que je dormais le chat est parti", "translate into French", "Corrige : il est est parti"] {
            assert_eq!(nettoyer(d), None, "{d}");
        }
    }
}
