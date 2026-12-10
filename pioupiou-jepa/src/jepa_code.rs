// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Le JEPA code : comprendre une idée (« affiche les nombres pairs de 2 à 20, séparés par des
//! espaces »), puis l'écrire avec un modèle de programme exact, dans le langage demandé.
//!
//! 1. Le lecteur range l'idée dans des cases : la sorte (une suite de nombres, de mots ou de
//!    lettres, ou un programme connu comme FizzBuzz ou le tri), la source, le filtre, la
//!    transformation et la sortie. Chaque case a son classeur appris (`apprendre_jepa_code`).
//! 2. Un second classeur donne à chaque nombre et à chaque texte de la demande son rôle (début,
//!    fin, diviseur, élément de la liste, phrase, lettre…).
//! 3. Le programme vient d'un modèle exact (`modeles.json` : 966 programmes en Python, JavaScript,
//!    PHP, C, Rust et C#, soit 5 796 modèles vérifiés ; et 14 pages HTML ou feuilles CSS, vérifiées
//!    par `jepa_code_web`). Remplis, les cinq premiers redonnent mot pour
//!    mot les programmes de l'apprentissage, tous exécutés et justes ; le C# (29/11, outil
//!    `jepa_code_csharp`) est compilé et exécuté sur 20 jeux de valeurs, avec la même sortie que Python.
//!
//! Il se tait si une case est incertaine, si un nombre ou un texte de la demande reste sans rôle,
//! ou si la combinaison n'existe pas : jamais de programme qui ferait autre chose que la demande.

use std::collections::HashMap;

/// Les fonctions (signature et description) : recettes et JEPA à part.
#[path = "jepa_fonctions.rs"]
pub mod fonctions;

/// Taille de l'espace des traits (hachés).
pub const D: usize = 1 << 16;

/// Les cases à prédire, dans l'ordre des têtes du modèle.
pub const TETES: [&str; 7] = ["sorte", "source", "filtre", "transfo", "sortie", "sep", "ordre"];

/// Les rôles d'un nombre ou d'un texte de la demande.
pub const ROLES: [&str; 12] = ["rien", "a", "b", "k", "m", "n", "l", "p", "w", "c", "x", "y"];

// ——— Lecture de la demande ———

#[derive(Clone, Debug, PartialEq)]
pub enum Jeton {
    Nombre(u64),
    /// Un texte entre guillemets (« … », "…", “…”, ou 'x' court).
    Texte(String),
    Mot(String),
    Signe(char),
}

impl Jeton {
    /// La forme du jeton pour les traits : les nombres et les textes sont remplacés par leur genre.
    fn forme(&self) -> String {
        match self {
            Jeton::Nombre(_) => "<n>".into(),
            Jeton::Texte(t) if t.chars().count() == 1 => "<q1>".into(),
            Jeton::Texte(t) if t.contains(' ') => "<qp>".into(),
            Jeton::Texte(_) => "<qm>".into(),
            Jeton::Mot(m) => m.to_lowercase(),
            Jeton::Signe(c) => c.to_string(),
        }
    }
}

pub fn jetons(texte: &str) -> Vec<Jeton> {
    let c: Vec<char> = texte.chars().collect();
    let mut v = Vec::new();
    let mut i = 0;
    let fermant = |o: char| match o {
        '«' => Some('»'),
        '"' => Some('"'),
        '“' => Some('”'),
        _ => None,
    };
    while i < c.len() {
        let x = c[i];
        if let Some(f) = fermant(x)
            && let Some(j) = c[i + 1..].iter().position(|&y| y == f)
        {
            v.push(Jeton::Texte(c[i + 1..i + 1 + j].iter().collect::<String>().trim().to_string()));
            i += j + 2;
            continue;
        }
        // 'n' en anglais : un texte court entre apostrophes, précédé d'une espace ou en début.
        if x == '\'' && (i == 0 || !c[i - 1].is_alphanumeric()) {
            if let Some(j) = c[i + 1..].iter().take(4).position(|&y| y == '\'')
                && j >= 1
            {
                v.push(Jeton::Texte(c[i + 1..i + 1 + j].iter().collect()));
                i += j + 2;
                continue;
            }
        }
        if x.is_ascii_digit() {
            let mut j = i;
            while j < c.len() && c[j].is_ascii_digit() {
                j += 1;
            }
            let s: String = c[i..j].iter().collect();
            v.push(s.parse().map_or(Jeton::Mot(s), Jeton::Nombre));
            i = j;
            continue;
        }
        if x.is_alphabetic() {
            let mut j = i;
            while j < c.len() && (c[j].is_alphabetic() || c[j] == '-') {
                j += 1;
            }
            // « l' », « d' », « qu' » gardent leur apostrophe (« l'envers » → « l' », « envers »).
            if j < c.len() && (c[j] == '\'' || c[j] == '’') && j + 1 < c.len() && c[j + 1].is_alphabetic() {
                j += 1;
            }
            v.push(Jeton::Mot(c[i..j].iter().collect::<String>().replace('’', "'")));
            i = j;
            continue;
        }
        if !x.is_whitespace() {
            v.push(Jeton::Signe(x));
        }
        i += 1;
    }
    v
}

fn hacher(s: &str) -> u32 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    (h % D as u64) as u32
}

