// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Les concepts de raisonnement par le sens (08/12, Tony : « fais les 8 », voir `docs/concepts.md`).
//! Même principe que le JEPA analogie : l'encodeur de sens (gelé) lit les mots, une mémoire écrite à la main
//! (`modeles/concepts-categories.tsv`, chiffrée) dit ce qui est connu, et le plus proche par le sens répond
//! quand la mémoire ne sait pas. Jamais appris sur les bancs. Chaque concept a sa liaison dans `etoile.rs`.
//!
//! 1. Catégorie : « pomme, poire et cerise sont des… ? » → « Des fruits. » ; « apple, pear and cherry are all…? ».
//! 2. Intrus : « quel est l'intrus : lundi, mars, jeudi ? » → « Mars. » (passe devant la table d'`enigmes.rs`
//!    seulement quand la mémoire connaît la catégorie de chaque mot et qu'un seul diffère).

use crate::assistant::jepa_analogie::norme;
use std::collections::HashMap;
use std::sync::OnceLock;

static CATEGORIES: crate::coffre::Texte = crate::chiffre_texte!("modeles/concepts-categories.tsv");

/// La mémoire des catégories.
pub struct Categories {
    /// mot (minuscules) → (catégorie, langue).
    pub de: HashMap<String, (String, String)>,
    /// catégorie → catégorie dans l'autre langue (fruit ↔ fruit, légume ↔ vegetable…).
    pub traduction: HashMap<String, String>,
    /// (catégorie, langue) et ses mots.
    pub mots: Vec<(String, String, Vec<String>)>,
}

pub fn categories_de(texte: &str) -> Categories {
    let mut de = HashMap::new();
    let mut mots: Vec<(String, String, Vec<String>)> = Vec::new();
    for l in texte.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()) {
        let c: Vec<&str> = l.split('\t').collect();
        if c.len() != 3 {
            continue;
        }
        let (cat, lang, mot) = (c[0].to_string(), c[1].to_string(), c[2].to_lowercase());
        de.entry(mot.clone()).or_insert((cat.clone(), lang.clone()));
        match mots.iter_mut().find(|m| m.0 == cat && m.1 == lang) {
            Some(m) => m.2.push(mot),
            None => mots.push((cat, lang, vec![mot])),
        }
    }
    // Les catégories viennent par paires dans le fichier : la française, puis l'anglaise.
    let mut traduction = HashMap::new();
    let fr: Vec<&String> = mots.iter().filter(|m| m.1 == "fr").map(|m| &m.0).collect();
    let en: Vec<&String> = mots.iter().filter(|m| m.1 == "en").map(|m| &m.0).collect();
    for (f, e) in fr.iter().zip(&en) {
        traduction.insert((*f).clone(), (*e).clone());
        traduction.insert((*e).clone(), (*f).clone());
    }
    Categories { de, traduction, mots }
}

pub fn categories() -> &'static Categories {
    static C: OnceLock<Categories> = OnceLock::new();
    C.get_or_init(|| categories_de(&CATEGORIES))
}

