// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Des scripts complets autour des fonctions du JEPA code : ils lisent les valeurs (une ligne par
//! paramètre), les contrôlent, appellent la fonction et affichent le résultat.
//!
//! Un script ne se sert que de valeurs vérifiées : hors de Python, les entiers sont bornés et les
//! calculs qui grandissent vite (produits, cubes, factorielle…) ne sont pas écrits du tout.

use super::{comprendre, minimum, noms, traduire, Recette, SEUILS, T};

/// La plus grande valeur acceptée hors de Python : les sommes restent exactes partout.
pub const BORNE: i128 = 10_000_000;

/// Vrai si le calcul multiplie des valeurs lues : il pourrait dépasser les entiers du langage.
pub fn multiplie(r: &Recette) -> bool {
    let mut c = r.corps.to_string();
    for m in ["d * d", "r * r", "r * 10", "x * 2", "n * 2", "x * 3", "n * 3"] {
        c = c.replace(m, "");
    }
    r.grand || c.contains('*')
}

/// Ce que le script demande pour un paramètre.
pub fn invite(p: &str, anglais: bool) -> String {
    match (p, anglais) {
        ("liste", false) => "Nombres de la liste, séparés par des espaces :".into(),
        ("liste", true) => "Numbers of the list, separated by spaces:".into(),
        ("autre", false) => "Nombres de la deuxième liste, séparés par des espaces :".into(),
        ("autre", true) => "Numbers of the second list, separated by spaces:".into(),
        (_, false) => format!("Valeur de {p} (nombre entier) :"),
        (_, true) => format!("Value of {p} (whole number):"),
    }
}

/// Les contrôles : (condition qui arrête, message), avec des morceaux à remplacer selon le langage.
pub enum Controle {
    Vide(String),
    AuMoins(String, i64),
    Rang(String, String),
}

impl Controle {
    pub fn javascript(&self) -> String {
        match self {
            Controle::Vide(v) => format!("{v}.length === 0"),
            Controle::AuMoins(v, m) => format!("{v} < {m}"),
            Controle::Rang(v, t) => format!("{v} > {t}.length"),
        }
    }
}

/// Les contrôles d'une recette dont les paramètres portent ces noms.
pub fn controles(r: &Recette, vars: &[String]) -> Vec<Controle> {
    let mut c = Vec::new();
    if r.plein {
        c.push(Controle::Vide(vars[0].clone()));
    }
    let min = minimum(r.nom);
    for (v, t) in vars.iter().zip(r.types()) {
        if t == T::N && min > i64::MIN {
            c.push(Controle::AuMoins(v.clone(), min));
        }
    }
    if r.nom.starts_with("kieme") {
        c.push(Controle::Rang(vars[1].clone(), vars[0].clone()));
    }
    c
}

pub fn messages(x: &Controle, anglais: bool) -> String {
    let dit = |fr: &str, en: &str| if anglais { en.to_string() } else { fr.to_string() };
    match x {
        Controle::Vide(_) => dit("La liste ne doit pas être vide.", "The list must not be empty."),
        Controle::AuMoins(v, m) => dit(&format!("{v} doit être au moins {m}."), &format!("{v} must be at least {m}.")),
        Controle::Rang(v, _) => dit(&format!("{v} ne doit pas dépasser la taille de la liste."), &format!("{v} must not exceed the size of the list.")),
    }
}

