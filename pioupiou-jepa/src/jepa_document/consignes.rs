// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Les consignes de forme (03/12) : « en moins de 80 mots », « en 3 puces », « sans le mot « désolé » »,
//! « with a greeting and a sign-off »… Elles sont retirées de la demande avant la lecture, puis le
//! document écrit doit les tenir, comptées comme un lecteur les compterait. Une consigne pas tenue : rien.
//! Une consigne que ce module ne reconnaît pas reste dans la demande, et la liste REFUS fait taire.
//! « Exactement N phrases » n'est jamais reconnue : un modèle fixe ne la tient pas.

use crate::assistant::lecteur_texte::plat;

/// Ce que la demande exige de la forme du document.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Consignes {
    pub mots_min: Option<usize>,
    pub mots_max: Option<usize>,
    pub puces: Option<usize>,
    pub numerotes: bool,
    pub interdits: Vec<String>,
    pub appel: bool,
    pub politesse: bool,
}

impl Consignes {
    pub fn vide(&self) -> bool {
        *self == Consignes::default()
    }

    /// Le document qui tient les consignes (puces numérotées si demandé), sinon `None`.
    pub fn appliquer(&self, texte: String) -> Option<String> {
        let texte = if self.numerotes {
            let mut n = 0;
            texte
                .lines()
                .map(|l| match l.strip_prefix("- ") {
                    Some(r) => {
                        n += 1;
                        format!("{n}. {r}")
                    }
                    None => l.to_string(),
                })
                .collect::<Vec<_>>()
                .join("\n")
        } else {
            texte
        };
        let m = mots(&texte);
        if self.mots_max.is_some_and(|x| m > x) || self.mots_min.is_some_and(|x| m < x) {
            return None;
        }
        if self.puces.is_some_and(|n| puces(&texte) != n) {
            return None;
        }
        let bas = format!(" {} ", mots_plats(&texte).join(" "));
        if self.interdits.iter().any(|i| bas.contains(&format!(" {} ", mots_plats(i).join(" ")))) {
            return None;
        }
        if self.appel && !texte.lines().any(|l| l.starts_with("Madame, Monsieur") || l.starts_with("Dear ")) {
            return None;
        }
        if self.politesse && !texte.lines().any(|l| l.contains("salutations") || l.starts_with("Yours ") || l.starts_with("Cordialement") || l.starts_with("Kind regards")) {
            return None;
        }
        Some(texte)
    }
}

/// Les mots comme un lecteur les compte : suites de lettres ou de chiffres ; un symbole de monnaie compte un mot.
pub fn mots(t: &str) -> usize {
    mots_plats(t).len() + t.chars().filter(|c| matches!(c, '€' | '$' | '£')).count()
}

fn mots_plats(t: &str) -> Vec<String> {
    plat(t).split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).map(String::from).collect()
}

/// Les lignes à puce : « - », « * », « • » ou « 1. », « 1) ».
pub fn puces(t: &str) -> usize {
    t.lines()
        .map(str::trim_start)
        .filter(|l| {
            l.starts_with("- ") || l.starts_with("* ") || l.starts_with("• ") || {
                let c = l.chars().take_while(char::is_ascii_digit).count();
                c > 0 && matches!(l.chars().nth(c), Some('.') | Some(')'))
            }
        })
        .count()
}

/// Un mot de la demande et sa place (octets).
struct Mot {
    plat: String,
    debut: usize,
    fin: usize,
}

fn decouper(t: &str) -> Vec<Mot> {
    let mut v = Vec::new();
    let mut debut = None;
    for (i, c) in t.char_indices().chain(std::iter::once((t.len(), ' '))) {
        if c.is_alphanumeric() {
            debut.get_or_insert(i);
        } else if let Some(d) = debut.take() {
            v.push(Mot { plat: plat(&t[d..i]), debut: d, fin: i });
        }
    }
    v
}

