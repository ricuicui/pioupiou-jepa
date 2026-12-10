// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Un petit monde décrit par des règles (cubes à empiler, colis à livrer, caisses à ranger…) :
//! Pioupiou lit l'état de départ, les actions et le but écrits en anglais (format PlanBench),
//! puis vérifie un plan, dit l'état après un plan ou écrit lui-même le plan le plus court.
//! Tout est calculé exactement (simulation et recherche en largeur) : il ne devine rien, et
//! se tait s'il ne reconnaît pas le monde ou une phrase.

use std::collections::{BTreeSet, HashMap};

/// Une action générale : son nom, son nombre d'objets, ses conditions, ce qu'elle rend vrai
/// et ce qu'elle rend faux (chaque fait : prédicat et numéros des objets de l'action).
#[derive(Clone, Debug)]
struct Schema {
    nom: String,
    n: usize,
    pre: Vec<(String, Vec<usize>)>,
    ajout: Vec<(String, Vec<usize>)>,
    retrait: Vec<(String, Vec<usize>)>,
}

fn s(nom: &str, n: usize, pre: &[(&str, &[usize])], ajout: &[(&str, &[usize])], retrait: &[(&str, &[usize])]) -> Schema {
    let v = |l: &[(&str, &[usize])]| l.iter().map(|(p, a)| (p.to_string(), a.to_vec())).collect();
    Schema { nom: nom.into(), n, pre: v(pre), ajout: v(ajout), retrait: v(retrait) }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Sorte {
    Cubes,
    Mystere,
    Logistique,
    Depots,
    Libre,
}

/// Les couleurs des cubes et leurs lettres (convention PlanBench).
const COULEURS: [(&str, &str); 12] = [
    ("red", "a"),
    ("blue", "b"),
    ("orange", "c"),
    ("yellow", "d"),
    ("white", "e"),
    ("magenta", "f"),
    ("black", "g"),
    ("cyan", "h"),
    ("green", "i"),
    ("violet", "j"),
    ("silver", "k"),
    ("gold", "l"),
];

fn lettre(couleur: &str) -> Option<String> {
    COULEURS.iter().find(|(c, _)| *c == couleur).map(|(_, l)| l.to_string())
}

fn couleur(l: &str) -> String {
    COULEURS.iter().find(|(_, x)| *x == l).map_or(l, |(c, _)| c).to_string()
}

fn schemas(sorte: Sorte) -> Vec<Schema> {
    match sorte {
        Sorte::Cubes => vec![
            s("pick-up", 1, &[("clear", &[0]), ("ontable", &[0]), ("handempty", &[])], &[("holding", &[0])], &[("ontable", &[0]), ("clear", &[0]), ("handempty", &[])]),
            s("put-down", 1, &[("holding", &[0])], &[("clear", &[0]), ("handempty", &[]), ("ontable", &[0])], &[("holding", &[0])]),
            s("stack", 2, &[("holding", &[0]), ("clear", &[1])], &[("handempty", &[]), ("clear", &[0]), ("on", &[0, 1])], &[("holding", &[0]), ("clear", &[1])]),
            s("unstack", 2, &[("on", &[0, 1]), ("clear", &[0]), ("handempty", &[])], &[("holding", &[0]), ("clear", &[1])], &[("on", &[0, 1]), ("clear", &[0]), ("handempty", &[])]),
        ],
        Sorte::Mystere => vec![
            s("attack", 1, &[("province", &[0]), ("planet", &[0]), ("harmony", &[])], &[("pain", &[0])], &[("province", &[0]), ("planet", &[0]), ("harmony", &[])]),
            s("succumb", 1, &[("pain", &[0])], &[("province", &[0]), ("planet", &[0]), ("harmony", &[])], &[("pain", &[0])]),
            s("overcome", 2, &[("province", &[1]), ("pain", &[0])], &[("harmony", &[]), ("province", &[0]), ("craves", &[0, 1])], &[("province", &[1]), ("pain", &[0])]),
            s("feast", 2, &[("craves", &[0, 1]), ("province", &[0]), ("harmony", &[])], &[("pain", &[0]), ("province", &[1])], &[("craves", &[0, 1]), ("province", &[0]), ("harmony", &[])]),
        ],
        Sorte::Logistique => vec![
            s("load-truck", 3, &[("obj", &[0]), ("truck", &[1]), ("location", &[2]), ("at", &[1, 2]), ("at", &[0, 2])], &[("in", &[0, 1])], &[("at", &[0, 2])]),
            s("load-airplane", 3, &[("obj", &[0]), ("airplane", &[1]), ("location", &[2]), ("at", &[0, 2]), ("at", &[1, 2])], &[("in", &[0, 1])], &[("at", &[0, 2])]),
            s("unload-truck", 3, &[("obj", &[0]), ("truck", &[1]), ("location", &[2]), ("at", &[1, 2]), ("in", &[0, 1])], &[("at", &[0, 2])], &[("in", &[0, 1])]),
            s("unload-airplane", 3, &[("obj", &[0]), ("airplane", &[1]), ("location", &[2]), ("in", &[0, 1]), ("at", &[1, 2])], &[("at", &[0, 2])], &[("in", &[0, 1])]),
            s("drive-truck", 4, &[("truck", &[0]), ("location", &[1]), ("location", &[2]), ("city", &[3]), ("at", &[0, 1]), ("in-city", &[1, 3]), ("in-city", &[2, 3])], &[("at", &[0, 2])], &[("at", &[0, 1])]),
            s("fly-airplane", 3, &[("airplane", &[0]), ("airport", &[1]), ("airport", &[2]), ("at", &[0, 1])], &[("at", &[0, 2])], &[("at", &[0, 1])]),
        ],
        Sorte::Depots => vec![
            s("drive", 3, &[("truck", &[0]), ("place", &[1]), ("place", &[2]), ("at", &[0, 1])], &[("at", &[0, 2])], &[("at", &[0, 1])]),
            s(
                "lift",
                4,
                &[("hoist", &[0]), ("crate", &[1]), ("surface", &[2]), ("place", &[3]), ("at", &[0, 3]), ("available", &[0]), ("at", &[1, 3]), ("on", &[1, 2]), ("clear", &[1])],
                &[("lifting", &[0, 1]), ("clear", &[2])],
                &[("at", &[1, 3]), ("clear", &[1]), ("available", &[0]), ("on", &[1, 2])],
            ),
            s(
                "drop",
                4,
                &[("hoist", &[0]), ("crate", &[1]), ("surface", &[2]), ("place", &[3]), ("at", &[0, 3]), ("at", &[2, 3]), ("clear", &[2]), ("lifting", &[0, 1])],
                &[("available", &[0]), ("at", &[1, 3]), ("clear", &[1]), ("on", &[1, 2])],
                &[("lifting", &[0, 1]), ("clear", &[2])],
            ),
            s(
                "load",
                4,
                &[("hoist", &[0]), ("crate", &[1]), ("truck", &[2]), ("place", &[3]), ("at", &[0, 3]), ("at", &[2, 3]), ("lifting", &[0, 1])],
                &[("in", &[1, 2]), ("available", &[0])],
                &[("lifting", &[0, 1])],
            ),
            s(
                "unload",
                4,
                &[("hoist", &[0]), ("crate", &[1]), ("truck", &[2]), ("place", &[3]), ("at", &[0, 3]), ("at", &[2, 3]), ("available", &[0]), ("in", &[1, 2])],
                &[("lifting", &[0, 1])],
                &[("in", &[1, 2]), ("available", &[0])],
            ),
        ],
        Sorte::Libre => Vec::new(),
    }
}

/// Le monde reconnu d'après les premières lignes.
fn sorte(texte: &str) -> Option<Sorte> {
    let debut = texte.trim_start();
    if debut.starts_with("I am playing with a set of blocks") {
        Some(Sorte::Cubes)
    } else if debut.starts_with("I have to plan logistics to transport packages") {
        Some(Sorte::Logistique)
    } else if debut.starts_with("I have to plan the logistics of transporting crates") {
        Some(Sorte::Depots)
    } else if debut.starts_with("I am playing with a set of objects") {
        let actions = texte.split("I have the following restrictions").next()?;
        if actions.contains("Attack object") && actions.contains("Feast object from another object") {
            Some(Sorte::Mystere)
        } else if actions.contains("object_0") {
            Some(Sorte::Libre)
        } else {
            None
        }
    } else {
        None
    }
}

/// Le monde « libre » : ses actions et ses règles écrites avec object_0, object_1…
fn schemas_libres(texte: &str) -> Option<Vec<Schema>> {
    let entete = texte.split("[STATEMENT]").next()?;
    let (actions, regles) = entete.split_once("I have the following restrictions on my actions:")?;
    let mut v: Vec<Schema> = Vec::new();
    for l in actions.lines().skip(1) {
        let l = l.trim().trim_end_matches('.');
        let mots: Vec<&str> = l.split_whitespace().collect();
        if mots.len() >= 2 && mots[1..].iter().all(|m| m.starts_with("object_")) {
            v.push(Schema { nom: mots[0].to_lowercase(), n: mots.len() - 1, pre: vec![], ajout: vec![], retrait: vec![] });
        }
    }
    if v.is_empty() {
        return None;
    }
    let faits = |liste: &str| -> Option<Vec<(String, Vec<usize>)>> {
        let mut r = Vec::new();
        for f in liste_de_faits(liste) {
            let mots: Vec<&str> = f.split_whitespace().collect();
            let pred = mots.first()?.to_string();
            let args: Option<Vec<usize>> = mots[1..].iter().map(|m| m.strip_prefix("object_").and_then(|n| n.parse().ok())).collect();
            r.push((pred, args?));
        }
        Some(r)
    };
    for l in regles.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(reste) = l.strip_prefix("To perform ") {
            let (nom, liste) = reste.split_once(" action, the following facts need to be true: ")?;
            v.iter_mut().find(|s| s.nom == nom.to_lowercase())?.pre = faits(liste)?;
        } else if let Some(reste) = l.strip_prefix("Once ") {
            let (nom, liste) = reste.split_once(" is performed the following facts will be ")?;
            let sc = v.iter_mut().find(|s| s.nom == nom.to_lowercase())?;
            if let Some(l) = liste.strip_prefix("true: ") {
                sc.ajout = faits(l)?;
            } else if let Some(l) = liste.strip_prefix("false: ") {
                sc.retrait = faits(l)?;
            } else {
                return None;
            }
        } else {
            return None;
        }
    }
    v.iter().all(|s| !s.pre.is_empty() && s.pre.iter().chain(&s.ajout).chain(&s.retrait).all(|(_, a)| a.iter().all(|&i| i < s.n))).then_some(v)
}

