// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Les secrets qui partent par erreur : un numéro de carte, un IBAN, un numéro de sécurité sociale, une clé
//! d'accès ou un mot de passe écrits dans un texte. Carte, IBAN et sécurité sociale se vérifient par leur clé
//! de contrôle ; le reste par sa forme exacte. Le secret n'est jamais répété dans l'avertissement.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Secret {
    Carte,
    Iban,
    Secu,
    Cle,
    MotDePasse,
}

impl Secret {
    pub fn nom(self) -> &'static str {
        match self {
            Secret::Carte => "carte",
            Secret::Iban => "iban",
            Secret::Secu => "secu",
            Secret::Cle => "cle",
            Secret::MotDePasse => "motdepasse",
        }
    }
}

/// La clé de contrôle d'une carte (Luhn).
fn luhn(c: &[u8]) -> bool {
    let s: u32 = c.iter().rev().enumerate().map(|(i, d)| { let d = u32::from(*d); if i % 2 == 0 { d } else if d > 4 { 2 * d - 9 } else { 2 * d } }).sum();
    s % 10 == 0
}

/// Les suites de chiffres du texte, avec leurs séparateurs (espaces, tirets), et leur place.
fn suites(t: &[char]) -> Vec<(usize, usize, Vec<u8>, Vec<usize>)> {
    let mut v = Vec::new();
    let mut i = 0;
    while i < t.len() {
        let colle = i > 0 && (t[i - 1].is_alphanumeric() || matches!(t[i - 1], '_' | '#'));
        if !t[i].is_ascii_digit() || colle {
            i += 1;
            continue;
        }
        let d = i;
        let (mut chiffres, mut groupes, mut n) = (Vec::new(), Vec::new(), 0);
        while i < t.len() {
            if let Some(x) = t[i].to_digit(10).filter(|_| t[i].is_ascii_digit()) {
                chiffres.push(x as u8);
                n += 1;
            } else if matches!(t[i], ' ' | '-' | '\u{a0}' | '\u{202f}' | '.') && t.get(i + 1).is_some_and(char::is_ascii_digit) {
                groupes.push(n);
                n = 0;
            } else {
                break;
            }
            i += 1;
        }
        groupes.push(n);
        if !t.get(i).is_some_and(|c| c.is_alphabetic() || *c == '_') {
            v.push((d, i, chiffres, groupes));
        }
    }
    v
}

/// Ce qui précède (40 lettres au plus), en forme plate.
fn avant(t: &[char], i: usize) -> String {
    crate::briques::plat(&t[i.saturating_sub(40)..i].iter().collect::<String>().to_lowercase())
}

fn carte(t: &[char]) -> bool {
    suites(t).iter().any(|(d, _, c, g)| {
        let nombre = |n: usize| c[..n].iter().fold(0u32, |a, x| a * 10 + u32::from(*x));
        if c.len() < 13 {
            return false;
        }
        let p = (nombre(1), nombre(2), nombre(4));
        let marque = match c.len() {
            16 => p.0 == 4 || (51..=55).contains(&p.1) || (2221..=2720).contains(&p.2) || p.1 == 65 || p.2 == 6011 || p.1 == 35,
            15 => p.1 == 34 || p.1 == 37,
            14 => p.1 == 36 || p.1 == 38 || p.1 == 30,
            _ => false,
        };
        // Groupes d'une carte : tout collé, 4-4-4-4, 4-6-5 ou 4-6-4.
        let forme = matches!(g.as_slice(), [_] | [4, 4, 4, 4] | [4, 6, 5] | [4, 6, 4]);
        let a = avant(t, *d);
        let dit = ["carte", "card", "pan", "visa", "mastercard", "amex", "cb ", "bancaire"].iter().any(|m| a.contains(m));
        let autre = ["suivi", "colis", "commande", "tracking", "parcel", "order", "ref", "dossier", "imei", "serie", "serial", "ean", "client", "facture", "invoice", "ticket", "contrat", "fidelite", "loyalty", "transaction", "timestamp", " id"].iter().any(|m| a.contains(m));
        marque && forme && luhn(c) && c.iter().any(|x| *x != c[0]) && (dit || !autre)
    })
}

