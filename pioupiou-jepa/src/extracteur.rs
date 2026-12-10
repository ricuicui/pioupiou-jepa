// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Extracteur appris : repère les champs d'une demande (montant, facture, date, nom…)
//! en étiquetant chaque mot (B-champ, I-champ ou O), avec un perceptron moyenné sur des
//! traits de forme (« Xx », « X-ddd », « d ddd,dd € »), de mot et de voisins. La forme
//! des mots lui permet de reconnaître des noms et des montants jamais vus.

use std::collections::{BTreeMap, HashMap};

use serde_json::Value;

const TRAITS: usize = 1 << 16;

/// Un mot de la demande et sa position en caractères [debut, fin).
#[derive(Clone, Debug, PartialEq)]
pub struct Mot {
    pub texte: String,
    pub debut: usize,
    pub fin: usize,
    /// Fin avec la ponctuation collée (« F-118. » → après le point).
    pub fin_brute: usize,
}

const ABREVIATIONS: &[&str] = &["M.", "MM.", "Mr.", "Dr."];

/// Découpe en mots (suites sans espace), sans la ponctuation collée autour.
pub fn mots(texte: &str) -> Vec<Mot> {
    let c: Vec<char> = texte.chars().collect();
    let mut r = Vec::new();
    let mut i = 0;
    while i < c.len() {
        if c[i].is_whitespace() {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < c.len() && !c[j].is_whitespace() {
            j += 1;
        }
        let (mut d, mut f) = (i, j);
        while d < f && "(«\"“".contains(c[d]) {
            d += 1;
        }
        loop {
            let mot: String = c[d..f].iter().collect();
            if f > d + 1 && ",;:)»\"”!?%".contains(c[f - 1]) {
                f -= 1;
            } else if f > d + 1 && c[f - 1] == '.' && !ABREVIATIONS.contains(&mot.as_str()) {
                f -= 1;
            } else {
                break;
            }
        }
        if f > d {
            r.push(Mot { texte: c[d..f].iter().collect(), debut: d, fin: f, fin_brute: j });
        }
        i = j;
    }
    r
}

fn forme(m: &str) -> String {
    let mut s = String::new();
    for ch in m.chars() {
        let k = if ch.is_ascii_digit() { 'd' } else if ch.is_uppercase() { 'X' } else if ch.is_alphabetic() { 'x' } else { ch };
        if !s.ends_with(k) || !matches!(k, 'x' | 'd') {
            s.push(k);
        }
    }
    s
}

#[cfg(test)]
fn hacher(s: &str) -> usize {
    hacher_parties(&[s.as_bytes()])
}

/// FNV-1a de la suite des morceaux, comme s'ils étaient mis bout à bout (sans rien allouer).
fn hacher_parties(parties: &[&[u8]]) -> usize {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in parties.iter().flat_map(|p| p.iter()) {
        h = (h ^ *b as u64).wrapping_mul(0x0100_0000_01b3);
    }
    (h % TRAITS as u64) as usize
}

/// Les traits d'un mot : les 16 premiers ne dépendent pas de l'étiquette précédente et se
/// calculent une fois par mot ; les 3 derniers (avec l'étiquette précédente) à chaque pas.
struct TraitsMot {
    fixes: [usize; 16],
    w: String,
    forme: String,
}

/// Les traits de chaque mot d'une phrase. Les minuscules et les formes des mots sont
/// calculées une fois, puis les traits sont hachés morceau par morceau, sans texte assemblé.
fn traits_phrase(ms: &[Mot]) -> Vec<TraitsMot> {
    let bas: Vec<String> = ms.iter().map(|m| m.texte.to_lowercase().chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect()).collect();
    let formes: Vec<String> = ms.iter().map(|m| forme(&m.texte)).collect();
    let n = ms.len() as isize;
    let b = |j: isize| -> &[u8] { if j < 0 || j >= n { b"<>" } else { bas[j as usize].as_bytes() } };
    let f = |j: isize| -> &[u8] { if j < 0 || j >= n { b"<>" } else { formes[j as usize].as_bytes() } };
    let h = hacher_parties;
    (0..ms.len())
        .map(|i| {
            let k = i as isize;
            let w = bas[i].as_bytes();
            let debut = &bas[i][..bas[i].char_indices().nth(3).map_or(bas[i].len(), |(p, _)| p)];
            let fin: String = bas[i].chars().rev().take(3).collect();
            let fixes = [
                h(&[b"biais"]),
                h(&[b"w=", w]),
                h(&[b"f=", f(k)]),
                h(&[b"d=", debut.as_bytes()]),
                h(&[b"s=", fin.as_bytes()]),
                h(&[b"w-1=", b(k - 1)]),
                h(&[b"w+1=", b(k + 1)]),
                h(&[b"w-2=", b(k - 2)]),
                h(&[b"w+2=", b(k + 2)]),
                h(&[b"w,w+1=", w, b"|", b(k + 1)]),
                h(&[b"w-1,w+1=", b(k - 1), b"|", b(k + 1)]),
                h(&[b"w-1,w=", b(k - 1), b"|", w]),
                h(&[b"f-1=", f(k - 1)]),
                h(&[b"f+1=", f(k + 1)]),
                h(&[b"f+2=", f(k + 2)]),
                h(&[b"f-1,f=", f(k - 1), b"|", f(k)]),
            ];
            TraitsMot { fixes, w: bas[i].clone(), forme: formes[i].clone() }
        })
        .collect()
}

impl TraitsMot {
    /// Tous les traits (dans le même ordre qu'à l'origine : les sommes de poids sont les mêmes).
    fn avec(&self, precedente: &str, t: &mut Vec<usize>) {
        let p = precedente.as_bytes();
        t.clear();
        t.extend_from_slice(&self.fixes);
        t.push(hacher_parties(&[b"p=", p]));
        t.push(hacher_parties(&[b"p,f=", p, b"|", self.forme.as_bytes()]));
        t.push(hacher_parties(&[b"p,w=", p, b"|", self.w.as_bytes()]));
    }
}

/// Les traits du mot `i` (forme d'origine, gardée pour vérifier `TraitsMot`).
#[cfg(test)]
fn traits(ms: &[Mot], i: usize, precedente: &str) -> Vec<usize> {
    let bas = |k: isize| -> String {
        let j = i as isize + k;
        if j < 0 || j >= ms.len() as isize {
            return "<>".into();
        }
        ms[j as usize].texte.to_lowercase().chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect()
    };
    let m = &ms[i].texte;
    let w = bas(0);
    let debut: String = w.chars().take(3).collect();
    let fin: String = w.chars().rev().take(3).collect();
    let fv = |k: isize| {
        let j = i as isize + k;
        if j < 0 || j >= ms.len() as isize { "<>".to_string() } else { forme(&ms[j as usize].texte) }
    };
    [
        "biais".to_string(),
        format!("w={w}"),
        format!("f={}", forme(m)),
        format!("d={debut}"),
        format!("s={fin}"),
        format!("w-1={}", bas(-1)),
        format!("w+1={}", bas(1)),
        format!("w-2={}", bas(-2)),
        format!("w+2={}", bas(2)),
        format!("w,w+1={w}|{}", bas(1)),
        format!("w-1,w+1={}|{}", bas(-1), bas(1)),
        format!("w-1,w={}|{w}", bas(-1)),
        format!("f-1={}", fv(-1)),
        format!("f+1={}", fv(1)),
        format!("f+2={}", fv(2)),
        format!("f-1,f={}|{}", fv(-1), forme(m)),
        format!("p={precedente}"),
        format!("p,f={precedente}|{}", forme(m)),
        format!("p,w={precedente}|{w}"),
    ]
    .iter()
    .map(|t| hacher(t))
    .collect()
}

/// Étiquettes B/I/O des mots à partir des champs (positions en caractères).
pub fn etiquettes(ms: &[Mot], champs: &[(String, usize, usize)]) -> Vec<String> {
    ms.iter()
        .map(|m| {
            for (nom, d, f) in champs {
                if m.debut >= *d && m.fin <= *f {
                    return if m.debut == *d { format!("B-{nom}") } else { format!("I-{nom}") };
                }
            }
            "O".into()
        })
        .collect()
}

pub struct Extracteur {
    pub etiquettes: Vec<String>,
    poids: Poids,
    /// Champs dont la valeur garde la ponctuation finale (un texte cité, une phrase).
    avec_ponctuation: Vec<String>,
}

/// Les poids du perceptron, rangés par trait : seuls les traits vus à l'apprentissage ont
/// une ligne (une sur six environ), les autres valent zéro partout. `ligne[f]` : 0 si le
/// trait n'a pas de ligne, sinon le numéro de sa ligne + 1 dans `valeurs`.
struct Poids {
    ligne: Vec<u32>,
    valeurs: Vec<f32>,
}

impl Poids {
    /// Ne garde que les lignes non nulles d'une table pleine (TRAITS × k).
    fn compacter(pleine: &[f32], k: usize) -> Self {
        let mut p = Poids { ligne: vec![0; TRAITS], valeurs: Vec::new() };
        for (f, l) in pleine.chunks_exact(k).enumerate() {
            if l.iter().any(|&w| w != 0.0) {
                p.valeurs.extend_from_slice(l);
                p.ligne[f] = (p.valeurs.len() / k) as u32;
            }
        }
        p.valeurs.shrink_to_fit();
        p
    }
}

/// Les scores de chaque étiquette pour les traits `t` (une table pleine TRAITS × k). Les
/// lignes sont ajoutées l'une après l'autre (lecture contiguë) : pour chaque étiquette, ce
/// sont les mêmes additions dans le même ordre qu'une somme trait par trait, donc les mêmes
/// nombres au bit près (départ à −0, comme `Iterator::sum`).
fn scores_pleins(poids: &[f32], k: usize, t: &[usize]) -> Vec<f32> {
    let mut s = vec![-0.0f32; k];
    for &f in t {
        for (a, w) in s.iter_mut().zip(&poids[f * k..(f + 1) * k]) {
            *a += w;
        }
    }
    s
}

impl Extracteur {
    /// Mêmes scores qu'avec la table pleine : un trait sans ligne ajoute zéro, qu'on saute
    /// (x + 0 = x : les sommes et les décisions sont identiques).
    fn scores(&self, t: &[usize]) -> Vec<f32> {
        let k = self.etiquettes.len();
        let mut s = vec![-0.0f32; k];
        for &f in t {
            if let n @ 1.. = self.poids.ligne[f] as usize {
                for (a, w) in s.iter_mut().zip(&self.poids.valeurs[(n - 1) * k..n * k]) {
                    *a += w;
                }
            }
        }
        s
    }

    /// Étiquette les mots de gauche à droite (l'étiquette précédente sert de trait).
    fn etiqueter(&self, ms: &[Mot]) -> Vec<usize> {
        let mut r: Vec<usize> = Vec::new();
        let mut t = Vec::with_capacity(19);
        let traits_mots = traits_phrase(ms);
        for i in 0..ms.len() {
            let prec = r.last().map(|&e| self.etiquettes[e].as_str()).unwrap_or("<>");
            // Le champ de l'étiquette précédente (« B-x » ou « I-x » → « x »).
            let champ_prec = prec.strip_prefix("B-").or_else(|| prec.strip_prefix("I-"));
            traits_mots[i].avec(prec, &mut t);
            let s = self.scores(&t);
            let mut meilleure = 0;
            for e in 0..s.len() {
                // Un I-x ne peut suivre que B-x ou I-x.
                let nom = &self.etiquettes[e];
                if let Some(champ) = nom.strip_prefix("I-")
                    && champ_prec != Some(champ)
                {
                    continue;
                }
                if s[e] > s[meilleure] || self.etiquettes[meilleure].starts_with("I-") && !nom.starts_with("I-") && s[e] >= s[meilleure] {
                    meilleure = e;
                }
            }
            r.push(meilleure);
        }
        r
    }

    /// Apprend sur des exemples (texte, [(champ, début, fin)]) ; perceptron moyenné.
    pub fn apprendre(exemples: &[(String, Vec<(String, usize, usize)>)], epoques: usize) -> Self {
        let donnees: Vec<(Vec<Mot>, Vec<String>)> = exemples.iter().map(|(t, c)| {
            let ms = mots(t);
            let e = etiquettes(&ms, c);
            (ms, e)
        }).collect();
        // Les traits fixes de chaque mot, calculés une fois pour toutes les époques.
        let traits_mots: Vec<Vec<TraitsMot>> = crate::parallele::en_parallele(&donnees, |(ms, _)| traits_phrase(ms));
        let mut t = Vec::with_capacity(19);
        let mut noms: Vec<String> = donnees.iter().flat_map(|(_, e)| e.iter().cloned()).collect();
        noms.sort();
        noms.dedup();
        let k = noms.len();
        let indice: HashMap<&str, usize> = noms.iter().enumerate().map(|(i, n)| (n.as_str(), i)).collect();
        // Appris sur les données : un champ garde sa ponctuation finale si c'est le cas
        // de la plupart de ses exemples.
        let mut ponctuation: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
        for ((_, champs), (ms, _)) in exemples.iter().zip(&donnees) {
            for (nom, _, f) in champs {
                if let Some(m) = ms.iter().find(|m| m.fin <= *f && m.fin_brute >= *f && m.fin != m.fin_brute) {
                    let e = ponctuation.entry(nom.as_str()).or_default();
                    e.1 += 1;
                    if *f == m.fin_brute {
                        e.0 += 1;
                    }
                }
            }
        }
        let avec_ponctuation = ponctuation.into_iter().filter(|(_, (oui, n))| 2 * oui > *n).map(|(c, _)| c.to_string()).collect();
        let mut poids = vec![0.0f32; TRAITS * k];
        let mut somme = vec![0.0f32; TRAITS * k];
        let mut c = 1.0f32;
        let mut graine: u64 = 11;
        let mut ordre: Vec<usize> = (0..donnees.len()).collect();
        for _ in 0..epoques {
            for i in (1..ordre.len()).rev() {
                graine ^= graine << 13;
                graine ^= graine >> 7;
                graine ^= graine << 17;
                ordre.swap(i, (graine % (i as u64 + 1)) as usize);
            }
            for &n in &ordre {
                let (ms, vraies) = &donnees[n];
                let mut prec = "<>";
                for i in 0..ms.len() {
                    traits_mots[n][i].avec(prec, &mut t);
                    let s = scores_pleins(&poids, k, &t);
                    let devinee = (0..k).max_by(|&a, &b| s[a].total_cmp(&s[b])).unwrap();
                    let vraie = indice[vraies[i].as_str()];
                    if devinee != vraie {
                        for &f in &t {
                            poids[f * k + vraie] += 1.0;
                            poids[f * k + devinee] -= 1.0;
                            somme[f * k + vraie] += c;
                            somme[f * k + devinee] -= c;
                        }
                    }
                    prec = &vraies[i];
                    c += 1.0;
                }
            }
        }
        // Moyenne des poids : w_moyen = w − somme / c.
        for (w, s) in poids.iter_mut().zip(&somme) {
            *w -= s / c;
        }
        drop(somme);
        Extracteur { etiquettes: noms, poids: Poids::compacter(&poids, k), avec_ponctuation }
    }

    /// Nombre de valeurs apprises gardées (lignes non nulles × étiquettes) et taille de la table
    /// pleine équivalente (traits × étiquettes).
    pub fn parametres(&self) -> (usize, usize) {
        (self.poids.valeurs.len(), TRAITS * self.etiquettes.len())
    }

    /// Les poids appris, en octets (en clair : le coffre les chiffre). Format `PEXT1` :
    /// étiquettes, champs avec ponctuation, k, puis chaque ligne non nulle (trait, k poids).
    pub fn vers_octets(&self) -> Vec<u8> {
        let k = self.etiquettes.len();
        let mut o = b"PEXT1".to_vec();
        for liste in [&self.etiquettes, &self.avec_ponctuation] {
            ecrire_u32(&mut o, liste.len());
            for e in liste.iter() {
                ecrire_u32(&mut o, e.len());
                o.extend_from_slice(e.as_bytes());
            }
        }
        ecrire_u32(&mut o, self.poids.valeurs.len() / k.max(1));
        for (f, &n) in self.poids.ligne.iter().enumerate().filter(|(_, n)| **n != 0) {
            ecrire_u32(&mut o, f);
            for w in &self.poids.valeurs[(n as usize - 1) * k..n as usize * k] {
                o.extend_from_slice(&w.to_le_bytes());
            }
        }
        o
    }

    /// Relit des poids écrits par `vers_octets` (en clair).
    pub fn depuis_octets(o: &[u8]) -> Result<Self, String> {
        let mut l = Lecteur { o, pos: 0 };
        if l.prendre(5)? != b"PEXT1" {
            return Err("fichier d'extracteur inconnu".into());
        }
        let mut listes = Vec::new();
        for _ in 0..2 {
            let n = l.u32()?;
            let mut v = Vec::with_capacity(n.min(1 << 12));
            for _ in 0..n {
                let t = l.u32()?;
                v.push(String::from_utf8(l.prendre(t)?.to_vec()).map_err(|e| e.to_string())?);
            }
            listes.push(v);
        }
        let avec_ponctuation = listes.pop().unwrap();
        let etiquettes = listes.pop().unwrap();
        let k = etiquettes.len();
        let n = l.u32()?;
        let mut poids = Poids { ligne: vec![0; TRAITS], valeurs: Vec::with_capacity((n * k).min(1 << 24)) };
        for i in 0..n {
            let f = l.u32()?;
            if f >= TRAITS || poids.ligne[f] != 0 {
                return Err("extracteur : trait invalide".into());
            }
            poids.ligne[f] = i as u32 + 1;
            poids.valeurs.extend(l.prendre(4 * k)?.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())));
        }
        if l.pos != o.len() {
            return Err("extracteur : octets en trop".into());
        }
        Ok(Extracteur { etiquettes, poids, avec_ponctuation })
    }

    /// Les champs trouvés, avec un nom servi sous tous ses rôles (personne, client,
    /// destinataire) : le rôle dépend de l'action plus que de la phrase.
    pub fn extraire(&self, texte: &str) -> BTreeMap<String, String> {
        let mut r = self.extraire_brut(texte);
        let roles = ["personne", "client", "destinataire"];
        if let Some(nom) = roles.iter().find_map(|role| r.get(*role).cloned()) {
            for role in roles {
                r.entry(role.to_string()).or_insert_with(|| nom.clone());
            }
        }
        r
    }

    /// Les champs trouvés : nom → valeur, recopiée telle quelle depuis le texte.
    pub fn extraire_brut(&self, texte: &str) -> BTreeMap<String, String> {
        let texte = &heure_apres_jour(texte);
        let ms = mots(texte);
        let et = self.etiqueter(&ms);
        let caracteres: Vec<char> = texte.chars().collect();
        let mut r: BTreeMap<String, String> = BTreeMap::new();
        let mut i = 0;
        while i < ms.len() {
            if let Some(nom) = self.etiquettes[et[i]].strip_prefix("B-") {
                let mut j = i;
                while j + 1 < ms.len() && self.etiquettes[et[j + 1]].strip_prefix("I-") == Some(nom) {
                    j += 1;
                }
                let fin = if self.avec_ponctuation.iter().any(|c| c == nom) { ms[j].fin_brute } else { ms[j].fin };
                r.entry(nom.to_string()).or_insert_with(|| caracteres[ms[i].debut..fin].iter().collect());
                i = j + 1;
            } else {
                i += 1;
            }
        }
        r
    }
}