/// « a, b, c and d » → [a, b, c, d] (avec ou sans virgule avant « and »).
fn liste_de_faits(t: &str) -> Vec<String> {
    let t = t.trim().trim_end_matches('.').trim();
    t.split(", ").flat_map(|x| x.split(" and ")).map(|x| x.trim().trim_start_matches("and ").trim().to_string()).filter(|x| !x.is_empty()).collect()
}

/// Un nom d'objet de la logistique en nom court : package_3 → p3, location_1_1 → l1-1.
fn court_logistique(m: &str) -> Option<String> {
    for (long, c) in [("package_", "p"), ("truck_", "t"), ("airplane_", "a"), ("location_", "l"), ("city_", "c")] {
        if let Some(r) = m.strip_prefix(long) {
            return (!r.is_empty() && r.chars().all(|c| c.is_ascii_digit() || c == '_')).then(|| format!("{c}{}", r.replace('_', "-")));
        }
    }
    None
}

fn objet_libre(m: &str) -> Option<String> {
    m.strip_prefix("object_").filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())).map(|n| format!("o{n}"))
}

/// Un fait écrit en anglais → « prédicat arg arg ».
fn lire_fait(sorte: Sorte, f: &str) -> Option<String> {
    let f = f.trim().trim_end_matches('.');
    let m: Vec<&str> = f.split_whitespace().collect();
    match sorte {
        Sorte::Cubes => {
            let cube = |i: usize| -> Option<String> { (m.get(i + 2) == Some(&"block")).then_some(())?; lettre(m.get(i + 1)?) };
            match m.as_slice() {
                ["the", "hand", "is", "empty"] => Some("handempty".into()),
                ["the", "hand", "is", "currently", "holding", c, "block"] => Some(format!("holding {}", lettre(c)?)),
                ["the", _, "block", "is", "clear"] => Some(format!("clear {}", cube(0)?)),
                ["the", _, "block", "is", "on", "the", "table"] => Some(format!("ontable {}", cube(0)?)),
                ["the", _, "block", "is", "on", "top", "of", "the", _, "block"] => Some(format!("on {} {}", cube(0)?, cube(7)?)),
                _ => None,
            }
        }
        Sorte::Mystere => {
            let o = |x: &&str| (x.len() == 1 && x.chars().all(|c| c.is_ascii_lowercase())).then(|| x.to_string());
            match m.as_slice() {
                ["harmony"] => Some("harmony".into()),
                [p @ ("province" | "planet" | "pain"), "object", x] => Some(format!("{p} {}", o(x)?)),
                ["object", x, "craves", "object", y] => Some(format!("craves {} {}", o(x)?, o(y)?)),
                _ => None,
            }
        }
        Sorte::Logistique => {
            let c = |x: &&str| court_logistique(x);
            match m.as_slice() {
                [x, "is", "at", y] => Some(format!("at {} {}", c(x)?, c(y)?)),
                [x, "is", "in", y] if !y.starts_with("city") => Some(format!("in {} {}", c(x)?, c(y)?)),
                [x, "is", "an", "airport"] => Some(format!("airport {}", c(x)?)),
                [x, "is", "in", "the", "city", y] => Some(format!("in-city {} {}", c(x)?, c(y)?)),
                _ => None,
            }
        }
        Sorte::Depots => {
            let nom = |x: &&str| {
                let ok = ["crate", "pallet", "hoist", "truck", "depot", "distributor"].iter().any(|p| x.strip_prefix(p).is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())));
                ok.then(|| x.to_string())
            };
            match m.as_slice() {
                [x, "is", "at", y] => Some(format!("at {} {}", nom(x)?, nom(y)?)),
                [x, "is", "on", y] => Some(format!("on {} {}", nom(x)?, nom(y)?)),
                [x, "is", "in", y] => Some(format!("in {} {}", nom(x)?, nom(y)?)),
                [x, "is", "lifting", y] => Some(format!("lifting {} {}", nom(x)?, nom(y)?)),
                [x, "is", "available"] => Some(format!("available {}", nom(x)?)),
                [x, "is", "clear"] => Some(format!("clear {}", nom(x)?)),
                _ => None,
            }
        }
        Sorte::Libre => {
            let (p, args) = m.split_first()?;
            let a: Option<Vec<String>> = args.iter().map(|x| objet_libre(x)).collect();
            Some(std::iter::once(p.to_string()).chain(a?).collect::<Vec<_>>().join(" "))
        }
    }
}

/// Une action écrite en anglais → (nom, objets).
fn lire_action(sorte: Sorte, l: &str) -> Option<(String, Vec<String>)> {
    let l = l.trim().trim_end_matches('.').to_lowercase();
    let m: Vec<&str> = l.split_whitespace().collect();
    let v = |nom: &str, a: Vec<String>| Some((nom.to_string(), a));
    match sorte {
        Sorte::Cubes => match m.as_slice() {
            ["pick", "up", "the", c, "block"] => v("pick-up", vec![lettre(c)?]),
            ["put", "down", "the", c, "block"] => v("put-down", vec![lettre(c)?]),
            ["stack", "the", x, "block", "on", "top", "of", "the", y, "block"] => v("stack", vec![lettre(x)?, lettre(y)?]),
            ["unstack", "the", x, "block", "from", "on", "top", "of", "the", y, "block"] => v("unstack", vec![lettre(x)?, lettre(y)?]),
            _ => None,
        },
        Sorte::Mystere => {
            let o = |x: &&str| (x.len() == 1).then(|| x.to_string());
            match m.as_slice() {
                [a @ ("attack" | "succumb"), "object", x] => v(a, vec![o(x)?]),
                [a @ ("feast" | "overcome"), "object", x, "from", "object", y] => v(a, vec![o(x)?, o(y)?]),
                _ => None,
            }
        }
        Sorte::Logistique => {
            let c = |x: &&str| court_logistique(x);
            let vehicule = |x: &&str| if x.starts_with("truck") { "truck" } else { "airplane" };
            match m.as_slice() {
                ["load", p, "into", t, "at", l] => v(&format!("load-{}", vehicule(t)), vec![c(p)?, c(t)?, c(l)?]),
                ["unload", p, "from", t, "at", l] => v(&format!("unload-{}", vehicule(t)), vec![c(p)?, c(t)?, c(l)?]),
                ["drive", t, "from", a, "to", b, "in", ville] => v("drive-truck", vec![c(t)?, c(a)?, c(b)?, c(ville)?]),
                ["fly", t, "from", a, "to", b] => v("fly-airplane", vec![c(t)?, c(a)?, c(b)?]),
                _ => None,
            }
        }
        Sorte::Depots => match m.as_slice() {
            ["drive", t, "from", a, "to", b] => v("drive", vec![t.to_string(), a.to_string(), b.to_string()]),
            ["use", h, "to", "lift", c, "from", x, "at", p] => v("lift", vec![h.to_string(), c.to_string(), x.to_string(), p.to_string()]),
            ["use", h, "to", "drop", c, "to", x, "at", p] => v("drop", vec![h.to_string(), c.to_string(), x.to_string(), p.to_string()]),
            ["use", h, "to", "load", c, "into", t, "at", p] => v("load", vec![h.to_string(), c.to_string(), t.to_string(), p.to_string()]),
            ["use", h, "to", "unload", c, "from", t, "at", p] => v("unload", vec![h.to_string(), c.to_string(), t.to_string(), p.to_string()]),
            _ => None,
        },
        Sorte::Libre => {
            let (nom, args) = m.split_first()?;
            let a: Option<Vec<String>> = args.iter().map(|x| objet_libre(x)).collect();
            v(nom, a?)
        }
    }
}