fn produit(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn anglais(b: &str) -> bool {
    let b = format!(" {b} ");
    let en = [" the ", " is ", " what ", " which ", " are ", " and ", " all ", " have "].iter().filter(|m| b.contains(*m)).count();
    let fr = [" le ", " la ", " est ", " quel ", " quelle ", " sont ", " et ", " des ", " tous "].iter().filter(|m| b.contains(*m)).count();
    en > fr
}

/// Les éléments d'une liste : après le dernier « : » s'il y en a un, sinon toute la phrase ; séparés par , ; et / and.
fn elements(texte: &str) -> Vec<String> {
    let apres = texte.rsplit_once(':').map_or(texte, |x| x.1);
    apres
        .replace(" et ", ",")
        .replace(" and ", ",")
        .replace(" ou ", ",")
        .replace(" or ", ",")
        .split([',', ';'])
        .map(|x| x.trim().trim_end_matches(['.', '?', '!', '…']).trim().trim_start_matches("le ").trim_start_matches("la ").trim_start_matches("les ").trim_start_matches("the ").trim_start_matches("a ").trim_start_matches("an ").trim().to_string())
        .filter(|x| !x.is_empty() && x.split_whitespace().count() <= 2 && x.chars().all(|c| c.is_alphabetic() || c == ' ' || c == '-' || c == '\''))
        .collect()
}

/// La catégorie d'un mot : la mémoire, sinon le mot de la mémoire le plus proche par le sens (cosinus ≥ 0,9).
pub fn categorie_de(c: &Categories, enc: &dyn Fn(&str) -> Vec<f32>, mot: &str) -> Option<(String, bool)> {
    let m = mot.to_lowercase();
    if let Some((cat, _)) = c.de.get(&m) {
        return Some((cat.clone(), true));
    }
    let z = norme(enc(&m));
    let mut meilleur: Option<(f32, &String)> = None;
    for (k, (cat, _)) in &c.de {
        let s = produit(&z, &norme(enc(k)));
        if meilleur.is_none_or(|b| s > b.0) {
            meilleur = Some((s, cat));
        }
    }
    meilleur.filter(|b| b.0 >= 0.9).map(|b| (b.1.clone(), false))
}

/// Au pluriel, pour la réponse (« fruit » → « fruits »).
fn pluriel(m: &str) -> String {
    if m.ends_with('s') || m.ends_with('x') {
        m.to_string()
    } else if let Some(r) = m.strip_suffix('y').filter(|_| !m.ends_with("ey")) {
        format!("{r}ies")
    } else if m.ends_with("al") && !m.ends_with("val") {
        format!("{}aux", &m[..m.len() - 2])
    } else {
        format!("{m}s")
    }
}

// ——— 1. Catégorie ———

/// La question demande ce que des mots ont en commun.
pub fn est_question_categorie(b: &str) -> bool {
    ["ont en commun", "ont-ils en commun", "ont-elles en commun", "sont tous des", "sont toutes des", "sont des quoi", "à quelle catégorie", "quelle catégorie", "de quelle famille",
     "have in common", "are all kinds of", "are all types of", "what category", "which category", "what kind of thing", "what type of thing"]
        .iter()
        .any(|k| b.contains(k))
}

pub fn categorie_avec(c: &Categories, enc: &dyn Fn(&str) -> Vec<f32>, demande: &str) -> Option<String> {
    let b = demande.to_lowercase();
    if !est_question_categorie(&b) {
        return None;
    }
    let en = anglais(&b);
    // Les mots de la liste : la partie avant la question (« pomme, poire et cerise sont des… »), ou après « : ».
    let mut texte = b.clone();
    for k in ["ont en commun", "ont-ils en commun", "ont-elles en commun", "sont tous des", "sont toutes des", "sont des quoi", "have in common", "are all kinds of", "are all types of"] {
        if let Some(p) = texte.find(k) {
            texte = texte[..p].to_string();
            break;
        }
    }
    for k in ["qu'est-ce que ", "qu'ont ", "que ", "what do ", "what does "] {
        if let Some(p) = texte.find(k) {
            texte = texte[p + k.len()..].to_string();
        }
    }
    let items = elements(&texte);
    let items = if items.len() >= 2 { items } else { elements(&b) };
    if items.len() < 2 {
        return None;
    }
    // Vote de la mémoire, puis la catégorie dont les mots sont les plus proches du centre de la liste.
    let mut votes: HashMap<String, usize> = HashMap::new();
    for i in &items {
        if let Some((cat, _)) = categorie_de(c, enc, i) {
            *votes.entry(cat).or_default() += 1;
        }
    }
    let cat = match votes.iter().max_by_key(|(k, n)| (**n, std::cmp::Reverse((*k).clone()))) {
        Some((k, _)) => k.clone(),
        None => {
            let zs: Vec<Vec<f32>> = items.iter().map(|i| norme(enc(i))).collect();
            let centre = norme((0..zs[0].len()).map(|k| zs.iter().map(|z| z[k]).sum()).collect());
            c.mots.iter().map(|(cat, _, ms)| (ms.iter().map(|m| produit(&centre, &norme(enc(m)))).fold(f32::MIN, f32::max), cat)).max_by(|a, b| a.0.total_cmp(&b.0))?.1.clone()
        }
    };
    // Le nom de la catégorie dans la langue de la question.
    let est_en = c.mots.iter().any(|m| m.0 == cat && m.1 == "en");
    let nom = if en != est_en { c.traduction.get(&cat).cloned().unwrap_or(cat) } else { cat };
    Some(if en { format!("They are all {}.", pluriel(&nom)) } else { format!("Ce sont des {}.", pluriel(&nom)) })
}

// ——— 2. Intrus ———

/// L'intrus, seulement quand la mémoire connaît la catégorie de chaque mot et qu'un seul diffère des autres.
pub fn intrus_avec(c: &Categories, enc: &dyn Fn(&str) -> Vec<f32>, demande: &str) -> Option<String> {
    let b = demande.to_lowercase();
    if !["intrus", "odd one out", "does not belong", "doesn't belong", "n'a rien à faire", "pas à sa place"].iter().any(|k| b.contains(k)) {
        return None;
    }
    let items = elements(&b);
    if items.len() < 3 {
        return None;
    }
    let cats: Vec<Option<(String, bool)>> = items.iter().map(|i| categorie_de(c, enc, i)).collect();
    if cats.iter().any(|x| x.is_none()) {
        return None;
    }
    let cats: Vec<String> = cats.into_iter().map(|x| x.unwrap().0).collect();
    let differents: Vec<usize> = (0..items.len()).filter(|&i| cats.iter().filter(|c| **c == cats[i]).count() == 1).collect();
    let autres_pareils = |i: usize| cats.iter().enumerate().filter(|(j, _)| *j != i).all(|(_, x)| *x == cats[if i == 0 { 1 } else { 0 }]);
    let i = *differents.iter().find(|&&i| autres_pareils(i))?;
    let mut ch = items[i].chars();
    Some(ch.next()?.to_uppercase().chain(ch).collect::<String>() + ".")
}

fn sens() -> Option<std::sync::Arc<crate::preentrainement::EncodeurSens>> {
    crate::modele::sens_installe()
}

/// Concept 1, tel qu'installé (liaison `raisonnement.categorie`).
pub fn categorie(demande: &str) -> Option<String> {
    let e = sens()?;
    categorie_avec(categories(), &|t: &str| e.encoder(t), demande)
}

/// Concept 2, tel qu'installé (liaison `raisonnement.intrus`).
pub fn intrus(demande: &str) -> Option<String> {
    let e = sens()?;
    intrus_avec(categories(), &|t: &str| e.encoder(t), demande)
}

// ——— 3. Cause → effet, 4. Échelle, 5. Usage, 8. Métaphore ———

static SAVOIRS: crate::coffre::Texte = crate::chiffre_texte!("modeles/concepts-savoirs.tsv");

/// (concept, langue, clé, réponse).
pub fn savoirs_de(texte: &str) -> Vec<(String, String, String, String)> {
    texte
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .filter_map(|l| {
            let c: Vec<&str> = l.split('\t').collect();
            (c.len() == 4).then(|| (c[0].to_string(), c[1].to_string(), c[2].to_lowercase(), c[3].to_string()))
        })
        .collect()
}

fn savoirs() -> &'static [(String, String, String, String)] {
    static S: OnceLock<Vec<(String, String, String, String)>> = OnceLock::new();
    S.get_or_init(|| savoirs_de(&SAVOIRS))
}