/// « lundi 14 h » → « lundi à 14 h » : sans le « à », le jour et l'heure étaient lus ensemble
/// comme « lundi 14 » (30/11). Seulement un jour de la semaine suivi d'un nombre et de « h ».
pub fn heure_apres_jour(texte: &str) -> String {
    const JOURS: &[&str] = &["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"];
    let morceaux: Vec<&str> = texte.split(' ').collect();
    let mut r = String::with_capacity(texte.len() + 4);
    for (i, m) in morceaux.iter().enumerate() {
        if i > 0 {
            r.push(' ');
            let est_heure = {
                let chiffres = m.chars().take_while(char::is_ascii_digit).count();
                let heure = (1..=2).contains(&chiffres) && m[..chiffres].parse::<u32>().is_ok_and(|h| h < 24);
                let suite = m[chiffres..].trim_end_matches([',', '.', ';', '!', '?', ')']);
                let propre = |x: &&str| matches!(x.trim_end_matches([',', '.', ';', '!', '?', ')']), "h" | "heure" | "heures");
                heure && (suite.strip_prefix('h').is_some_and(|x| x.chars().all(|c| c.is_ascii_digit())) || (suite.is_empty() && morceaux.get(i + 1).is_some_and(propre)))
            };
            if est_heure && JOURS.contains(&morceaux[i - 1].to_lowercase().as_str()) {
                r.push_str("à ");
            }
        }
        r.push_str(m);
    }
    r
}