/// Les faits toujours vrais d'un monde (types des objets), déduits des noms.
fn faits_fixes(sorte: Sorte, objets: &BTreeSet<String>) -> Vec<String> {
    let mut f = Vec::new();
    for o in objets {
        match sorte {
            Sorte::Logistique => {
                let t = match o.chars().next() {
                    Some('p') => "obj",
                    Some('t') => "truck",
                    Some('a') => "airplane",
                    Some('l') => "location",
                    Some('c') => "city",
                    _ => continue,
                };
                f.push(format!("{t} {o}"));
            }
            Sorte::Depots => {
                for (prefixe, types) in [("crate", &["crate", "surface"][..]), ("pallet", &["surface"][..]), ("hoist", &["hoist"][..]), ("truck", &["truck"][..]), ("depot", &["place"][..]), ("distributor", &["place"][..])] {
                    if o.starts_with(prefixe) {
                        f.extend(types.iter().map(|t| format!("{t} {o}")));
                    }
                }
            }
            _ => {}
        }
    }
    f
}

/// Le problème posé (le dernier « [STATEMENT] ») : le monde, l'état de départ, le but, et le
/// plan donné s'il y en a un.
struct Probleme {
    sorte: Sorte,
    schemas: Vec<Schema>,
    objets: Vec<String>,
    depart: BTreeSet<String>,
    but: Vec<String>,
    plan: Option<Vec<(String, Vec<String>)>>,
}

fn entre<'a>(t: &'a str, debut: &str, fin: &str) -> Option<&'a str> {
    let i = t.find(debut)? + debut.len();
    let j = t[i..].find(fin).map_or(t.len(), |j| i + j);
    Some(&t[i..j])
}

/// L'ordre dans lequel les actions sont essayées (il départage les plans aussi courts) :
/// objets à l'envers, actions du domaine à l'envers.
type Ordre = (bool, bool);

fn lire_probleme(texte: &str, ordre: Ordre) -> Option<Probleme> {
    let sorte = sorte(texte)?;
    let schemas = if sorte == Sorte::Libre { schemas_libres(texte)? } else { schemas(sorte) };
    let dernier = texte.rsplit("[STATEMENT]").next()?;
    let lire_liste = |t: &str| -> Option<Vec<String>> { liste_de_faits(t).iter().map(|f| lire_fait(sorte, f)).collect() };
    let depart: Vec<String> = lire_liste(entre(dernier, "As initial conditions I have that, ", "\n")?)?;
    let but = match entre(dernier, "My goal is to have that ", "\n") {
        Some(b) => lire_liste(b)?,
        None => Vec::new(),
    };
    let lignes_plan = entre(dernier, "[PLAN]", "[PLAN END]").or_else(|| entre(dernier, "[ACTION SEQUENCE]", "[ACTION SEQUENCE END]"));
    let plan = match lignes_plan {
        Some(p) if p.contains('\n') && (dernier.contains("[PLAN END]") || dernier.contains("[ACTION SEQUENCE END]")) => {
            Some(p.lines().map(str::trim).filter(|l| !l.is_empty()).map(|l| lire_action(sorte, l)).collect::<Option<Vec<_>>>()?)
        }
        _ => None,
    };
    let mut objets: BTreeSet<String> = BTreeSet::new();
    for f in depart.iter().chain(&but) {
        objets.extend(f.split_whitespace().skip(1).map(String::from));
    }
    for (_, a) in plan.iter().flatten() {
        objets.extend(a.iter().cloned());
    }
    let mut d: BTreeSet<String> = depart.into_iter().collect();
    d.extend(faits_fixes(sorte, &objets));
    // Ordre naturel (o2 avant o10), éventuellement à l'envers.
    let mut objets: Vec<String> = objets.into_iter().collect();
    let cle = |o: &String| -> (String, Vec<u64>) {
        let lettres: String = o.chars().filter(|c| !c.is_ascii_digit()).collect();
        let nombres: Vec<u64> = o.split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty()).filter_map(|x| x.parse().ok()).collect();
        (lettres, nombres)
    };
    objets.sort_by_key(cle);
    if ordre.0 {
        objets.reverse();
    }
    let mut schemas = schemas;
    if ordre.1 {
        schemas.reverse();
    }
    Some(Probleme { sorte, schemas, objets, depart: d, but, plan })
}

fn instancier(p: &[(String, Vec<usize>)], args: &[String]) -> Vec<String> {
    p.iter().map(|(pred, a)| std::iter::once(pred.clone()).chain(a.iter().map(|&i| args[i].clone())).collect::<Vec<_>>().join(" ")).collect()
}

/// Applique une action : `None` si une condition manque.
fn appliquer(schemas: &[Schema], etat: &BTreeSet<String>, (nom, args): &(String, Vec<String>)) -> Option<BTreeSet<String>> {
    let sc = schemas.iter().find(|s| s.nom == *nom && s.n == args.len())?;
    if !instancier(&sc.pre, args).iter().all(|f| etat.contains(f)) {
        return None;
    }
    let mut e = etat.clone();
    for f in instancier(&sc.retrait, args) {
        e.remove(&f);
    }
    e.extend(instancier(&sc.ajout, args));
    Some(e)
}

/// Un état : les faits changeants vrais, un bit chacun.
type Etat = Box<[u64]>;

fn vrai(e: &[u64], f: u32) -> bool {
    e[(f / 64) as usize] >> (f % 64) & 1 == 1
}

/// Une action aux objets choisis : faits changeants requis, ajoutés, retirés (numéros).
struct Act {
    nom: String,
    args: Vec<String>,
    pre: Vec<u32>,
    ajout: Vec<u32>,
    retrait: Vec<u32>,
}

impl Act {
    fn suivant(&self, e: &[u64]) -> Option<Etat> {
        if !self.pre.iter().all(|&f| vrai(e, f)) {
            return None;
        }
        let mut n: Etat = e.into();
        for &f in &self.retrait {
            n[(f / 64) as usize] &= !(1u64 << (f % 64));
        }
        for &f in &self.ajout {
            n[(f / 64) as usize] |= 1u64 << (f % 64);
        }
        Some(n)
    }
}

/// Ce que la recherche en largeur a trouvé.
enum Exploration {
    /// But impossible, ou trop d'états sans recherche guidée.
    Rien,
    /// Trop d'états pour la largeur : le plan de la recherche guidée.
    Guidee(Option<Vec<(String, Vec<String>)>>),
    /// Les actions possibles, le départ, et par couche les états d'où le but s'atteint au plus
    /// court (le but est dans la dernière) ; le nombre de plans aussi courts.
    Couches { actions: Vec<Act>, depart: Etat, utiles: Vec<std::collections::HashSet<Etat>>, nombre: u64 },
}

/// Le plan le plus court (actions au format PDDL), et le nombre de plans aussi courts.
/// `None` si le but est impossible, ou si la recherche dépasse `limite` états ou 10 s.
fn planifier(p: &Probleme, limite: usize, guide: bool) -> Option<(Vec<(String, Vec<String>)>, u64)> {
    match explorer(p, limite, guide) {
        Exploration::Rien => None,
        Exploration::Guidee(plan) => plan.map(|plan| (plan, 0)),
        Exploration::Couches { actions, depart, utiles, nombre } => {
            // Le plan : à chaque pas, la première action (dans l'ordre) qui reste sur un chemin le plus court.
            let mut e = depart;
            let mut plan = Vec::new();
            for d in 0..utiles.len() - 1 {
                let (a, n) = actions.iter().find_map(|a| a.suivant(&e).filter(|n| utiles[d + 1].contains(n)).map(|n| (a, n)))?;
                plan.push((a.nom.clone(), a.args.clone()));
                e = n;
            }
            Some((plan, nombre))
        }
    }
}

