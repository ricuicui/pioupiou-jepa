// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Les actions sur un texte sélectionné dans Ricuicui (clic droit dans une page, ou « + » →
//! Texte copié) : améliorer, traduire, résumer, répondre, expliquer. La demande a toujours la
//! même forme, « Consigne :\n\n« texte » » (`iatab::ActionTexte::demande`) : elle se lit sans
//! l'aiguilleur, et le texte cité n'est jamais pris pour une consigne.

/// Ce que l'utilisateur veut faire du texte cité.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sorte {
    Ameliorer,
    Traduire,
    Resumer,
    Repondre,
    Expliquer,
}

/// La sorte d'action et le texte cité, si la demande est une action sur un texte de Ricuicui.
pub fn lire(demande: &str) -> Option<(Sorte, String)> {
    let Some((consigne, texte)) = demande.split_once("\n\n") else { return ameliorer_ecrit(demande) };
    if let Some(x) = ameliorer_ecrit(demande) {
        return Some(x);
    }
    let bas = consigne.trim().to_lowercase();
    const SORTES: &[(&str, Sorte)] = &[
        ("améliore ce texte", Sorte::Ameliorer),
        ("improve this text", Sorte::Ameliorer),
        ("traduis ce texte", Sorte::Traduire),
        ("translate this text", Sorte::Traduire),
        ("résume ce texte", Sorte::Resumer),
        ("summarise this text", Sorte::Resumer),
        ("summarize this text", Sorte::Resumer),
        ("rédige une réponse", Sorte::Repondre),
        ("write a short", Sorte::Repondre),
        ("explique simplement ce texte", Sorte::Expliquer),
        ("explain this text", Sorte::Expliquer),
    ];
    let sorte = SORTES.iter().find(|(d, _)| bas.starts_with(d)).map(|x| x.1)?;
    if !bas.ends_with(':') {
        return None;
    }
    let blancs = |c: char| c.is_whitespace() || c == '\u{a0}' || c == '\u{202f}';
    let t = texte.trim_matches(blancs);
    let t = t.strip_prefix('«').and_then(|t| t.strip_suffix('»')).or_else(|| t.strip_prefix('"').and_then(|t| t.strip_suffix('"'))).unwrap_or(t);
    let t = t.trim_matches(blancs);
    (!t.is_empty()).then(|| (sorte, t.to_string()))
}

/// « Améliore cet e-mail : … », « Corrige mon message :\n… », « Improve this email: … » : une consigne courte (un verbe
/// pour améliorer, puis un écrit), les deux-points, puis le texte, sur la même ligne ou dessous (Tony, 03/12 : « je lui
/// demande d'améliorer un e-mail, il répond je ne sais pas »). Le texte cité n'est jamais pris pour une consigne.
fn ameliorer_ecrit(demande: &str) -> Option<(Sorte, String)> {
    let (consigne, texte) = demande.split_once(':')?;
    let bas = consigne.trim().to_lowercase().replace('’', "'");
    let mots: Vec<&str> = bas.split(|c: char| c.is_whitespace() || c == '\'').filter(|m| !m.is_empty()).collect();
    // « Corrige » reste au correcteur d'orthographe, qui fait mieux sur les fautes.
    const VERBES: &[&str] = &["améliore", "ameliore", "reformule", "réécris", "reecris", "peaufine", "improve", "polish", "rewrite", "rephrase"];
    const ECRITS: &[&str] = &["mail", "email", "e-mail", "courriel", "message", "lettre", "réponse", "reponse", "courrier", "letter", "reply", "note"];
    if mots.len() > 7 || !mots.first().is_some_and(|m| VERBES.contains(m)) || !mots.iter().any(|m| ECRITS.contains(m)) {
        return None;
    }
    let blancs = |c: char| c.is_whitespace() || c == '\u{a0}' || c == '\u{202f}';
    let t = texte.trim_matches(blancs);
    let t = t.strip_prefix('«').and_then(|t| t.strip_suffix('»')).or_else(|| t.strip_prefix('"').and_then(|t| t.strip_suffix('"'))).unwrap_or(t);
    let t = t.trim_matches(blancs);
    (t.split_whitespace().count() >= 3).then(|| (Sorte::Ameliorer, t.to_string()))
}

