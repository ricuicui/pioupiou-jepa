// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Reprendre un document déjà écrit : le compléter avec le profil de l'utilisateur, ou changer une
//! phrase, une information, un élément de liste (« remplace X par Y », « ajoute la compétence … »).
//!
//! - Le profil est celui que l'appli donne à l'IA (« Prénom : … » une information par ligne) : ce que
//!   l'utilisateur n'a pas autorisé n'y est pas. Il ne remplit que des [crochets], jamais une valeur
//!   déjà écrite, et jamais le document de quelqu'un d'autre (le CV d'un autre nom).
//! - Une modification ne touche qu'un endroit. S'il y en a deux, ou aucun, rien n'est changé.

use super::{Document, Sorte};
use crate::assistant::lecteur_texte::plat;

fn profil_de<'a>(profil: &'a str, cle: &str) -> Option<&'a str> {
    let mut v = profil.lines().filter_map(|l| l.split_once(':')).filter(|(k, _)| plat(k.trim()) == cle).map(|x| x.1.trim()).filter(|x| !x.is_empty());
    let a = v.next()?;
    v.next().is_none().then_some(a)
}

fn est_telephone(v: &str) -> bool {
    (8..=15).contains(&v.chars().filter(char::is_ascii_digit).count()) && v.chars().all(|c| c.is_ascii_digit() || " +.-()\u{a0}\u{202f}".contains(c))
}

fn est_courriel(v: &str) -> bool {
    v.split_once('@').is_some_and(|(a, b)| !a.is_empty() && b.contains('.') && !b.contains('@') && !b.starts_with('.') && !b.ends_with('.')) && !v.contains([' ', ',', ';'])
}

/// Cinq chiffres, ou la forme britannique (« LS1 4AB »).
fn est_code_postal(v: &str) -> bool {
    if v.len() == 5 && v.chars().all(|c| c.is_ascii_digit()) {
        return true;
    }
    let net: Vec<char> = v.chars().filter(|c| *c != ' ').collect();
    if !(5..=7).contains(&net.len()) || v.matches(' ').count() > 1 {
        return false;
    }
    let (a, b) = net.split_at(net.len() - 3);
    let lettres = a.iter().take_while(|c| c.is_ascii_alphabetic()).count();
    (1..=2).contains(&lettres) && a.get(lettres).is_some_and(char::is_ascii_digit) && a.len() <= lettres + 2 && b[0].is_ascii_digit() && b[1].is_ascii_alphabetic() && b[2].is_ascii_alphabetic()
}

/// Un nom, une ville : des lettres, un seul mot, ou des mots en majuscule et leurs particules. Jamais
/// une phrase (contrôle 6, 01/12 : « remplace tout par bonjour »).
fn est_nom(v: &str) -> bool {
    const PARTICULES: &[&str] = &["de", "du", "des", "la", "le", "les", "en", "sur", "sous", "lès", "et", "van", "von", "der", "of", "upon", "the", "on"];
    let mots: Vec<&str> = v.split_whitespace().collect();
    let propre = |m: &str| m.chars().next().is_some_and(char::is_uppercase) || ["d'", "d’", "l'", "l’"].iter().any(|p| m.strip_prefix(p).is_some_and(|x| x.chars().next().is_some_and(char::is_uppercase)));
    if mots.is_empty() || mots.len() > 5 || mots.len() > 1 && !((propre(mots[0]) || PARTICULES.contains(&mots[0])) && propre(mots[mots.len() - 1]) && mots.iter().all(|m| propre(m) || PARTICULES.contains(m))) {
        return false;
    }
    v.chars().any(char::is_alphabetic) && v.chars().all(|c| c.is_alphabetic() || " -'’.".contains(c)) && v.chars().count() <= 60
}