/// Longueur d'un IBAN, par pays.
const IBAN: &[(&str, usize)] = &[
    ("FR", 27), ("GB", 22), ("DE", 22), ("ES", 24), ("IT", 27), ("BE", 16), ("CH", 21), ("LU", 20), ("NL", 18), ("PT", 25), ("IE", 22), ("AT", 20), ("MC", 27), ("PL", 28), ("SE", 24), ("DK", 18), ("NO", 15), ("FI", 18), ("GR", 27), ("RO", 24), ("CZ", 24),
    ("HU", 28), ("LT", 20), ("LV", 21), ("EE", 20), ("SK", 24), ("SI", 19), ("HR", 21), ("BG", 22), ("CY", 28), ("MT", 31), ("MA", 28), ("TN", 24), ("AD", 24), ("SM", 27), ("IS", 26),
];

fn iban(t: &[char]) -> bool {
    (0..t.len()).any(|i| {
        if i > 0 && t[i - 1].is_alphanumeric() {
            return false;
        }
        let Some(tete) = t.get(i..i + 4) else { return false };
        let pays: String = tete[..2].iter().collect::<String>().to_uppercase();
        let Some((_, n)) = IBAN.iter().find(|x| x.0 == pays) else { return false };
        if !tete[2..].iter().all(char::is_ascii_digit) {
            return false;
        }
        let mut s = Vec::new();
        let mut k = i;
        while s.len() < *n && k < t.len() {
            match t[k] {
                c if c.is_ascii_alphanumeric() => s.push(c.to_ascii_uppercase()),
                ' ' | '-' | '\u{a0}' | '\u{202f}' => {}
                _ => break,
            }
            k += 1;
        }
        if s.len() != *n || t.get(k).is_some_and(|c| c.is_alphanumeric()) {
            return false;
        }
        s.rotate_left(4);
        s.iter().fold(0u32, |r, c| {
            let v = c.to_digit(36).unwrap_or(0);
            if v < 10 { (r * 10 + v) % 97 } else { (r * 100 + v) % 97 }
        }) == 1
    })
}

fn secu(t: &[char]) -> bool {
    // France : 13 chiffres et une clé (97 − n mod 97).
    let fr = suites(t).iter().any(|(d, _, c, _)| {
        if c.len() != 15 || !matches!(c[0], 1 | 2) {
            return false;
        }
        let n = c[..13].iter().fold(0u64, |a, x| a * 10 + u64::from(*x));
        let cle = u64::from(c[13]) * 10 + u64::from(c[14]);
        let mois = c[3] * 10 + c[4];
        let a = avant(t, *d);
        ((1..=12).contains(&mois) || (20..=42).contains(&mois)) && cle == 97 - n % 97 && !["suivi", "colis", "commande", "tracking", "imei", "serie", "siret"].iter().any(|m| a.contains(m))
    });
    // Royaume-Uni (AB 12 34 56 C) et États-Unis (123-45-6789) : seulement si le texte le dit juste avant.
    let gb = (0..t.len()).any(|i| {
        if i > 0 && t[i - 1].is_alphanumeric() {
            return false;
        }
        let s: String = t[i..].iter().filter(|c| **c != ' ').take(9).collect();
        let c: Vec<char> = s.chars().collect();
        let a = avant(t, i);
        c.len() == 9 && c[..2].iter().all(char::is_ascii_uppercase) && c[2..8].iter().all(char::is_ascii_digit) && matches!(c[8], 'A'..='D') && ["national insurance", "ni number", "nino", "ni no"].iter().any(|m| a.contains(m))
    });
    let us = suites(t).iter().any(|(d, _, c, g)| {
        let a = avant(t, *d);
        c.len() == 9 && matches!(g.as_slice(), [9] | [3, 2, 4]) && ["social security", "ssn"].iter().any(|m| a.contains(m))
    });
    fr || gb || us
}