/// La recherche en largeur (puis guidée si `guide` et trop d'états).
fn explorer(p: &Probleme, limite: usize, guide: bool) -> Exploration {
    let debut = std::time::Instant::now();
    let pred = |f: &str| f.split_whitespace().next().unwrap_or("").to_string();
    // Les prédicats qui ne changent jamais : de quoi écarter d'avance les actions impossibles.
    let changeants: BTreeSet<String> = p.schemas.iter().flat_map(|s| s.ajout.iter().chain(&s.retrait).map(|(x, _)| x.clone())).collect();
    let fixes: std::collections::HashSet<&String> = p.depart.iter().filter(|f| !changeants.contains(&pred(f))).collect();
    if p.but.iter().any(|f| !changeants.contains(&pred(f)) && !fixes.contains(f)) {
        return Exploration::Rien;
    }
    let mut ids: HashMap<String, u32> = HashMap::new();
    fn id(f: String, ids: &mut HashMap<String, u32>) -> u32 {
        let n = ids.len() as u32;
        *ids.entry(f).or_insert(n)
    }
    // Les actions possibles : objets choisis un à un, chaque condition fixe vérifiée dès que
    // ses objets sont choisis (les combinaisons impossibles sont coupées tôt).
    let mut actions: Vec<Act> = Vec::new();
    let fait = |pr: &str, a: &[usize], args: &[usize]| -> String { std::iter::once(pr.to_string()).chain(a.iter().map(|&i| p.objets[args[i]].clone())).collect::<Vec<_>>().join(" ") };
    for sc in &p.schemas {
        let fixes_sc: Vec<(usize, &(String, Vec<usize>))> = sc.pre.iter().filter(|(x, _)| !changeants.contains(x)).map(|c| (c.1.iter().copied().max().map_or(0, |m| m + 1), c)).collect();
        let mut args: Vec<usize> = Vec::with_capacity(sc.n);
        let mut pile: Vec<usize> = vec![0];
        // Parcours en profondeur sans récursion : pile[d] = prochain objet à essayer au rang d.
        while let Some(&i) = pile.last() {
            let d = pile.len() - 1;
            if d == sc.n {
                let pre = sc.pre.iter().filter(|(x, _)| changeants.contains(x)).map(|(x, a)| id(fait(x, a, &args), &mut ids)).collect();
                let ajout = sc.ajout.iter().map(|(x, a)| id(fait(x, a, &args), &mut ids)).collect();
                let retrait = sc.retrait.iter().map(|(x, a)| id(fait(x, a, &args), &mut ids)).collect();
                actions.push(Act { nom: sc.nom.clone(), args: args.iter().map(|&i| p.objets[i].clone()).collect(), pre, ajout, retrait });
                pile.pop();
                args.pop();
                continue;
            }
            if i >= p.objets.len() {
                pile.pop();
                args.pop();
                continue;
            }
            *pile.last_mut().unwrap() += 1;
            args.push(i);
            let ok = fixes_sc.iter().filter(|(rang, _)| *rang == d + 1 || (*rang == 0 && d == 0)).all(|(_, (x, a))| fixes.contains(&fait(x, a, &args)));
            if ok {
                pile.push(0);
            } else {
                args.pop();
            }
        }
        if actions.len() > 200_000 {
            return Exploration::Rien;
        }
    }
    let changeant = |f: &&String| changeants.contains(&pred(f));
    let depart_ids: Vec<u32> = p.depart.iter().filter(changeant).map(|f| id(f.clone(), &mut ids)).collect();
    let but: Vec<u32> = p.but.iter().filter(changeant).map(|f| id(f.clone(), &mut ids)).collect();
    let mots = ids.len().div_ceil(64).max(1);
    let mut depart: Etat = vec![0u64; mots].into();
    for f in depart_ids {
        depart[(f / 64) as usize] |= 1u64 << (f % 64);
    }
    let atteint = |e: &[u64]| but.iter().all(|&f| vrai(e, f));
    let successeurs = |e: &Etat| -> Vec<Etat> { actions.iter().filter_map(|a| a.suivant(e)).collect() };
    // Recherche en largeur, couche par couche (chaque couche développée sur tous les cœurs), en
    // comptant les chemins les plus courts.
    let mut vus: HashMap<Etat, (usize, u64)> = HashMap::new();
    vus.insert(depart.clone(), (0, 1));
    let mut couches: Vec<Vec<Etat>> = vec![vec![depart.clone()]];
    let mut fin = atteint(&depart).then_some(0);
    while fin.is_none() {
        let d = couches.len() - 1;
        let suites = crate::parallele::en_parallele(&couches[d], successeurs);
        let mut nouvelle: Vec<Etat> = Vec::new();
        for (e, liste) in couches[d].iter().zip(suites) {
            let c = vus[e].1;
            for n in liste {
                match vus.get_mut(&n) {
                    Some((pd, pc)) if *pd == d + 1 => *pc = pc.saturating_add(c),
                    Some(_) => {}
                    None => {
                        vus.insert(n.clone(), (d + 1, c));
                        nouvelle.push(n);
                    }
                }
            }
        }
        if nouvelle.is_empty() {
            return Exploration::Rien;
        }
        if vus.len() > limite {
            if !guide {
                return Exploration::Rien;
            }
            // Trop d'états pour la largeur : recherche guidée (le même plan, un peu plus lent par état).
            drop(vus);
            drop(couches);
            let nf = ids.len();
            return Exploration::Guidee(guidee(&actions, nf, &depart, &but, debut));
        }
        if nouvelle.iter().any(|e| atteint(e)) {
            fin = Some(d + 1);
        }
        couches.push(nouvelle);
    }
    let Some(fin) = fin else { return Exploration::Rien };
    let nombre = couches[fin].iter().filter(|e| atteint(e)).map(|e| vus[e].1).fold(0u64, u64::saturating_add);
    // Les états d'où le but s'atteint en suivant les couches, en remontant.
    let mut utiles: Vec<std::collections::HashSet<Etat>> = vec![Default::default(); fin + 1];
    utiles[fin] = couches[fin].iter().filter(|e| atteint(e)).cloned().collect();
    for d in (0..fin).rev() {
        let apres = &utiles[d + 1];
        let garde = crate::parallele::en_parallele(&couches[d], |e| actions.iter().any(|a| a.suivant(e).is_some_and(|n| apres.contains(&n))));
        utiles[d] = couches[d].iter().zip(garde).filter(|(_, g)| *g).map(|(e, _)| e.clone()).collect();
    }
    Exploration::Couches { actions, depart, utiles, nombre }
}

/// Un hachage rapide pour les états (des suites de bits) : le hachage par défaut, prudent
/// contre les attaques, coûte cher ici, où les états viennent de nous seuls.
#[derive(Default, Clone, Copy)]
struct Hacheur(u64);

impl std::hash::Hasher for Hacheur {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, octets: &[u8]) {
        for c in octets.chunks(8) {
            let mut b = [0u8; 8];
            b[..c.len()].copy_from_slice(c);
            self.write_u64(u64::from_le_bytes(b));
        }
    }
    fn write_u64(&mut self, x: u64) {
        self.0 = (self.0.rotate_left(5) ^ x).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
    fn write_usize(&mut self, x: usize) {
        self.write_u64(x as u64);
    }
}

type Rapide = std::hash::BuildHasherDefault<Hacheur>;

/// Les tables de LM-cut, construites une fois par recherche, en listes à plat : pour chaque
/// action (la dernière est l'action « but », sans coût), ses conditions et ses ajouts ; pour
/// chaque fait (le dernier, numéro `nf`, est « but atteint »), les actions qui en ont besoin et
/// celles qui l'ajoutent.
struct TablesLmcut {
    nf: usize,
    na: usize,
    pre: Vec<u32>,
    pre_deb: Vec<u32>,
    ajout: Vec<u32>,
    ajout_deb: Vec<u32>,
    besoin: Vec<u32>,
    besoin_deb: Vec<u32>,
    source: Vec<u32>,
    source_deb: Vec<u32>,
    sans_pre: Vec<u32>,
}