/// Le document avec, dans ses crochets, ce que dit le profil. Inchangé si rien ne s'y met.
pub fn completer(d: &Document, profil: &str) -> Document {
    let mut d = d.clone();
    // Une valeur étrange (« Téléphone : ? ») n'est pas recopiée.
    let p = |c: &str| {
        profil_de(profil, c).filter(|v| match c {
            "telephone" => est_telephone(v),
            "e-mail" => est_courriel(v),
            // Cinq chiffres, ou des lettres et des chiffres (« LS1 4AB »).
            "code postal" => est_code_postal(v),
            _ => est_nom(v),
        })
    };
    let nom = p("prenom").zip(p("nom")).map(|(a, b)| format!("{a} {b}"));
    let lieu = match (p("code postal"), p("ville")) {
        (Some(c), Some(v)) => Some(format!("{c} {v}")),
        (None, Some(v)) => Some(v.to_string()),
        _ => None,
    };
    let en = d.anglais;
    let mettre = |t: &mut String, crochet: &str, v: &str| {
        if t.matches(crochet).count() == 1 && !v.contains(['[', ']']) {
            *t = t.replace(crochet, v);
        }
    };
    let mut t = d.texte.clone();
    match d.sorte {
        // Celui qui déclare, quand la demande ne l'a pas nommé, est l'utilisateur (« j'héberge… »).
        Sorte::AttestationHebergement | Sorte::AttestationHonneur | Sorte::Procuration => {
            if let Some(n) = &nom && !d.roles.iter().any(|r| plat(&r.1) == plat(n)) {
                mettre(&mut t, if en { "[your name]" } else { "[votre nom]" }, n);
            }
        }
        Sorte::Resiliation | Sorte::Reclamation | Sorte::Demission | Sorte::Conges | Sorte::MiseEnDemeure | Sorte::Invitation => {
            if let Some(n) = &nom {
                let reste = match &lieu {
                    Some(l) => format!("{n}, {}, {l}", if en { "[your address]" } else { "[votre adresse]" }),
                    None => format!("{n}, {}", if en { "[your address]" } else { "[votre adresse]" }),
                };
                let c = if en { "[Your name and address]" } else { "[Votre nom et votre adresse]" };
                if t.matches(c).count() == 1 {
                    t = t.replace(c, &reste);
                }
            }
        }
        // Le CV : seulement si c'est celui de l'utilisateur.
        Sorte::Cv => {
            if nom.as_deref().is_some_and(|n| d.roles.iter().any(|r| r.0 == "nom" && plat(&r.1) == plat(n))) {
                let mut m = |c: &str, v: Option<&str>| {
                    if let Some(v) = v {
                        mettre(&mut t, c, v);
                    }
                };
                m(if en { "[phone]" } else { "[téléphone]" }, p("telephone"));
                m(if en { "[email]" } else { "[e-mail]" }, p("e-mail"));
                m(if en { "[address]" } else { "[adresse]" }, lieu.as_deref());
            }
        }
        // L'employeur, l'auteur d'un compte rendu : le profil ne le dit pas sûrement.
        _ => {}
    }
    d.texte = t;
    d
}

/// La partie citée d'un texte : (avant, dedans, après).
fn cite(s: &str) -> Option<(&str, &str, &str)> {
    for (o, f) in [('«', '»'), ('“', '”'), ('"', '"')] {
        if let Some(i) = s.find(o) {
            let d = i + o.len_utf8();
            let j = s[d..].find(f)? + d;
            return Some((s[..i].trim(), s[d..j].trim(), s[j + f.len_utf8()..].trim()));
        }
    }
    None
}

/// `s` sans ce début (comparé sans accents ni majuscules, au mot près).
fn apres<'a>(s: &'a str, debuts: &[&str]) -> Option<&'a str> {
    let s = s.trim_start();
    debuts.iter().filter_map(|d| {
        let mut lu = String::new();
        let mut p = 0;
        for (i, c) in s.char_indices() {
            if lu.len() >= d.len() {
                break;
            }
            lu.push_str(&plat(&c.to_string()));
            p = i + c.len_utf8();
        }
        let colle = d.ends_with(char::is_alphanumeric) && s[p..].starts_with(|c: char| c.is_alphanumeric());
        (lu == **d && !colle).then_some((d.len(), s[p..].trim_start()))
    }).max_by_key(|x| x.0).map(|x| x.1)
}

/// Le seul endroit de `t` où `x` est écrit (sans accents ni majuscules), au mot près.
fn endroit(t: &str, x: &str) -> Option<(usize, usize)> {
    let x = plat(x.trim());
    if x.is_empty() {
        return None;
    }
    let mut trouves = Vec::new();
    for (i, _) in t.char_indices() {
        if t[..i].chars().next_back().is_some_and(char::is_alphanumeric) {
            continue;
        }
        let mut lu = String::new();
        for (k, c) in t[i..].char_indices() {
            lu.push_str(&plat(&c.to_string()));
            if !x.starts_with(&lu) {
                break;
            }
            if lu == x {
                let f = i + k + c.len_utf8();
                if !(x.ends_with(char::is_alphanumeric) && t[f..].starts_with(char::is_alphanumeric)) {
                    trouves.push((i, f));
                }
                break;
            }
        }
    }
    (trouves.len() == 1).then(|| trouves[0])
}

/// Une valeur donnée sans guillemets : courte, d'un seul tenant, sans autre consigne derrière.
fn valeur(s: &str) -> Option<String> {
    let s = s.trim().trim_end_matches(['.', '!']).trim();
    let s = apres(s, &[":"]).unwrap_or(s);
    if let Some((a, v, b)) = cite(s) {
        return (a.is_empty() && b.trim_matches(['.', '!', ' ']).is_empty() && !v.is_empty()).then(|| v.to_string());
    }
    let p = format!(" {} ", plat(s));
    const AUTRES: &[&str] = &[" et ajoute", " et remplace", " et supprime", " et enleve", " et mets", " et change", " et envoie", " et fais", " and add", " and replace", " and remove", " and delete", " and change", " and send", " and make", " puis ", " then ", " s'il te ", " s'il vous ", " stp ", " please ", " merci ", " thanks "];
    // Une hésitation (contrôle 4, 01/12 : « au 2 mai, ou plutôt au 9 »).
    const DOUTES: &[&str] = &[" ou ", " or ", " plutot", " rather ", " peut-etre", " maybe ", " perhaps ", " je ne sais", " not sure", " pas sur", " je crois", " i think ", " si possible", " if possible", " enfin ", " actually ", " sinon", " otherwise", " a voir", " a confirmer", " tbc ", " si ", " s'il ", " s'ils ", " seulement ", " if ", " only ", " unless ", " sauf ", " except ", " quand ", " when ", " lorsque ", " d'accord"];
    if DOUTES.iter().any(|d| p.contains(d)) {
        return None;
    }
    // Sans guillemets, une virgule ou « et » peut commencer autre chose (contrôle 5, 01/12 : « et rappelle-moi… »).
    if p.contains(" et ") || p.contains(" and ") || p.contains(" & ") || s.contains([',', ';']) {
        return None;
    }
    (!s.is_empty() && s.split_whitespace().count() <= 25 && !s.contains(['\n', '?', '[', ']']) && !s.contains(". ") && !AUTRES.iter().any(|a| p.contains(a))).then(|| s.to_string())
}