pub(crate) fn ecrire_u32(o: &mut Vec<u8>, n: usize) {
    o.extend_from_slice(&(n as u32).to_le_bytes());
}

/// Lecture pas à pas d'octets, qui échoue proprement sur un fichier tronqué.
pub(crate) struct Lecteur<'a> {
    pub o: &'a [u8],
    pub pos: usize,
}

impl<'a> Lecteur<'a> {
    pub fn prendre(&mut self, n: usize) -> Result<&'a [u8], String> {
        let b = self.o.get(self.pos..self.pos.checked_add(n).ok_or("fichier tronqué")?).ok_or("fichier tronqué")?;
        self.pos += n;
        Ok(b)
    }

    pub fn u32(&mut self) -> Result<usize, String> {
        Ok(u32::from_le_bytes(self.prendre(4)?.try_into().unwrap()) as usize)
    }
}

/// Exemples d'extracteur depuis `extracteur/*.jsonl`.
pub fn exemples(v: &[Value]) -> Vec<(String, Vec<(String, usize, usize)>)> {
    v.iter()
        .filter_map(|e| {
            let champs = e["champs"].as_array()?.iter().filter_map(|c| {
                Some((c["champ"].as_str()?.to_string(), c["debut"].as_u64()? as usize, c["fin"].as_u64()? as usize))
            });
            Some((e["texte"].as_str()?.to_string(), champs.collect()))
        })
        .collect()
}