/// Le script en `langage`, ou `None` si le résultat pourrait y être faux.
pub fn script(r: &Recette, langage: &str, anglais: bool) -> Option<String> {
    let l = langage;
    if l != "python" && multiplie(r) {
        return None;
    }
    let (nom, vars) = noms(r, anglais);
    let fonction = traduire(r, l, &nom, &vars, None, anglais)?;
    // Bash et SQL (10/12) : les valeurs arrivent par les arguments du script ; en SQL, l'appel est en commentaire.
    if l == "bash" {
        return Some(format!("#!/usr/bin/env bash\n\n{fonction}\n{nom} \"$@\"\n"));
    }
    if l == "sql" {
        return Some(fonction);
    }
    // Virgules, dates et fiches : pas encore lues au clavier, la fonction seule est rendue ailleurs.
    if super::typees::neuve(r) {
        return None;
    }
    let types = r.types();
    let dit = |fr: &str, en: &str| if anglais { en.to_string() } else { fr.to_string() };
    let c = controles(r, &vars);
    let message = |x: &Controle| messages(x, anglais);
    let entier_attendu = dit("Un nombre entier est attendu", "A whole number is expected") + &if l == "python" { ".".to_string() } else { dit(", au plus 10 millions.", ", at most 10 million.") };
    let (oui, non) = if anglais { ("yes", "no") } else { ("oui", "non") };
    let args = |avant: &str| vars.iter().map(|v| format!("{avant}{v}")).collect::<Vec<_>>().join(", ");
    let lu = r.params.iter().zip(&vars).zip(&types).map(|((p, v), t)| (invite(p, anglais), v.as_str(), *t));
    let mut o = String::new();
    match l {
        "python" => {
            o += &format!("{fonction}\n\n");
            for (q, v, t) in lu {
                o += &format!("print(\"{q}\")\n");
                o += &match t {
                    T::L | T::LS => format!("{v} = [int(x) for x in input().split()]\n"),
                    _ => format!("{v} = int(input())\n"),
                };
            }
            for x in &c {
                let k = match x {
                    Controle::Vide(v) => format!("not {v}"),
                    Controle::AuMoins(v, m) => format!("{v} < {m}"),
                    Controle::Rang(v, t) => format!("{v} > len({t})"),
                };
                o += &format!("if {k}:\n    raise SystemExit(\"{}\")\n", message(x));
            }
            let appel = format!("{nom}({})", args(""));
            o += &match r.rend {
                T::D | T::LD | T::F => return None,
                T::N | T::S => format!("print({appel})\n"),
                T::B => format!("print(\"{oui}\" if {appel} else \"{non}\")\n"),
                T::L | T::LS => format!("print(*{appel})\n"),
            };
        }
        "javascript" => {
            o += &format!("const fs = require(\"fs\");\n\n{fonction}\nfunction lireEntier(texte) {{\n  const x = Number(texte);\n  if (texte.trim() === \"\" || !Number.isInteger(x) || Math.abs(x) > {BORNE}) {{\n    throw new Error(\"{entier_attendu}\");\n  }}\n  return x;\n}}\n\n");
            let mut suite = String::new();
            for (i, (q, v, t)) in lu.enumerate() {
                o += &format!("console.log(\"{q}\");\n");
                suite += &match t {
                    T::L | T::LS => format!("const {v} = (lignes[{i}] || \"\").split(/\\s+/).filter((x) => x !== \"\").map(lireEntier);\n"),
                    _ => format!("const {v} = lireEntier(lignes[{i}] || \"\");\n"),
                };
            }
            o += &format!("const lignes = fs.readFileSync(0, \"utf8\").split(\"\\n\");\n{suite}");
            for x in &c {
                let k = match x {
                    Controle::Vide(v) => format!("{v}.length === 0"),
                    Controle::AuMoins(v, m) => format!("{v} < {m}"),
                    Controle::Rang(v, t) => format!("{v} > {t}.length"),
                };
                o += &format!("if ({k}) {{\n  throw new Error(\"{}\");\n}}\n", message(x));
            }
            let appel = format!("{nom}({})", args(""));
            o += &match r.rend {
                T::D | T::LD | T::F => return None,
                T::N | T::S => format!("console.log(String({appel}));\n"),
                T::B => format!("console.log({appel} ? \"{oui}\" : \"{non}\");\n"),
                T::L | T::LS => format!("console.log({appel}.join(\" \"));\n"),
            };
        }
        "php" => {
            o += &format!("<?php\n{fonction}\nfunction lire_entier($texte) {{\n    $x = filter_var(trim($texte), FILTER_VALIDATE_INT);\n    if ($x === false || abs($x) > {BORNE}) {{\n        arreter(\"{entier_attendu}\");\n    }}\n    return $x;\n}}\n\nfunction arreter($message) {{\n    fwrite(STDERR, $message . \"\\n\");\n    exit(1);\n}}\n\n");
            for (q, v, t) in lu {
                o += &format!("echo \"{q}\\n\";\n");
                o += &match t {
                    T::L | T::LS => format!("${v} = array_map('lire_entier', preg_split('/\\s+/', (string) fgets(STDIN), -1, PREG_SPLIT_NO_EMPTY));\n"),
                    _ => format!("${v} = lire_entier((string) fgets(STDIN));\n"),
                };
            }
            for x in &c {
                let k = match x {
                    Controle::Vide(v) => format!("count(${v}) === 0"),
                    Controle::AuMoins(v, m) => format!("${v} < {m}"),
                    Controle::Rang(v, t) => format!("${v} > count(${t})"),
                };
                o += &format!("if ({k}) {{\n    arreter(\"{}\");\n}}\n", message(x).replace('$', ""));
            }
            let appel = format!("{nom}({})", args("$"));
            o += &match r.rend {
                T::D | T::LD | T::F => return None,
                T::N | T::S => format!("echo {appel} . \"\\n\";\n"),
                T::B => format!("echo ({appel} ? \"{oui}\" : \"{non}\") . \"\\n\";\n"),
                T::L | T::LS => format!("echo implode(\" \", {appel}) . \"\\n\";\n"),
            };
        }
        "rust" => {
            o += &format!("use std::io;\n\n{fonction}\nfn lire_ligne() -> String {{\n    let mut ligne = String::new();\n    io::stdin().read_line(&mut ligne).expect(\"stdin\");\n    ligne\n}}\n\nfn lire_entier(texte: &str) -> i64 {{\n    let x: i64 = texte.trim().parse().expect(\"{entier_attendu}\");\n    assert!(x.abs() <= {BORNE}, \"{entier_attendu}\");\n    x\n}}\n\nfn main() {{\n");
            for (q, v, t) in lu {
                o += &format!("    println!(\"{q}\");\n");
                o += &match t {
                    T::L | T::LS => format!("    let {v}: Vec<i64> = lire_ligne().split_whitespace().map(lire_entier).collect();\n"),
                    _ => format!("    let {v} = lire_entier(&lire_ligne());\n"),
                };
            }
            for x in &c {
                let k = match x {
                    Controle::Vide(v) => format!("!{v}.is_empty()"),
                    Controle::AuMoins(v, m) => format!("{v} >= {m}"),
                    Controle::Rang(v, t) => format!("{v} <= {t}.len() as i64"),
                };
                o += &format!("    assert!({k}, \"{}\");\n", message(x));
            }
            let appel = format!("{nom}({})", vars.iter().zip(&types).map(|(v, t)| if *t == T::L { format!("&{v}") } else { v.clone() }).collect::<Vec<_>>().join(", "));
            o += &match r.rend {
                T::D | T::LD | T::F => return None,
                T::N | T::S => format!("    println!(\"{{}}\", {appel});\n"),
                T::B => format!("    println!(\"{{}}\", if {appel} {{ \"{oui}\" }} else {{ \"{non}\" }});\n"),
                T::L | T::LS => format!("    let textes: Vec<String> = {appel}.iter().map(|x| x.to_string()).collect();\n    println!(\"{{}}\", textes.join(\" \"));\n"),
            };
            o += "}\n";
        }
        "c" => {
            // Les lignes #include de la fonction, remises en tête avec celles du script.
            let (inc, corps): (Vec<&str>, Vec<&str>) = fonction.lines().partition(|x| x.starts_with("#include"));
            let mut inc: Vec<String> = inc.into_iter().map(String::from).collect();
            for x in ["stdio", "stdlib", "string", "errno"] {
                inc.push(format!("#include <{x}.h>"));
            }
            inc.sort();
            inc.dedup();
            o += &format!("{}\n\n{}\n\n", inc.join("\n"), corps.join("\n").trim());
            o += &format!("static void arreter(const char *message) {{\n    fprintf(stderr, \"%s\\n\", message);\n    exit(1);\n}}\n\nstatic void lire_ligne(char *ligne, int taille) {{\n    if (fgets(ligne, taille, stdin) == NULL) {{\n        ligne[0] = '\\0';\n    }} else if (strchr(ligne, '\\n') == NULL && strlen(ligne) + 1 == (size_t)taille) {{\n        arreter(\"{}\");\n    }}\n}}\n\nstatic long long lire_entier(const char *texte) {{\n    char *fin;\n    errno = 0;\n    long long x = strtoll(texte, &fin, 10);\n    if (fin == texte || *fin != '\\0' || errno != 0 || x > {BORNE} || x < -{BORNE}) {{\n        arreter(\"{entier_attendu}\");\n    }}\n    return x;\n}}\n\nint main(void) {{\n    static char ligne[65536];\n", dit("La ligne est trop longue.", "The line is too long."));
            for (q, v, t) in lu {
                o += &format!("    puts(\"{q}\");\n    lire_ligne(ligne, sizeof ligne);\n");
                o += &match t {
                    T::L | T::LS => format!("    static long long {v}[32768];\n    int {v}_taille = 0;\n    for (char *mot = strtok(ligne, \" \\t\\r\\n\"); mot != NULL; mot = strtok(NULL, \" \\t\\r\\n\")) {{\n        {v}[{v}_taille++] = lire_entier(mot);\n    }}\n"),
                    _ => format!("    char *mot_{v} = strtok(ligne, \" \\t\\r\\n\");\n    long long {v} = lire_entier(mot_{v} == NULL ? \"\" : mot_{v});\n    if (strtok(NULL, \" \\t\\r\\n\") != NULL) {{\n        arreter(\"{entier_attendu}\");\n    }}\n"),
                };
            }
            for x in &c {
                let k = match x {
                    Controle::Vide(v) => format!("{v}_taille == 0"),
                    Controle::AuMoins(v, m) => format!("{v} < {m}"),
                    Controle::Rang(v, t) => format!("{v} > {t}_taille"),
                };
                o += &format!("    if ({k}) {{\n        arreter(\"{}\");\n    }}\n", message(x));
            }
            let appel = format!("{nom}({})", vars.iter().zip(&types).map(|(v, t)| if *t == T::L { format!("{v}, {v}_taille") } else { v.clone() }).collect::<Vec<_>>().join(", "));
            o += &match r.rend {
                T::D | T::LD | T::F => return None,
                T::N | T::S => format!("    printf(\"%lld\\n\", {appel});\n"),
                T::B => format!("    puts({appel} ? \"{oui}\" : \"{non}\");\n"),
                T::L | T::LS => format!("    Liste reponse = {appel};\n    for (int i = 0; i < reponse.n; i++) {{\n        printf(i > 0 ? \" %lld\" : \"%lld\", reponse.v[i]);\n    }}\n    puts(\"\");\n    free(reponse.v);\n"),
            };
            o += "    return 0;\n}\n";
        }
        "csharp" => {
            let decale: String = fonction.lines().map(|x| if x.is_empty() { "\n".into() } else { format!("    {x}\n") }).collect();
            o += &format!("using System;\nusing System.Collections.Generic;\n\nstatic class Programme {{\n{decale}\n    static long LireEntier(string texte) {{\n        if (!long.TryParse(texte, out long x) || x > {BORNE} || x < -{BORNE}) {{\n            Arreter(\"{entier_attendu}\");\n        }}\n        return x;\n    }}\n\n    static void Arreter(string message) {{\n        Console.Error.WriteLine(message);\n        Environment.Exit(1);\n    }}\n\n    static List<long> LireListe(string ligne) {{\n        var nombres = new List<long>();\n        foreach (string mot in ligne.Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries)) {{\n            nombres.Add(LireEntier(mot));\n        }}\n        return nombres;\n    }}\n\n    static void Main() {{\n").replace("(char[]?)null", "(char[])null");
            if !types.contains(&T::L) {
                // Pas de liste à lire : pas de LireListe.
                if let (Some(d), Some(f)) = (o.find("    static List<long> LireListe"), o.find("    static void Main()")) {
                    o.replace_range(d..f, "");
                }
            }
            for (q, v, t) in lu {
                o += &format!("        Console.WriteLine(\"{q}\");\n");
                o += &match t {
                    T::L | T::LS => format!("        List<long> {v} = LireListe(Console.ReadLine() ?? \"\");\n"),
                    _ => format!("        long {v} = LireEntier((Console.ReadLine() ?? \"\").Trim());\n"),
                };
            }
            for x in &c {
                let k = match x {
                    Controle::Vide(v) => format!("{v}.Count == 0"),
                    Controle::AuMoins(v, m) => format!("{v} < {m}"),
                    Controle::Rang(v, t) => format!("{v} > {t}.Count"),
                };
                o += &format!("        if ({k}) {{\n            Arreter(\"{}\");\n        }}\n", message(x));
            }
            let appel = format!("{nom}({})", args(""));
            o += &match r.rend {
                T::D | T::LD | T::F => return None,
                T::N | T::S => format!("        Console.WriteLine({appel});\n"),
                T::B => format!("        Console.WriteLine({appel} ? \"{oui}\" : \"{non}\");\n"),
                T::L | T::LS => format!("        Console.WriteLine(string.Join(\" \", {appel}));\n"),
            };
            o += "    }\n}\n";
        }
        _ => return None,
    }
    Some(o)
}