fn sans_accents_ni_ponctuation(s: &str) -> String {
    s.to_lowercase().replace(['«', '»', '"', '“', '”', '?', '!', '.', ',', ':', ';'], " ").replace('’', "'").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// La réponse d'un concept dont la clé est dans `morceau` (mot pour mot), sinon la clé la plus proche par le sens
/// (cosinus ≥ 0,92).
fn par_cle<'a>(s: &'a [(String, String, String, String)], enc: &dyn Fn(&str) -> Vec<f32>, concept: &str, morceau: &str) -> Option<&'a str> {
    let m = sans_accents_ni_ponctuation(morceau);
    let du: Vec<&(String, String, String, String)> = s.iter().filter(|x| x.0 == concept).collect();
    if let Some(x) = du.iter().filter(|x| format!(" {m} ").contains(&format!(" {} ", sans_accents_ni_ponctuation(&x.2)))).max_by_key(|x| x.2.len()) {
        return Some(&x.3);
    }
    let z = norme(enc(&m));
    du.iter().map(|x| (produit(&z, &norme(enc(&x.2))), x)).filter(|p| p.0 >= 0.92).max_by(|a, b| a.0.total_cmp(&b.0)).map(|p| p.1 .3.as_str())
}

/// Le morceau après le premier déclencheur trouvé.
fn apres<'a>(b: &'a str, declencheurs: &[&str]) -> Option<&'a str> {
    declencheurs.iter().find_map(|d| b.find(d).map(|p| &b[p + d.len()..]))
}