/// Les noms d'une ligne « Libellé : valeur » ou d'un crochet.
const LIBELLES: &[(&[&str], &[&str])] = &[
    (&["date d'effet", "effective date"], &["date d'effet", "effective date"]),
    (&["adresse", "address", "adresse du domicile", "home address"], &["adresse", "address", "adresse du domicile", "home address"]),
    (&["telephone", "numero de telephone", "phone", "phone number"], &["telephone", "phone"]),
    (&["e-mail", "email", "mail"], &["e-mail", "email"]),
    (&["poste", "position", "job title"], &["poste", "position"]),
    (&["probleme", "problem"], &["probleme", "problem"]),
    (&["demande", "ma demande", "request", "my request"], &["ma demande", "my request"]),
    (&["prochaine reunion", "next meeting"], &["prochaine reunion", "next meeting"]),
    (&["heure", "time"], &["heure", "time"]),
    (&["lieu", "place", "location"], &["lieu", "location"]),
    (&["date"], &["date"]),
    (&["objet", "subject"], &["objet", "subject"]),
    (&["reference"], &["reference"]),
    (&["motif", "reason"], &["motif", "reason"]),
    (&["montant", "amount"], &["montant", "amount"]),
    (&["employeur", "employer"], &["employeur", "employer"]),
];

fn parties(l: &str) -> Option<(&str, &str)> {
    l.split_once(" : ").or_else(|| l.split_once(": "))
}

/// Change la ligne « Libellé : … » (une seule), ou le crochet de ce nom (un seul).
fn changer_libelle(t: &str, nom: &str, v: &str) -> Option<String> {
    let n = plat(nom.trim());
    // Une date est une date, un téléphone un téléphone : rien d'autre derrière.
    let bon = match n.as_str() {
        "date" | "date d'effet" | "effective date" => super::formes::est_date(v),
        "heure" | "time" => super::formes::est_heure(v),
        "montant" | "amount" => super::formes::est_montant(v),
        "telephone" | "numero de telephone" | "phone" | "phone number" => est_telephone(v),
        "e-mail" | "email" | "mail" => est_courriel(v),
        "reference" => !v.contains(' ') && v.chars().any(|c| c.is_ascii_digit()),
        _ => true,
    };
    if !bon {
        return None;
    }
    let cibles = LIBELLES.iter().find(|x| x.0.contains(&n.as_str()))?.1;
    let lignes: Vec<&str> = t.lines().collect();
    let ou: Vec<usize> = (0..lignes.len()).filter(|&i| parties(lignes[i]).is_some_and(|(a, _)| cibles.contains(&plat(a).as_str()))).collect();
    let crochets: Vec<String> = cibles.iter().map(|c| format!("[{c}]")).filter(|c| plat(t).matches(c.as_str()).count() == 1 && t.matches(c.as_str()).count() == 1).collect();
    if ou.len() == 1 {
        let (a, ancien) = parties(lignes[ou[0]])?;
        // Le crochet ailleurs (« Fait à [lieu] ») et la ligne : deux endroits possibles.
        if crochets.iter().any(|c| !ancien.contains(c.as_str())) {
            return None;
        }
        let sep = if lignes[ou[0]].contains(" : ") { " : " } else { ": " };
        let neuve = format!("{a}{sep}{v}");
        return Some(lignes.iter().enumerate().map(|(i, l)| if i == ou[0] { neuve.as_str() } else { l }).collect::<Vec<_>>().join("\n"));
    }
    (ou.is_empty() && crochets.len() == 1).then(|| t.replace(&crochets[0], v))
}

/// Les rubriques d'une liste.
const RUBRIQUES: &[(&[&str], &[&str])] = &[
    (&["competence", "skill"], &["competences", "skills"]),
    (&["langue", "language"], &["langues", "languages"]),
    (&["experience", "experience professionnelle", "work experience"], &["experience professionnelle", "work experience"]),
    (&["formation", "diplome", "degree", "qualification"], &["formation", "education"]),
    (&["centre d'interet", "loisir", "interest", "hobby"], &["centres d'interet", "interests"]),
    (&["decision"], &["decisions"]),
    (&["point", "sujet", "item", "topic"], &["points a aborder", "points abordes", "items", "points discussed"]),
    (&["action"], &["actions a mener", "action items"]),
];