fn a_plat(listes: &[Vec<u32>]) -> (Vec<u32>, Vec<u32>) {
    let mut deb = Vec::with_capacity(listes.len() + 1);
    let mut v = Vec::new();
    deb.push(0);
    for l in listes {
        v.extend_from_slice(l);
        deb.push(v.len() as u32);
    }
    (v, deb)
}

fn tranche<'a>(v: &'a [u32], deb: &[u32], i: usize) -> &'a [u32] {
    &v[deb[i] as usize..deb[i + 1] as usize]
}

impl TablesLmcut {
    fn new(actions: &[Act], nf: usize, but: &[u32]) -> TablesLmcut {
        let nettoyer = |mut l: Vec<u32>| {
            l.sort_unstable();
            l.dedup();
            l
        };
        let mut pre: Vec<Vec<u32>> = actions.iter().map(|a| nettoyer(a.pre.clone())).collect();
        let mut ajout: Vec<Vec<u32>> = actions.iter().map(|a| nettoyer(a.ajout.clone())).collect();
        pre.push(nettoyer(but.to_vec()));
        ajout.push(vec![nf as u32]);
        let na = pre.len();
        let mut besoin: Vec<Vec<u32>> = vec![Vec::new(); nf + 1];
        let mut source: Vec<Vec<u32>> = vec![Vec::new(); nf + 1];
        for a in 0..na {
            for &f in &pre[a] {
                besoin[f as usize].push(a as u32);
            }
            for &f in &ajout[a] {
                source[f as usize].push(a as u32);
            }
        }
        let sans_pre = (0..na as u32).filter(|&a| pre[a as usize].is_empty()).collect();
        let (pre, pre_deb) = a_plat(&pre);
        let (ajout, ajout_deb) = a_plat(&ajout);
        let (besoin, besoin_deb) = a_plat(&besoin);
        let (source, source_deb) = a_plat(&source);
        TablesLmcut { nf, na, pre, pre_deb, ajout, ajout_deb, besoin, besoin_deb, source, source_deb, sans_pre }
    }
    fn npre(&self, a: usize) -> u32 {
        self.pre_deb[a + 1] - self.pre_deb[a]
    }
}

/// La mémoire de travail de LM-cut, gardée d'un état à l'autre (rien à réserver à chaque appel).
struct Brouillon {
    cout: Vec<u8>,
    hmax: Vec<u32>,
    reste: Vec<u32>,
    pcf: Vec<u32>,
    supp: Vec<u32>,
    /// Pour chaque fait, les actions dont il est la condition la plus chère (`pcf`), et la place
    /// de chaque action dans sa liste.
    portees: Vec<Vec<u32>>,
    place: Vec<u32>,
    seaux: Vec<Vec<u32>>,
    zone: Vec<bool>,
    atteint: Vec<bool>,
    marque: Vec<bool>,
    ici: Vec<u32>,
    apres: Vec<u32>,
    pile: Vec<u32>,
    liste_zone: Vec<u32>,
    coupe: Vec<u32>,
    vrais: Vec<u32>,
}

impl Brouillon {
    fn new(t: &TablesLmcut) -> Brouillon {
        let (nf, na) = (t.nf + 1, t.na);
        Brouillon {
            cout: vec![1; na],
            hmax: vec![0; nf],
            reste: vec![0; na],
            pcf: vec![u32::MAX; na],
            supp: vec![0; na],
            portees: vec![Vec::new(); nf],
            place: vec![0; na],
            seaux: vec![Vec::new(); nf + 2],
            zone: vec![false; nf],
            atteint: vec![false; nf],
            marque: vec![false; na],
            ici: Vec::new(),
            apres: Vec::new(),
            pile: Vec::new(),
            liste_zone: Vec::new(),
            coupe: Vec::new(),
            vrais: Vec::new(),
        }
    }
}

/// L'heuristique LM-cut (Helmert et Domshlak, 2009) : une borne basse du nombre d'actions
/// encore nécessaires depuis l'état `e`, jamais trop haute (le plan trouvé reste le plus court).
/// `None` : le but est inatteignable depuis cet état.
/// Les coûts ne valent que 0 ou 1 : h_max se calcule par niveaux, sans tas ; la zone du but,
/// la partie atteinte et la coupe se parcourent par les listes de chaque fait.
fn lmcut(t: &TablesLmcut, b: &mut Brouillon, e: &[u64]) -> Option<u32> {
    const INF: u32 = u32::MAX / 4;
    let (nf, na) = (t.nf, t.na);
    let g = nf;
    b.cout.iter_mut().for_each(|c| *c = 1);
    b.cout[na - 1] = 0;
    b.vrais.clear();
    for (i, &mot) in e.iter().enumerate() {
        let mut w = mot;
        while w != 0 {
            let f = i * 64 + w.trailing_zeros() as usize;
            if f < nf {
                b.vrais.push(f as u32);
            }
            w &= w - 1;
        }
    }
    // h_max, niveau par niveau ; `pcf` : la condition la plus chère de chaque action, `supp` son coût.
    b.hmax.iter_mut().for_each(|x| *x = INF);
    for a in 0..na {
        b.reste[a] = t.npre(a);
    }
    b.ici.clear();
    b.apres.clear();
    for &f in &b.vrais {
        b.hmax[f as usize] = 0;
        b.ici.push(f);
    }
    for &a in &t.sans_pre {
        b.pcf[a as usize] = u32::MAX;
        b.supp[a as usize] = 0;
        let v = b.cout[a as usize] as u32;
        for &q in tranche(&t.ajout, &t.ajout_deb, a as usize) {
            if v < b.hmax[q as usize] {
                b.hmax[q as usize] = v;
                if v == 0 { b.ici.push(q) } else { b.apres.push(q) }
            }
        }
    }
    let mut niveau = 0u32;
    loop {
        while let Some(f) = b.ici.pop() {
            if b.hmax[f as usize] != niveau {
                continue;
            }
            for &a in tranche(&t.besoin, &t.besoin_deb, f as usize) {
                let a = a as usize;
                b.reste[a] -= 1;
                if b.reste[a] == 0 {
                    // La dernière condition remplie est celle qui coûte le plus.
                    b.pcf[a] = f;
                    b.supp[a] = niveau;
                    let c = b.cout[a] as u32;
                    let v = niveau + c;
                    for &q in tranche(&t.ajout, &t.ajout_deb, a) {
                        if v < b.hmax[q as usize] {
                            b.hmax[q as usize] = v;
                            if c == 0 { b.ici.push(q) } else { b.apres.push(q) }
                        }
                    }
                }
            }
        }
        if b.apres.is_empty() {
            break;
        }
        std::mem::swap(&mut b.ici, &mut b.apres);
        niveau += 1;
    }
    if b.hmax[g] >= INF {
        return None;
    }
    b.portees.iter_mut().for_each(Vec::clear);
    for a in 0..na {
        if b.reste[a] == 0 && t.npre(a) > 0 {
            let p = b.pcf[a] as usize;
            b.place[a] = b.portees[p].len() as u32;
            b.portees[p].push(a as u32);
        }
    }
    let mut h = 0u32;
    for _ in 0..10_000 {
        if b.hmax[g] == 0 {
            return Some(h);
        }
        // La zone du but : les faits d'où le but s'atteint par des actions devenues gratuites.
        b.zone.iter_mut().for_each(|x| *x = false);
        b.zone[g] = true;
        b.liste_zone.clear();
        b.liste_zone.push(g as u32);
        b.pile.clear();
        b.pile.push(g as u32);
        while let Some(f) = b.pile.pop() {
            for &a in tranche(&t.source, &t.source_deb, f as usize) {
                let a = a as usize;
                if b.reste[a] == 0 && b.cout[a] == 0 && t.npre(a) > 0 {
                    let p = b.pcf[a] as usize;
                    if !b.zone[p] {
                        b.zone[p] = true;
                        b.liste_zone.push(p as u32);
                        b.pile.push(p as u32);
                    }
                }
            }
        }
        // Ce qui s'atteint depuis l'état sans entrer dans la zone du but.
        b.atteint.iter_mut().for_each(|x| *x = false);
        b.pile.clear();
        for &f in &b.vrais {
            if !b.zone[f as usize] {
                b.atteint[f as usize] = true;
                b.pile.push(f);
            }
        }
        for &a in &t.sans_pre {
            for &q in tranche(&t.ajout, &t.ajout_deb, a as usize) {
                if !b.zone[q as usize] && !b.atteint[q as usize] {
                    b.atteint[q as usize] = true;
                    b.pile.push(q);
                }
            }
        }
        while let Some(f) = b.pile.pop() {
            for k in 0..b.portees[f as usize].len() {
                let a = b.portees[f as usize][k] as usize;
                {
                    for &q in tranche(&t.ajout, &t.ajout_deb, a) {
                        if !b.zone[q as usize] && !b.atteint[q as usize] {
                            b.atteint[q as usize] = true;
                            b.pile.push(q);
                        }
                    }
                }
            }
        }
        // La coupe : les actions qui passent de la partie atteinte à la zone du but.
        b.coupe.clear();
        for &f in &b.liste_zone {
            for &a in tranche(&t.source, &t.source_deb, f as usize) {
                let a = a as usize;
                if b.reste[a] == 0 && !b.marque[a] && (t.npre(a) == 0 || b.atteint[b.pcf[a] as usize]) {
                    b.marque[a] = true;
                    b.coupe.push(a as u32);
                }
            }
        }
        for &a in &b.coupe {
            b.marque[a as usize] = false;
        }
        let m = b.coupe.iter().map(|&a| b.cout[a as usize]).min()?;
        if m == 0 {
            return Some(h);
        }
        h += m as u32;
        for &a in &b.coupe {
            b.cout[a as usize] -= m;
        }
        // h_max après la baisse des coûts de la coupe : seules les valeurs qui baissent changent
        // (méthode incrémentale de Fast Downward), traitées par coût croissant.
        let mut haut = 0usize;
        for &a in &b.coupe {
            let a = a as usize;
            let v = b.supp[a] + b.cout[a] as u32;
            for &q in tranche(&t.ajout, &t.ajout_deb, a) {
                if v < b.hmax[q as usize] {
                    b.hmax[q as usize] = v;
                    b.seaux[v as usize].push(q);
                    haut = haut.max(v as usize);
                }
            }
        }
        let mut k = 0usize;
        while k <= haut {
            while let Some(f) = b.seaux[k].pop() {
                let v = k as u32;
                if b.hmax[f as usize] != v {
                    continue;
                }
                for &a in tranche(&t.besoin, &t.besoin_deb, f as usize) {
                    let a = a as usize;
                    if b.reste[a] != 0 || b.pcf[a] != f || b.supp[a] <= v {
                        continue;
                    }
                    let (mut m, mut arg) = (b.hmax[f as usize], f);
                    for &p in tranche(&t.pre, &t.pre_deb, a) {
                        if b.hmax[p as usize] > m {
                            m = b.hmax[p as usize];
                            arg = p;
                        }
                    }
                    if arg != f {
                        // L'action change de condition la plus chère : elle change de liste.
                        let i = b.place[a] as usize;
                        let liste = &mut b.portees[f as usize];
                        liste.swap_remove(i);
                        if let Some(&autre) = liste.get(i) {
                            b.place[autre as usize] = i as u32;
                        }
                        b.place[a] = b.portees[arg as usize].len() as u32;
                        b.portees[arg as usize].push(a as u32);
                    }
                    b.pcf[a] = arg;
                    let avant = b.supp[a];
                    b.supp[a] = m;
                    if m != avant {
                        let w = m + b.cout[a] as u32;
                        for &q in tranche(&t.ajout, &t.ajout_deb, a) {
                            if w < b.hmax[q as usize] {
                                b.hmax[q as usize] = w;
                                b.seaux[w as usize].push(q);
                                haut = haut.max(w as usize);
                            }
                        }
                    }
                }
            }
            k += 1;
        }
    }
    Some(h)
}