/// Abréviations de messagerie, toujours au sens unique : (abréviation, forme écrite).
const ABREGES_FR: &[(&str, &str)] = &[
    ("stp", "s'il te plaît"),
    ("svp", "s'il vous plaît"),
    ("pk", "pourquoi"),
    ("pq", "pourquoi"),
    ("bcp", "beaucoup"),
    ("tjrs", "toujours"),
    ("tjs", "toujours"),
    ("qd", "quand"),
    ("dc", "donc"),
    ("mtn", "maintenant"),
    ("jsp", "je ne sais pas"),
    ("rdv", "rendez-vous"),
    ("ds", "dans"),
    ("pr", "pour"),
    ("pcq", "parce que"),
    ("pck", "parce que"),
    ("parceque", "parce que"),
    ("ajd", "aujourd'hui"),
    ("auj", "aujourd'hui"),
    ("qqn", "quelqu'un"),
    ("qqch", "quelque chose"),
    ("qqs", "quelques"),
    ("msg", "message"),
    ("dsl", "désolé"),
    ("bjr", "bonjour"),
    ("slt", "bonjour"),
    ("cdt", "cordialement"),
    ("cdlt", "cordialement"),
    ("tkt", "ne t'inquiète pas"),
    ("ca", "ça"),
    ("deja", "déjà"),
    ("voila", "voilà"),
    ("tres", "très"),
    ("apres", "après"),
    ("bientot", "bientôt"),
    ("etre", "être"),
    ("meme", "même"),
    ("probleme", "problème"),
    ("reponse", "réponse"),
    ("malgrés", "malgré"),
];

const ABREGES_EN: &[(&str, &str)] = &[
    ("pls", "please"),
    ("plz", "please"),
    ("thx", "thanks"),
    ("btw", "by the way"),
    ("asap", "as soon as possible"),
    ("dont", "don't"),
    ("cant", "can't"),
    ("wont", "won't"),
    ("didnt", "didn't"),
    ("doesnt", "doesn't"),
    ("isnt", "isn't"),
    ("im", "I'm"),
    ("ive", "I've"),
    ("i", "I"),
    ("tmrw", "tomorrow"),
    ("msg", "message"),
];

/// Le texte amélioré, seulement là où la correction est sûre : abréviations de messagerie
/// écrites en entier, accents oubliés sur des mots sans autre sens, majuscule en début de
/// phrase, espaces de la ponctuation, point final. `None` si rien ne change : Pioupiou ne
/// rend pas le même texte en le disant amélioré (l'IA fera mieux).
pub fn ameliorer(texte: &str, en: bool) -> Option<String> {
    let lignes: Vec<String> = texte.lines().map(|l| ameliorer_ligne(l, en)).collect();
    let r = lignes.join("\n");
    let pareil = |a: &str, b: &str| a.split_whitespace().eq(b.split_whitespace());
    (!pareil(&r, texte)).then_some(r)
}