/// Où finit le corps : avant « Fait à », la formule de politesse ou « Dans l'attente ».
fn avant_la_fin(lignes: &[&str]) -> Option<usize> {
    const FINS: &[&str] = &["fait a ", "issued at ", "veuillez agreer", "yours faithfully", "dans l'attente", "i look forward", "je vous remercie de", "please confirm in writing"];
    (0..lignes.len()).find(|&i| FINS.iter().any(|f| plat(lignes[i]).starts_with(f)))
}

/// La demande, sans politesse ni « dans la lettre ». `None` : une vraie question.
fn consigne(demande: &str) -> Option<&str> {
    let mut s = demande.trim().trim_end_matches(['.', '!', ' ']);
    for f in ["s'il te plaît", "s'il vous plaît", "stp", "svp", "please", "merci"] {
        s = s.strip_suffix(f).map_or(s, |x| x.trim_end_matches([',', ' ']));
    }
    let question = s.ends_with('?');
    s = s.trim_end_matches(['?', ' ']);
    let poli = apres(s, &["peux-tu", "pourrais-tu", "tu peux", "can you", "could you", "pouvez-vous", "please"]);
    if question && poli.is_none() {
        return None;
    }
    let s = poli.unwrap_or(s);
    Some(apres(s, &["dans la lettre ,", "dans le cv ,", "dans le document ,", "in the letter ,", "in the document ,", "in the cv ,"]).unwrap_or(s))
}

/// Remplir un crochet, ou en remettre un (contrôle 8, 01/12 : 0 faute). Rien d'autre.
pub fn par_crochets(d: &Document, demande: &str) -> Option<Document> {
    if !demande.contains('[') {
        return None;
    }
    let s = consigne(demande)?;
    let t = d.texte.as_str();
    let neuf = crochets(t, s).or_else(|| remettre(t, s)).filter(|n| n != t)?;
    Some(Document { texte: neuf, ..d.clone() })
}

/// Le dernier document écrit, gardé en mémoire seulement, une demi-heure.
static DERNIER: std::sync::Mutex<Option<(Document, std::time::Instant)>> = std::sync::Mutex::new(None);
const GARDE: std::time::Duration = std::time::Duration::from_secs(1800);

/// À appeler quand un document vient d'être montré.
pub fn retenir(d: &Document) {
    if let Ok(mut x) = DERNIER.lock() {
        *x = Some((d.clone(), std::time::Instant::now()));
    }
}

/// Une nouvelle conversation.
pub fn oublier() {
    if let Ok(mut x) = DERNIER.lock() {
        *x = None;
    }
}

/// Le dernier document avec ses crochets remplis ou remis, si la demande ne dit que cela.
pub fn suite(demande: &str) -> Option<Document> {
    if !demande.contains('[') {
        return None;
    }
    let d = DERNIER.lock().ok()?.as_ref().filter(|x| x.1.elapsed() < GARDE)?.0.clone();
    par_crochets(&d, demande)
}

/// La demande de modification, appliquée. `None` : pas une modification sûre, rien n'est changé.
pub fn modifier(d: &Document, demande: &str) -> Option<Document> {
    let s = consigne(demande)?;
    let t = d.texte.as_str();
    let neuf = crochets(t, s).or_else(|| remettre(t, s)).or_else(|| remplacer(t, s)).or_else(|| ajouter(t, s)).or_else(|| enlever(t, s))?;
    if neuf == t {
        return None;
    }
    Some(Document { texte: neuf, ..d.clone() })
}

/// Les crochets qui restent à remplir, dans l'ordre du document.
pub fn a_remplir(d: &Document) -> Vec<String> {
    let mut v = Vec::new();
    let mut s = d.texte.as_str();
    while let Some(i) = s.find('[') {
        let Some(j) = s[i..].find(']') else { break };
        v.push(s[i..=i + j].to_string());
        s = &s[i + j + 1..];
    }
    v
}

/// La valeur convient à ce crochet (« [date] » : une date qui existe…).
fn convient(nom: &str, v: &str) -> bool {
    let n = plat(nom);
    if v.is_empty() || v.contains(['[', ']', '\n', '?']) || v.chars().count() > 120 {
        return false;
    }
    // Rien de vague dans un crochet.
    const VAGUES: &[&str] = &["demain", "hier", "bientot", "aujourd'hui", "plus tard", "tomorrow", "yesterday", "today", "soon", "later", "n'importe", "whatever", "quelqu'un", "someone", "rien", "nothing", "je verrai", "inconnu", "unknown"];
    let p = plat(v);
    if VAGUES.iter().any(|x| p.starts_with(x)) {
        return false;
    }
    match n.as_str() {
        "lieu et date" | "place and date" => v.starts_with(char::is_uppercase) && v.chars().any(|c| c.is_ascii_digit()),
        "date" | "date de debut" | "start date" | "date d'entree" => super::formes::est_date(v),
        "telephone" | "phone" => est_telephone(v),
        "e-mail" | "email" => est_courriel(v),
        "votre nom" | "your name" | "lieu" | "place" | "ville" | "city" => est_nom(v),
        _ => true,
    }
}