/// Les paires d'actions indépendantes : `a` puis `b` ou `b` puis `a` mènent au même état, et
/// l'une n'empêche jamais l'autre (ni condition retirée ou ajoutée par l'autre, ni effet contraire).
/// Une ligne de bits par action ; vide si les actions sont trop nombreuses.
fn independantes(actions: &[Act]) -> Vec<Vec<u64>> {
    let na = actions.len();
    if na > 20_000 {
        return Vec::new();
    }
    let ensemble = |l: &[u32]| -> Vec<u32> {
        let mut v = l.to_vec();
        v.sort_unstable();
        v.dedup();
        v
    };
    let pre: Vec<Vec<u32>> = actions.iter().map(|a| ensemble(&a.pre)).collect();
    let ajout: Vec<Vec<u32>> = actions.iter().map(|a| ensemble(&a.ajout)).collect();
    let retrait: Vec<Vec<u32>> = actions.iter().map(|a| ensemble(&a.retrait)).collect();
    let disjoints = |x: &[u32], y: &[u32]| {
        let (mut i, mut j) = (0, 0);
        while i < x.len() && j < y.len() {
            match x[i].cmp(&y[j]) {
                std::cmp::Ordering::Less => i += 1,
                std::cmp::Ordering::Greater => j += 1,
                std::cmp::Ordering::Equal => return false,
            }
        }
        true
    };
    // Les actions qui touchent chaque fait : seules elles peuvent dépendre l'une de l'autre.
    let nf = actions.iter().flat_map(|a| a.pre.iter().chain(&a.ajout).chain(&a.retrait)).map(|&f| f as usize + 1).max().unwrap_or(0);
    let mut touche: Vec<Vec<usize>> = vec![Vec::new(); nf];
    for a in 0..na {
        for &f in ensemble(&[&pre[a][..], &ajout[a][..], &retrait[a][..]].concat()).iter() {
            touche[f as usize].push(a);
        }
    }
    let mots = na.div_ceil(64);
    let mut ind = vec![vec![!0u64; mots]; na];
    for a in 0..na {
        let mut voisines: Vec<usize> = pre[a].iter().chain(&ajout[a]).chain(&retrait[a]).flat_map(|&f| touche[f as usize].iter().copied()).collect();
        voisines.sort_unstable();
        voisines.dedup();
        for b in voisines {
            let ok = a != b
                && disjoints(&pre[a], &ajout[b])
                && disjoints(&pre[a], &retrait[b])
                && disjoints(&pre[b], &ajout[a])
                && disjoints(&pre[b], &retrait[a])
                && disjoints(&ajout[a], &retrait[b])
                && disjoints(&ajout[b], &retrait[a]);
            if !ok {
                ind[a][b / 64] &= !(1u64 << (b % 64));
            }
        }
        ind[a][a / 64] &= !(1u64 << (a % 64));
    }
    ind
}

/// Recherche guidée (IDA* avec LM-cut et mémoire des échecs) : le plan le plus court, et parmi
/// eux le premier dans l'ordre des actions, comme la recherche en largeur. `None` après 8 s.
/// Ce qui ne change pas ce plan, seulement le temps :
/// - toute borne basse juste (LM-cut) ;
/// - après l'action `b`, une action `a` indépendante et rangée avant `b` n'est pas essayée : le
///   même plan avec `a` puis `b` vient plus tôt dans l'ordre, à la même longueur, donc le plan
///   cherché ne contient jamais `b` puis `a`.
fn guidee(actions: &[Act], nf: usize, depart: &Etat, but: &[u32], debut: std::time::Instant) -> Option<Vec<(String, Vec<String>)>> {
    let tables = TablesLmcut::new(actions, nf, but);
    let aides = crate::parallele::coeurs().saturating_sub(1);
    if aides == 0 {
        return guidee_avec(actions, &tables, None, depart, but, debut);
    }
    let equipe = Equipe::default();
    std::thread::scope(|s| {
        for _ in 0..aides {
            s.spawn(|| equipe.aider(&tables));
        }
        let plan = guidee_avec(actions, &tables, Some(&equipe), depart, but, debut);
        equipe.finir();
        plan
    })
}

/// Des fils de calcul qui attendent des lots d'états et calculent LM-cut de chacun (le fil
/// principal participe). LM-cut ne dépend que de l'état : le résultat est le même qu'en série.
#[derive(Default)]
struct Equipe {
    tour: std::sync::Mutex<(u64, bool)>,
    reveil: std::sync::Condvar,
    lot: std::sync::RwLock<(Vec<Etat>, Vec<std::sync::atomic::AtomicU32>)>,
    prochain: std::sync::atomic::AtomicUsize,
    faits: std::sync::atomic::AtomicUsize,
}

impl Equipe {
    const SANS: u32 = u32::MAX;

    fn travailler(&self, t: &TablesLmcut, b: &mut Brouillon) {
        use std::sync::atomic::Ordering;
        let lot = self.lot.read().unwrap_or_else(|e| e.into_inner());
        loop {
            let i = self.prochain.fetch_add(1, Ordering::AcqRel);
            if i >= lot.0.len() {
                break;
            }
            let v = lmcut(t, b, &lot.0[i]).unwrap_or(Self::SANS);
            lot.1[i].store(v, Ordering::Release);
            self.faits.fetch_add(1, Ordering::AcqRel);
        }
    }