/// 3. « Que se passe-t-il si on lâche un verre ? » / « What happens if you drop a glass? »
pub fn cause_avec(s: &[(String, String, String, String)], enc: &dyn Fn(&str) -> Vec<f32>, demande: &str) -> Option<String> {
    let b = demande.to_lowercase();
    let m = apres(&b, &["que se passe-t-il si ", "que se passe-t-il quand ", "qu'arrive-t-il si ", "qu'arrive-t-il quand ", "que se passe-t-il lorsqu'", "what happens if ", "what happens when ", "what will happen if "])?;
    par_cle(s, enc, "cause", m).map(str::to_string)
}

/// 5. « À quoi sert un marteau ? » / « What is a hammer used for? »
pub fn usage_avec(s: &[(String, String, String, String)], enc: &dyn Fn(&str) -> Vec<f32>, demande: &str) -> Option<String> {
    let b = demande.to_lowercase();
    let m = apres(&b, &["à quoi sert ", "à quoi servent ", "a quoi sert ", "what is a ", "what is an ", "what is the ", "what are ", "what do you use a ", "what do you use an "])?;
    if !(b.contains("sert") || b.contains("servent") || b.contains("used for") || b.contains(" for?") || b.contains("use a") || b.contains("use an")) {
        return None;
    }
    let m = m.replace(" used for", " ").replace(" for", " ");
    par_cle(s, enc, "usage", &m).map(str::to_string)
}

/// 8. « Que veut dire « avoir le cafard » ? » / « What does "time is money" mean? »
pub fn metaphore_avec(s: &[(String, String, String, String)], enc: &dyn Fn(&str) -> Vec<f32>, demande: &str) -> Option<String> {
    let b = demande.to_lowercase();
    let m = apres(&b, &["que veut dire ", "que signifie ", "qu'est-ce que veut dire ", "what does ", "what is the meaning of ", "meaning of "])?;
    par_cle(s, enc, "metaphore", m).map(str::to_string)
}