/// Les débuts des clés d'accès, et leur longueur totale au moins.
const CLES: &[(&str, usize)] = &[
    ("sk-", 24), ("sk_live_", 20), ("sk_test_", 20), ("rk_live_", 20), ("pk_live_", 20), ("ghp_", 30), ("gho_", 30), ("ghs_", 30), ("github_pat_", 30), ("glpat-", 20), ("AKIA", 20), ("ASIA", 20), ("AIza", 35), ("xoxb-", 20), ("xoxp-", 20), ("xapp-", 20), ("hf_", 25), ("npm_", 25), ("SG.", 30), ("whsec_", 20), ("eyJ", 60),
    ("ya29.", 25), ("dop_v1_", 30), ("shpat_", 25), ("pypi-", 30),
];

fn cle(texte: &str) -> bool {
    if texte.contains("PRIVATE KEY-----") && texte.contains("-----BEGIN") {
        return true;
    }
    texte.split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))).any(|m| {
        let m = m.trim_end_matches(['.', '-', '_']);
        CLES.iter().any(|(d, n)| {
            m.strip_prefix(d).is_some_and(|r| {
                let differents = r.chars().collect::<std::collections::HashSet<_>>().len();
                // Un exemple vide (« sk-xxxxxxxx ») n'est pas une clé.
                m.len() >= *n && differents >= 8 && r.chars().any(|c| c.is_ascii_digit()) && r.chars().any(|c| c.is_ascii_alphabetic()) && (!d.starts_with("AKIA") && !d.starts_with("ASIA") || m.len() == 20 && m.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()))
            })
        })
    })
}

/// Ce qui annonce un mot de passe ou un code secret.
const ANNONCES: &[&str] = &["mot de passe", "mots de passe", "motdepasse", "code secret", "pw", "mdp", "password", "passwd", "passcode", "passphrase", "pwd", "pass"];
const ANNONCES_PIN: &[&str] = &["code pin", "pin code", "pin", "code secret", "secret code", "code de ma carte", "code de la carte"];
/// Entre l'annonce et la valeur.
const LIENS: &[&str] = &["est", "c'est", "is", "was", "etait", "sera", "du", "de", "la", "le", "wifi", "wi-fi", "pour", "for", "of", "the", "my", "mon", "ma", "compte", "account", "box", "session", "messagerie", "mail", "email", "boite", "serveur", "server", "admin", "ftp", "ssh", "banque", "bank", "actuel", "current", "temporaire", "temporary", "nouveau", "new", "maison", "ordinateur", "ordi", "laptop", "computer", "root", "bdd", "base", "database", "db", "site", "vpn", "carte", "card", "toujours", "still", "now", "desormais", "maintenant", "nas", "router", "guest", "invite", "cest", "are", "bleue", "bancaire", "debit", "credit", "perso", "pro", "personal", "work", "root", "impots", "ameli", "netflix", "gmail", "wordpress"];