fn nombre(m: &str) -> Option<usize> {
    if !m.is_empty() && m.chars().all(|c| c.is_ascii_digit()) {
        return m.parse().ok().filter(|n| *n > 0 && *n <= 2000);
    }
    const FR: [&str; 10] = ["un", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix"];
    const EN: [&str; 10] = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"];
    FR.iter().position(|x| *x == m).or_else(|| EN.iter().position(|x| *x == m)).map(|i| i + 1)
}

#[derive(Clone, Copy)]
enum Genre {
    /// « moins de N » : N exclu.
    MaxExclu,
    /// « au plus N » : N compris.
    Max,
    Min,
    /// « de N à M ».
    Entre,
    Puces,
    PucesNumerotees,
    Appel,
    Politesse,
    AppelPolitesse,
}

/// Les formes reconnues ; « # » : un nombre.
const FORMES: &[(&str, Genre)] = &[
    ("en moins de # mots", Genre::MaxExclu),
    ("de moins de # mots", Genre::MaxExclu),
    ("moins de # mots", Genre::MaxExclu),
    ("en # mots maximum", Genre::Max),
    ("de # mots maximum", Genre::Max),
    ("en # mots au maximum", Genre::Max),
    ("de # mots au maximum", Genre::Max),
    ("en # mots au plus", Genre::Max),
    ("de # mots au plus", Genre::Max),
    ("# mots maximum", Genre::Max),
    ("# mots au maximum", Genre::Max),
    ("# mots au plus", Genre::Max),
    ("d au plus # mots", Genre::Max),
    ("en au plus # mots", Genre::Max),
    ("au plus # mots", Genre::Max),
    ("en pas plus de # mots", Genre::Max),
    ("pas plus de # mots", Genre::Max),
    ("d au moins # mots", Genre::Min),
    ("au moins # mots", Genre::Min),
    ("de # a # mots", Genre::Entre),
    ("en # a # mots", Genre::Entre),
    ("entre # et # mots", Genre::Entre),
    ("in under # words", Genre::MaxExclu),
    ("under # words", Genre::MaxExclu),
    ("in fewer than # words", Genre::MaxExclu),
    ("of fewer than # words", Genre::MaxExclu),
    ("fewer than # words", Genre::MaxExclu),
    ("in less than # words", Genre::MaxExclu),
    ("of less than # words", Genre::MaxExclu),
    ("less than # words", Genre::MaxExclu),
    ("in no more than # words", Genre::Max),
    ("of no more than # words", Genre::Max),
    ("no more than # words", Genre::Max),
    ("in at most # words", Genre::Max),
    ("of at most # words", Genre::Max),
    ("at most # words", Genre::Max),
    ("in # words or fewer", Genre::Max),
    ("of # words or fewer", Genre::Max),
    ("# words or fewer", Genre::Max),
    ("in # words or less", Genre::Max),
    ("of # words or less", Genre::Max),
    ("# words or less", Genre::Max),
    ("# words maximum", Genre::Max),
    ("# words max", Genre::Max),
    ("up to # words", Genre::Max),
    ("of at least # words", Genre::Min),
    ("at least # words", Genre::Min),
    ("between # and # words", Genre::Entre),
    ("of between # and # words", Genre::Entre),
    ("in between # and # words", Genre::Entre),
    ("of # to # words", Genre::Entre),
    ("in # to # words", Genre::Entre),
    ("# to # words", Genre::Entre),
    ("en exactement # points numerotes", Genre::PucesNumerotees),
    ("en # points numerotes", Genre::PucesNumerotees),
    ("sous forme de # points numerotes", Genre::PucesNumerotees),
    ("en exactement # puces", Genre::Puces),
    ("en # puces", Genre::Puces),
    ("sous forme de # puces", Genre::Puces),
    ("en exactement # points", Genre::Puces),
    ("en # points", Genre::Puces),
    ("as exactly # numbered points", Genre::PucesNumerotees),
    ("as # numbered points", Genre::PucesNumerotees),
    ("in # numbered points", Genre::PucesNumerotees),
    ("as exactly # bullet points", Genre::Puces),
    ("as # bullet points", Genre::Puces),
    ("in exactly # bullet points", Genre::Puces),
    ("in # bullet points", Genre::Puces),
    ("as # bullets", Genre::Puces),
    ("in # bullets", Genre::Puces),
    ("avec une formule d appel et une formule de politesse", Genre::AppelPolitesse),
    ("avec formule d appel et formule de politesse", Genre::AppelPolitesse),
    ("avec une formule de politesse", Genre::Politesse),
    ("avec une formule d appel", Genre::Appel),
    ("with a greeting and a sign off", Genre::AppelPolitesse),
    ("with a greeting and a closing", Genre::AppelPolitesse),
    ("with a greeting and a closing line", Genre::AppelPolitesse),
    ("with a greeting and a sign-off", Genre::AppelPolitesse),
    ("with a greeting", Genre::Appel),
    ("with a sign off", Genre::Politesse),
];

/// Les débuts de « sans le mot « … » » ; les mots entre guillemets suivent.
const SANS: &[&str] = &[
    "sans le mot", "sans les mots", "sans utiliser le mot", "sans utiliser les mots", "sans employer le mot", "sans employer les mots", "sans le terme", "sans les termes",
    "n utilise pas le mot", "n utilise pas les mots", "n emploie pas le mot", "n emploie pas les mots",
    "without the word", "without the words", "without using the word", "without using the words", "do not use the word", "do not use the words", "don t use the word", "don t use the words", "avoiding the word", "avoiding the words", "avoid the word", "avoid the words",
];

const OUVRE: &[char] = &['«', '"', '“', '\''];
const FERME: &[char] = &['»', '"', '”', '\''];

/// La demande sans ses consignes reconnues, et ces consignes.
pub fn lire(demande: &str) -> (String, Consignes) {
    let mut c = Consignes::default();
    let m = decouper(demande);
    let mut retirer: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    'mots: while i < m.len() {
        for (forme, genre) in FORMES {
            let f: Vec<&str> = forme.split(' ').collect();
            if i + f.len() > m.len() {
                continue;
            }
            let mut n = Vec::new();
            let ok = f.iter().zip(&m[i..]).all(|(p, x)| if *p == "#" { nombre(&x.plat).map(|v| n.push(v)).is_some() } else { *p == x.plat });
            // Les mots doivent se suivre (rien d'autre qu'un blanc ou une apostrophe entre eux).
            let suivis = m[i..i + f.len()].windows(2).all(|w| demande[w[0].fin..w[1].debut].chars().all(|c| c.is_whitespace() || matches!(c, '\'' | '’' | '-')));
            if !(ok && suivis) {
                continue;
            }
            match genre {
                Genre::MaxExclu => c.mots_max = Some(n[0] - 1),
                Genre::Max => c.mots_max = Some(n[0]),
                Genre::Min => c.mots_min = Some(n[0]),
                Genre::Entre => {
                    c.mots_min = Some(n[0].min(n[1]));
                    c.mots_max = Some(n[0].max(n[1]));
                }
                Genre::Puces => c.puces = Some(n[0]),
                Genre::PucesNumerotees => {
                    c.puces = Some(n[0]);
                    c.numerotes = true;
                }
                Genre::Appel => c.appel = true,
                Genre::Politesse => c.politesse = true,
                Genre::AppelPolitesse => {
                    c.appel = true;
                    c.politesse = true;
                }
            }
            retirer.push((m[i].debut, m[i + f.len() - 1].fin));
            i += f.len();
            continue 'mots;
        }
        for s in SANS {
            let f: Vec<&str> = s.split(' ').collect();
            if i + f.len() > m.len() || !f.iter().zip(&m[i..]).all(|(p, x)| *p == x.plat) {
                continue;
            }
            // Puis un ou plusieurs mots entre guillemets, séparés par « , », « ni », « ou », « et », « or », « and », « nor ».
            let mut pos = m[i + f.len() - 1].fin;
            let mut mots = Vec::new();
            loop {
                let reste = &demande[pos..];
                let blanc = reste.len() - reste.trim_start_matches(|c: char| c.is_whitespace() || c == ',').len();
                let mut r = &reste[blanc..];
                let mut avance = blanc;
                if !mots.is_empty() {
                    let lien = ["ni ", "ou ", "et ", "or ", "and ", "nor "].iter().find(|l| r.starts_with(**l));
                    if let Some(l) = lien {
                        r = r[l.len()..].trim_start();
                        avance = reste.len() - r.len();
                    }
                }
                let Some(o) = r.chars().next().filter(|c| OUVRE.contains(c)) else { break };
                let dedans = &r[o.len_utf8()..];
                let Some(fin) = dedans.find(FERME) else { break };
                let mot = dedans[..fin].trim();
                if mot.is_empty() || mot.split_whitespace().count() > 3 {
                    break;
                }
                mots.push(mot.to_string());
                let ferme = dedans[fin..].chars().next().map_or(1, char::len_utf8);
                pos += avance + o.len_utf8() + fin + ferme;
            }
            if mots.is_empty() {
                continue;
            }
            c.interdits.extend(mots);
            retirer.push((m[i].debut, pos));
            // Reprendre après les guillemets.
            i = m.iter().position(|x| x.debut >= pos).unwrap_or(m.len());
            continue 'mots;
        }
        i += 1;
    }
    if retirer.is_empty() {
        return (demande.to_string(), c);
    }
    let mut o = String::new();
    let mut dernier = 0;
    for (a, b) in retirer {
        // Le blanc devant la consigne part avec elle (« minutes as 4 bullet points: » → « minutes: »).
        let a = demande[..a].trim_end().len().max(dernier);
        o.push_str(&demande[dernier..a]);
        dernier = b;
    }
    o.push_str(&demande[dernier..]);
    (nettoyer(&o), c)
}