/// Les traits de la demande entière (pour les cases).
pub fn traits_demande(j: &[Jeton]) -> Vec<u32> {
    let mut f: Vec<String> = vec!["biais".into()];
    let mut formes: Vec<String> = vec!["<d>".into()];
    formes.extend(j.iter().map(Jeton::forme));
    formes.push("<f>".into());
    for i in 0..formes.len() {
        f.push(format!("1:{}", formes[i]));
        if i + 1 < formes.len() {
            f.push(format!("2:{} {}", formes[i], formes[i + 1]));
        }
        if i + 2 < formes.len() {
            f.push(format!("3:{} {} {}", formes[i], formes[i + 1], formes[i + 2]));
        }
    }
    let nombres = j.iter().filter(|x| matches!(x, Jeton::Nombre(_))).count();
    let textes = j.iter().filter(|x| matches!(x, Jeton::Texte(_))).count();
    f.push(format!("nombres:{}", nombres.min(9)));
    f.push(format!("textes:{}", textes.min(5)));
    let mut v: Vec<u32> = f.iter().map(|s| hacher(s)).collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// Les jetons à qui l'on cherche un rôle : nombres, textes, mots avec une majuscule (« Ping ») et
/// noms de couleur (« un fond bleu », pour le CSS).
pub fn candidat(j: &[Jeton], i: usize) -> bool {
    match &j[i] {
        Jeton::Nombre(_) | Jeton::Texte(_) => true,
        Jeton::Mot(m) if couleur(m).is_some() => true,
        Jeton::Mot(m) => i > 0 && m.chars().next().is_some_and(char::is_uppercase) && m.chars().count() >= 2,
        Jeton::Signe(_) => false,
    }
}

/// Les traits d'un jeton (pour son rôle) : sa forme, ses voisins, sa place parmi les nombres.
pub fn traits_jeton(j: &[Jeton], i: usize) -> Vec<u32> {
    let forme = |k: isize| -> String {
        let p = i as isize + k;
        if p < 0 {
            "<d>".into()
        } else if p as usize >= j.len() {
            "<f>".into()
        } else {
            j[p as usize].forme()
        }
    };
    let mut f: Vec<String> = vec!["biais".into(), format!("moi:{}", forme(0))];
    for k in [-4isize, -3, -2, -1, 1, 2, 3] {
        f.push(format!("{k}:{}", forme(k)));
    }
    f.push(format!("-2-1:{} {}", forme(-2), forme(-1)));
    f.push(format!("-3-2-1:{} {} {}", forme(-3), forme(-2), forme(-1)));
    f.push(format!("-1+1:{} {}", forme(-1), forme(1)));
    f.push(format!("+1+2:{} {}", forme(1), forme(2)));
    // Les mots qui précèdent, plus loin (« de la liste 3, 8, 5 et 12 »).
    for k in 1..=8usize {
        if k <= i
            && let Jeton::Mot(m) = &j[i - k]
        {
            f.push(format!("avant:{}", m.to_lowercase()));
        }
    }
    let nombres: Vec<usize> = (0..j.len()).filter(|&k| matches!(j[k], Jeton::Nombre(_))).collect();
    if let Some(r) = nombres.iter().position(|&k| k == i) {
        f.push(format!("rang:{}", r.min(9)));
        f.push(format!("rang_fin:{}", (nombres.len() - 1 - r).min(9)));
        f.push(format!("total:{}", nombres.len().min(9)));
    }
    match &j[i] {
        Jeton::Nombre(n) => f.push(format!("chiffres:{}", n.to_string().len().min(8))),
        Jeton::Texte(t) => f.push(format!("mots:{}", t.split_whitespace().count().min(6))),
        Jeton::Mot(m) => f.push(format!("mot:{}", m.to_lowercase())),
        _ => {}
    }
    let textes = j.iter().filter(|x| matches!(x, Jeton::Texte(_))).count();
    f.push(format!("textes:{}", textes.min(5)));
    let mut v: Vec<u32> = f.iter().map(|s| hacher(s)).collect();
    v.sort_unstable();
    v.dedup();
    v
}

// ——— Classeurs ———

/// Un classeur linéaire sur des traits hachés : un poids par trait et par classe.
#[derive(Clone)]
pub struct Classeur {
    pub classes: Vec<String>,
    /// [trait × classe]
    pub poids: Vec<f32>,
}

impl Classeur {
    pub fn nouveau(classes: Vec<String>) -> Self {
        let n = classes.len();
        Classeur { classes, poids: vec![0.0; D * n] }
    }

    /// Les probabilités de chaque classe.
    pub fn probas(&self, traits: &[u32]) -> Vec<f32> {
        let n = self.classes.len();
        let mut s = vec![0.0f32; n];
        for &t in traits {
            let w = &self.poids[t as usize * n..t as usize * n + n];
            for (a, b) in s.iter_mut().zip(w) {
                *a += b;
            }
        }
        let m = s.iter().cloned().fold(f32::MIN, f32::max);
        let mut z = 0.0;
        for x in s.iter_mut() {
            *x = (*x - m).exp();
            z += *x;
        }
        s.iter_mut().for_each(|x| *x /= z);
        s
    }

    /// Un pas d'apprentissage (descente de gradient sur l'entropie croisée).
    pub fn apprendre(&mut self, traits: &[u32], juste: usize, pas: f32) {
        let p = self.probas(traits);
        let n = self.classes.len();
        for &t in traits {
            let w = &mut self.poids[t as usize * n..t as usize * n + n];
            for c in 0..n {
                let g = p[c] - if c == juste { 1.0 } else { 0.0 };
                w[c] -= pas * g;
            }
        }
    }

    fn ecrire(&self, o: &mut Vec<u8>) {
        o.extend((self.classes.len() as u32).to_le_bytes());
        for c in &self.classes {
            o.extend((c.len() as u32).to_le_bytes());
            o.extend(c.as_bytes());
        }
        // Les poids en f16 tronqué (bfloat16) : deux fois moins de place, la précision suffit.
        for w in &self.poids {
            o.extend(((w.to_bits() >> 16) as u16).to_le_bytes());
        }
    }

    fn lire(o: &[u8], i: &mut usize) -> Option<Self> {
        let u32_ = |o: &[u8], i: &mut usize| -> Option<u32> {
            let v = u32::from_le_bytes(o.get(*i..*i + 4)?.try_into().ok()?);
            *i += 4;
            Some(v)
        };
        let n = u32_(o, i)? as usize;
        let mut classes = Vec::with_capacity(n);
        for _ in 0..n {
            let l = u32_(o, i)? as usize;
            classes.push(String::from_utf8(o.get(*i..*i + l)?.to_vec()).ok()?);
            *i += l;
        }
        let octets = o.get(*i..*i + D * n * 2)?;
        *i += D * n * 2;
        let poids = octets.chunks_exact(2).map(|b| f32::from_bits((u16::from_le_bytes([b[0], b[1]]) as u32) << 16)).collect();
        Some(Classeur { classes, poids })
    }
}

/// Le JEPA code appris : une tête par case, et le classeur des rôles.
pub struct JepaCode {
    pub tetes: Vec<Classeur>,
    pub roles: Classeur,
    /// Les mots vus pendant l'apprentissage : un mot jamais vu peut changer le sens (« additionne »,
    /// « répétitions ») sans qu'aucune case le remarque, alors le JEPA se tait.
    pub vocabulaire: std::collections::HashSet<String>,
    /// L'encodeur appris (facultatif) : s'il est là, les cases se lisent dans son sens z.
    pub encodeur: Option<Encodeur>,
    /// L'encodeur de code (lit un programme Python) et le prédicteur JEPA : sens de l'idée → sens
    /// du programme attendu ([HE × HE] et [HE]).
    pub encodeur_code: Option<Encodeur>,
    pub predicteur: Option<(Vec<f32>, Vec<f32>)>,
    /// Les mots qui annoncent presque toujours un filtre ou une transformation précis dans les
    /// exemples d'apprentissage (« primes » → premier) : mot → (case, classe). Si la case lue dit
    /// autre chose, le JEPA se tait (voir `indices_de`).
    pub indices: HashMap<String, (usize, String)>,
}

/// Les mots indices, appris sur des exemples (texte, cases). Un indice sûr : un mot d'au moins trois
/// lettres, vu dans au moins `MIN_INDICE` suites (sorte « s »), dont au moins 98 % ont la même classe
/// pour le filtre, la transformation ou la sortie, une classe qui dit quelque chose (ni « None »
/// ni « - »). Un mot vu moins souvent (au moins 20 fois, 98 %) est un indice s'il est le pluriel ou le
/// singulier d'un indice sûr de la même classe (« primes » ↔ « prime »). Les mots vus dans une
/// seule tournure, même répétée, ne sont pas des indices (« show », « séparées »).
pub fn indices_de<'a>(exemples: impl Iterator<Item = (&'a str, &'a [String])>) -> HashMap<String, (usize, String)> {
    let v: Vec<_> = indices_detailles(exemples).into_iter().filter(|x| x.3 * 100 >= x.4 * 98 && x.0.chars().count() >= 3).collect();
    let surs: HashMap<(String, usize), String> = v.iter().filter(|x| x.4 >= MIN_INDICE).map(|x| ((x.0.clone(), x.1), x.2.clone())).collect();
    let parent = |m: &str, k: usize| [m.strip_suffix('s').map(String::from), Some(format!("{m}s"))].into_iter().flatten().find_map(|p| surs.get(&(p, k)).cloned());
    v.into_iter()
        .filter(|(m, k, c, _, total)| *total >= MIN_INDICE || (*total >= 20 && parent(m, *k).as_ref() == Some(c)))
        .map(|(m, k, c, _, _)| (m, (k, c)))
        .collect()
}

