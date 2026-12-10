// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Lire le code ouvert dans l'IDE de Ricuicui : trouver ses fonctions, dire ce que fait chacune,
//! repérer les erreurs courantes et proposer une version corrigée. Python, Rust et JavaScript.
//! Rien n'est exécuté : seul le texte du fichier est lu.

pub mod extrait;
pub mod projet;
pub mod completer;

/// Une fonction trouvée dans le fichier (lignes comptées à partir de 1).
#[derive(Clone, Debug, PartialEq)]
pub struct FonctionLue {
    pub nom: String,
    pub params: Vec<String>,
    pub debut: usize,
    pub fin: usize,
}

/// Une erreur repérée : la ligne (à partir de 1) et l'explication.
#[derive(Clone, Debug, PartialEq)]
pub struct Erreur {
    pub ligne: usize,
    pub message: String,
}

/// Le langage, d'après le nom du fichier s'il est connu, sinon d'après le texte.
pub fn langage(fichier: Option<&str>, code: &str) -> &'static str {
    if let Some(f) = fichier {
        let f = f.to_lowercase();
        if f.ends_with(".py") {
            return "python";
        }
        if f.ends_with(".rs") {
            return "rust";
        }
        if f.ends_with(".js") || f.ends_with(".mjs") || f.ends_with(".ts") {
            return "javascript";
        }
    }
    if code.lines().any(|l| l.trim_start().starts_with("def ")) {
        "python"
    } else if code.lines().any(|l| l.trim_start().starts_with("fn ") || l.trim_start().starts_with("pub fn ")) {
        "rust"
    } else if code.contains("function ") || code.contains("=>") {
        "javascript"
    } else {
        "python"
    }
}

fn marge(l: &str) -> usize {
    l.chars().take_while(|c| c.is_whitespace()).count()
}

/// Les paramètres écrits entre les premières parenthèses de la ligne, sans types ni valeurs par défaut.
fn params_de(ligne: &str) -> Vec<String> {
    let (Some(a), Some(b)) = (ligne.find('('), ligne.rfind(')')) else { return Vec::new() };
    if b <= a {
        return Vec::new();
    }
    ligne[a + 1..b]
        .split(',')
        .map(|p| {
            let p = p.trim().trim_start_matches("mut ").trim_start_matches('&');
            let p = p.split([':', '=']).next().unwrap_or("").trim();
            p.trim_start_matches('*').to_string()
        })
        .filter(|p| !p.is_empty() && p != "self" && p != "&self" && p != "&mut self")
        .collect()
}

/// Les fonctions du fichier, dans l'ordre.
pub fn fonctions(code: &str, langage: &str) -> Vec<FonctionLue> {
    let lignes: Vec<&str> = code.lines().collect();
    let mut v = Vec::new();
    for (i, l) in lignes.iter().enumerate() {
        let t = l.trim_start();
        let nom = match langage {
            "python" => t.strip_prefix("def ").or_else(|| t.strip_prefix("async def ")),
            "rust" => {
                let t = t.trim_start_matches("pub(crate) ").trim_start_matches("pub ").trim_start_matches("async ").trim_start_matches("const ").trim_start_matches("unsafe ");
                t.strip_prefix("fn ")
            }
            _ => t.strip_prefix("function ").or_else(|| t.strip_prefix("async function ")),
        };
        let Some(reste) = nom else { continue };
        let nom: String = reste.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        if nom.is_empty() {
            continue;
        }
        // La fin : Python, la dernière ligne plus indentée ; ailleurs, l'accolade qui ferme.
        let fin = if langage == "python" {
            let m = marge(l);
            let mut f = i;
            for (j, x) in lignes.iter().enumerate().skip(i + 1) {
                if x.trim().is_empty() {
                    continue;
                }
                if marge(x) <= m {
                    break;
                }
                f = j;
            }
            f
        } else {
            let mut prof = 0i32;
            let mut vu = false;
            let mut f = i;
            'l: for (j, x) in lignes.iter().enumerate().skip(i) {
                for c in x.chars() {
                    if c == '{' {
                        prof += 1;
                        vu = true;
                    } else if c == '}' {
                        prof -= 1;
                        if vu && prof == 0 {
                            f = j;
                            break 'l;
                        }
                    }
                }
                f = j;
            }
            f
        };
        v.push(FonctionLue { nom, params: params_de(l), debut: i + 1, fin: fin + 1 });
    }
    v
}

/// La liste divisée par son nombre d'éléments dans une ligne : « / v.len() », « / len(v) », « / v.length ».
fn divise_par_taille(t: &str) -> Option<String> {
    let i = t.find('/')?;
    let apres = t[i + 1..].trim_start().trim_start_matches('(').trim_start();
    if let Some(r) = apres.strip_prefix("len(") {
        let x: String = r.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        return (!x.is_empty()).then_some(x);
    }
    let x: String = apres.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
    let reste = &apres[x.len()..];
    (!x.is_empty() && (reste.starts_with(".len()") || reste.starts_with(".length") || reste.starts_with(".count()") || reste.starts_with(".size()"))).then_some(x)
}

/// La division par la taille de `x` est-elle gardée (« if v.is_empty() », « if not v », « len(v) == 0 »…) ?
fn taille_gardee(code: &str, x: &str) -> bool {
    [format!("{x}.is_empty()"), format!("{x}.len() == 0"), format!("{x}.length === 0"), format!("{x}.length == 0"), format!("!{x}.length"), format!("if not {x}"), format!("len({x}) == 0"), format!("len({x}) > 0"), format!("{x}.len() > 0")]
        .iter()
        .any(|g| code.contains(g.as_str()))
}