    fn aider(&self, t: &TablesLmcut) {
        let mut b = Brouillon::new(t);
        let mut vu = 0u64;
        loop {
            {
                let mut tour = self.tour.lock().unwrap_or_else(|e| e.into_inner());
                while tour.0 == vu && !tour.1 {
                    tour = self.reveil.wait(tour).unwrap_or_else(|e| e.into_inner());
                }
                if tour.1 {
                    return;
                }
                vu = tour.0;
            }
            self.travailler(t, &mut b);
        }
    }

    /// LM-cut de chaque état, calculé à plusieurs.
    fn calculer(&self, t: &TablesLmcut, b: &mut Brouillon, etats: Vec<Etat>) -> Vec<(Etat, Option<u32>)> {
        use std::sync::atomic::{AtomicU32, Ordering};
        let n = etats.len();
        {
            let mut lot = self.lot.write().unwrap_or_else(|e| e.into_inner());
            lot.1 = (0..n).map(|_| AtomicU32::new(Self::SANS)).collect();
            lot.0 = etats;
            self.prochain.store(0, Ordering::Release);
            self.faits.store(0, Ordering::Release);
        }
        {
            let mut tour = self.tour.lock().unwrap_or_else(|e| e.into_inner());
            tour.0 += 1;
            self.reveil.notify_all();
        }
        self.travailler(t, b);
        while self.faits.load(Ordering::Acquire) < n {
            std::hint::spin_loop();
        }
        let mut lot = self.lot.write().unwrap_or_else(|e| e.into_inner());
        let res: Vec<u32> = lot.1.iter().map(|v| v.load(Ordering::Acquire)).collect();
        std::mem::take(&mut lot.0).into_iter().zip(res).map(|(e, v)| (e, (v != Self::SANS).then_some(v))).collect()
    }

    fn finir(&self) {
        let mut tour = self.tour.lock().unwrap_or_else(|e| e.into_inner());
        tour.1 = true;
        self.reveil.notify_all();
    }
}

fn guidee_avec(actions: &[Act], tables: &TablesLmcut, equipe: Option<&Equipe>, depart: &Etat, but: &[u32], debut: std::time::Instant) -> Option<Vec<(String, Vec<String>)>> {
    struct Ctx<'a> {
        actions: &'a [Act],
        tables: &'a TablesLmcut,
        equipe: Option<&'a Equipe>,
        brouillon: Brouillon,
        independantes: Vec<Vec<u64>>,
        but: &'a [u32],
        h: HashMap<Etat, Option<u32>, Rapide>,
        echecs: HashMap<Etat, u32, Rapide>,
        debut: std::time::Instant,
        trop_long: bool,
    }
    impl Ctx<'_> {
        fn h(&mut self, e: &Etat) -> Option<u32> {
            if let Some(v) = self.h.get(e) {
                return *v;
            }
            let v = lmcut(self.tables, &mut self.brouillon, e);
            self.h.insert(e.clone(), v);
            v
        }
        /// `derniere` : l'action qui a mené à `e` (aucune au départ).
        fn chercher(&mut self, e: &Etat, g: u32, borne: u32, derniere: Option<usize>, chemin: &mut Vec<usize>) -> bool {
            if self.but.iter().all(|&f| vrai(e, f)) {
                return true;
            }
            let reste = borne - g;
            if self.echecs.get(e).is_some_and(|&r| r >= reste) {
                return false;
            }
            if self.debut.elapsed().as_secs() >= 8 {
                self.trop_long = true;
                return false;
            }
            let mut suivants: Vec<(usize, Etat)> = Vec::new();
            for (i, a) in self.actions.iter().enumerate() {
                if let Some(b) = derniere {
                    if i < b && self.independantes.get(i).is_some_and(|l| l[b / 64] >> (b % 64) & 1 == 1) {
                        continue;
                    }
                }
                if let Some(n) = a.suivant(e) {
                    suivants.push((i, n));
                }
            }
            // Les h encore inconnus des suivants, calculés d'un coup sur tous les cœurs.
            if let Some(equipe) = self.equipe {
                let mut inconnus: Vec<Etat> = Vec::new();
                for (_, n) in &suivants {
                    if !self.h.contains_key(n) && !self.echecs.get(n).is_some_and(|&r| r >= reste.saturating_sub(1)) && !inconnus.contains(n) {
                        inconnus.push(n.clone());
                    }
                }
                if inconnus.len() >= 2 {
                    for (n, v) in equipe.calculer(self.tables, &mut self.brouillon, inconnus) {
                        self.h.insert(n, v);
                    }
                }
            }
            for (i, n) in suivants {
                // Un état déjà sans issue à cette distance : inutile d'y entrer (ni de calculer h).
                if self.echecs.get(&n).is_some_and(|&r| r >= reste.saturating_sub(1)) {
                    continue;
                }
                let Some(hn) = self.h(&n) else { continue };
                if g + 1 + hn > borne {
                    continue;
                }
                chemin.push(i);
                if self.chercher(&n, g + 1, borne, Some(i), chemin) {
                    return true;
                }
                chemin.pop();
                if self.trop_long {
                    return false;
                }
            }
            self.echecs.insert(e.clone(), reste);
            false
        }
    }
    let brouillon = Brouillon::new(tables);
    let independantes = independantes(actions);
    let mut c = Ctx { actions, tables, equipe, brouillon, independantes, but, h: HashMap::default(), echecs: HashMap::default(), debut, trop_long: false };
    let mut borne = c.h(depart)?;
    loop {
        let mut chemin = Vec::new();
        if c.chercher(depart, 0, borne, None, &mut chemin) {
            return Some(chemin.iter().map(|&i| (actions[i].nom.clone(), actions[i].args.clone())).collect());
        }
        if c.trop_long || borne > 200 {
            return None;
        }
        borne += 1;
    }
}

/// Un fait au format des faits de PlanBench (« on_a_b »).
fn fait_planbench(f: &str) -> String {
    f.split_whitespace().collect::<Vec<_>>().join("_")
}

fn action_planbench(sorte: Sorte, (nom, args): &(String, Vec<String>)) -> String {
    let a: Vec<String> = args.iter().map(|x| if sorte == Sorte::Cubes { couleur(x) } else { x.clone() }).collect();
    format!("({nom} {})", a.join(" "))
}

/// La réponse à une tâche PlanBench (vérifier, exécuter ou écrire un plan), ou `None` si ce
/// n'en est pas une ou si quelque chose n'est pas compris.
pub fn repondre(texte: &str) -> Option<String> {
    if !texte.contains("[STATEMENT]") {
        return None;
    }
    // Les réponses déjà calculées restent en mémoire (512 au plus) : la même tâche redemandée
    // répond tout de suite.
    use std::hash::{Hash, Hasher};
    static CACHE: std::sync::OnceLock<std::sync::Mutex<HashMap<u64, Option<String>>>> = std::sync::OnceLock::new();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    texte.hash(&mut h);
    let cle = h.finish();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(r) = cache.lock().ok().and_then(|c| c.get(&cle).cloned()) {
        return r;
    }
    let r = calculer(texte);
    if let Ok(mut c) = cache.lock() {
        if c.len() >= 512 {
            c.clear();
        }
        c.insert(cle, r.clone());
    }
    r
}

fn calculer(texte: &str) -> Option<String> {
    let fin = texte.trim_end();
    let ordre = if fin.ends_with("[PLAN]") { ordre_des_exemples(texte) } else { (false, false) };
    let p = lire_probleme(texte, ordre)?;
    if fin.ends_with("[VERIFICATION]") {
        let plan = p.plan.as_ref()?;
        if p.but.is_empty() {
            return None;
        }
        let mut e = p.depart.clone();
        for (i, a) in plan.iter().enumerate() {
            match appliquer(&p.schemas, &e, a) {
                Some(n) => e = n,
                None => return Some(format!("invalid\nThe action at step {} has an unmet precondition: {}", i + 1, action_planbench(p.sorte, a))),
            }
        }
        let manque: Vec<&String> = p.but.iter().filter(|f| !e.contains(*f)).collect();
        return Some(if manque.is_empty() { "valid".into() } else { format!("invalid\nUnmet goal condition: {}", manque.iter().map(|f| fait_planbench(f)).collect::<Vec<_>>().join(", ")) });
    }
    if fin.ends_with("[RESULTING STATE]") {
        let mut e = p.depart.clone();
        for a in p.plan.as_ref()? {
            e = appliquer(&p.schemas, &e, a)?;
        }
        return Some(e.iter().map(|f| fait_planbench(f)).collect::<Vec<_>>().join("\n"));
    }
    if fin.ends_with("[PLAN]") {
        if p.but.is_empty() {
            return None;
        }
        let (plan, _) = planifier(&p, 30_000, true)?;
        return Some(plan.iter().map(|a| action_planbench(p.sorte, a)).collect::<Vec<_>>().join("\n"));
    }
    None
}