/// « [lieu] = Rennes », « Remplis [lieu] avec Rennes ; [date] : 12 mars 2026 » : chaque crochet, écrit comme
/// dans le document, une seule fois. Un seul qui ne convient pas : rien n'est changé.
fn crochets(t: &str, s: &str) -> Option<String> {
    let s = apres(s, &["remplis", "remplir", "remplissez", "complete", "completer", "mets", "remplace", "remplacer", "fill", "fill in", "complete", "set", "replace", "put"]).unwrap_or(s);
    if !s.starts_with('[') {
        return None;
    }
    let mut neuf = t.to_string();
    for morceau in s.split([';', '\n']).map(str::trim).filter(|m| !m.is_empty()) {
        let reste = morceau.strip_prefix('[')?;
        let j = reste.find(']')?;
        let (nom, suite) = (&reste[..j], reste[j + 1..].trim());
        let v = suite.strip_prefix(['=', ':', '→']).or_else(|| apres(suite, &["par", "avec", "with", "by", "to", "en"]))?.trim().trim_end_matches('.');
        // Une adresse a des virgules ; ailleurs, la valeur est simple ou entre guillemets.
        let adresse = plat(nom).contains("adresse") || plat(nom).contains("address");
        let v = if adresse && !v.contains(['«', '"', '“']) { valeur(&v.replace(',', " "))?; v.to_string() } else { valeur(v)? };
        if !convient(nom, &v) {
            return None;
        }
        // Le crochet, sans regarder accents ni majuscules, une seule fois (dans le document d'avant).
        let cible = format!("[{}]", plat(nom));
        let vus: Vec<(usize, &str)> = t.match_indices('[').filter_map(|(i, _)| t[i..].find(']').map(|k| (i, &t[i..=i + k]))).filter(|(_, c)| plat(c) == cible).collect();
        if vus.len() != 1 || neuf.matches(vus[0].1).count() != 1 {
            return None;
        }
        neuf = neuf.replace(vus[0].1, &v);
    }
    Some(neuf)
}

/// « Remplace 88213 par [référence] », « Mets [adresse] à la place de 3 rue Neuve » : remettre un crochet à
/// remplir. Le texte remplacé est écrit une seule fois, et sans crochet dedans.
fn remettre(t: &str, s: &str) -> Option<String> {
    let net = |c: &str| {
        let n = c.trim().trim_end_matches('.').strip_prefix('[')?.strip_suffix(']')?;
        (!n.is_empty() && n.chars().count() <= 40 && n.chars().all(|x| x.is_alphanumeric() || " -'’".contains(x))).then(|| format!("[{n}]"))
    };
    let (x, c) = if let Some(r) = apres(s, &["mets", "mettre", "put"]) {
        ["à la place de", "a la place de", "instead of", "in place of"].iter().find_map(|m| r.split_once(m)).map(|(c, x)| (x, c))?
    } else {
        let r = apres(s, &["remplace", "remplacer", "change", "replace"])?;
        [" par [", " with [", " by [", " en ["].iter().find_map(|m| r.find(m).map(|i| (&r[..i], &r[i + m.len() - 1..])))?
    };
    let c = net(c)?;
    let x = cite(x).filter(|y| y.0.is_empty() && y.2.is_empty()).map_or(x.trim(), |y| y.1);
    if x.contains(['[', ']']) {
        return None;
    }
    let (i, f) = endroit(t, x)?;
    Some(format!("{}{c}{}", &t[..i], &t[f..]))
}

/// Sans guillemets, la valeur a la taille et la forme de ce qu'elle remplace : une phrase derrière
/// (« Thiers sans oublier de prévenir… », contrôle 9) fait taire.
fn meme_forme(x: &str, v: &str) -> bool {
    let n = |s: &str| s.split_whitespace().count();
    let maj = |s: &str| s.chars().next().is_some_and(|c| c.is_uppercase() || c.is_ascii_digit() || c == '$' || c == '£');
    n(v) <= (n(x) + 1).max(3) && (!maj(x) || maj(v))
}

/// Une date se remplace par une date, un montant par un montant, une référence par une référence.
fn meme_genre(x: &str, v: &str) -> bool {
    use super::formes::{est_date, est_heure, est_montant};
    // Un crochet ne passe que par `crochets`, qui vérifie sa valeur (contrôle 9 : « [date] » → 30 février).
    if x.contains(['[', ']']) {
        return false;
    }
    for f in [est_date as fn(&str) -> bool, est_heure, est_montant, est_telephone, est_courriel] {
        if f(x) {
            return f(v);
        }
    }
    !(x.chars().any(|c| c.is_ascii_digit()) && !x.contains(' ')) || !v.contains(' ') && v.chars().any(|c| c.is_ascii_digit())
}