/// Le type entier rendu par une fonction Rust, Go, C… (« -> i32 », « ) int {») : sa division est tronquée.
fn rend_un_entier(tete: &str, langage: &str) -> bool {
    match langage {
        "rust" => tete.split("->").nth(1).is_some_and(|t| ["i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128", "usize"].contains(&t.trim().trim_end_matches('{').trim())),
        _ => false,
    }
}

/// Le but d'une fonction, d'après son corps d'abord, sinon d'après son nom : « calcule la moyenne de v ».
fn but(f: &FonctionLue, tete: &str, corps: &str, langage: &str, anglais: bool) -> Option<String> {
    let a = |fr: String, en: String| if anglais { en } else { fr };
    let somme = corps.contains(".sum()") || corps.contains(".sum::<") || corps.contains("sum(") || corps.contains("+=") || corps.contains(".reduce(") || corps.lines().any(|l| l.split_once('=').is_some_and(|(g, d)| !g.trim().is_empty() && d.trim_start().starts_with(&format!("{} +", g.trim()))));
    let division = corps.lines().find_map(divise_par_taille);
    if let (true, Some(x)) = (somme, &division) {
        let mut s = a(format!("calcule la moyenne des éléments de {x} (leur somme divisée par leur nombre)"), format!("computes the average of the items of {x} (their sum divided by their count)"));
        let entiere = (langage == "rust" && rend_un_entier(tete, langage) && !corps.contains("as f64") && !corps.contains("as f32")) || (langage == "python" && corps.contains("//"));
        if entiere {
            s += &a(
                " ; c'est une division entière : le résultat est tronqué (la moyenne de 1 et 2 donne 1, pas 1,5)".into(),
                "; it is an integer division: the result is truncated (the average of 1 and 2 gives 1, not 1.5)".into(),
            );
        }
        return Some(s);
    }
    let nom = f.nom.to_lowercase();
    let a_mot = |ms: &[&str]| ms.iter().any(|m| nom.split(|c: char| !c.is_alphanumeric()).any(|x| x == *m) || nom.starts_with(m));
    let p = f.params.first().cloned().unwrap_or_default();
    let (fr, en) = if a_mot(&["moyenne", "average", "mean", "avg"]) {
        (format!("calcule la moyenne de {p}"), format!("computes the average of {p}"))
    } else if a_mot(&["somme", "sum", "total"]) {
        (format!("additionne les éléments de {p}"), format!("adds up the items of {p}"))
    } else if a_mot(&["max", "maximum", "plus_grand", "largest"]) {
        (format!("cherche le plus grand élément de {p}"), format!("finds the largest item of {p}"))
    } else if a_mot(&["min", "minimum", "plus_petit", "smallest"]) {
        (format!("cherche le plus petit élément de {p}"), format!("finds the smallest item of {p}"))
    } else if a_mot(&["factorielle", "factorial", "fact"]) {
        (format!("calcule la factorielle de {p}"), format!("computes the factorial of {p}"))
    } else if a_mot(&["fibonacci", "fib"]) {
        (format!("calcule un terme de la suite de Fibonacci"), "computes a Fibonacci number".into())
    } else if a_mot(&["pgcd", "gcd"]) {
        ("calcule le plus grand diviseur commun".into(), "computes the greatest common divisor".into())
    } else if a_mot(&["est_premier", "is_prime", "premier", "prime"]) {
        (format!("dit si {p} est un nombre premier"), format!("tells whether {p} is a prime number"))
    } else if a_mot(&["palindrome"]) {
        (format!("dit si {p} se lit pareil dans les deux sens"), format!("tells whether {p} reads the same both ways"))
    } else if a_mot(&["inverse", "inverser", "reverse"]) {
        (format!("inverse {p}"), format!("reverses {p}"))
    } else if a_mot(&["trie", "trier", "sort", "sorted"]) {
        (format!("trie {p}"), format!("sorts {p}"))
    } else {
        return None;
    };
    Some(a(fr, en))
}

/// Ce que fait chaque fonction, en quelques mots tirés de son corps.
pub fn expliquer(code: &str, langage: &str, anglais: bool) -> String {
    let lignes: Vec<&str> = code.lines().collect();
    let fs = fonctions(code, langage);
    if fs.is_empty() {
        return if anglais { "This file has no function I can find; it runs from top to bottom.".into() } else { "Ce fichier n'a pas de fonction : il s'exécute de haut en bas.".into() };
    }
    let mut o = String::new();
    for f in &fs {
        let corps = lignes[f.debut.min(lignes.len())..f.fin.min(lignes.len())].join("\n");
        let mut traits: Vec<&str> = Vec::new();
        let a = |fr: &'static str, en: &'static str| if anglais { en } else { fr };
        if corps.contains("for ") || corps.contains("while ") || corps.contains(".iter()") || corps.contains(".forEach") || corps.contains(".map(") {
            traits.push(a("parcourt des éléments", "goes through elements"));
        }
        if corps.contains("if ") {
            traits.push(a("teste des conditions", "checks conditions"));
        }
        if corps.contains(&format!("{}(", f.nom)) {
            traits.push(a("s'appelle elle-même (récursion)", "calls itself (recursion)"));
        }
        if corps.contains("open(") || corps.contains("File::") || corps.contains("readFile") {
            traits.push(a("lit ou écrit un fichier", "reads or writes a file"));
        }
        if corps.contains("print(") || corps.contains("println!") || corps.contains("console.log") {
            traits.push(a("affiche du texte", "prints text"));
        }
        if corps.contains(".append(") || corps.contains(".push(") {
            traits.push(a("construit une liste", "builds a list"));
        }
        if corps.contains("sort") {
            traits.push(a("trie", "sorts"));
        }
        let rend = corps.contains("return ") || (langage == "rust" && !corps.trim_end().ends_with(';'));
        if rend {
            traits.push(a("renvoie un résultat", "returns a result"));
        }
        let mots = f.nom.replace('_', " ");
        let p = f.params.join(", ");
        // Le but d'abord (« calcule la moyenne de v ; division entière »), puis la façon de faire (08/12, Tony : « une lecture plus fine »).
        let tete = lignes.get(f.debut.saturating_sub(1)).copied().unwrap_or("");
        let quoi = if traits.is_empty() { a("quelques instructions directes", "a few direct instructions").to_string() } else { traits.join(", ") };
        let quoi = match but(f, tete, &corps, langage, anglais) {
            Some(b) => {
                let mut c = quoi.chars();
                format!("{b}. {}{}", c.next().map(|x| x.to_uppercase().collect::<String>()).unwrap_or_default(), c.as_str())
            }
            None => quoi,
        };
        o += &if anglais { format!("- `{}({p})`, lines {}–{} (« {mots} ») : {quoi}.\n", f.nom, f.debut, f.fin) } else { format!("- `{}({p})`, lignes {} à {} (« {mots} ») : {quoi}.\n", f.nom, f.debut, f.fin) };
    }
    o
}