/// L'ordre d'essai qui retrouve les plans d'exemple donnés avec la tâche (les « [STATEMENT] »
/// précédents, avec leur plan) ; sans exemple retrouvé, l'ordre naturel.
fn ordre_des_exemples(texte: &str) -> Ordre {
    let blocs: Vec<&str> = texte.split("[STATEMENT]").collect();
    let entete = blocs[0];
    let exemples: Vec<String> = blocs[1..blocs.len().saturating_sub(1)].iter().filter(|b| b.contains("[PLAN END]")).map(|b| format!("{entete}[STATEMENT]{b}")).collect();
    let ordres = [(false, false), (true, false), (false, true), (true, true)];
    if exemples.is_empty() {
        return ordres[0];
    }
    let mut bons = [true; 4];
    for ex in &exemples {
        let r = ordres_qui_retrouvent(ex, &ordres);
        for (b, ok) in bons.iter_mut().zip(r) {
            *b &= ok;
        }
        if !bons.iter().any(|&b| b) {
            break;
        }
    }
    ordres.iter().zip(bons).find(|(_, b)| *b).map_or(ordres[0], |(o, _)| *o)
}

/// Pour chaque ordre : le plan écrit dans l'exemple est-il celui que `planifier` trouverait
/// (le plus court, et le premier dans cet ordre) ? Les états visités ne dépendent pas de l'ordre :
/// une seule recherche en largeur sert aux quatre. À chaque pas, l'action de l'exemple doit être,
/// parmi celles qui restent sur un chemin le plus court, la première dans l'ordre essayé (schémas,
/// puis objets un à un, chacun à l'endroit ou à l'envers).
fn ordres_qui_retrouvent(ex: &str, ordres: &[Ordre; 4]) -> [bool; 4] {
    let non = [false; 4];
    let Some(p) = lire_probleme(ex, (false, false)) else { return non };
    let Some(plan) = p.plan.as_ref() else { return non };
    let Exploration::Couches { actions, depart, utiles, .. } = explorer(&p, 50_000, false) else { return non };
    if plan.len() != utiles.len() - 1 {
        return non;
    }
    let (ns, no) = (p.schemas.len(), p.objets.len());
    let rang_schema = |a: &Act| p.schemas.iter().position(|s| s.nom == a.nom && s.n == a.args.len()).unwrap_or(0);
    let rang_objet: HashMap<&str, usize> = p.objets.iter().enumerate().map(|(i, o)| (o.as_str(), i)).collect();
    let cle = |o: &Ordre, a: &Act| -> (usize, Vec<usize>) {
        let s = rang_schema(a);
        let s = if o.1 { ns - 1 - s } else { s };
        let objets = a.args.iter().map(|x| rang_objet.get(x.as_str()).copied().unwrap_or(0)).map(|i| if o.0 { no - 1 - i } else { i }).collect();
        (s, objets)
    };
    let mut bons = [true; 4];
    let mut e = depart;
    for (d, (nom, args)) in plan.iter().enumerate() {
        let mut possibles: Vec<(&Act, Etat)> = actions.iter().filter_map(|a| a.suivant(&e).filter(|n| utiles[d + 1].contains(n)).map(|n| (a, n))).collect();
        let Some(i) = possibles.iter().position(|(a, _)| a.nom == *nom && a.args == *args) else { return non };
        for (b, o) in bons.iter_mut().zip(ordres) {
            if *b {
                let premiere = possibles.iter().min_by_key(|(a, _)| cle(o, a)).map(|(a, _)| *a);
                *b = premiere.is_some_and(|a| std::ptr::eq(a, possibles[i].0));
            }
        }
        if !bons.iter().any(|&b| b) {
            return non;
        }
        e = possibles.swap_remove(i).1;
    }
    bons
}

#[cfg(test)]
mod tests {
    use super::*;

    const CUBES: &str = "I am playing with a set of blocks where I need to arrange the blocks into stacks. Here are the actions I can do\n\nPick up a block\n\n[STATEMENT]\nAs initial conditions I have that, the red block is clear, the orange block is clear, the hand is empty, the orange block is on top of the blue block, the red block is on the table and the blue block is on the table.\nMy goal is to have that the blue block is on top of the red block and the orange block is on top of the blue block.\n\nMy plan is as follows:\n\n[PLAN]";

    #[test]
    fn ecrit_le_plan_le_plus_court() {
        let r = repondre(CUBES).unwrap();
        assert_eq!(r, "(unstack orange blue)\n(put-down orange)\n(pick-up blue)\n(stack blue red)\n(pick-up orange)\n(stack orange blue)");
    }

    #[test]
    fn verifie_et_execute_un_plan() {
        let base = CUBES.trim_end_matches("[PLAN]");
        let bon = format!("{base}[PLAN]\nunstack the orange block from on top of the blue block\nput down the orange block\npick up the blue block\nstack the blue block on top of the red block\npick up the orange block\nstack the orange block on top of the blue block\n[PLAN END]\n\n[VERIFICATION]");
        assert_eq!(repondre(&bon).as_deref(), Some("valid"));
        let mauvais = format!("{base}[PLAN]\npick up the blue block\n[PLAN END]\n\n[VERIFICATION]");
        assert!(repondre(&mauvais).unwrap().starts_with("invalid"));
        let etat = format!("{}\n I have executed the following action sequence:\n\n[ACTION SEQUENCE]\nunstack the orange block from on top of the blue block\n[ACTION SEQUENCE END]\n[RESULTING STATE]", base.split("\nMy goal").next().unwrap());
        let r = repondre(&etat).unwrap();
        for f in ["holding_c", "clear_b", "clear_a", "ontable_a", "ontable_b"] {
            assert!(r.lines().any(|l| l == f), "{f} manque : {r}");
        }
        assert!(!r.contains("on_c_b") && !r.contains("handempty"), "{r}");
    }

    #[test]
    fn la_recherche_guidee_trouve_le_meme_plan_que_la_largeur() {
        // Une tour de cinq cubes à retourner, et deux tours à échanger : la recherche guidée
        // (LM-cut, actions indépendantes écartées, calcul sur plusieurs cœurs) doit rendre
        // exactement le plan de la recherche en largeur.
        let tete = CUBES.split("[STATEMENT]").next().unwrap();
        let enonces = [
            "the yellow block is clear, the hand is empty, the yellow block is on top of the white block, the white block is on top of the orange block, the orange block is on top of the blue block, the blue block is on top of the red block and the red block is on the table.\nMy goal is to have that the red block is on top of the blue block, the blue block is on top of the orange block, the orange block is on top of the white block and the white block is on top of the yellow block.",
            "the orange block is clear, the white block is clear, the hand is empty, the orange block is on top of the blue block, the blue block is on top of the red block, the white block is on top of the yellow block, the red block is on the table and the yellow block is on the table.\nMy goal is to have that the yellow block is on top of the orange block, the red block is on top of the white block and the blue block is on top of the yellow block.",
        ];
        for e in enonces {
            let texte = format!("{tete}[STATEMENT]\nAs initial conditions I have that, {e}\n\nMy plan is as follows:\n\n[PLAN]");
            let p = lire_probleme(&texte, (false, false)).unwrap();
            let (largeur, _) = planifier(&p, 1_000_000, false).unwrap();
            let (guide, _) = planifier(&p, 1, true).unwrap();
            assert_eq!(guide, largeur);
        }
    }

    #[test]
    fn se_tait_hors_des_mondes_connus() {
        assert_eq!(repondre("Bonjour"), None);
        assert_eq!(repondre("I am playing chess.\n[STATEMENT]\nAs initial conditions I have that, x.\n[PLAN]"), None);
    }

    #[test]
    fn noms_de_la_logistique() {
        assert_eq!(court_logistique("location_1_1").as_deref(), Some("l1-1"));
        assert_eq!(lire_fait(Sorte::Logistique, "location_0_0 is in the city city_0").as_deref(), Some("in-city l0-0 c0"));
        assert_eq!(lire_action(Sorte::Logistique, "drive truck_1 from location_1_1 to location_1_0 in city_1"), Some(("drive-truck".into(), vec!["t1".into(), "l1-1".into(), "l1-0".into(), "c1".into()])));
    }
}