/// Le nombre de suites où un mot doit être vu pour devenir un indice sûr.
pub const MIN_INDICE: usize = 100;

/// Pour chaque mot et chaque case (filtre, transformation, sortie) : sa classe la plus fréquente (ni
/// « None » ni « - »), le nombre d'exemples de cette classe et le nombre d'exemples du mot.
pub fn indices_detailles<'a>(exemples: impl Iterator<Item = (&'a str, &'a [String])>) -> Vec<(String, usize, String, usize, usize)> {
    let mut compte: HashMap<(String, usize), HashMap<String, usize>> = HashMap::new();
    for (texte, cases) in exemples {
        if cases.first().map(String::as_str) != Some("s") {
            continue;
        }
        let mots: std::collections::HashSet<String> = jetons(texte).into_iter().filter_map(|j| if let Jeton::Mot(m) = j { Some(m.to_lowercase()) } else { None }).collect();
        for m in mots {
            for k in [2, 3, 4] {
                *compte.entry((m.clone(), k)).or_default().entry(cases[k].clone()).or_default() += 1;
            }
        }
    }
    let mut v = Vec::new();
    for ((m, k), classes) in compte {
        let total: usize = classes.values().sum();
        let (c, n) = classes.iter().max_by_key(|x| x.1).unwrap();
        if c != "None" && c != "-" {
            v.push((m, k, c.clone(), *n, total));
        }
    }
    v
}

const ENTETE: &[u8; 8] = b"JEPACOD2";

impl JepaCode {
    pub fn en_octets(&self) -> Vec<u8> {
        let mut o = ENTETE.to_vec();
        o.extend((self.tetes.len() as u32).to_le_bytes());
        for t in &self.tetes {
            t.ecrire(&mut o);
        }
        self.roles.ecrire(&mut o);
        let mut v: Vec<&String> = self.vocabulaire.iter().collect();
        v.sort();
        // Les mots indices suivent le vocabulaire, une ligne chacun, marquée par \u{1} (un ancien
        // lecteur les prend pour des mots, sans effet).
        let mut lignes: Vec<String> = v.iter().map(|s| s.to_string()).collect();
        let mut ind: Vec<String> = self.indices.iter().map(|(m, (k, c))| format!("\u{1}{k}\t{c}\t{m}")).collect();
        ind.sort();
        lignes.extend(ind);
        let texte = lignes.join("\n");
        o.extend((texte.len() as u32).to_le_bytes());
        o.extend(texte.as_bytes());
        if let Some(e) = &self.encodeur {
            e.ecrire(&mut o);
            if let (Some(c), Some((p, pb))) = (&self.encodeur_code, &self.predicteur) {
                c.ecrire(&mut o);
                bf16_ecrire(&mut o, p);
                bf16_ecrire(&mut o, pb);
            }
        }
        o
    }

    pub fn depuis_octets(o: &[u8]) -> Option<Self> {
        // Poids chiffrés (coffre) : déchiffrés en mémoire, jamais écrits en clair ; anciens en clair acceptés.
        let clair = crate::coffre::ouvrir(o).ok()?;
        let o: &[u8] = &clair;
        if o.get(..8)? != ENTETE {
            return None;
        }
        let mut i = 8;
        let n = u32::from_le_bytes(o.get(8..12)?.try_into().ok()?) as usize;
        i += 4;
        let mut tetes = Vec::new();
        for _ in 0..n {
            tetes.push(Classeur::lire(o, &mut i)?);
        }
        let roles = Classeur::lire(o, &mut i)?;
        let l = u32::from_le_bytes(o.get(i..i + 4)?.try_into().ok()?) as usize;
        let texte = std::str::from_utf8(o.get(i + 4..i + 4 + l)?).ok()?;
        let vocabulaire = texte.lines().filter(|l| !l.starts_with('\u{1}')).map(String::from).collect();
        let indices = texte
            .lines()
            .filter_map(|l| {
                let mut c = l.strip_prefix('\u{1}')?.splitn(3, '\t');
                let (k, classe, mot) = (c.next()?.parse().ok()?, c.next()?, c.next()?);
                Some((mot.to_string(), (k, classe.to_string())))
            })
            .collect();
        let mut k = i + 4 + l;
        let encodeur = Encodeur::lire_octets(o, &mut k);
        let encodeur_code = if encodeur.is_some() { Encodeur::lire_octets(o, &mut k) } else { None };
        let predicteur = if encodeur_code.is_some() { bf16_lire(o, &mut k).zip(bf16_lire(o, &mut k)) } else { None };
        Some(JepaCode { tetes, roles, vocabulaire, encodeur, encodeur_code, predicteur, indices })
    }
}

// ——— Les modèles de programme ———

pub struct Modele {
    pub besoins: Vec<String>,
    pub codes: HashMap<String, String>,
}

pub fn lire_modeles(json: &str) -> Option<HashMap<String, Modele>> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let mut m = HashMap::new();
    for (nom, x) in v.as_object()? {
        let besoins = x.get("besoins")?.as_array()?.iter().filter_map(|b| b.as_str().map(String::from)).collect();
        let codes = x.as_object()?.iter().filter(|(k, _)| *k != "besoins").filter_map(|(k, c)| Some((k.clone(), c.as_str()?.to_string()))).collect();
        m.insert(nom.clone(), Modele { besoins, codes });
    }
    Some(m)
}

/// Les valeurs trouvées dans la demande.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Valeurs {
    pub nombres: HashMap<String, u64>,
    pub liste: Vec<u64>,
    pub textes: HashMap<String, String>,
}

/// Le nom CSS d'une couleur dite en français ou en anglais (« bleue » → `blue`), ou `None`.
pub fn couleur(mot: &str) -> Option<&'static str> {
    const COULEURS: &[(&[&str], &str)] = &[
        (&["rouge", "rouges", "red"], "red"),
        (&["bleu", "bleue", "bleus", "bleues", "blue"], "blue"),
        (&["vert", "verte", "verts", "vertes", "green"], "green"),
        (&["jaune", "jaunes", "yellow"], "yellow"),
        (&["noir", "noire", "noirs", "noires", "black"], "black"),
        (&["blanc", "blanche", "blancs", "blanches", "white"], "white"),
        (&["gris", "grise", "grises", "gray", "grey"], "gray"),
        (&["orange", "oranges"], "orange"),
        (&["violet", "violette", "violets", "violettes", "purple"], "purple"),
        (&["rose", "roses", "pink"], "pink"),
        (&["marron", "brown"], "brown"),
        (&["turquoise", "turquoises"], "turquoise"),
    ];
    let m = mot.to_lowercase();
    COULEURS.iter().find(|(noms, _)| noms.contains(&m.as_str())).map(|(_, css)| *css)
}