/// Les erreurs courantes repérées dans le fichier.
pub fn erreurs(code: &str, langage: &str, anglais: bool) -> Vec<Erreur> {
    let mut v = Vec::new();
    let dit = |fr: &str, en: &str| if anglais { en.to_string() } else { fr.to_string() };
    let fs = fonctions(code, langage);
    for (i, l) in code.lines().enumerate() {
        let t = l.trim();
        let n = i + 1;
        if langage == "python" {
            if t.starts_with("def ") && (t.contains("=[]") || t.contains("= []") || t.contains("={}") || t.contains("= {}")) {
                v.push(Erreur { ligne: n, message: dit("Valeur par défaut modifiable ([] ou {}) : elle est partagée entre les appels. Mettre None et créer la liste dans la fonction.", "Mutable default value ([] or {}): it is shared between calls. Use None and create it inside the function.") });
            }
            if let Some(a) = t.find("range(") {
                let dedans: String = t[a + 6..].chars().take_while(|c| *c != ')').collect();
                let parts: Vec<&str> = dedans.split(',').map(str::trim).collect();
                if parts.len() == 2 && parts[1] == "0" && parts[0] != "0" {
                    v.push(Erreur { ligne: n, message: dit("range(n, 0) est vide quand n ≥ 0 : pour compter à rebours, range(n, -1, -1).", "range(n, 0) is empty when n ≥ 0: to count down, use range(n, -1, -1).") });
                }
                if parts.len() == 1 && parts[0].starts_with("len(") && parts[0].ends_with("+ 1") {
                    v.push(Erreur { ligne: n, message: dit("range(len(x) + 1) dépasse le dernier indice de un.", "range(len(x) + 1) goes one past the last index.") });
                }
            }
            if t.contains("list(set(") {
                v.push(Erreur { ligne: n, message: dit("list(set(…)) perd l'ordre : list(dict.fromkeys(…)) garde l'ordre de première apparition.", "list(set(...)) loses the order: list(dict.fromkeys(...)) keeps first-appearance order.") });
            }
            if t.contains("== None") || t.contains("!= None") {
                v.push(Erreur { ligne: n, message: dit("Comparer à None avec « is None » ou « is not None ».", "Compare with None using \"is None\" or \"is not None\".") });
            }
            if t == "except:" {
                v.push(Erreur { ligne: n, message: dit("« except: » attrape tout, même l'arrêt du programme : préciser l'exception.", "Bare \"except:\" catches everything, even program exit: name the exception.") });
            }
            if t.contains("/ len(") {
                let arg: String = t[t.find("/ len(").unwrap_or(0) + 6..].chars().take_while(|c| *c != ')').collect();
                let garde = fs.iter().any(|f| f.params.contains(&arg)) && code.contains(&format!("if not {arg}")) || code.contains(&format!("len({arg}) == 0"));
                if !garde {
                    v.push(Erreur { ligne: n, message: dit(&format!("Division par len({arg}) : plante si la liste est vide."), &format!("Division by len({arg}): crashes when the list is empty.")) });
                }
            }
            if t.contains("[0]") && !t.starts_with('#') {
                let nom: String = t[..t.find("[0]").unwrap_or(0)].chars().rev().take_while(|c| c.is_alphanumeric() || *c == '_').collect::<Vec<_>>().into_iter().rev().collect();
                if !nom.is_empty() && fs.iter().any(|f| f.params.contains(&nom)) && !code.contains(&format!("if not {nom}")) && !code.contains(&format!("len({nom})")) {
                    v.push(Erreur { ligne: n, message: dit(&format!("{nom}[0] plante si {nom} est vide."), &format!("{nom}[0] crashes when {nom} is empty.")) });
                }
            }
            if t.contains("for i in range(2, n)") || t.contains("for i in range(2, n // 2)") {
                // Correct mais lent : rien à dire. Le cas faux courant est range(2, int(n ** 0.5)) sans + 1.
            }
            if t.contains("int(n ** 0.5))") || t.contains("int(math.sqrt(n)))") {
                v.push(Erreur { ligne: n, message: dit("La racine elle-même n'est pas testée : int(n ** 0.5) + 1 (sinon 9, 25… passent pour premiers).", "The square root itself is not tested: use int(n ** 0.5) + 1 (otherwise 9, 25... look prime).") });
            }
        }
        // Une division par le nombre d'éléments sans garde (08/12, Tony : « moyenne(v) » en Rust passait sans erreur).
        if langage != "python" && !t.starts_with("//") && !t.starts_with('#') && !t.starts_with("/*") && !t.starts_with('*') {
            if let Some(x) = divise_par_taille(t)
                && !taille_gardee(code, &x)
            {
                let (fr, en) = match langage {
                    "rust" => (format!("Si {x} est vide, c'est une division par zéro : le programme panique. Tester {x}.is_empty() avant (et renvoyer 0 ou None)."), format!("If {x} is empty, this divides by zero: the program panics. Check {x}.is_empty() first (and return 0 or None).")),
                    "javascript" | "typescript" => (format!("Si {x} est vide, la division par 0 donne NaN sans erreur : tester {x}.length avant."), format!("If {x} is empty, dividing by 0 gives NaN without any error: check {x}.length first.")),
                    _ => (format!("Si {x} est vide, c'est une division par zéro : tester sa taille avant."), format!("If {x} is empty, this divides by zero: check its size first.")),
                };
                v.push(Erreur { ligne: n, message: dit(&fr, &en) });
            }
        }
        // Une somme rangée dans un petit entier peut déborder (panique en debug, valeur fausse en release).
        if langage == "rust" && [": i32 = ", ": u32 = ", ": i16 = ", ": u16 = ", ": i8 = ", ": u8 = "].iter().any(|m| t.contains(m)) && (t.contains(".sum()") || t.contains(".product()")) {
            v.push(Erreur { ligne: n, message: dit("Le total peut dépasser la capacité de ce type (panique en debug, résultat faux en release) : prendre i64 ou checked_add.", "The total can overflow this type (panic in debug, wrong result in release): use i64 or checked_add.") });
        }
        if langage == "rust" && t.contains(".unwrap()") && !t.starts_with("//") {
            v.push(Erreur { ligne: n, message: dit("unwrap() arrête le programme en cas d'erreur : préférer ? ou un message clair.", "unwrap() stops the program on error: prefer ? or a clear message.") });
        }
        if langage == "javascript" {
            if (t.contains(" == ") || t.contains(" != ")) && !t.starts_with("//") {
                v.push(Erreur { ligne: n, message: dit("== convertit les types : préférer ===.", "== converts types: prefer ===.") });
            }
            if t.starts_with("var ") {
                v.push(Erreur { ligne: n, message: dit("var a une portée de fonction : préférer let ou const.", "var is function-scoped: prefer let or const.") });
            }
        }
    }
    v
}