/// 4. Échelles : « Lequel est le plus chaud : tiède ou brûlant ? », « Which is longer, a metre or a kilometre? »,
/// « Tiède est-il entre froid et chaud ? ».
pub fn echelle_avec(s: &[(String, String, String, String)], demande: &str) -> Option<String> {
    // 08/12 : seulement une vraie question d'échelle, courte, sans chiffre ni code, avec des choix (« ou », « or », « entre », « dans l'ordre »).
    let d = demande.to_lowercase();
    if demande.len() > 200 || demande.contains('\n') || demande.contains('`') || demande.chars().any(|c| c.is_ascii_digit()) || ["fonction", "function", "écris", "write", "code"].iter().any(|k| d.contains(k)) || ![" ou ", " or ", " entre ", " between ", "dans l'ordre", " order", "range "].iter().any(|k| d.contains(k)) {
        return None;
    }
    let b = sans_accents_ni_ponctuation(demande);
    let en = anglais(&b);
    const HAUT: &[&str] = &["plus grand", "plus chaud", "plus long", "plus lourd", "plus vieux", "plus âgé", "plus rapide", "le plus", "meilleur", "bigger", "larger", "hotter", "longer", "heavier", "older", "faster", "greater", "better", "biggest", "largest", "hottest", "longest"];
    const BAS: &[&str] = &["plus petit", "plus froid", "plus court", "plus léger", "plus jeune", "plus lent", "le moins", "moins bon", "smaller", "colder", "shorter", "lighter", "younger", "slower", "worse", "smallest", "coldest", "shortest"];
    for (_, l, _, liste) in s.iter().filter(|x| x.0 == "echelle") {
        if (l == "en") != en {
            continue;
        }
        let rangs: Vec<&str> = liste.split(',').map(str::trim).collect();
        let trouves: Vec<(usize, &str)> = {
            let mut v: Vec<(usize, &str)> = rangs.iter().enumerate().filter(|(_, r)| format!(" {b} ").contains(&format!(" {r} "))).map(|(i, r)| (i, *r)).collect();
            v.sort_by_key(|x| b.find(x.1));
            v
        };
        if trouves.len() < 2 {
            continue;
        }
        let maj = |m: &str| { let mut c = m.chars(); c.next().map_or(String::new(), |p| p.to_uppercase().chain(c).collect::<String>()) + "." };
        if trouves.len() == 3 && (b.contains(" entre ") || b.contains(" between ")) {
            let (x, a, c) = (trouves[0].0, trouves[1].0, trouves[2].0);
            let dedans = (a.min(c)..=a.max(c)).contains(&x);
            return Some(match (en, dedans) { (true, true) => "Yes.".into(), (true, false) => "No.".into(), (false, true) => "Oui.".into(), (false, false) => "Non.".into() });
        }
        if BAS.iter().any(|k| b.contains(k)) {
            return trouves.iter().min_by_key(|x| x.0).map(|x| maj(x.1));
        }
        if HAUT.iter().any(|k| b.contains(k)) {
            return trouves.iter().max_by_key(|x| x.0).map(|x| maj(x.1));
        }
        if b.contains("dans l'ordre") || b.contains("range") || b.contains("order") {
            let mut t = trouves.clone();
            t.sort_by_key(|x| x.0);
            return Some(t.iter().map(|x| x.1).collect::<Vec<_>>().join(", ") + ".");
        }
    }
    None
}

/// Le texte cité après « : » ou entre guillemets.
fn cite(demande: &str) -> Option<String> {
    for (o, f) in [('«', '»'), ('"', '"'), ('“', '”')] {
        if let Some(p) = demande.find(o) {
            let reste = &demande[p + o.len_utf8()..];
            if let Some(q) = reste.find(f) {
                return Some(reste[..q].trim().to_string());
            }
        }
    }
    demande.split_once(':').map(|x| x.1.trim().to_string()).filter(|t| !t.is_empty())
}