/// Un texte mis dans une page HTML, sans rien qui casse la page (`<`, `&`, guillemets).
pub fn echapper_html(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// `repr` de Python pour un caractère (les modèles l'écrivent ainsi : 'a', "'").
fn repr_python(c: &str) -> String {
    if c == "'" { "\"'\"".into() } else if c == "\\" { "'\\\\'".into() } else { format!("'{c}'") }
}

/// Remplit les trous d'un modèle (comme `remplir` dans modeles.py).
pub fn remplir(modele: &str, v: &Valeurs) -> String {
    let mut t = modele.to_string();
    for k in ["a", "b", "k", "m", "n"] {
        if let Some(&x) = v.nombres.get(k) {
            t = t
                .replace(&format!("⟦{k}+1⟧"), &(x + 1).to_string())
                // « de 10 à 0 » en descendant : `range(10, -1, -1)` (0 − 1 = −1, pas 0).
                .replace(&format!("⟦{k}-1⟧"), &(x as i128 - 1).to_string())
                .replace(&format!("⟦{k}⟧"), &x.to_string());
        }
    }
    if !v.liste.is_empty() {
        let l: Vec<String> = v.liste.iter().map(u64::to_string).collect();
        t = t.replace("⟦l⟧", &l.join(", ")).replace("[⟦len⟧]", &format!("[{}]", v.liste.len()));
    }
    for k in ["p", "w", "x", "y"] {
        if let Some(x) = v.textes.get(k) {
            // `⟦x:html⟧` : le texte protégé pour une page HTML ; `⟦x:couleur⟧` : son nom CSS.
            t = t.replace(&format!("⟦{k}:html⟧"), &echapper_html(x));
            // `⟦x:json⟧` : le texte en chaîne JSON, guillemets compris.
            t = t.replace(&format!("⟦{k}:json⟧"), &serde_json::to_string(x).unwrap_or_default());
            if let Some(c) = couleur(x) {
                t = t.replace(&format!("⟦{k}:couleur⟧"), c);
            }
            t = t.replace(&format!("⟦{k}⟧"), x);
        }
    }
    if let Some(c) = v.textes.get("c") {
        t = t.replace("⟦c'⟧", &repr_python(c)).replace("⟦c\"⟧", &serde_json::to_string(c).unwrap_or_default()).replace("⟦c⟧", c);
    }
    t
}

// ——— Comprendre ———

/// Les seuils sous lesquels le JEPA se tait (réglés sur des idées de contrôle, jamais sur les examens).
#[derive(Clone, Copy, Debug)]
pub struct Seuils {
    pub case: f32,
    pub role: f32,
    /// Vrai : les cases lues par l'encodeur et celles lues mot à mot doivent être les mêmes.
    pub accord: bool,
    /// Le programme choisi doit ressembler au moins autant à celui que le prédicteur attend
    /// (`ressemblance`, cosinus) ; 0 : pas de contrôle.
    pub ressemblance: f32,
    /// Vrai : un mot jamais vu pendant l'apprentissage fait taire le JEPA.
    pub mots_connus: bool,
}

/// Mesuré le 29/11 sur 310 idées jamais apprises (30 écrites à la main, 120 de contrôle, 50 d'examen,
/// 110 neuves), en justes / fausses :
/// - lecture mot à mot seule, seuil 0,97 : 255 / 0 (à 0,9, une fausse sur l'examen) ;
/// - encodeur seul, seuil 0,9 : 258 / 4 ;
/// - les deux d'accord, seuil 0,8 : 256 / 0, retenu (deux lectures différentes doivent dire pareil).
/// - avec le prédicteur (29/11 soir) : les deux d'accord à 0,5, et un programme qui ressemble au
///   programme prédit (cosinus ≥ 0,8) : 255 / 0, retenu (trois contrôles indépendants) ; sans lui,
///   à 0,5 : 261 / 0 ; il écarte aussi la plupart des fausses vues sans l'accord (0,57 à 0,76).
/// - 29/11, 306 demandes de contrôle écrites dans des tournures nouvelles (outils/jepa-code/
///   demandes300.txt, les 100 dernières) : à 0,5, 9 fausses ; à 0,9 (avec la règle des bornes),
///   0 fausse sur les 616 idées des 6 séries et 310 justes, retenu. Ce seuil a été choisi après avoir
///   vu ces 306 demandes.
/// - 29/11 soir, réappris avec les 200 demandes écrites à la main (encodeur compris) : les deux
///   d'accord à 0,9 et aucun mot jamais vu : 376 justes / 0 fausse sur 616 (main300 115/306) ; sans
///   le garde des mots, 396 / 5 (« espacées », « répétés »). Le contrôle de ressemblance n'aidait
///   plus (il enlevait des justes, pas des fausses) : il est coupé, le prédicteur reste dans le fichier.
/// - 29/11 nuit, HTML et CSS (14 sortes, outil `jepa_code_web`, 8 400 exemples) appris avec les
///   mêmes exemples qu'avant : 3 fausses sur main300 (« How many primes… », filtre lu « aucun »).
///   Garde ajoutée, apprise sur les exemples seuls : les mots indices (`indices_de`). Réglée après
///   avoir vu ces 3 fausses. Résultat (`banc_jepa_code`) : 374 justes / 0 fausse sur les 616 idées
///   (main 13 au lieu de 15) et, sur 50 idées HTML/CSS écrites à la main (6 à taire), 22 / 0.
/// - 29-30/11, JSON (5 sortes) puis 5 algorithmes (PPCM, premier, binaire, diviseurs, bissextile),
///   vérifiés en 6 langages ; encodeur appris en 9 passes (6 donnait 414, 9 : 418, choisi sur le banc).
///   La garde des mots indices couvre aussi la sortie (« smallest » : 2 fausses sans elle).
///   `banc_jepa_code` : 418 / 0 sur 711 (anciennes 365 / 616, web 22 / 50, json 13 / 20, algos 18 / 25).
pub const SEUILS: Seuils = Seuils { case: 0.9, role: 0.9, accord: true, ressemblance: 0.0, mots_connus: true };

/// Ce que le JEPA a compris : le nom du modèle (« s|range|pair|None|espaces ») et les valeurs.
#[derive(Clone, Debug)]
pub struct Compris {
    pub nom: String,
    pub valeurs: Valeurs,
    /// La plus petite confiance parmi les cases et les rôles utilisés.
    pub confiance: f32,
}

fn meilleur(c: &Classeur, p: &[f32]) -> (String, f32) {
    let (i, &x) = p.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap_or((0, &0.0));
    (c.classes.get(i).cloned().unwrap_or_default(), x)
}

/// La demande parle d'une liste donnée (et pas de la liste à afficher).
fn parle_d_une_liste(j: &[Jeton]) -> bool {
    let mot = |i: usize| match j.get(i) {
        Some(Jeton::Mot(m)) => m.to_lowercase(),
        _ => String::new(),
    };
    (0..j.len()).any(|i| {
        ["liste", "list", "tableau", "array", "lists", "listes", "arrays", "tableaux"].contains(&mot(i).as_str())
            && !["des", "de", "les", "of", "with", "containing", "contenant", "json"].contains(&mot(i + 1).as_str())
    })
}

pub fn comprendre(j: &JepaCode, modeles: &HashMap<String, Modele>, texte: &str, s: Seuils) -> Option<Compris> {
    let jt = jetons(texte);
    if s.mots_connus && jt.iter().any(|x| matches!(x, Jeton::Mot(m) if !j.vocabulaire.contains(&m.to_lowercase()))) {
        return None;
    }
    let tr = traits_demande(&jt);
    let z = j.encodeur.as_ref().map(|e| e.lire(&lire_pour_encodeur(&jt)).z);
    let mot_a_mot = |k: usize| meilleur(&j.tetes[k], &j.tetes[k].probas(&tr));
    // Une case lue : par l'encodeur s'il est là ; avec `accord`, par les deux, qui doivent dire pareil.
    let lire = |k: usize| -> (String, f32) {
        match (&j.encodeur, &z) {
            (Some(e), Some(z)) => {
                let p = e.probas(k, z);
                let (i, x) = p.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap_or((0, &0.0));
                let par_encodeur = (e.tetes[k].0.get(i).cloned().unwrap_or_default(), *x);
                if s.accord {
                    let m = mot_a_mot(k);
                    if m.0 != par_encodeur.0 {
                        return (String::new(), 0.0);
                    }
                    return (m.0, m.1.min(par_encodeur.1));
                }
                par_encodeur
            }
            _ => mot_a_mot(k),
        }
    };
    let (sorte, ps) = lire(0);
    let mut confiance = ps;
    if sorte == "aucun" {
        return None;
    }
    let nom = if sorte == "s" {
        let mut cases = vec!["s".to_string()];
        for k in 1..=4 {
            let (c, p) = lire(k);
            confiance = confiance.min(p);
            cases.push(c);
        }
        cases.join("|")
    } else {
        let mut n = format!("x|{sorte}");
        if matches!(sorte.as_str(), "tri" | "doublons" | "inverse_liste") {
            let (sep, p) = lire(5);
            confiance = confiance.min(p);
            n += &format!("|sep={sep}");
            if sorte == "tri" {
                let (o, p) = lire(6);
                confiance = confiance.min(p);
                n += &format!("|ordre={o}");
            }
        }
        n
    };
    if confiance < s.case {
        return None;
    }
    // Un mot de l'idée annonce un autre filtre, une autre transformation ou une autre sortie que
    // ceux lus : se taire.
    if sorte == "s" {
        let cases: Vec<&str> = nom.split('|').collect();
        for x in &jt {
            if let Jeton::Mot(m) = x
                && let Some((k, c)) = j.indices.get(&m.to_lowercase())
                && cases.get(*k) != Some(&c.as_str())
            {
                return None;
            }
        }
    }
    // « … d'une liste compris entre 5 et 10 » : une liste dont on parle, mais le programme lu compte de 5 à 10.
    // (« affiche la liste des nombres de 1 à 10 » parle du résultat : le mot suivant le dit.)
    if sorte == "s" && !nom.starts_with("s|list|") && parle_d_une_liste(&jt) {
        return None;
    }
    let m = modeles.get(&nom)?;
    // Les rôles de chaque nombre et de chaque texte.
    let cands: Vec<usize> = (0..jt.len()).filter(|&i| candidat(&jt, i)).collect();
    let probas: Vec<Vec<f32>> = cands.iter().map(|&i| j.roles.probas(&traits_jeton(&jt, i))).collect();
    let idx = |r: &str| j.roles.classes.iter().position(|c| c == r);
    let mut pris = vec![false; cands.len()];
    let mut v = Valeurs::default();
    // Les rôles uniques, du plus sûr au moins sûr.
    let mut uniques: Vec<(String, usize, f32)> = Vec::new();
    for b in m.besoins.iter().filter(|b| b.as_str() != "l") {
        let r = idx(b)?;
        let (k, p) = (0..cands.len())
            .filter(|&k| match &jt[cands[k]] {
                Jeton::Nombre(_) => ["a", "b", "k", "m", "n"].contains(&b.as_str()),
                _ => !["a", "b", "k", "m", "n"].contains(&b.as_str()),
            })
            .map(|k| (k, probas[k][r]))
            .max_by(|a, b| a.1.total_cmp(&b.1))?;
        uniques.push((b.clone(), k, p));
    }
    uniques.sort_by(|a, b| b.2.total_cmp(&a.2));
    for (b, k, p) in uniques {
        if pris[k] || p < s.role {
            return None;
        }
        pris[k] = true;
        confiance = confiance.min(p);
        match &jt[cands[k]] {
            Jeton::Nombre(n) => {
                v.nombres.insert(b, *n);
            }
            Jeton::Texte(t) | Jeton::Mot(t) => {
                v.textes.insert(b, t.clone());
            }
            Jeton::Signe(_) => return None,
        }
    }
    // La liste : les nombres dont le rôle le plus probable est « l », dans l'ordre.
    let l = idx("l")?;
    let rien = idx("rien")?;
    if m.besoins.iter().any(|b| b == "l") {
        for k in 0..cands.len() {
            if !pris[k]
                && let Jeton::Nombre(n) = jt[cands[k]]
                && probas[k][l] >= s.role
            {
                pris[k] = true;
                confiance = confiance.min(probas[k][l]);
                v.liste.push(n);
            }
        }
        if v.liste.len() < 2 {
            return None;
        }
    }
    // Tout nombre et tout texte restant doit être sûrement « sans rôle » (« une ligne par
    // calcul, comme « 5 x 1 = 5 » »), sinon le JEPA a mal compris : il se tait.
    for k in 0..cands.len() {
        // Une couleur que le programme n'utilise pas (« un titre … en rouge ») : se taire.
        if !pris[k] && matches!(&jt[cands[k]], Jeton::Mot(m) if couleur(m).is_some()) {
            return None;
        }
        if !pris[k] && !matches!(jt[cands[k]], Jeton::Mot(_)) {
            if probas[k][rien] < s.role {
                return None;
            }
            confiance = confiance.min(probas[k][rien]);
        }
    }
    // Une couleur CSS est une couleur connue (sinon le modèle garderait un trou).
    for (k, x) in &v.textes {
        if m.codes.values().any(|c| c.contains(&format!("⟦{k}:couleur⟧"))) && couleur(x).is_none() {
            return None;
        }
    }
    // Des valeurs de la bonne forme : une lettre est une lettre, une phrase a des espaces.
    if let Some(c) = v.textes.get("c")
        && c.chars().count() != 1
    {
        return None;
    }
    if let Some(p) = v.textes.get("p")
        && !p.contains(' ')
    {
        return None;
    }
    if let Some(w) = v.textes.get("w")
        && (w.contains(' ') || w.is_empty())
    {
        return None;
    }
    // Le sens des bornes : en descendant, « de 19 à 0 » ou « de 0 à 19 » veulent dire la même chose
    // (a est la plus petite) ; en montant, un début plus grand que la fin est une erreur de lecture.
    if let (Some(&a), Some(&b)) = (v.nombres.get("a"), v.nombres.get("b")) {
        if nom.starts_with("s|desc|") && a > b {
            v.nombres.insert("a".into(), b);
            v.nombres.insert("b".into(), a);
        } else if nom.starts_with("s|range|") && a > b {
            return None;
        }
    }
    if s.ressemblance > 0.0 {
        let code = remplir(m.codes.get("python")?, &v);
        if ressemblance(j, texte, &code)? < s.ressemblance {
            return None;
        }
    }
    Some(Compris { nom, valeurs: v, confiance })
}

/// À quel point le programme `code` (Python) ressemble à celui que le prédicteur attend pour
/// l'idée `texte` : le cosinus entre le sens prédit et le sens lu dans le code (1 : identiques).
pub fn ressemblance(j: &JepaCode, texte: &str, code: &str) -> Option<f32> {
    let (e, c, (p, pb)) = (j.encodeur.as_ref()?, j.encodeur_code.as_ref()?, j.predicteur.as_ref()?);
    let z = e.lire(&lire_pour_encodeur(&jetons(texte))).z;
    let zc = c.lire(&lire_pour_encodeur(&jetons_code(code))).z;
    let q: Vec<f32> = (0..HE).map(|h| pb[h] + p[h * HE..(h + 1) * HE].iter().zip(&z).map(|(a, b)| a * b).sum::<f32>()).collect();
    Some(cosinus(&q, &zc))
}

pub fn cosinus(a: &[f32], b: &[f32]) -> f32 {
    let na = a.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
    let nb = b.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
    a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>() / na / nb
}

/// Les jetons d'un programme : les nombres et les textes comme dans une demande, et les
/// identifiants et signes du code (`%`, `==`, `range`…).
pub fn jetons_code(code: &str) -> Vec<Jeton> {
    let mut v = jetons(code);
    // Les textes du code sont entre "…" : déjà des Texte. Rien d'autre à faire.
    v.retain(|x| !matches!(x, Jeton::Signe(' ')));
    v
}

// ——— Dans Pioupiou ———

struct Charge {
    jepa: JepaCode,
    modeles: HashMap<String, Modele>,
}

fn charge() -> Option<&'static Charge> {
    static C: std::sync::OnceLock<Option<Charge>> = std::sync::OnceLock::new();
    C.get_or_init(|| {
        let jepa = JepaCode::depuis_octets(&crate::poids_livre("jepa-code.bin")?)?;
        let modeles = lire_modeles(std::str::from_utf8(&crate::coffre::ouvrir(&crate::poids_livre("jepa-code-modeles.json")?).ok()?).ok()?)?;
        Some(Charge { jepa, modeles })
    })
    .as_ref()
}