/// Le fichier avec les erreurs que l'on sait corriger sans risque, ou `None` s'il n'y a rien à changer.
pub fn ameliorer(code: &str, langage: &str) -> Option<String> {
    let mut sortie: Vec<String> = Vec::new();
    let mut change = false;
    let lignes: Vec<&str> = code.lines().collect();
    let mut i = 0;
    while i < lignes.len() {
        let l = lignes[i];
        let t = l.trim();
        let m: String = l.chars().take_while(|c| c.is_whitespace()).collect();
        if langage == "python" {
            // Valeur par défaut modifiable : None, puis une liste neuve au début de la fonction.
            if t.starts_with("def ") {
                let mut nouvelle = l.to_string();
                let mut neufs: Vec<(String, &str)> = Vec::new();
                for p in params_de(l) {
                    for (motif, vide) in [(format!("{p}=[]"), "[]"), (format!("{p} = []"), "[]"), (format!("{p}={{}}"), "{}"), (format!("{p} = {{}}"), "{}")] {
                        if nouvelle.contains(&motif) {
                            nouvelle = nouvelle.replace(&motif, &format!("{p}=None"));
                            neufs.push((p.clone(), vide));
                        }
                    }
                }
                if !neufs.is_empty() {
                    change = true;
                    sortie.push(nouvelle);
                    let interieur = lignes.get(i + 1).map(|x| x.chars().take_while(|c| c.is_whitespace()).collect::<String>()).unwrap_or(format!("{m}    "));
                    for (p, vide) in neufs {
                        sortie.push(format!("{interieur}if {p} is None:"));
                        sortie.push(format!("{interieur}    {p} = {vide}"));
                    }
                    i += 1;
                    continue;
                }
            }
            let mut x = l.to_string();
            if x.contains("list(set(") {
                x = x.replace("list(set(", "list(dict.fromkeys(");
            }
            if x.contains("== None") {
                x = x.replace("== None", "is None");
            }
            if x.contains("!= None") {
                x = x.replace("!= None", "is not None");
            }
            if x.contains("int(n ** 0.5))") {
                x = x.replace("int(n ** 0.5))", "int(n ** 0.5) + 1)");
            }
            if let Some(a) = x.find("range(") {
                let dedans: String = x[a + 6..].chars().take_while(|c| *c != ')').collect();
                let parts: Vec<String> = dedans.split(',').map(|s| s.trim().to_string()).collect();
                if parts.len() == 2 && parts[1] == "0" && parts[0] != "0" {
                    x = x.replacen(&format!("range({dedans})"), &format!("range({}, -1, -1)", parts[0]), 1);
                }
            }
            if x != l {
                change = true;
            }
            sortie.push(x);
        } else if langage == "javascript" {
            let mut x = l.to_string();
            if !t.starts_with("//") {
                x = x.replace(" == ", " === ").replace(" != ", " !== ").replace("==== ", "=== ").replace("!=== ", "!== ");
                if t.starts_with("var ") {
                    x = format!("{m}let {}", &t[4..]);
                }
            }
            if x != l {
                change = true;
            }
            sortie.push(x);
        } else {
            sortie.push(l.to_string());
        }
        i += 1;
    }
    change.then(|| sortie.join("\n") + if code.ends_with('\n') { "\n" } else { "" })
}