/// Part des demandes dont tous les champs sont retrouvés exactement, et part des champs exacts.
pub fn precision(x: &Extracteur, exemples: &[(String, Vec<(String, usize, usize)>)]) -> (f64, f64) {
    let (mut demandes, mut champs, mut total) = (0, 0, 0);
    for (t, cs) in exemples {
        let trouves = x.extraire(t);
        let car: Vec<char> = t.chars().collect();
        let mut tout = true;
        for (nom, d, f) in cs {
            total += 1;
            let attendu: String = car[*d..*f].iter().collect();
            if trouves.get(nom) == Some(&attendu) {
                champs += 1;
            } else {
                tout = false;
            }
        }
        if tout {
            demandes += 1;
        }
    }
    (demandes as f64 / exemples.len().max(1) as f64, champs as f64 / total.max(1) as f64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jeu::{Options, generer};

    #[test]
    fn mots_sans_ponctuation_collee() {
        let m: Vec<String> = mots("Relance M. Martin (facture F-118, 1 240,50 €).").into_iter().map(|m| m.texte).collect();
        assert_eq!(m, ["Relance", "M.", "Martin", "facture", "F-118", "1", "240,50", "€"]);
    }

    #[test]
    fn l_extracteur_trouve_des_champs_jamais_vus() {
        let jeu = generer(&Options { par_action: 20, par_modele: 60, par_prudence: 2, ..Options::default() });
        let x = Extracteur::apprendre(&exemples(&jeu.extracteur[0]), 6);
        let (demandes, champs) = precision(&x, &exemples(&jeu.extracteur[2]));
        assert!(champs > 0.8, "champs exacts {champs}, demandes {demandes}");
        let c = x.extraire("Relance M. Martin pour la facture F-118 de 1 240 € du 3 octobre.");
        assert_eq!(c.get("facture").map(String::as_str), Some("F-118"));
        assert_eq!(c.get("montant").map(String::as_str), Some("1 240 €"));
    }

    #[test]
    fn traits_precalcules_identiques_a_l_origine() {
        let mut t = Vec::new();
        for texte in ["Relance M. Martin pour la facture F-118 de 1 240 € du 3 octobre.", "a", "Écris à Zoé, « merci » !", "", "ÉTÉ İstanbul ß ǅ 12h30 œuf…"] {
            let ms = mots(texte);
            let tm = traits_phrase(&ms);
            for i in 0..ms.len() {
                for prec in ["<>", "O", "B-montant", "I-personne"] {
                    tm[i].avec(prec, &mut t);
                    assert_eq!(t, traits(&ms, i, prec));
                }
            }
        }
    }

    /// L'étiquetage avec les poids compacts et les traits précalculés donne les mêmes
    /// étiquettes que la méthode d'origine (table pleine, traits recalculés à chaque mot).
    #[test]
    fn etiquetage_identique_a_la_table_pleine() {
        let jeu = generer(&Options { par_action: 10, par_modele: 30, par_prudence: 1, ..Options::default() });
        let x = Extracteur::apprendre(&exemples(&jeu.extracteur[0]), 3);
        let k = x.etiquettes.len();
        let mut pleine = vec![0.0f32; TRAITS * k];
        for (f, &n) in x.poids.ligne.iter().enumerate().filter(|(_, n)| **n != 0) {
            pleine[f * k..(f + 1) * k].copy_from_slice(&x.poids.valeurs[(n as usize - 1) * k..n as usize * k]);
        }
        let (mut t_origine, mut t_nouveau) = (std::time::Duration::ZERO, std::time::Duration::ZERO);
        for (texte, _) in exemples(&jeu.extracteur[2]) {
            let ms = mots(&texte);
            let debut = std::time::Instant::now();
            let mut origine: Vec<usize> = Vec::new();
            for i in 0..ms.len() {
                let prec = origine.last().map(|&e| x.etiquettes[e].as_str()).unwrap_or("<>");
                // La somme d'origine, trait par trait, étiquette par étiquette.
                let t = traits(&ms, i, prec);
                let s: Vec<f32> = (0..k).map(|e| t.iter().map(|&f| pleine[f * k + e]).sum()).collect();
                assert_eq!(s.iter().map(|x| x.to_bits()).collect::<Vec<_>>(), scores_pleins(&pleine, k, &t).iter().map(|x| x.to_bits()).collect::<Vec<_>>());
                let mut meilleure = 0;
                for e in 0..k {
                    let nom = &x.etiquettes[e];
                    if let Some(champ) = nom.strip_prefix("I-")
                        && !(prec == format!("B-{champ}") || prec == format!("I-{champ}"))
                    {
                        continue;
                    }
                    if s[e] > s[meilleure] || x.etiquettes[meilleure].starts_with("I-") && !nom.starts_with("I-") && s[e] >= s[meilleure] {
                        meilleure = e;
                    }
                }
                origine.push(meilleure);
            }
            t_origine += debut.elapsed();
            let debut = std::time::Instant::now();
            let nouveau = x.etiqueter(&ms);
            t_nouveau += debut.elapsed();
            assert_eq!(nouveau, origine, "{texte}");
        }
        println!("étiquetage : origine {t_origine:?}, maintenant {t_nouveau:?}");
    }

    #[test]
    fn poids_en_octets_aller_retour() {
        let jeu = generer(&Options { par_action: 10, par_modele: 30, par_prudence: 1, ..Options::default() });
        let ex = exemples(&jeu.extracteur[0]);
        let x = Extracteur::apprendre(&ex, 3);
        let o = x.vers_octets();
        let y = Extracteur::depuis_octets(&o).unwrap();
        assert_eq!(y.vers_octets(), o);
        for (t, _) in exemples(&jeu.extracteur[2]) {
            assert_eq!(x.extraire(&t), y.extraire(&t));
        }
        assert!(Extracteur::depuis_octets(&o[..o.len() - 1]).is_err());
    }
}

#[cfg(test)]
mod diagnostic {
    use super::*;
    use crate::jeu::{Options, generer};

    #[test]
    #[ignore]
    fn erreurs() {
        let jeu = generer(&Options { par_action: 20, par_modele: 60, par_prudence: 2, ..Options::default() });
        let x = Extracteur::apprendre(&exemples(&jeu.extracteur[0]), 6);
        let mut par_champ: BTreeMap<String, (usize, usize)> = BTreeMap::new();
        let mut montres = 0;
        for (t, cs) in exemples(&jeu.extracteur[2]) {
            let tr = x.extraire(&t);
            let car: Vec<char> = t.chars().collect();
            for (nom, d, f) in &cs {
                let att: String = car[*d..*f].iter().collect();
                let e = par_champ.entry(nom.clone()).or_default();
                e.1 += 1;
                if tr.get(nom) == Some(&att) { e.0 += 1 } else if montres < 400 {
                    montres += 1;
                    println!("{nom}: attendu «{att}» trouvé {:?} | {t}", tr.get(nom));
                }
            }
        }
        println!("{par_champ:?}");
    }
}

// ——— Réconciliation avec l'action choisie ———

/// Les gabarits d'entraînement d'une action (le dernier de chaque langue, réservé au test,
/// n'est jamais lu ici).
fn gabarits_d_entrainement(action: &str) -> Vec<&'static str> {
    use crate::jeu::{ACTIONS, MODELES};
    let mut g = Vec::new();
    for a in ACTIONS.iter().filter(|a| a.id == action) {
        g.extend(&a.fr[..a.fr.len() - 1]);
        g.extend(&a.en[..a.en.len() - 1]);
    }
    for m in MODELES {
        for liste in [m.demandes_fr, m.demandes_en] {
            g.extend(liste[..liste.len() - 1].iter().filter(|(_, a)| *a == action).map(|(t, _)| *t));
        }
    }
    g
}