const MOTS_SCRIPT: &[&str] = &["script", "programme", "program"];

/// La demande d'un script, ramenée à celle de la fonction qu'il contient. `None` : pas un script.
pub fn fonction_du_script(demande: &str) -> Option<String> {
    if demande.contains('\n') || demande.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|m| ["fonction", "function"].contains(&m)) {
        return None;
    }
    let net = |m: &str| m.to_lowercase().trim_matches(|c: char| !c.is_alphanumeric()).to_string();
    let mots: Vec<&str> = demande.split_whitespace().collect();
    let p = mots.iter().take(6).position(|m| MOTS_SCRIPT.contains(&net(m).as_str()))?;
    let anglais = super::en_anglais(demande) || net(mots[p]) == "program";
    let mut v: Vec<String> = mots.iter().map(|m| m.to_string()).collect();
    v[p] = if anglais { "function".into() } else { "fonction".into() };
    // Le début de la description : après « qui », « that », « to ».
    let d = (p + 1..v.len().min(p + 5)).find(|&i| ["qui", "that", "which", "to", "pour"].contains(&net(&v[i]).as_str()))? + 1;
    // « lit une liste et affiche… », « asks for a number and prints… » : seule la fin compte.
    if ["lit", "demande", "prend", "reads", "read", "asks", "ask", "takes", "take"].contains(&net(v.get(d)?).as_str()) {
        let et = (d..v.len()).find(|&i| ["et", "and", "puis", "then"].contains(&net(&v[i]).as_str()))?;
        v.drain(d..=et);
    }
    if ["affiche", "afficher", "affichant", "print", "prints", "display", "displays", "show", "shows"].contains(&net(v.get(d)?).as_str()) {
        let si = v.get(d + 1).is_some_and(|m| ["si", "if", "whether"].contains(&net(m).as_str()));
        v[d] = match (anglais, si) {
            (true, true) => "check",
            (true, false) => "find",
            (false, true) => "dit",
            (false, false) => "donne",
        }
        .into();
    }
    Some(v.join(" "))
}