/// Tout en un texte pour l'IDE : ce que fait le fichier, ses erreurs, la version corrigée.
pub fn lire(fichier: Option<&str>, code: &str, anglais: bool) -> String {
    let l = langage(fichier, code);
    let mut o = String::new();
    o += if anglais { "What the code does:\n" } else { "Ce que fait le code :\n" };
    o += &expliquer(code, l, anglais);
    let e = erreurs(code, l, anglais);
    if e.is_empty() {
        o += if anglais { "\nNo common mistake found.\n" } else { "\nAucune erreur courante repérée.\n" };
    } else {
        o += if anglais { "\nPossible mistakes:\n" } else { "\nErreurs possibles :\n" };
        for x in &e {
            o += &if anglais { format!("- line {} : {}\n", x.ligne, x.message) } else { format!("- ligne {} : {}\n", x.ligne, x.message) };
        }
    }
    if let Some(c) = ameliorer(code, l) {
        o += &format!("\n{}\n```{l}\n{c}```\n", if anglais { "Corrected version:" } else { "Version corrigée :" });
    }
    o
}

/// Une demande de corriger un code qu'elle contient : le code corrigé, s'il y a une erreur courante à corriger.
pub fn corriger_demande(demande: &str) -> Option<String> {
    let b = demande.to_lowercase();
    if !["corrige", "corriger", "répare", "fix it", "fix the", "fix this", "bug", "erreur"].iter().any(|m| b.contains(m)) {
        return None;
    }
    // Le code : entre ``` ou, à défaut, à partir de la première ligne « def », « fn » ou « function ».
    let code = if let Some(a) = demande.find("```") {
        let reste = &demande[a + 3..];
        let reste = reste.split_once('\n').map(|x| x.1).unwrap_or(reste);
        reste.split("```").next().unwrap_or(reste).to_string()
    } else {
        let lignes: Vec<&str> = demande.lines().collect();
        let i = lignes.iter().position(|l| {
            let t = l.trim_start();
            t.starts_with("def ") || t.starts_with("fn ") || t.starts_with("function ")
        })?;
        lignes[i..].join("\n") + "\n"
    };
    let l = langage(None, &code);
    let c = ameliorer(&code, l)?;
    let anglais = crate::jepa_code::fonctions::en_anglais(demande);
    Some(format!("{}\n```{l}\n{}\n```", if anglais { "Here is the corrected code:" } else { "Voici le code corrigé :" }, c.trim_end()))
}

/// « Écris une classe X avec les méthodes … » : une classe Python dont chaque méthode nommée reçoit le corps
/// le plus courant pour son nom (pile, compte, file, dictionnaire) ; jamais rien quand une classe est demandée.
pub fn ecrire_classe(demande: &str) -> Option<String> {
    let b = demande.to_lowercase();
    let i = b.find("classe ").map(|i| i + 7).or_else(|| b.find("class ").map(|i| i + 6))?;
    let nom: String = demande[i..].trim_start_matches(['`', ' ']).chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
    if nom.is_empty() || !nom.chars().next()?.is_uppercase() {
        return None;
    }
    // Les méthodes : chaque `nom(…)` entre accents graves, puis les mots-clés connus écrits sans parenthèses.
    let mut methodes: Vec<(String, Vec<String>)> = Vec::new();
    let mut reste = demande;
    while let Some(a) = reste.find('`') {
        let apres = &reste[a + 1..];
        let Some(z) = apres.find('`') else { break };
        let m = &apres[..z];
        let n: String = m.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        if !n.is_empty() && n != nom && !methodes.iter().any(|x| x.0 == n) {
            methodes.push((n, params_de(m)));
        }
        reste = &apres[z + 1..];
    }
    let anglais = crate::jepa_code::fonctions::en_anglais(demande);
    let solde = ["solde", "balance"].iter().find(|m| b.contains(*m)).copied();
    let defaut = b.contains("0 par défaut") || b.contains("default 0") || b.contains("defaults to 0");
    let capacite = b.contains("capacit");
    let mut o = format!("class {nom}:\n");
    o += &if let Some(s) = solde {
        format!("    def __init__(self, {s}=0):\n        self.{s} = {s}\n")
    } else if capacite {
        "    def __init__(self, capacity):\n        self.capacity = capacity\n        self.data = {}\n".to_string()
    } else {
        let _ = defaut;
        "    def __init__(self):\n        self.items = []\n".to_string()
    };
    let s = solde.unwrap_or("solde");
    for (m, p) in &methodes {
        if m == s || m == "__init__" {
            continue;
        }
        let ml = m.to_lowercase();
        let arg = p.first().cloned().unwrap_or_else(|| "x".into());
        let corps = if solde.is_some() && ["deposer", "déposer", "deposit", "crediter", "add"].iter().any(|k| ml.starts_with(k)) {
            let e = if anglais { "The amount must be positive." } else { "Le montant doit être positif." };
            format!("        if {arg} <= 0:\n            raise ValueError(\"{e}\")\n        self.{s} += {arg}\n")
        } else if solde.is_some() && ["retirer", "withdraw", "debiter"].iter().any(|k| ml.starts_with(k)) {
            let e = if anglais { "Invalid amount or insufficient balance." } else { "Montant invalide ou solde insuffisant." };
            format!("        if {arg} <= 0 or {arg} > self.{s}:\n            raise ValueError(\"{e}\")\n        self.{s} -= {arg}\n")
        } else if capacite && ml == "get" {
            format!("        if {arg} not in self.data:\n            return -1\n        v = self.data.pop({arg})\n        self.data[{arg}] = v\n        return v\n")
        } else if capacite && ml == "put" {
            let v = p.get(1).cloned().unwrap_or_else(|| "value".into());
            format!("        if {arg} in self.data:\n            self.data.pop({arg})\n        elif len(self.data) >= self.capacity:\n            self.data.pop(next(iter(self.data)))\n        self.data[{arg}] = {v}\n")
        } else if ["push", "empiler", "ajouter", "add", "append", "enqueue", "enfiler"].contains(&ml.as_str()) {
            format!("        self.items.append({arg})\n")
        } else if ["pop", "depiler", "dépiler"].contains(&ml.as_str()) {
            let e = if anglais { "empty" } else { "vide" };
            format!("        if not self.items:\n            raise IndexError(\"{e}\")\n        return self.items.pop()\n")
        } else if ["dequeue", "defiler", "défiler"].contains(&ml.as_str()) {
            "        return self.items.pop(0)\n".to_string()
        } else if ["peek", "top", "sommet"].contains(&ml.as_str()) {
            let e = if anglais { "empty" } else { "vide" };
            format!("        if not self.items:\n            raise IndexError(\"{e}\")\n        return self.items[-1]\n")
        } else if ["is_empty", "isempty", "est_vide", "vide", "empty"].contains(&ml.as_str()) {
            "        return len(self.items) == 0\n".to_string()
        } else if ["size", "len", "taille", "length", "__len__", "count"].contains(&ml.as_str()) {
            "        return len(self.items)\n".to_string()
        } else if solde.is_some() {
            format!("        return self.{s}\n")
        } else {
            "        return self.items\n".to_string()
        };
        let params: String = p.iter().map(|x| format!(", {x}")).collect();
        o += &format!("\n    def {m}(self{params}):\n{corps}");
    }
    // Une collection : len(objet) marche aussi.
    if solde.is_none() && !capacite && !methodes.iter().any(|x| x.0 == "__len__") {
        o += "\n    def __len__(self):\n        return len(self.items)\n";
    }
    let titre = if anglais { "Here is the class:" } else { "Voici la classe :" };
    Some(format!("{titre}\n```python\n{}```", o))
}