/// 6. « Dis-le autrement : je suis content de commencer ce travail. » → les mots connus remplacés par leur synonyme.
/// Seulement si au moins un mot change.
pub fn reformuler_avec(s: &[(String, String, String, String)], demande: &str) -> Option<String> {
    let b = demande.to_lowercase();
    if !["dis-le autrement", "dis le autrement", "reformule", "autrement dit", "say it another way", "rephrase", "paraphrase", "say it differently"].iter().any(|k| b.contains(k)) {
        return None;
    }
    let texte = cite(demande)?;
    let mut changes = 0;
    let mots: Vec<String> = texte
        .split(' ')
        .map(|m| {
            let nu = m.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'' && c != '-');
            let bas = nu.to_lowercase();
            let syn = s.iter().filter(|x| x.0 == "synonyme").find_map(|x| if x.2 == bas { Some(x.3.as_str()) } else if x.3.to_lowercase() == bas { Some(x.2.as_str()) } else { None });
            match syn {
                Some(y) if !nu.is_empty() => {
                    changes += 1;
                    let y = if nu.chars().next().is_some_and(char::is_uppercase) { let mut c = y.chars(); c.next().map_or(String::new(), |p| p.to_uppercase().chain(c).collect()) } else { y.to_string() };
                    m.replacen(nu, &y, 1)
                }
                _ => m.to_string(),
            }
        })
        .collect();
    (changes > 0).then(|| mots.join(" "))
}

/// 7. « Ces deux phrases peuvent-elles être vraies ensemble : « Il fait chaud. » et « Il ne fait pas chaud. » ? »
/// Contradiction quand l'une nie l'autre (mêmes mots, une négation en plus) ou quand un mot y est remplacé par son
/// contraire (mémoire des relations du JEPA analogie).
pub fn contradiction_avec(demande: &str) -> Option<String> {
    let b = demande.to_lowercase();
    if !["vraies en même temps", "vraies ensemble", "vraies toutes les deux", "se contredisent", "contradictoires", "both be true", "true at the same time", "contradict each other", "contradictory"].iter().any(|k| b.contains(k)) {
        return None;
    }
    let en = anglais(&b);
    // Les deux phrases : entre guillemets, sinon de part et d'autre de « et » / « and » après « : ».
    let mut phrases: Vec<String> = Vec::new();
    let mut reste = demande;
    while let Some(p) = reste.find(['«', '"', '“']) {
        let o = reste[p..].chars().next().unwrap();
        let f = match o { '«' => '»', '“' => '”', _ => '"' };
        let apres = &reste[p + o.len_utf8()..];
        let Some(q) = apres.find(f) else { break };
        phrases.push(apres[..q].trim().to_string());
        reste = &apres[q + f.len_utf8()..];
    }
    if phrases.len() < 2 {
        let t = demande.split_once(':')?.1;
        let (x, y) = t.split_once(" et ").or_else(|| t.split_once(" and "))?;
        phrases = vec![x.to_string(), y.to_string()];
    }
    let mots = |s: &str| -> Vec<String> { s.to_lowercase().replace('’', "'").split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|m| !m.is_empty()).map(str::to_string).collect() };
    const NEG: &[&str] = &["ne", "n'", "pas", "jamais", "plus", "not", "never", "no", "isn't", "aren't", "doesn't", "don't", "didn't", "wasn't", "n't"];
    let (a, c) = (mots(&phrases[0]), mots(&phrases[1]));
    let sans_neg = |v: &[String]| -> Vec<String> { v.iter().map(|m| m.trim_start_matches("n'").to_string()).filter(|m| !NEG.contains(&m.as_str())).collect() };
    let neg = |v: &[String]| v.iter().filter(|m| NEG.contains(&m.as_str()) || m.starts_with("n'")).count();
    let mut contradiction = sans_neg(&a) == sans_neg(&c) && (neg(&a) > 0) != (neg(&c) > 0);
    if !contradiction && a.len() == c.len() {
        let diff: Vec<(&String, &String)> = a.iter().zip(&c).filter(|(x, y)| x != y).collect();
        if diff.len() == 1 {
            let (x, y) = diff[0];
            contradiction = crate::assistant::jepa_analogie::paires_memoire().iter().any(|p| p.0 == "contraire" && ((p.1.to_lowercase() == *x && p.2.to_lowercase() == *y) || (p.1.to_lowercase() == *y && p.2.to_lowercase() == *x)));
        }
    }
    Some(match (en, contradiction) {
        (true, true) => "No: they contradict each other.".into(),
        (true, false) => "Yes: they can both be true.".into(),
        (false, true) => "Non : elles se contredisent.".into(),
        (false, false) => "Oui : elles peuvent être vraies ensemble.".into(),
    })
}