/// Le script demandé : (langage, code), ou `None`. Les recettes qui demandent un exemple se taisent.
pub fn repondre(demande: &str) -> Option<(String, String)> {
    let f = fonction_du_script(demande)?;
    let d = super::lire(&f)?;
    let (r, _) = comprendre(super::charge()?, &d.texte, SEUILS)?;
    if r.exemple {
        return None;
    }
    Some((d.langage.clone(), script(r, &d.langage, super::en_anglais(demande))?))
}

#[cfg(test)]
mod essais {
    use super::super::{recette, RECETTES};
    use super::*;

    #[test]
    fn ramene_le_script_a_sa_fonction() {
        let f = |s: &str| fonction_du_script(s).unwrap_or_default();
        assert_eq!(f("Écris un script Python qui calcule la somme d'une liste."), "Écris un fonction Python qui calcule la somme d'une liste.");
        assert_eq!(f("Write a Rust program that reads a list and prints the maximum of a list."), "Write a Rust function that find the maximum of a list.");
        assert_eq!(f("Un programme qui demande un nombre et affiche si un nombre est premier"), "Un fonction qui dit si un nombre est premier");
        assert!(fonction_du_script("Écris une fonction qui trie une liste.").is_none());
        assert!(fonction_du_script("Donne le programme de la fête").is_none());
    }

    #[test]
    fn un_script_bash_appelle_sa_fonction() {
        let s = script(recette("addition").unwrap(), "bash", true).unwrap();
        assert!(s.starts_with("#!/usr/bin/env bash") && s.trim_end().ends_with("\"$@\""), "{s}");
        assert!(script(recette("addition").unwrap(), "sql", true).unwrap().contains("CREATE FUNCTION"));
    }

    #[test]
    fn pas_de_script_qui_deborde() {
        for l in ["javascript", "php", "rust", "c", "csharp"] {
            assert!(script(recette("factorielle").unwrap(), l, false).is_none());
            assert!(script(recette("produit_liste").unwrap(), l, false).is_none());
            assert!(script(recette("somme_cubes_liste").unwrap(), l, false).is_none());
            assert!(script(recette("somme_liste").unwrap(), l, false).is_some());
        }
        assert!(RECETTES.iter().all(|r| script(r, "python", true).is_some()));
    }
}