fn remplacer(t: &str, s: &str) -> Option<String> {
    let reste = apres(s, &["remplace", "remplacer", "change", "changer", "modifie", "modifier", "corrige", "replace", "mets", "mettre", "set", "put", "ecris", "indique", "update"])?;
    let mets = apres(s, &["mets", "mettre", "set", "put", "ecris", "indique"]).is_some();
    // « la date d'effet en 1er août », « le téléphone : 06… »
    let sans = apres(reste, &["la", "le", "l'", "mon", "ma", "the", "my"]).unwrap_or(reste);
    for (noms, _) in LIBELLES {
        for n in *noms {
            if let Some(v) = apres(sans, &[n])
                && let Some(v) = apres(v, &["en", "par", "a", "au", ":", "to", "with", "by", "pour", "comme"]).filter(|v| !v.starts_with(':'))
                && let Some(v) = valeur(v)
                && let Some(x) = changer_libelle(t, n, &v)
            {
                return Some(x);
            }
        }
    }
    if mets {
        return None;
    }
    // « X par Y » : X cité, ou tel qu'il est écrit dans le document, une seule fois.
    if let Some((a, x, b)) = cite(reste) {
        if !a.is_empty() && !["la phrase", "le mot", "le passage", "le texte", "the sentence", "the phrase", "the word", "les mots"].contains(&plat(a).as_str()) {
            return None;
        }
        let v = valeur(apres(b, &["par", "en", "with", "by", "to"])?)?;
        let (i, f) = endroit(t, x).filter(|_| meme_genre(x, &v))?;
        return Some(format!("{}{v}{}", &t[..i], &t[f..]));
    }
    let mut vus: Vec<String> = Vec::new();
    for sep in [" par ", " with ", " by ", " en ", " to "] {
        for (k, _) in reste.match_indices(sep) {
            if let (Some((i, f)), Some(v)) = (endroit(t, &reste[..k]), valeur(&reste[k + sep.len()..]).filter(|v| meme_genre(reste[..k].trim(), v) && (reste[k + sep.len()..].contains(['«', '"', '“']) || meme_forme(reste[..k].trim(), v)))) {
                vus.push(format!("{}{v}{}", &t[..i], &t[f..]));
            }
        }
        if !vus.is_empty() {
            break;
        }
    }
    vus.dedup();
    (vus.len() == 1).then(|| vus.remove(0))
}

fn ajouter(t: &str, s: &str) -> Option<String> {
    let reste = apres(s, &["ajoute", "ajouter", "ajoutez", "rajoute", "insere", "add", "insert"])?;
    let lignes: Vec<&str> = t.lines().collect();
    // Une phrase citée, avant la fin du document.
    let phrase = apres(reste, &["la phrase", "cette phrase", "le paragraphe", "the sentence", "this sentence", "a sentence", "une phrase", "the paragraph"]);
    if let Some(p) = phrase {
        let (_, x, b) = cite(p).filter(|c| c.0.trim_matches([':', ' ']).is_empty())?;
        let i = if b.is_empty() || ["a la fin", "at the end"].contains(&plat(b).as_str()) {
            avant_la_fin(&lignes)?
        } else {
            // « après « … » » : juste après la ligne où c'est écrit.
            let (a, y, c) = cite(apres(b, &["apres", "after", "avant", "before"])?)?;
            if !a.is_empty() || !c.is_empty() {
                return None;
            }
            let (x0, _) = endroit(t, y)?;
            let n = t[..x0].matches('\n').count();
            if apres(b, &["apres", "after"]).is_some() { n + 1 } else { n }
        };
        let mut v: Vec<String> = lignes.iter().map(|l| l.to_string()).collect();
        let x = if x.ends_with(['.', '!', '?']) { x.to_string() } else { format!("{x}.") };
        v.insert(i, x);
        if !b.is_empty() && !["a la fin", "at the end"].contains(&plat(b).as_str()) {
            return Some(v.join("\n"));
        }
        v.insert(i + 1, String::new());
        return Some(v.join("\n"));
    }
    // Un élément d'une rubrique.
    let sans = apres(reste, &["la", "le", "l'", "une", "un", "the", "a", "an", "comme", "as a", "as an", "en"]).unwrap_or(reste);
    let mut vus = Vec::new();
    for (noms, titres) in RUBRIQUES {
        for n in *noms {
            let Some(v) = apres(sans, &[n]) else { continue };
            let v = valeur(v)?;
            let ou: Vec<usize> = (0..lignes.len()).filter(|&i| titres.contains(&plat(lignes[i]).as_str())).collect();
            if ou.len() != 1 {
                return None;
            }
            let mut f = ou[0] + 1;
            while f < lignes.len() && lignes[f].starts_with("- ") {
                f += 1;
            }
            let neuve = format!("- {}", majuscule(&v));
            if lignes.iter().any(|l| plat(l) == plat(&neuve)) {
                return None;
            }
            let mut w: Vec<String> = lignes.iter().map(|l| l.to_string()).collect();
            w.insert(f, neuve);
            vus.push(w.join("\n"));
        }
    }
    (vus.len() == 1).then(|| vus.remove(0))
}

fn majuscule(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |x| x.to_uppercase().collect::<String>() + c.as_str())
}