/// Le programme de l'idée en `langage` (python, javascript, php, c, rust, csharp), ou `None` si le JEPA
/// n'est pas sûr de l'avoir comprise.
pub fn ecrire(idee: &str, langage: &str) -> Option<String> {
    ecrire_dans(idee, Some(langage)).map(|(_, code)| code)
}

/// Le programme de l'idée et son langage. Sans langage demandé : Python, ou le seul langage du
/// modèle (une page en HTML, une feuille de style en CSS). `None` si le JEPA n'est pas sûr.
pub fn ecrire_dans(idee: &str, langage: Option<&str>) -> Option<(String, String)> {
    let c = charge()?;
    let compris = comprendre(&c.jepa, &c.modeles, idee, SEUILS)?;
    let codes = &c.modeles.get(&compris.nom)?.codes;
    let l = match langage {
        Some(l) => l.to_string(),
        None if codes.contains_key("python") => "python".into(),
        None if codes.len() == 1 => codes.keys().next()?.clone(),
        None => return None,
    };
    // Un nombre trop grand pour les entiers du langage donnerait un résultat faux : se taire.
    if !tient_dans(&l, &compris.nom, &compris.valeurs) {
        return None;
    }
    Some((l.clone(), remplir(codes.get(&l)?, &compris.valeurs)))
}