#[cfg(test)]
mod essais {
    use super::*;

    const PY: &str = "def moyenne(valeurs):\n    total = 0\n    for v in valeurs:\n        total = total + v\n    return total / len(valeurs)\n\n\ndef ajoute(x, l=[]):\n    l.append(x)\n    return l\n\ndef compte(n):\n    return list(range(n, 0))\n";

    #[test]
    fn trouve_les_fonctions_python() {
        let f = fonctions(PY, "python");
        assert_eq!(f.iter().map(|x| x.nom.as_str()).collect::<Vec<_>>(), ["moyenne", "ajoute", "compte"]);
        assert_eq!((f[0].debut, f[0].fin), (1, 5));
        assert_eq!(f[1].params, ["x", "l"]);
    }

    #[test]
    fn trouve_les_fonctions_rust_et_js() {
        let r = "pub fn somme(v: &[i32]) -> i32 {\n    v.iter().sum()\n}\nfn autre() {}\n";
        let f = fonctions(r, "rust");
        assert_eq!((f[0].nom.as_str(), f[0].debut, f[0].fin), ("somme", 1, 3));
        assert_eq!(f[0].params, ["v"]);
        let j = "function f(a, b) {\n  if (a == b) {\n    return 1;\n  }\n}\n";
        assert_eq!(fonctions(j, "javascript")[0].fin, 5);
    }

    #[test]
    fn une_conversion_recoit_sa_fonction() {
        let (l, c) = conversion("J'ai besoin d'un petit programme Rust qui convertit des euros en dollars.").unwrap();
        assert_eq!(l, "rust");
        assert!(c.contains("fn euros_en_dollars(montant: f64, taux: f64) -> f64") && c.contains("montant * taux"), "{c}");
        let (l, c) = conversion("Write a function that converts Celsius to Fahrenheit").unwrap();
        assert_eq!(l, "python");
        assert!(c.contains("def celsius_to_fahrenheit(amount):") && c.contains("amount * 9.0 / 5.0 + 32.0"), "{c}");
        let (_, c) = conversion("Écris une fonction JavaScript qui convertit des km en miles").unwrap();
        assert!(c.contains("function kmEnMiles(montant)") && c.contains("montant * 0.621371"), "{c}");
        assert!(conversion("Écris une fonction qui trie une liste").is_none());
        let r = fonction_plutot_que_web("Urgent : J'ai besoin d'un petit programme Rust qui convertit des euros en dollars. Merci beaucoup.").unwrap();
        assert!(r.1.contains("euros_en_dollars"), "{}", r.1);
    }

    #[test]
    fn lit_la_moyenne_rust_finement() {
        // 08/12, Tony : dire que c'est une moyenne tronquée, et que v vide fait paniquer.
        let r = "fn moyenne(v: &[i32]) -> i32 {\n    let somme: i32 = v.iter().sum();\n    somme / v.len() as i32\n}\n";
        let t = lire(None, r, false);
        assert!(t.contains("calcule la moyenne des éléments de v"), "{t}");
        assert!(t.contains("division entière"), "{t}");
        assert!(t.contains("division par zéro") && t.contains("panique"), "{t}");
        assert!(!t.contains("Aucune erreur"), "{t}");
        let gardee = "fn moyenne(v: &[f64]) -> f64 {\n    if v.is_empty() { return 0.0; }\n    v.iter().sum::<f64>() / v.len() as f64\n}\n";
        let g = lire(None, gardee, false);
        assert!(g.contains("calcule la moyenne") && !g.contains("division par zéro") && !g.contains("division entière"), "{g}");
        let js = "function moyenne(t) {\n  return t.reduce((a, b) => a + b, 0) / t.length;\n}\n";
        let j = lire(None, js, true);
        assert!(j.contains("computes the average") && j.contains("NaN"), "{j}");
    }

    #[test]
    fn repere_les_erreurs_courantes() {
        let e = erreurs(PY, "python", false);
        let lignes: Vec<usize> = e.iter().map(|x| x.ligne).collect();
        assert!(lignes.contains(&5), "{e:?}");
        assert!(lignes.contains(&8), "{e:?}");
        assert!(lignes.contains(&13), "{e:?}");
        assert!(erreurs(PY, "python", true).iter().all(|x| !x.message.contains("plante")));
    }