/// Les champs qu'attend une action (d'après ses gabarits d'entraînement), calculés une fois.
fn champs_attendus(action: &str) -> Option<&'static Vec<String>> {
    use std::collections::HashMap;
    use std::sync::OnceLock;
    static CACHE: OnceLock<HashMap<String, Vec<String>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| {
        let mut actions: Vec<&str> = crate::jeu::ACTIONS.iter().map(|a| a.id).collect();
        actions.extend(crate::jeu::MODELES.iter().flat_map(|m| m.demandes_fr.iter().chain(m.demandes_en.iter()).map(|(_, a)| *a)));
        actions.sort();
        actions.dedup();
        actions
            .into_iter()
            .map(|a| {
                let mut c: Vec<String> = gabarits_d_entrainement(a).iter().flat_map(|g| crate::jeu::champs_du_gabarit(g)).map(String::from).collect();
                c.sort();
                c.dedup();
                (a.to_string(), c)
            })
            .collect()
    });
    cache.get(action).filter(|c| !c.is_empty())
}

/// Les mots de consigne qui suivent un champ dans les gabarits (« online », « en schéma »,
/// « , au cours du jour »), appris sur les gabarits d'entraînement.
fn suites(champ: &str) -> &'static [String] {
    use std::collections::HashMap;
    use std::sync::OnceLock;
    // Calculées une seule fois : la réconciliation reste rapide (quelques µs par demande).
    static CACHE: OnceLock<HashMap<String, Vec<String>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| {
        let mut noms: Vec<String> = crate::jeu::ACTIONS.iter().flat_map(|a| a.fr.iter().chain(a.en.iter())).flat_map(|g| crate::jeu::champs_du_gabarit(g)).map(String::from).collect();
        noms.sort();
        noms.dedup();
        noms.into_iter().map(|n| { let v = calculer_suites(&n); (n, v) }).collect()
    });
    cache.get(champ).map(Vec::as_slice).unwrap_or(&[])
}