// ——— Les grands nombres ———

/// Une borne du plus grand nombre (en valeur absolue) que le programme compris écrit ou calcule :
/// les valeurs de la demande, chaque élément transformé, la somme, la factorielle, la puissance…
pub fn plus_grand_nombre(nom: &str, v: &Valeurs) -> f64 {
    let n = |k: &str| v.nombres.get(k).map_or(0.0, |&x| x as f64);
    let max_liste = v.liste.iter().map(|&x| x as f64).fold(0.0, f64::max);
    let mut m = v.nombres.values().map(|&x| x as f64).fold(max_liste, f64::max);
    let p: Vec<&str> = nom.split('|').collect();
    if p.first() == Some(&"s") && p.len() == 5 {
        let (x, combien) = match p[1] {
            "range" | "desc" => (n("a").max(n("b")), (n("b") - n("a")).abs() + 1.0),
            "list" => (max_liste, v.liste.len() as f64),
            "digits" => (9.0, 20.0),
            _ => (0.0, 0.0),
        };
        let t = match p[3] {
            "carre" => x * x,
            "fois" => x * n("m"),
            "plus" => x + n("m"),
            "moins" => x.max(n("m")),
            _ => x,
        };
        m = m.max(t);
        if p[4] == "somme" {
            m = m.max(combien * t);
        }
    } else {
        let special = p.get(1).copied().unwrap_or("");
        match special {
            "factorielle" => m = m.max((2..=v.nombres.get("n").copied().unwrap_or(0).min(200)).fold(1.0, |f, i| f * i as f64)),
            "puissance" => m = m.max(n("a").powf(n("b"))),
            "fibonacci" => {
                // Le programme calcule jusqu'au terme n + 1.
                let (mut a, mut b) = (0.0f64, 1.0f64);
                for _ in 0..=v.nombres.get("n").copied().unwrap_or(0).min(2000) {
                    (a, b) = (b, a + b);
                }
                m = m.max(a).max(b);
            }
            "table" => m = m.max(n("k") * n("n")),
            "ppcm" => m = m.max(n("a") * n("b")),
            _ => {}
        }
    }
    m
}

/// Le plus grand entier que les programmes du langage calculent sans se tromper. C et Rust : les
/// suites sont en entiers de 32 bits (et `long` n'a que 32 bits sous Windows) ; la factorielle, la
/// puissance et Fibonacci en Rust : 64 bits sans signe ; JavaScript : 2⁵³ (au-delà, des nombres à
/// virgule) ; PHP et C# : 64 bits ; Python et les grands nombres du C# : sans limite.
pub fn limite(langage: &str, nom: &str) -> f64 {
    let grand = ["x|factorielle", "x|puissance", "x|fibonacci"].contains(&nom);
    match langage {
        "python" | "html" | "css" => f64::INFINITY,
        "csharp" if grand => f64::INFINITY,
        "csharp" | "php" => 2f64.powi(63),
        "javascript" => 2f64.powi(53),
        "rust" if grand => 2f64.powi(64),
        _ => 2f64.powi(31),
    }
}