fn ameliorer_ligne(ligne: &str, en: bool) -> String {
    let ligne = ligne.split_whitespace().collect::<Vec<_>>().join(" ");
    if ligne.is_empty() {
        return ligne;
    }
    let abreges = if en { ABREGES_EN } else { ABREGES_FR };
    // Mot par mot : une abréviation connue est remplacée, en gardant la majuscule du début.
    let mut r = String::with_capacity(ligne.len() + 16);
    let mut mot = String::new();
    // `brut` : le mot reste tel quel (« i.e. », « U.S. », un sigle en capitales « DS »).
    let vider = |mot: &mut String, r: &mut String, brut: bool| {
        if !mot.is_empty() {
            let bas = mot.to_lowercase();
            let lien = r.ends_with(['@', '/', '.', '-', '_']);
            let sigle = mot.chars().count() > 1 && mot.chars().all(|c| !c.is_lowercase());
            // « Pr Martin » (professeur) : « pr » n'est remplacé qu'en minuscules.
            let sigle = sigle || (bas == "pr" && mot != "pr");
            match abreges.iter().find(|(a, _)| *a == bas).filter(|_| !lien && !brut && !sigle) {
                Some((_, e)) if mot.chars().next().is_some_and(char::is_uppercase) && *e != "I" => r.push_str(&majuscule(e)),
                Some((_, e)) => r.push_str(e),
                None => r.push_str(mot),
            }
            mot.clear();
        }
    };
    let c: Vec<char> = ligne.chars().collect();
    for (i, &x) in c.iter().enumerate() {
        if x.is_alphanumeric() || (x == '\'' && en) {
            mot.push(x);
        } else {
            let abreviation = x == '.' && c.get(i + 1).is_some_and(|n| n.is_alphabetic());
            vider(&mut mot, &mut r, abreviation);
            r.push(x);
        }
    }
    vider(&mut mot, &mut r, false);
    let r = ponctuation(&r, en);
    phrases_en_majuscule(&r)
}

/// Espaces de la ponctuation : aucune avant « , . », une après ; en français une espace
/// insécable avant « ; : ! ? ». Ni dans les nombres (« 3,5 », « 10:30 »), ni dans les liens.
fn ponctuation(s: &str, en: bool) -> String {
    if s.contains("://") || s.contains("www.") || s.contains('@') {
        return s.to_string();
    }
    let c: Vec<char> = s.chars().collect();
    let mut r = String::with_capacity(s.len() + 8);
    for (i, &x) in c.iter().enumerate() {
        let avant = c[..i].iter().rev().find(|c| **c != ' ').copied();
        let apres = c.get(i + 1).copied();
        let entre_chiffres = avant.is_some_and(|p| p.is_ascii_digit()) && apres.is_some_and(|n| n.is_ascii_digit());
        if matches!(x, ',' | '.' | ';' | ':' | '!' | '?') && !entre_chiffres {
            while r.ends_with([' ', '\u{a0}', '\u{202f}']) {
                r.pop();
            }
            if !en && matches!(x, ';' | ':' | '!' | '?') && !r.is_empty() && !r.ends_with(['!', '?']) {
                r.push(if x == ':' { '\u{a0}' } else { '\u{202f}' });
            }
            r.push(x);
            // Pas d'espace dans « U.S. » ni « i.e. » : un point après une lettre seule.
            let lettre_seule = i >= 1 && c[i - 1].is_alphabetic() && (i < 2 || !c[i - 2].is_alphanumeric());
            if apres.is_some_and(char::is_alphabetic) && !(x == '.' && lettre_seule) {
                r.push(' ');
            }
            continue;
        }
        r.push(x);
    }
    // Un texte d'au moins trois mots sans ponctuation finale : un point.
    let fin = r.trim_end_matches(['»', '"', ')', ' ']);
    if r.split_whitespace().count() >= 3 && !fin.ends_with(['.', '!', '?', '…', ':', ',', ';']) && fin.chars().last().is_some_and(char::is_alphanumeric) {
        r.push('.');
    }
    r
}

/// Une majuscule au début de la ligne et après chaque fin de phrase.
fn phrases_en_majuscule(s: &str) -> String {
    let mut r = String::with_capacity(s.len());
    let mut debut = true;
    // La longueur du dernier mot : après « i. » ou « U. », pas de nouvelle phrase.
    let mut longueur = 0;
    let mut fin = false;
    for c in s.chars() {
        if debut && c.is_alphabetic() {
            r.extend(c.to_uppercase());
            debut = false;
        } else {
            r.push(c);
            if c.is_alphanumeric() {
                debut = false;
            }
        }
        // Une fin de phrase suivie d'une espace (pas « ca.fr », ni « 3.5 »).
        if c.is_whitespace() && fin {
            debut = true;
        }
        fin = matches!(c, '.' | '!' | '?') && (c != '.' || longueur != 1);
        longueur = if c.is_alphanumeric() { longueur + 1 } else { 0 };
    }
    r
}