    #[test]
    fn corrige_sans_risque() {
        let c = ameliorer(PY, "python").unwrap();
        assert!(c.contains("def ajoute(x, l=None):\n    if l is None:\n        l = []"), "{c}");
        assert!(c.contains("range(n, -1, -1)"), "{c}");
        assert!(ameliorer("def f(x):\n    return x\n", "python").is_none());
        assert!(ameliorer("var a = 1;\nif (a == 1) {}\n", "javascript").unwrap().contains("let a = 1;\nif (a === 1)"));
    }

    #[test]
    fn explique_dans_les_deux_langues() {
        let fr = lire(Some("a.py"), PY, false);
        assert!(fr.contains("`moyenne(valeurs)`, lignes 1 à 5") && fr.contains("calcule la moyenne des éléments de valeurs") && fr.contains("Parcourt"), "{fr}");
        let en = lire(Some("a.py"), PY, true);
        assert!(en.contains("lines 1–5") && en.contains("Corrected version"), "{en}");
        assert_eq!(langage(None, "fn main() {}"), "rust");
        let d = "This function should count down. Fix it.\n\n```python\ndef count_down(n):\n    return list(range(n, 0))\n```";
        assert!(corriger_demande(d).unwrap().contains("range(n, -1, -1)"));
        let c = ecrire_classe("Write a class `Stack` with the methods `push(x)`, `pop()`, `peek()`, `is_empty()` and `size()`.").unwrap();
        assert!(c.contains("class Stack:") && c.contains("self.items.append(x)") && c.contains("def size(self):"), "{c}");
        let c = ecrire_classe("Écris une classe `CompteBancaire` : le constructeur prend un solde initial (0 par défaut), `deposer(montant)` et `retirer(montant)`.").unwrap();
        assert!(c.contains("def __init__(self, solde=0)") && c.contains("self.solde -= montant"), "{c}");
        assert!(corriger_demande("Explique ce code :\n```python\ndef f(x):\n    return x\n```").is_none());
    }
}