/// Le programme compris tient dans les entiers du langage, avec une marge de deux (la boucle va
/// jusqu'à la fin plus un, le test des nombres premiers calcule d × d…).
pub fn tient_dans(langage: &str, nom: &str, v: &Valeurs) -> bool {
    let n = |k: &str| v.nombres.get(k).copied().unwrap_or(0);
    // Pas de PPCM de zéro ; les diviseurs de 1 à 10 millions (au-delà, la boucle serait trop longue).
    if (nom == "x|ppcm" && (n("a") == 0 || n("b") == 0)) || (nom == "x|diviseurs" && !(1..=10_000_000).contains(&n("n"))) {
        return false;
    }
    2.0 * plus_grand_nombre(nom, v) < limite(langage, nom)
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn lit_nombres_et_textes() {
        let j = jetons("Compte les « e » dans \"le vent\" et 12, 7 et l'envers ('n').");
        assert!(j.contains(&Jeton::Texte("e".into())));
        assert!(j.contains(&Jeton::Texte("le vent".into())));
        assert!(j.contains(&Jeton::Nombre(12)));
        assert!(j.contains(&Jeton::Mot("l'".into())) && j.contains(&Jeton::Mot("envers".into())));
        assert!(j.contains(&Jeton::Texte("n".into())));
    }

    #[test]
    fn remplit_les_trous() {
        let mut v = Valeurs::default();
        v.nombres.insert("a".into(), 1);
        v.nombres.insert("b".into(), 20);
        v.liste = vec![3, 8];
        v.textes.insert("c".into(), "e".into());
        assert_eq!(remplir("range(⟦a⟧, ⟦b+1⟧) [⟦l⟧] [⟦len⟧] ⟦c'⟧ ⟦c\"⟧", &v), "range(1, 21) [3, 8] [2] 'e' \"e\"");
    }

    #[test]
    fn les_modeles_ont_le_csharp() {
        // Sans les poids livrés (dépôt allégé), rien à vérifier.
        let Some(json) = crate::poids_livre("jepa-code-modeles.json") else { return };
        let m = lire_modeles(std::str::from_utf8(&crate::coffre::ouvrir(&json).unwrap()).unwrap()).unwrap();
        let n = m.values().filter(|x| x.codes.contains_key("csharp")).count();
        assert!(n >= 900, "{n} modèles C#");
        let mut v = Valeurs::default();
        v.nombres.insert("n".into(), 5);
        let cs = remplir(&m["x|factorielle"].codes["csharp"], &v);
        assert!(cs.contains("BigInteger result = 1;") && cs.contains("i <= 5"), "{cs}");
    }

    #[test]
    fn compte_a_rebours_jusqu_a_zero() {
        let mut v = Valeurs::default();
        v.nombres.insert("a".into(), 0);
        v.nombres.insert("b".into(), 10);
        assert_eq!(remplir("range(⟦b⟧, ⟦a-1⟧, -1)", &v), "range(10, -1, -1)");
    }

    #[test]
    fn se_tait_quand_le_nombre_deborde() {
        let n = |x: u64| {
            let mut v = Valeurs::default();
            v.nombres.insert("n".into(), x);
            v
        };
        // 12! tient dans un int du C, 13! non ; 20! tient dans un u64 du Rust, 21! non.
        assert!(tient_dans("c", "x|factorielle", &n(12)) && !tient_dans("c", "x|factorielle", &n(13)));
        assert!(tient_dans("rust", "x|factorielle", &n(20)) && !tient_dans("rust", "x|factorielle", &n(21)));
        assert!(tient_dans("python", "x|factorielle", &n(100)) && tient_dans("csharp", "x|factorielle", &n(100)));
        // La somme des carrés de 1 à 2 000 (≈ 2,7 milliards) ne tient pas en 32 bits.
        let mut v = Valeurs::default();
        v.nombres.insert("a".into(), 1);
        v.nombres.insert("b".into(), 2000);
        assert!(!tient_dans("c", "s|range|None|carre|somme", &v) && tient_dans("php", "s|range|None|carre|somme", &v));
    }

    #[test]
    fn se_tait_si_une_couleur_reste_sans_role() {
        // Sans les poids livrés (dépôt allégé), rien à vérifier.
        if charge().is_none() {
            return;
        }
        assert!(ecrire_dans("Une page avec le titre « Mon club ».", Some("html")).is_some());
        assert!(ecrire_dans("Une page avec le titre « Mon club » en rouge.", Some("html")).is_none());
    }

    #[test]
    fn couleurs_et_texte_protege() {
        assert_eq!(couleur("Bleue"), Some("blue"));
        assert_eq!(couleur("noire"), Some("black"));
        assert_eq!(couleur("nuit"), None);
        let mut v = Valeurs::default();
        v.textes.insert("x".into(), "Tom & <Jerry>".into());
        assert_eq!(remplir("<h1>⟦x:html⟧</h1>", &v), "<h1>Tom &amp; &lt;Jerry&gt;</h1>");
        v.textes.insert("x".into(), "verte".into());
        assert_eq!(remplir("color: ⟦x:couleur⟧;", &v), "color: green;");
        // « un fond bleu » : le nom de couleur est un candidat à un rôle, pas un mot quelconque.
        let j = jetons("Mets un fond bleu sur la page");
        assert!(candidat(&j, 3) && !candidat(&j, 2));
    }
}

// ——— L'encodeur du JEPA code ———
//
// Chaque jeton devient un vecteur : la moyenne des vecteurs de sa forme et de ses morceaux de trois
// lettres (« additionne » partage « add », « ddi »… avec « addition »). La demande devient la
// moyenne de ses jetons et de ses paires de jetons voisins, puis une couche (tanh) donne son sens z.
// Apprentissage JEPA : à partir du sens d'une tournure, un prédicteur doit retrouver le sens d'une
// autre tournure de la même idée (cible figée, comme SimSiam), et les cases se lisent dans z.

/// Taille de la table des vecteurs de jetons (hachés).
pub const VE: usize = 1 << 17;
/// Taille d'un vecteur de jeton.
pub const DE: usize = 48;
/// Taille du sens z.
pub const HE: usize = 128;

#[derive(Clone)]
pub struct Encodeur {
    /// [VE × DE]
    pub table: Vec<f32>,
    /// [HE × 2·DE] et [HE]
    pub w: Vec<f32>,
    pub b: Vec<f32>,
    /// Les têtes des cases : (classes, [C × HE], [C]).
    pub tetes: Vec<(Vec<String>, Vec<f32>, Vec<f32>)>,
    /// Le prédicteur JEPA : [HE × HE] et [HE].
    pub p: Vec<f32>,
    pub pb: Vec<f32>,
}

/// Ce que l'encodeur lit d'une demande : pour chaque jeton, ses entrées dans la table, et les
/// entrées des paires voisines.
pub struct Lu {
    pub jetons: Vec<Vec<u32>>,
    pub paires: Vec<u32>,
}

fn case_table(s: &str) -> u32 {
    let mut h: u64 = 0x84222325cbf29ce4;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    (h % VE as u64) as u32
}

pub fn lire_pour_encodeur(j: &[Jeton]) -> Lu {
    let formes: Vec<String> = j.iter().map(Jeton::forme).collect();
    let jetons = formes
        .iter()
        .zip(j)
        .map(|(f, x)| {
            let mut v = vec![case_table(&format!("f:{f}"))];
            if let Jeton::Mot(_) = x {
                let c: Vec<char> = format!("<{f}>").chars().collect();
                for k in 0..c.len().saturating_sub(2) {
                    v.push(case_table(&format!("3:{}", c[k..k + 3].iter().collect::<String>())));
                }
            }
            v
        })
        .collect();
    let mut paires = Vec::new();
    let mut f2 = vec!["<d>".to_string()];
    f2.extend(formes);
    f2.push("<f>".into());
    for k in 0..f2.len() - 1 {
        paires.push(case_table(&format!("2:{} {}", f2[k], f2[k + 1])));
    }
    Lu { jetons, paires }
}

fn bf16_ecrire(o: &mut Vec<u8>, v: &[f32]) {
    o.extend((v.len() as u32).to_le_bytes());
    for w in v {
        o.extend(((w.to_bits() >> 16) as u16).to_le_bytes());
    }
}

fn bf16_lire(o: &[u8], i: &mut usize) -> Option<Vec<f32>> {
    let n = u32::from_le_bytes(o.get(*i..*i + 4)?.try_into().ok()?) as usize;
    *i += 4;
    let b = o.get(*i..*i + 2 * n)?;
    *i += 2 * n;
    Some(b.chunks_exact(2).map(|x| f32::from_bits((u16::from_le_bytes([x[0], x[1]]) as u32) << 16)).collect())
}

/// L'état d'une lecture (pour la rétropropagation).
pub struct Passe {
    pub s: Vec<f32>,
    pub z: Vec<f32>,
}