fn mot_de_passe(texte: &str) -> bool {
    let bas = crate::briques::plat(&texte.to_lowercase());
    // Une valeur : lettres et chiffres mêlés (ou un signe), jamais du code ni un modèle à remplir.
    let valeur = |v: &str| {
        let v = v.trim_matches(|c: char| matches!(c, '"' | '\'' | '`' | ',' | ';' | '«' | '»' | '“' | '”' | '(' | ')'));
        let v = v.strip_suffix('.').unwrap_or(v);
        let (l, n, s) = (v.chars().any(char::is_alphabetic), v.chars().any(|c| c.is_ascii_digit()), v.chars().any(|c| matches!(c, '!' | '@' | '#' | '$' | '%' | '&' | '*' | '?' | '+' | '=' | '_' | '-')));
        let code = v.contains(['(', ')', '[', ']', '{', '}', '<', '>', '/', '\\']) || v.starts_with('$') || v.starts_with("env.") || v.contains("process.") || v.contains("os.") || v.contains("://");
        let vide = v.to_lowercase().chars().filter(|c| c.is_alphanumeric()).all(|c| matches!(c, 'x' | '*' | '0'));
        (6..=64).contains(&v.chars().count()) && l && n && !code && !vide && !(v.contains('.') && v.contains('@')) && (s || v.chars().filter(char::is_ascii_digit).count() >= 1)
    };
    let suite = |annonce: &str, juge: &dyn Fn(&str) -> bool| {
        bas.match_indices(annonce).any(|(i, _)| {
            let libre = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
            let j = i + annonce.len();
            if !libre(bas[..i].chars().next_back()) || !libre(bas[j..].chars().next()) {
                return false;
            }
            // « mot de passe : 12 caractères minimum » n'a pas de valeur ; on saute quelques petits mots.
            let mut essais = 0;
            for m in bas[j..].split_whitespace().flat_map(|m| m.split([':', '=']).map(str::to_string).collect::<Vec<_>>()) {
                let m = m.trim_matches(|c: char| matches!(c, ',' | '(' | ')'));
                if m.is_empty() {
                    continue;
                }
                if juge(m) {
                    return true;
                }
                essais += 1;
                if !LIENS.contains(&m) || essais > 6 {
                    return false;
                }
            }
            false
        })
    };
    let pin = |v: &str| { let v = v.trim_matches(|c: char| !c.is_alphanumeric()); (4..=6).contains(&v.len()) && v.chars().all(|c| c.is_ascii_digit()) };
    // « base://nom:motdepasse@serveur », « api_key=… ».
    let dans_adresse = texte.split_whitespace().any(|x| x.split_once("://").and_then(|y| y.1.split_once('@')).and_then(|y| y.0.split_once(':')).is_some_and(|(_, v)| v.chars().count() >= 4 && !v.contains(['<', '{', '$', '/', '*']) && !matches!(v, "password" | "pass" | "user" | "motdepasse" | "secret")));
    let cle = |v: &str| {
        let v = v.trim_matches(|c: char| !c.is_alphanumeric());
        v.len() >= 20 && v.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '/' | '+' | '=')) && v.chars().any(|c| c.is_ascii_digit()) && v.chars().any(|c| c.is_ascii_alphabetic()) && v.chars().collect::<std::collections::HashSet<_>>().len() >= 8
    };
    let nommee = ["api_key", "apikey", "api key", "secret_key", "secret key", "secret_access_key", "access_token", "auth_token", "cle api", "client_secret", "cle secrete"].iter().any(|a| suite(a, &cle));
    dans_adresse || nommee || ANNONCES.iter().any(|a| suite(a, &valeur)) || ANNONCES_PIN.iter().any(|a| suite(a, &pin))
}

/// Le secret écrit dans ce texte, ou `None` (ce qui ne veut pas dire qu'il n'y en a pas).
pub fn secret(texte: &str) -> Option<Secret> {
    let t: Vec<char> = texte.chars().collect();
    if cle(texte) {
        Some(Secret::Cle)
    } else if iban(&t) {
        Some(Secret::Iban)
    } else if secu(&t) {
        Some(Secret::Secu)
    } else if carte(&t) {
        Some(Secret::Carte)
    } else if mot_de_passe(texte) {
        Some(Secret::MotDePasse)
    } else {
        None
    }
}

/// L'avertissement avant d'envoyer ce texte ailleurs (autre IA, moteur de recherche), dans la langue voulue.
/// Il ne répète pas le secret, et n'empêche rien : l'utilisateur décide.
pub fn avant_envoi(texte: &str, en: bool) -> Option<String> {
    let s = secret(texte)?;
    let quoi = match (s, en) {
        (Secret::Carte, false) => "un numéro de carte bancaire",
        (Secret::Carte, true) => "a bank card number",
        (Secret::Iban, false) => "un IBAN",
        (Secret::Iban, true) => "an IBAN",
        (Secret::Secu, false) => "un numéro de sécurité sociale",
        (Secret::Secu, true) => "a social security or national insurance number",
        (Secret::Cle, false) => "une clé d'accès secrète",
        (Secret::Cle, true) => "a secret access key",
        (Secret::MotDePasse, false) => "un mot de passe ou un code secret",
        (Secret::MotDePasse, true) => "a password or a secret code",
    };
    Some(if en { format!("Careful: this text seems to contain {quoi}; remove it if you don't want it to leave your computer.") } else { format!("Attention : ce texte semble contenir {quoi} ; retirez-le si vous ne voulez pas qu'il quitte votre ordinateur.") })
}