/// Une demande de fonction ou de petit programme que le JEPA envoyait chercher sur le web (« un petit programme Rust qui
/// convertit des euros en dollars ») : la meilleure hypothèse du JEPA code des fonctions (08/12, « 0 silence »).
/// Une conversion « des euros en dollars », « Celsius to Fahrenheit » : une vraie fonction, pas une recette sans rapport
/// (08/12 : « convertit des euros en dollars » recevait `concatener`). Monnaies : le taux en paramètre, il change chaque jour.
fn conversion(demande: &str) -> Option<(String, String)> {
    let b = demande.to_lowercase();
    if !["convert", "conversion", "transforme", "passe de"].iter().any(|m| b.contains(m)) {
        return None;
    }
    let mots: Vec<String> = b.split(|c: char| !c.is_alphanumeric() && c != '°').filter(|m| !m.is_empty()).map(String::from).collect();
    const UNITES: &[(&str, &str, &str)] = &[
        // (mot, nom de variable fr, nom en)
        ("euros", "euros", "euros"), ("euro", "euros", "euros"), ("eur", "euros", "euros"), ("dollars", "dollars", "dollars"), ("dollar", "dollars", "dollars"), ("usd", "dollars", "dollars"),
        ("livres", "livres", "pounds"), ("pounds", "livres", "pounds"), ("yens", "yens", "yen"), ("yen", "yens", "yen"), ("francs", "francs", "francs"), ("bitcoins", "bitcoins", "bitcoins"),
        ("celsius", "celsius", "celsius"), ("fahrenheit", "fahrenheit", "fahrenheit"), ("kelvin", "kelvin", "kelvin"),
        ("kilomètres", "km", "km"), ("kilometres", "km", "km"), ("kilometers", "km", "km"), ("km", "km", "km"), ("miles", "miles", "miles"),
        ("kilos", "kg", "kg"), ("kilogrammes", "kg", "kg"), ("kilograms", "kg", "kg"), ("kg", "kg", "kg"), ("lbs", "livres", "pounds"),
        ("centimètres", "cm", "cm"), ("centimetres", "cm", "cm"), ("centimeters", "cm", "cm"), ("cm", "cm", "cm"), ("pouces", "pouces", "inches"), ("inches", "pouces", "inches"),
        ("mètres", "metres", "meters"), ("metres", "metres", "meters"), ("meters", "metres", "meters"), ("pieds", "pieds", "feet"), ("feet", "pieds", "feet"),
        ("litres", "litres", "liters"), ("liters", "litres", "liters"), ("gallons", "gallons", "gallons"),
        ("secondes", "secondes", "seconds"), ("seconds", "secondes", "seconds"), ("minutes", "minutes", "minutes"), ("heures", "heures", "hours"), ("hours", "heures", "hours"),
    ];
    let unite = |m: &str| UNITES.iter().find(|u| u.0 == m);
    // « X en Y », « X to Y », « X into Y », « de X vers Y ».
    let (mut de, mut vers) = (None, None);
    for (i, m) in mots.iter().enumerate() {
        if let Some(u) = unite(m) {
            if de.is_none() {
                de = Some((i, u));
            } else if vers.is_none() && de.is_some_and(|(_, d)| d.1 != u.1) && i > 0 && ["en", "to", "into", "vers", "in", "a", "à"].contains(&mots[i - 1].as_str()) {
                vers = Some(u);
            }
        }
    }
    let ((_, de), vers) = (de?, vers?);
    let en = crate::jepa_code::fonctions::en_anglais(demande);
    let (x, y) = if en { (de.2, vers.2) } else { (de.1, vers.1) };
    // La formule, sur la variable `v`.
    let facteur = |f: &str| format!("v * {f}");
    let formule: Option<String> = match (de.1, vers.1) {
        ("celsius", "fahrenheit") => Some("v * 9.0 / 5.0 + 32.0".into()),
        ("fahrenheit", "celsius") => Some("(v - 32.0) * 5.0 / 9.0".into()),
        ("celsius", "kelvin") => Some("v + 273.15".into()),
        ("kelvin", "celsius") => Some("v - 273.15".into()),
        ("km", "miles") => Some(facteur("0.621371")),
        ("miles", "km") => Some(facteur("1.609344")),
        ("kg", "livres") => Some(facteur("2.204623")),
        ("livres", "kg") => Some(facteur("0.453592")),
        ("cm", "pouces") => Some("v / 2.54".into()),
        ("pouces", "cm") => Some(facteur("2.54")),
        ("metres", "pieds") => Some(facteur("3.28084")),
        ("pieds", "metres") => Some(facteur("0.3048")),
        ("litres", "gallons") => Some(facteur("0.264172")),
        ("gallons", "litres") => Some(facteur("3.785412")),
        ("heures", "minutes") | ("minutes", "secondes") => Some(facteur("60.0")),
        ("minutes", "heures") | ("secondes", "minutes") => Some("v / 60.0".into()),
        ("heures", "secondes") => Some(facteur("3600.0")),
        ("secondes", "heures") => Some("v / 3600.0".into()),
        _ => None,
    };
    let taux = formule.is_none();
    let nom = if en { format!("{x}_to_{y}") } else { format!("{x}_en_{y}") };
    let v = if en { "amount" } else { "montant" };
    let t = if en { "rate" } else { "taux" };
    let corps = formule.unwrap_or_else(|| format!("v * {t}")).replace('v', v);
    let note = if taux {
        if en { format!("{t}: how many {y} for one {x} (it changes every day; check it before use)") } else { format!("{t} : combien de {y} pour un {x} (il change chaque jour ; le vérifier avant usage)") }
    } else {
        String::new()
    };
    let l = ["rust", "javascript", "typescript", "golang", "go", "php", "python"]
        .into_iter()
        .find(|l| mots.iter().any(|m| m == l || (*l == "javascript" && m == "js") || (*l == "typescript" && m == "ts")))
        .map(|l| if l == "golang" { "go" } else { l })
        .unwrap_or("python");
    let p = if taux { format!(", {t}") } else { String::new() };
    let code = match l {
        "rust" => {
            let p = if taux { format!(", {t}: f64") } else { String::new() };
            let n = if taux { format!("/// {note}\n") } else { String::new() };
            format!("{n}fn {nom}({v}: f64{p}) -> f64 {{\n    {corps}\n}}\n\nfn main() {{\n    println!(\"{{:.2}}\", {nom}(100.0{}));\n}}", if taux { ", 1.08" } else { "" })
        }
        "javascript" | "typescript" => {
            let ts = l == "typescript";
            let ty = |s: &str| if ts { format!("{s}: number") } else { s.to_string() };
            let p = if taux { format!(", {}", ty(t)) } else { String::new() };
            let n = if taux { format!("// {note}\n") } else { String::new() };
            let nom = nom.split('_').enumerate().map(|(i, m)| if i == 0 { m.to_string() } else { m[..1].to_uppercase() + &m[1..] }).collect::<String>();
            format!("{n}function {nom}({}{p}){} {{\n  return {corps};\n}}\n\nconsole.log({nom}(100{}).toFixed(2));", ty(v), if ts { ": number" } else { "" }, if taux { ", 1.08" } else { "" })
        }
        "go" => {
            let p = if taux { format!(", {t} float64") } else { String::new() };
            let n = if taux { format!("// {note}\n") } else { String::new() };
            format!("package main\n\nimport \"fmt\"\n\n{n}func {nom}({v} float64{p}) float64 {{\n\treturn {corps}\n}}\n\nfunc main() {{\n\tfmt.Printf(\"%.2f\\n\", {nom}(100{}))\n}}", if taux { ", 1.08" } else { "" })
        }
        "php" => {
            let n = if taux { format!("// {note}\n") } else { String::new() };
            let c = corps.replace(v, &format!("${v}")).replace(t, &format!("${t}"));
            let p = if taux { format!(", float ${t}") } else { String::new() };
            format!("<?php\n{n}function {nom}(float ${v}{p}): float {{\n    return {c};\n}}\n\necho round({nom}(100{}), 2);", if taux { ", 1.08" } else { "" })
        }
        _ => {
            let n = if taux { format!("    \"\"\"{note}\"\"\"\n") } else { String::new() };
            format!("def {nom}({v}{p}):\n{n}    return {corps}\n\n\nprint(round({nom}(100{}), 2))", if taux { ", 1.08" } else { "" })
        }
    };
    Some((l.to_string(), code))
}

pub fn fonction_plutot_que_web(demande: &str) -> Option<(String, String)> {
    use crate::jepa_code::fonctions as f;
    let b = demande.to_lowercase();
    // Une demande d'écriture seulement : « à quoi sert la fonction exponentielle ? » reste une recherche.
    let ecrire = ["écris", "ecris", "write", "code-moi", "code a ", "crée", "cree", "create", "j'ai besoin d'", "i need a", "petit programme", "small program", "implémente", "implement"].iter().any(|m| b.contains(m));
    if !ecrire || !f::demande_de_fonction(demande) || f::lire_avec(demande, true).is_none() {
        return None;
    }
    let (l, code) = conversion(demande).or_else(|| f::hypothese(demande))?;
    let titre = if f::en_anglais(demande) { "Here is the function:" } else { "Voici la fonction :" };
    Some(("code.ecrire".into(), format!("{titre}\n```{l}\n{}\n```", code.trim_end())))
}