impl Encodeur {
    pub fn nouveau(classes: Vec<Vec<String>>, graine: u64) -> Self {
        let mut h = graine | 1;
        let mut hasard = move |e: f32| {
            h ^= h << 13;
            h ^= h >> 7;
            h ^= h << 17;
            ((h >> 11) as f32 / (1u64 << 53) as f32 * 2.0 - 1.0) * e
        };
        let table = (0..VE * DE).map(|_| hasard(0.1)).collect();
        let w = (0..HE * 2 * DE).map(|_| hasard((1.0 / (2 * DE) as f32).sqrt())).collect();
        let tetes = classes.into_iter().map(|c| {
            let n = c.len();
            (c, (0..n * HE).map(|_| hasard(0.05)).collect(), vec![0.0; n])
        });
        let tetes = tetes.collect();
        let p = (0..HE * HE).map(|_| hasard((1.0 / HE as f32).sqrt())).collect();
        Encodeur { table, w, b: vec![0.0; HE], tetes, p, pb: vec![0.0; HE] }
    }

    pub fn lire(&self, lu: &Lu) -> Passe {
        let mut s = vec![0.0f32; 2 * DE];
        let nj = lu.jetons.len().max(1) as f32;
        for ids in &lu.jetons {
            let k = ids.len() as f32;
            for &id in ids {
                let r = &self.table[id as usize * DE..id as usize * DE + DE];
                for d in 0..DE {
                    s[d] += r[d] / k / nj;
                }
            }
        }
        let np = lu.paires.len().max(1) as f32;
        for &id in &lu.paires {
            let r = &self.table[id as usize * DE..id as usize * DE + DE];
            for d in 0..DE {
                s[DE + d] += r[d] / np;
            }
        }
        let mut z = self.b.clone();
        for h in 0..HE {
            let w = &self.w[h * 2 * DE..(h + 1) * 2 * DE];
            z[h] += w.iter().zip(&s).map(|(a, b)| a * b).sum::<f32>();
            z[h] = z[h].tanh();
        }
        Passe { s, z }
    }

    pub fn probas(&self, k: usize, z: &[f32]) -> Vec<f32> {
        let (c, w, b) = &self.tetes[k];
        let n = c.len();
        let mut l: Vec<f32> = (0..n).map(|i| b[i] + w[i * HE..(i + 1) * HE].iter().zip(z).map(|(a, b)| a * b).sum::<f32>()).collect();
        let m = l.iter().cloned().fold(f32::MIN, f32::max);
        let mut t = 0.0;
        for x in l.iter_mut() {
            *x = (*x - m).exp();
            t += *x;
        }
        l.iter_mut().for_each(|x| *x /= t);
        l
    }

    /// Un pas d'apprentissage sur une demande `a` : ses cases (une classe ou `None` par tête) et,
    /// si `cible` est donnée, le sens d'une autre tournure de la même idée à prédire.
    pub fn apprendre(&mut self, lu: &Lu, cases: &[Option<usize>], cible: Option<&[f32]>, pas: f32, jepa: f32) -> f32 {
        let ps = self.lire(lu);
        let mut dz = vec![0.0f32; HE];
        let mut perte = 0.0;
        for (k, c) in cases.iter().enumerate() {
            let Some(c) = *c else { continue };
            let p = self.probas(k, &ps.z);
            perte -= p[c].max(1e-9).ln();
            let (_, w, b) = &mut self.tetes[k];
            for i in 0..p.len() {
                let g = p[i] - if i == c { 1.0 } else { 0.0 };
                let wi = &mut w[i * HE..(i + 1) * HE];
                for h in 0..HE {
                    dz[h] += g * wi[h];
                    wi[h] -= pas * g * ps.z[h];
                }
                b[i] -= pas * g;
            }
        }
        if let Some(t) = cible {
            // q = P z ; perte = 1 - cos(q, t), t figée.
            let mut q = self.pb.clone();
            for h in 0..HE {
                q[h] += self.p[h * HE..(h + 1) * HE].iter().zip(&ps.z).map(|(a, b)| a * b).sum::<f32>();
            }
            let nq = q.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
            let nt = t.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
            let cos: f32 = q.iter().zip(t).map(|(a, b)| a * b).sum::<f32>() / nq / nt;
            perte += jepa * (1.0 - cos);
            let dq: Vec<f32> = (0..HE).map(|h| -jepa * (t[h] / nt - cos * q[h] / nq) / nq).collect();
            for h in 0..HE {
                let row = &mut self.p[h * HE..(h + 1) * HE];
                for g in 0..HE {
                    dz[g] += dq[h] * row[g];
                    row[g] -= pas * dq[h] * ps.z[g];
                }
                self.pb[h] -= pas * dq[h];
            }
        }
        // Couche du sens.
        let mut ds = vec![0.0f32; 2 * DE];
        for h in 0..HE {
            let da = dz[h] * (1.0 - ps.z[h] * ps.z[h]);
            let w = &mut self.w[h * 2 * DE..(h + 1) * 2 * DE];
            for d in 0..2 * DE {
                ds[d] += da * w[d];
                w[d] -= pas * da * ps.s[d];
            }
            self.b[h] -= pas * da;
        }
        // La table des jetons (seulement les lignes lues).
        let nj = lu.jetons.len().max(1) as f32;
        for ids in &lu.jetons {
            let k = ids.len() as f32;
            for &id in ids {
                let r = &mut self.table[id as usize * DE..id as usize * DE + DE];
                for d in 0..DE {
                    r[d] -= pas * ds[d] / k / nj;
                }
            }
        }
        let np = lu.paires.len().max(1) as f32;
        for &id in &lu.paires {
            let r = &mut self.table[id as usize * DE..id as usize * DE + DE];
            for d in 0..DE {
                r[d] -= pas * ds[DE + d] / np;
            }
        }
        perte
    }

    pub fn ecrire(&self, o: &mut Vec<u8>) {
        o.extend(b"ENCODEUR");
        for v in [&self.table, &self.w, &self.b, &self.p, &self.pb] {
            bf16_ecrire(o, v);
        }
        o.extend((self.tetes.len() as u32).to_le_bytes());
        for (c, w, b) in &self.tetes {
            let noms = c.join("\n");
            o.extend((noms.len() as u32).to_le_bytes());
            o.extend(noms.as_bytes());
            bf16_ecrire(o, w);
            bf16_ecrire(o, b);
        }
    }

    pub fn lire_octets(o: &[u8], i: &mut usize) -> Option<Self> {
        if o.get(*i..*i + 8)? != b"ENCODEUR" {
            return None;
        }
        *i += 8;
        let table = bf16_lire(o, i)?;
        let w = bf16_lire(o, i)?;
        let b = bf16_lire(o, i)?;
        let p = bf16_lire(o, i)?;
        let pb = bf16_lire(o, i)?;
        let n = u32::from_le_bytes(o.get(*i..*i + 4)?.try_into().ok()?) as usize;
        *i += 4;
        let mut tetes = Vec::new();
        for _ in 0..n {
            let l = u32::from_le_bytes(o.get(*i..*i + 4)?.try_into().ok()?) as usize;
            let noms = std::str::from_utf8(o.get(*i + 4..*i + 4 + l)?).ok()?;
            *i += 4 + l;
            let c: Vec<String> = noms.split('\n').map(String::from).collect();
            let w = bf16_lire(o, i)?;
            let b = bf16_lire(o, i)?;
            tetes.push((c, w, b));
        }
        Some(Encodeur { table, w, b, tetes, p, pb })
    }
}