/// Concepts 3, 4, 5 et 8, tels qu'installés, derrière la liaison `raisonnement.concepts` (assistant.rs) : (action, texte).
pub fn savoir(demande: &str) -> Option<(&'static str, String)> {
    // 08/12 : jamais sur un document joint ni une longue demande.
    if demande.len() > 400 || demande.contains('\n') {
        return None;
    }
    let e = sens()?;
    let enc = |t: &str| e.encoder(t);
    let s = savoirs();
    (echelle_avec(s, demande).map(|t| ("raisonnement.echelle", t)))
        .or_else(|| cause_avec(s, &enc, demande).map(|t| ("raisonnement.cause", t)))
        .or_else(|| usage_avec(s, &enc, demande).map(|t| ("raisonnement.usage", t)))
        .or_else(|| metaphore_avec(s, &enc, demande).map(|t| ("raisonnement.metaphore", t)))
        .or_else(|| reformuler_avec(s, demande).map(|t| ("raisonnement.reformuler", t)))
        .or_else(|| contradiction_avec(demande).map(|t| ("raisonnement.contradiction", t)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bidon(t: &str) -> Vec<f32> {
        let mut v = vec![0.0f32; 16];
        for (i, b) in t.bytes().enumerate() {
            v[(b as usize + i) % 16] += 1.0;
        }
        v
    }

    #[test]
    fn categorie_et_intrus_par_la_memoire() {
        let c = categories();
        assert_eq!(categorie_avec(c, &bidon, "Pomme, poire et cerise sont tous des quoi ?").as_deref(), Some("Ce sont des fruits."));
        assert_eq!(categorie_avec(c, &bidon, "What do apple, pear and cherry have in common?").as_deref(), Some("They are all fruits."));
        assert_eq!(intrus_avec(c, &bidon, "Quel est l'intrus : lundi, mars, jeudi, samedi ?").as_deref(), Some("Mars."));
        assert_eq!(intrus_avec(c, &bidon, "Which is the odd one out: red, blue, dog, green?").as_deref(), Some("Dog."));
        assert!(categorie_avec(c, &bidon, "Quelle heure est-il ?").is_none());
    }

    #[test]
    fn echelle_seulement_sur_une_vraie_question() {
        let s = savoirs();
        assert!(echelle_avec(s, "Écris une fonction `ecart(liste)` qui renvoie la différence entre le plus grand et le plus petit nombre d'une liste.").is_none());
        assert!(echelle_avec(s, "A clock shows 3:15. What is the smaller angle between the hour hand and the minute hand?").is_none());
        assert!(echelle_avec(s, "How many minutes does the express take?\nTimetable: hour, minute, second, day.").is_none());
        assert!(savoir("Avant quelle heure faut-il partir ?\nArticle 1 : entre la minute, l'heure et le jour.").is_none());
    }

    #[test]
    fn reformulation_et_contradiction() {
        let s = savoirs();
        assert_eq!(reformuler_avec(s, "Dis-le autrement : je suis content.").as_deref(), Some("je suis heureux."));
        assert_eq!(reformuler_avec(s, "Say it another way: I am happy.").as_deref(), Some("I am glad."));
        assert!(reformuler_avec(s, "Quelle heure est-il ?").is_none());
        assert_eq!(contradiction_avec("Ces deux phrases peuvent-elles être vraies ensemble : « Il fait chaud. » et « Il ne fait pas chaud. » ?").as_deref(), Some("Non : elles se contredisent."));
        assert_eq!(contradiction_avec("Can these both be true: \"The door is open.\" and \"The door is red.\"?").as_deref(), Some("Yes: they can both be true."));
    }
}