fn majuscule(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|p| p.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_les_demandes_de_ricuicui() {
        let d = "Améliore ce texte (clarté, orthographe, ton professionnel) et donne seulement la version améliorée :\n\n« salut, tu peux m'envoyer le devis stp »";
        assert_eq!(lire(d), Some((Sorte::Ameliorer, "salut, tu peux m'envoyer le devis stp".to_string())));
        let d = "Rédige une réponse courte et polie à ce message :\n\n« Bonjour,\n\nPouvez-vous me rappeler ? »";
        assert_eq!(lire(d).unwrap(), (Sorte::Repondre, "Bonjour,\n\nPouvez-vous me rappeler ?".to_string()));
        assert_eq!(lire("Traduis ce texte (en français s'il est dans une autre langue, sinon en anglais) :\n\n« Thank you. »").unwrap().0, Sorte::Traduire);
        assert_eq!(lire("Résume ce texte en quelques points :\n\n« a. b. c. »").unwrap().0, Sorte::Resumer);
        assert_eq!(lire("Explique simplement ce texte :\n\n« x »").unwrap().0, Sorte::Expliquer);
        // Une autre demande, ou un texte vide : pas une action sur un texte.
        assert_eq!(lire("Résume cette page"), None);
        assert_eq!(lire("Résume ce texte en quelques points :\n\n«  »"), None);
        assert_eq!(lire("Améliore ce texte et dis-moi pourquoi\n\n« x »"), None);
    }

    #[test]
    fn ameliorer_un_ecrit_cite() {
        let (s, t) = lire("améliore cet email : Bonjour Paul,\n\nla réunion est decalée a 15h. merci\n\nTony").unwrap();
        assert_eq!(s, Sorte::Ameliorer);
        assert!(t.starts_with("Bonjour Paul,") && t.ends_with("Tony"), "{t}");
        assert_eq!(lire("Improve this email: hi sam, meeting moved tmrw thx").map(|x| x.0), Some(Sorte::Ameliorer));
        assert_eq!(lire("Peaufine mon message :\nslt, je serai en retard dsl").map(|x| x.1), Some("slt, je serai en retard dsl".into()));
        assert!(lire("Corrige ce texte : je mange des pomme").is_none());
        assert!(lire("améliore mon email").is_none());
        assert!(lire("Réunion : améliorer le texte du site").is_none());
    }

    #[test]
    fn ameliore_seulement_le_sur() {
        assert_eq!(ameliorer("salut, tu peux m'envoyer le devis stp", false).unwrap(), "Salut, tu peux m'envoyer le devis s'il te plaît.");
        assert_eq!(ameliorer("bjr ,je serai en retard au rdv de demain dsl", false).unwrap(), "Bonjour, je serai en retard au rendez-vous de demain désolé.");
        assert_eq!(ameliorer("ok merci.bonne soirée", false).unwrap(), "Ok merci. Bonne soirée.");
        assert_eq!(ameliorer("see you at the U.S. office, i.e. tomorrow", true).unwrap(), "See you at the U.S. office, i.e. tomorrow.");
        assert_eq!(ameliorer("hi, i cant come tmrw, sorry", true).unwrap(), "Hi, I can't come tomorrow, sorry.");
        // Les nombres, les liens et les adresses ne bougent pas.
        assert_eq!(ameliorer("le total est de 3,5 kg à 10:30", false).unwrap(), "Le total est de 3,5 kg à 10:30.");
        assert!(ameliorer("Écrivez à contact@ca.fr", false).is_none());
        // Déjà correct : rien (pas le même texte présenté comme amélioré).
        assert!(ameliorer("Bonjour, je vous envoie le devis.", false).is_none());
        assert!(ameliorer("Merci\u{202f}!", false).is_none());
    }
}