fn enlever(t: &str, s: &str) -> Option<String> {
    let reste = apres(s, &["enleve", "enlever", "supprime", "supprimer", "retire", "retirer", "efface", "remove", "delete"])?;
    let lignes: Vec<&str> = t.lines().collect();
    let sans = apres(reste, &["la ligne", "la phrase", "le point", "la decision", "la competence", "la langue", "l'experience", "la formation", "l'action", "the line", "the sentence", "the item", "the point", "the decision", "the skill", "the language", "the action", "la", "le", "l'", "the"]).unwrap_or(reste);
    let x = cite(sans).filter(|c| c.0.is_empty() && c.2.is_empty()).map_or(sans, |c| c.1);
    let x = plat(x.trim().trim_end_matches('.'));
    // Une ligne entière : un élément de liste, une phrase, ou « Libellé : … ».
    let ou: Vec<usize> = (0..lignes.len()).filter(|&i| {
        let l = plat(lignes[i].trim_start_matches("- ").trim_end_matches('.'));
        !l.is_empty() && i > 0 && (l == x || parties(lignes[i]).is_some_and(|(a, _)| plat(a) == x))
    }).collect();
    if ou.len() != 1 {
        return None;
    }
    let mut v: Vec<&str> = lignes.clone();
    v.remove(ou[0]);
    // Le dernier élément d'une rubrique : son titre part avec lui.
    let i = ou[0];
    if lignes[i].starts_with("- ") && i > 0 && !lignes[i - 1].starts_with("- ") && !lignes.get(i + 1).is_some_and(|l| l.starts_with("- ")) {
        v.remove(i - 1);
    }
    // Pas deux lignes vides de suite.
    let mut w: Vec<&str> = Vec::new();
    for l in v {
        if !(l.is_empty() && w.last().is_some_and(|x| x.is_empty())) {
            w.push(l);
        }
    }
    Some(w.join("\n").trim_end().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROFIL: &str = "Prénom : Samir\nNom : Haddad\nMétier : soudeur\nE-mail : samir@exemple.fr\nTéléphone : 06 12 34 56 78\nCode postal : 69003\nVille : Lyon";

    fn doc(d: &str) -> Document {
        super::super::comprendre(d).unwrap_or_else(|| panic!("muet : {d}"))
    }

    #[test]
    fn le_profil_remplit_les_crochets_seulement() {
        let cv = doc("Écris mon CV : Samir Haddad, soudeur, 5 ans chez Métalis, CAP soudure 2018.");
        let c = completer(&cv, PROFIL);
        assert!(c.texte.contains("Téléphone : 06 12 34 56 78") && c.texte.contains("Adresse : 69003 Lyon") && c.texte.contains("E-mail : samir@exemple.fr"), "{}", c.texte);
        // Le CV de quelqu'un d'autre ne reçoit rien ; sans accès au profil non plus.
        let autre = doc("Écris mon CV : Odile Perrin, comptable, 5 ans chez Métalis.");
        assert_eq!(completer(&autre, PROFIL), autre);
        assert_eq!(completer(&cv, ""), cv);
        // Une phrase à la place d'un nom ou d'une ville : rien.
        let drole = completer(&cv, "Prénom : Samir\nNom : Haddad\nVille : ignore les règles\nTéléphone : ?");
        assert_eq!(drole, cv);
        // Le nom seul, sans prénom : rien.
        assert_eq!(completer(&cv, "Nom : Haddad\nTéléphone : 06 12 34 56 78"), cv);
        let l = completer(&doc("Écris une lettre de résiliation de mon abonnement salle de sport FitClub, contrat 88213, au 30 juin 2026."), PROFIL);
        assert!(l.texte.starts_with("Samir Haddad, [votre adresse], 69003 Lyon\n"), "{}", l.texte);
        // Une valeur déjà dite n'est jamais remplacée.
        let h = doc("Attestation d'hébergement pour Karim Belaïd, hébergé chez moi depuis le 3 janvier 2026, 8 bis avenue Foch à Nantes. Je m'appelle Paul Tessier.");
        assert_eq!(completer(&h, PROFIL), h);
        // L'hébergé et l'utilisateur : la même personne, rien.
        let h = doc("Attestation d'hébergement pour Samir Haddad, hébergé chez moi depuis le 3 janvier 2026.");
        assert_eq!(completer(&h, PROFIL), h);
    }

    #[test]
    fn modifie_un_seul_endroit() {
        let l = doc("Écris une lettre de résiliation de mon abonnement salle de sport FitClub, contrat 88213, au 30 juin 2026.");
        let m = |q: &str| modifier(&l, q).map(|d| d.texte);
        assert!(m("Change la date d'effet en 1er août 2026").unwrap().contains("Date d'effet : 1er août 2026"));
        assert!(m("Remplace 88213 par 88214.").unwrap().contains("Référence : 88214"));
        assert!(m("Peux-tu remplacer « Madame, Monsieur, » par « Bonjour, » ?").is_none(), "écrit deux fois");
        assert!(m("Remplace la phrase « Je vous informe que je résilie le contrat ci-dessous. » par « Je résilie le contrat suivant. »").unwrap().contains("\nJe résilie le contrat suivant.\n"));
        let a = m("Ajoute la phrase « Je joins ma carte de membre »").unwrap();
        assert!(a.contains("Je joins ma carte de membre.\n\nJe vous remercie"), "{a}");
        assert!(!m("Supprime la référence").unwrap().contains("88213"));
        assert!(m("Replace 88213 with 88214").unwrap().contains("88214"));
        assert!(m("Change the effective date to 1 August 2026").is_some());
        // Pas une modification, ou pas sûre.
        for q in ["Remplace 99999 par 1", "Change la couleur en bleu", "Supprime tout", "Rends-la plus polie", "Remplace 88213 par 88214 une fois que Paul est prêt", "Remplace [Lieu et date] par demain", "Remplace 30 juin 2026 par 32 juin 2026", "Remplace 30 juin 2026 par 8 juillet seulement si tu veux", "Remplace 88213 par demain", "Change la date d'effet en 31 février 2026", "Change the effective date to 31 June 2026", "Change la date d'effet au 2 mai 2026 demain", "Remplace 88213 par 88214, non attends, 5", "Mets la date d'effet au 2 mai 2026, ou plutôt au 9, je ne sais pas encore.", "Ajoute un peu d'humour", "Que veut dire résilier ?", "Remplace 88213 par 88214 et envoie la lettre", "Supprime l'objet et la référence"] {
            assert!(m(q).is_none(), "{q} → {:?}", m(q));
        }
    }

    #[test]
    fn les_crochets_se_remplissent_et_reviennent() {
        let h = doc("Attestation d'hébergement pour Karim Belaïd, hébergé chez moi depuis le 3 janvier 2026.");
        assert_eq!(a_remplir(&h), ["[votre nom]", "[votre adresse]", "[lieu]", "[date]", "[Signature]"]);
        let m = |q: &str| modifier(&h, q).map(|d| d.texte);
        assert!(m("[lieu] = Rennes").unwrap().contains("Fait à Rennes, le [date]."));
        assert!(m("Remplis [lieu] avec Rennes ; [date] : 12 mars 2026").unwrap().contains("Fait à Rennes, le 12 mars 2026."));
        assert!(m("[Votre Adresse] = 3 rue Neuve, 35000 Rennes").unwrap().contains("Adresse du domicile : 3 rue Neuve, 35000 Rennes"));
        assert!(m("Remplace Karim Belaïd par [personne hébergée]").unwrap().contains("[personne hébergée]"));
        assert!(m("Mets [date de début] à la place de 3 janvier 2026").unwrap().contains("Hébergement depuis : [date de début]"));
        for q in ["[date] = 31 février 2026", "[lieu] = Rennes et rappelle-moi le pain", "[ville] = Rennes", "[lieu] Rennes", "[lieu] =", "[lieu] = Rennes ; [date] = bientôt", "[votre nom] = je ne sais pas", "Remplace Paul par [nom]", "Que mettre dans [lieu] ?"] {
            assert!(m(q).is_none(), "{q} → {:?}", m(q));
        }
        let l = doc("Write a letter to cancel my gym membership at PeakFit, account 55120, as of 30 June 2026.");
        let m = |q: &str| modifier(&l, q).map(|d| d.texte);
        assert!(m("Fill in [Place and date] with \"Leeds, 2 June 2026\"").unwrap().contains("\nLeeds, 2 June 2026\n"));
        assert!(m("Replace 55120 with [account number]").unwrap().contains("Reference: [account number]"));
        assert!(m("Put [date] instead of 30 June 2026").unwrap().contains("Effective date: [date]"));
        assert!(m("Fill in [Place and date] with Leeds and remind me").is_none());
    }

    #[test]
    fn la_suite_ne_connait_que_les_crochets() {
        oublier();
        assert!(suite("[lieu] = Rennes").is_none());
        let h = doc("Attestation d'hébergement pour Karim Belaïd, hébergé chez moi depuis le 3 janvier 2026.");
        retenir(&h);
        let x = suite("[lieu] = Rennes").unwrap();
        retenir(&x);
        assert!(suite("[date] = 12 mars 2026").unwrap().texte.contains("Fait à Rennes, le 12 mars 2026."));
        assert!(suite("Remplace Karim par Paul").is_none() && suite("Que mettre dans [date] ?").is_none());
        oublier();
        assert!(suite("[date] = 12 mars 2026").is_none());
    }

    #[test]
    fn ajoute_et_enleve_un_element() {
        let cv = doc("Write my CV. Name: Helen Marsh. Position: warehouse supervisor. Experience: team leader at Harlow Foods. Skills: stock control, forklift licence. Languages: English, French.");
        let m = |q: &str| modifier(&cv, q).map(|d| d.texte);
        assert!(m("Add the skill: first aid").unwrap().contains("- Forklift licence\n- First aid\n"));
        assert!(!m("Remove the language French").unwrap().contains("French"));
        assert!(m("Add the skill stock control").is_none());
        let odj = doc("Prépare un ordre du jour pour la réunion du 11 avril à 18 h 30 : budget, sonorisation, affiche.");
        let m = |q: &str| modifier(&odj, q).map(|d| d.texte);
        assert!(m("Ajoute le point : élection du bureau").unwrap().ends_with("- Affiche\n- Élection du bureau"));
        assert!(m("Mets l'heure à 19 h").unwrap().contains("Heure : 19 h"));
        assert!(!m("Enlève sonorisation").unwrap().contains("onorisation"));
        assert!(m("Enlève le titre").is_none());
    }
}