fn calculer_suites(champ: &str) -> Vec<String> {
    use crate::jeu::ACTIONS;
    let mut r: Vec<String> = Vec::new();
    for a in ACTIONS {
        for g in a.fr[..a.fr.len() - 1].iter().chain(&a.en[..a.en.len() - 1]) {
            let cle = format!("{{{champ}}}");
            if let Some(i) = g.find(&cle) {
                let suite = g[i + cle.len()..].trim_end_matches(['.', '?', '!']).to_string();
                if !suite.trim().is_empty() && !suite.contains('{') && !r.contains(&suite) {
                    r.push(suite);
                }
            }
        }
    }
    r.sort_by_key(|s| std::cmp::Reverse(s.len()));
    r
}

/// Les champs dont la valeur est un bout de phrase libre.
const CHAMPS_TEXTE: &[&str] = &[
    "fait", "tache", "objet", "motif", "sujet", "texte", "message", "processus", "requete", "indicateur", "colonnes", "page", "document", "graine",
];

/// Remet les champs d'accord avec l'action choisie par l'aiguilleur :
/// 1. un champ que l'action n'attend pas devient le champ attendu qui manque, s'il n'en
///    manque qu'un (« Bristol » lu comme une graine dans « nouveau client … à Bristol ») ;
/// 2. les mots de consigne collés à la fin d'un champ sont retirés.
pub fn reconcilier(action: &str, mut champs: BTreeMap<String, String>) -> BTreeMap<String, String> {
    let Some(attendus) = champs_attendus(action) else { return champs };
    let roles = ["personne", "client", "destinataire"];
    let present = |c: &BTreeMap<String, String>, a: &str| c.contains_key(a) || (roles.contains(&a) && roles.iter().any(|r| c.contains_key(*r)));
    let manquants: Vec<&String> = attendus.iter().filter(|a| !present(&champs, a)).collect();
    let etrangers: Vec<String> = champs.keys().filter(|k| !attendus.contains(k) && !roles.contains(&k.as_str())).cloned().collect();
    if manquants.len() == 1 && etrangers.len() == 1 {
        if let Some(v) = champs.remove(&etrangers[0]) {
            champs.insert(manquants[0].clone(), v);
        }
    } else {
        // Sinon, par famille : un champ de texte mal nommé (« fait » au lieu de « tache »)
        // prend le seul champ de texte qui manque.
        let textes_manquants: Vec<&&String> = manquants.iter().filter(|m| CHAMPS_TEXTE.contains(&m.as_str())).collect();
        let textes_etrangers: Vec<&String> = etrangers.iter().filter(|e| CHAMPS_TEXTE.contains(&e.as_str())).collect();
        if textes_manquants.len() == 1 && textes_etrangers.len() == 1 {
            if let Some(v) = champs.remove(textes_etrangers[0]) {
                champs.insert((*textes_manquants[0]).clone(), v);
            }
        }
    }
    for (champ, valeur) in champs.iter_mut() {
        for suite in suites(champ).iter() {
            let bas = valeur.to_lowercase();
            if bas.ends_with(&suite.to_lowercase()) && valeur.len() > suite.len() {
                let coupe = valeur.len() - suite.len();
                if valeur.is_char_boundary(coupe) {
                    *valeur = valeur[..coupe].trim_end().trim_end_matches(',').trim_end().to_string();
                }
                break;
            }
        }
    }
    champs
}