/// Les virgules et les points restés seuls après le retrait.
fn nettoyer(t: &str) -> String {
    let mut s = t.split_whitespace().collect::<Vec<_>>().join(" ");
    loop {
        let avant = s.clone();
        for (a, b) in [(" ,", ","), (" .", "."), (",,", ","), (",.", "."), (". ,", "."), (". .", "."), ("..", "."), (", .", "."), (": ,", ":"), (":,", ":"), (": .", "."), (", et.", "."), (", and.", "."), (" et.", "."), (" and.", "."), ("  ", " ")] {
            s = s.replace(a, b);
        }
        if s == avant {
            break;
        }
    }
    let s = s.trim().trim_start_matches([',', '.']).trim();
    let s = s.strip_suffix(',').unwrap_or(s).trim();
    s.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retire_les_consignes() {
        let (d, c) = lire("Écris une lettre de résiliation de mon abonnement à la salle FormaPlus (n° 30917), à compter du 31 mars. Moins de 100 mots, sans le mot « malheureusement », avec une formule d'appel et une formule de politesse.");
        assert_eq!(d, "Écris une lettre de résiliation de mon abonnement à la salle FormaPlus (n° 30917), à compter du 31 mars.");
        assert_eq!(c.mots_max, Some(99));
        assert_eq!(c.interdits, vec!["malheureusement".to_string()]);
        assert!(c.appel && c.politesse);
        let (d, c) = lire("Write meeting minutes as exactly 4 bullet points: budget approved, next meeting on 9 January.");
        assert_eq!(d, "Write meeting minutes: budget approved, next meeting on 9 January.");
        assert_eq!(c.puces, Some(4));
        let (d, c) = lire("Write a complaint to Voltline under 60 words, without using the words \"sorry\" or \"unacceptable\".");
        assert_eq!(d, "Write a complaint to Voltline.");
        assert_eq!(c.mots_max, Some(59));
        assert_eq!(c.interdits.len(), 2);
        let (d, c) = lire("Rédige un compte rendu de 60 à 120 mots de l'assemblée du club : cotisation inchangée.");
        assert_eq!(d, "Rédige un compte rendu de l'assemblée du club : cotisation inchangée.");
        assert_eq!((c.mots_min, c.mots_max), (Some(60), Some(120)));
    }

    #[test]
    fn ne_touche_pas_au_reste() {
        for d in ["Rédige l'ordre du jour : budget, travaux.", "Écris un compte rendu en exactement 3 phrases : budget voté.", "Write minutes in a few words."] {
            let (x, c) = lire(d);
            assert_eq!(x, d);
            assert!(c.vide());
        }
    }

    #[test]
    fn verifie_le_document() {
        let c = Consignes { puces: Some(2), numerotes: true, interdits: vec!["désolé".into()], mots_max: Some(20), ..Default::default() };
        assert_eq!(c.appliquer("ORDRE DU JOUR\n- Budget\n- Travaux".into()).as_deref(), Some("ORDRE DU JOUR\n1. Budget\n2. Travaux"));
        assert!(c.appliquer("- Budget\n- Travaux\n- Fête".into()).is_none());
        assert!(c.appliquer("Nous sommes désolés.\n- Budget\n- Travaux".into()).is_some());
        assert!(c.appliquer("Désolé.\n- Budget\n- Travaux".into()).is_none());
        assert!(Consignes { mots_max: Some(3), ..Default::default() }.appliquer("un deux trois 4 €".into()).is_none());
    }
}