#[cfg(test)]
mod tests_reconcilier {
    use super::*;

    #[test]
    fn champs_remis_d_accord_avec_l_action() {
        let c = BTreeMap::from([("graine".to_string(), "Bristol".to_string()), ("personne".to_string(), "Mr Hughes".to_string())]);
        let r = reconcilier("client.ajouter", c);
        assert_eq!(r.get("ville").map(String::as_str), Some("Bristol"));
        let c = BTreeMap::from([("requete".to_string(), "post office opening hours online".to_string())]);
        assert_eq!(reconcilier("recherche.web", c).get("requete").map(String::as_str), Some("post office opening hours"));
        let c = BTreeMap::from([("processus".to_string(), "la validation des devis en schéma".to_string())]);
        assert_eq!(reconcilier("schema", c).get("processus").map(String::as_str), Some("la validation des devis"));
        assert_eq!(mots("take 15% off").iter().map(|m| m.texte.as_str()).collect::<Vec<_>>(), ["take", "15", "off"]);
        let c = BTreeMap::from([("fait".to_string(), "rappeler le comptable".to_string()), ("jour".to_string(), "mardi 25".to_string())]);
        assert_eq!(reconcilier("rappel.creer", c).get("tache").map(String::as_str), Some("rappeler le comptable"));
    }
}
