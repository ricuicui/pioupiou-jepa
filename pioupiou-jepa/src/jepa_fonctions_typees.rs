// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Le petit langage des recettes écrit avec ses types (10/12) : les textes en Go, PHP, Rust et C#, et, dans tous les
//! langages, ce que le petit langage a appris ce jour-là : les nombres décimaux, les dates (un texte « AAAA-MM-JJ »)
//! et les fiches (factures, clients…). Bash et SQL sont dans `jepa_fonctions_bash_sql.rs`.
//!
//! Aucune réponse toute faite : le JEPA choisit la recette, ce fichier l'écrit instruction par instruction.
//! `None` : une tournure que la traduction ne sait pas écrire dans ce langage. `jepa_fonctions verifier-typees`
//! exécute toutes les fonctions et les compare à l'interprète.

use super::bash_sql::{preparer, type_de, Types};
use super::{poses, priorite, Expr, Instr, Recette, T};
use std::collections::{HashMap, HashSet};

// ——— Les fiches ———

/// Un champ : nom français, nom anglais, type.
pub type Champ = (&'static str, &'static str, T);

/// Une sorte de fiche : le paramètre (fr, en), le type (fr, en), ses champs.
pub struct Fiche {
    pub liste: (&'static str, &'static str),
    pub une: (&'static str, &'static str),
    pub champs: &'static [Champ],
}

pub const FICHES: &[Fiche] = &[
    Fiche { liste: ("factures", "invoices"), une: ("Facture", "Invoice"), champs: &[("numero", "number", T::S), ("date", "date", T::S), ("montant", "amount", T::D)] },
    Fiche { liste: ("commandes", "orders"), une: ("Commande", "Order"), champs: &[("numero", "number", T::S), ("date", "date", T::S), ("total", "total", T::D)] },
    Fiche { liste: ("clients", "customers"), une: ("Client", "Customer"), champs: &[("nom", "name", T::S), ("ville", "city", T::S), ("achats", "purchases", T::D)] },
    Fiche { liste: ("produits", "products"), une: ("Produit", "Product"), champs: &[("nom", "name", T::S), ("prix", "price", T::D), ("stock", "stock", T::N)] },
    Fiche { liste: ("employes", "employees"), une: ("Employe", "Employee"), champs: &[("nom", "name", T::S), ("embauche", "hired", T::S), ("salaire", "salary", T::D)] },
    Fiche { liste: ("taches", "tasks"), une: ("Tache", "Task"), champs: &[("titre", "title", T::S), ("echeance", "due", T::S), ("priorite", "priority", T::N)] },
];

/// La sorte de fiche d'un paramètre de recette (son nom français).
pub fn fiche(param: &str) -> Option<&'static Fiche> {
    FICHES.iter().find(|f| f.liste.0 == param)
}

/// Le nom d'un champ dans la langue de la demande.
pub fn champ(f: &Fiche, nom: &str, anglais: bool) -> Option<(&'static str, T)> {
    f.champs.iter().find(|c| c.0 == nom).map(|c| (if anglais { c.1 } else { c.0 }, c.2))
}

fn majuscule(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|x| x.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

// ——— Les expressions ———

struct Ecrit<'a> {
    l: &'a str,
    ts: bool,
    t: &'a Types,
    params: &'a [String],
    /// Les variables qui parcourent les lettres d'un texte : jamais vides.
    lettres: HashSet<String>,
    /// Rust : les variables qui parcourent une liste de textes sont prêtées, pas à soi.
    pretes: HashSet<String>,
    /// Combien de fois chaque variable est changée (Rust : `let` ou `let mut`).
    compte: HashMap<String, usize>,
    fiche: Option<&'static Fiche>,
    anglais: bool,
    rend: T,
}

impl Ecrit<'_> {
    fn ty(&self, x: &Expr) -> Option<T> {
        type_de(x, self.t)
    }

    fn v(&self, x: &str) -> String {
        if self.l == "php" { format!("${x}") } else { x.to_string() }
    }

    /// Un indice ou une taille, dans le type qu'attend le langage.
    fn indice(&self, i: &Expr) -> Option<String> {
        let s = self.nombre(i, 0, false, false)?;
        Some(match (self.l, i) {
            ("rust", Expr::N(_)) => s,
            ("rust", Expr::Var(_)) => format!("{s} as usize"),
            ("rust", _) => format!("({s}) as usize"),
            ("csharp", Expr::N(_)) => s,
            ("csharp", Expr::Var(_)) => format!("(int){s}"),
            ("csharp", _) => format!("(int)({s})"),
            _ => s,
        })
    }

    /// Un nombre. `reel` : le langage veut un décimal ici (Rust et Go ne mélangent pas les deux).
    fn nombre(&self, x: &Expr, p: usize, droite: bool, reel: bool) -> Option<String> {
        let l = self.l;
        let strict = matches!(l, "rust" | "go");
        // Un entier là où il faut un décimal : converti en entier d'abord.
        if reel && strict && self.ty(x)? == T::N && !matches!(x, Expr::N(_) | Expr::Op(..)) {
            let s = self.nombre(x, 0, false, false)?;
            return Some(if l == "rust" { format!("({s} as f64)") } else { format!("float64({s})") });
        }
        Some(match x {
            Expr::N(k) => if reel && l == "rust" { format!("{k}.0") } else { k.to_string() },
            Expr::D(s) => s.clone(),
            Expr::Var(v) if matches!(self.t.get(v)?, T::N | T::D) => self.v(v),
            Expr::Abs(y) => {
                let s = self.nombre(y, 0, false, reel)?;
                match l {
                    "rust" if matches!(**y, Expr::Var(_)) => format!("{s}.abs()"),
                    "rust" => format!("({s}).abs()"),
                    "javascript" => format!("Math.abs({s})"),
                    "csharp" => format!("Math.Abs({s})"),
                    "go" if self.ty(y)? == T::D => format!("math.Abs({s})"),
                    "c" => if self.ty(y)? == T::D { format!("fabs({s})") } else { format!("llabs({s})") },
                    _ => format!("abs({s})"),
                }
            }
            Expr::Taille(v) => {
                let (n, texte) = (self.v(v), self.t.get(v)? == &T::S);
                match l {
                    "python" => format!("len({n})"),
                    "javascript" => format!("{n}.length"),
                    "php" => if texte { format!("mb_strlen({n})") } else { format!("count({n})") },
                    "rust" => if texte { format!("({n}.chars().count() as i64)") } else { format!("({n}.len() as i64)") },
                    "go" => if texte { format!("utf8.RuneCountInString({n})") } else { format!("len({n})") },
                    "csharp" => if texte { format!("{n}.Length") } else { format!("{n}.Count") },
                    _ => return None,
                }
            }
            Expr::Case(v, i) if matches!(self.t.get(v)?, T::L | T::LD) && l != "c" => format!("{}[{}]", self.v(v), self.indice(i)?),
            Expr::Appel(f, a) if f == "num" => {
                let s = self.texte(a.first()?)?;
                match l {
                    "python" => format!("int({s})"),
                    "javascript" => format!("Number({s})"),
                    "php" => format!("(int) {s}"),
                    "rust" => format!("{s}.parse::<i64>().unwrap_or(0)"),
                    "go" => format!("entier({s})"),
                    "csharp" => format!("long.Parse({s})"),
                    _ => return None,
                }
            }
            Expr::Appel(f, a) if f == "round2" => {
                let a = a.first()?;
                // « (x / 100) × 100 » : x.
                let fois = match a { Expr::Op("/", y, c) if matches!(**c, Expr::N(100)) && self.ty(y)? == T::D => None, _ => Some(self.nombre(a, 4, false, true)?) };
                let fois = match (fois, a, l) {
                    (Some(s), _, "rust") => format!("{s} * 100.0"),
                    (Some(s), _, "go") => format!("{s}*100"),
                    (Some(s), ..) => format!("{s} * 100"),
                    (None, Expr::Op(_, y, _), _) => self.nombre(y, 0, false, true)?,
                    _ => return None,
                };
                let s = match l {
                    "python" | "php" => return Some(format!("round({}, 2)", self.nombre(a, 0, false, true)?)),
                    "csharp" => return Some(format!("Math.Round({}, 2, MidpointRounding.AwayFromZero)", self.nombre(a, 0, false, true)?)),
                    "javascript" => format!("Math.round({fois}) / 100"),
                    "rust" => format!("({fois}).round() / 100.0"),
                    "go" => format!("math.Round({fois}) / 100"),
                    _ => format!("round({fois}) / 100"),
                };
                if p > 4 || (p == 4 && droite) { format!("({s})") } else { s }
            }
            Expr::Op("-", z, y) if matches!(**z, Expr::N(0)) && matches!(**y, Expr::Var(_) | Expr::N(_)) => format!("-{}", self.nombre(y, 9, false, reel)?),
            Expr::Op(op @ ("+" | "-" | "*" | "/" | "%"), a, c) => {
                let reel = reel || self.ty(x)? == T::D;
                let k = priorite(op);
                if *op == "/" && !reel {
                    match l {
                        "javascript" => return Some(format!("Math.floor({} / {})", self.nombre(a, 4, false, false)?, self.nombre(c, 4, true, false)?)),
                        "php" => return Some(format!("intdiv({}, {})", self.nombre(a, 0, false, false)?, self.nombre(c, 0, false, false)?)),
                        _ => {}
                    }
                }
                // Un entier divisé par un entier pour un décimal : pas rencontré, pas écrit.
                if *op == "/" && reel && self.ty(x)? != T::D {
                    return None;
                }
                let signe = if *op == "/" && !reel && l == "python" { "//" } else { op };
                let s = format!("{} {signe} {}", self.nombre(a, k, false, reel)?, self.nombre(c, k, true, reel)?);
                if k < p || (k == p && droite) { format!("({s})") } else { s }
            }
            _ => return None,
        })
    }

    /// Un texte prêté (Rust : `&str`) ; ailleurs, le texte.
    fn texte(&self, x: &Expr) -> Option<String> {
        if self.l != "rust" {
            return self.texte_a_soi(x);
        }
        Some(match x {
            Expr::Texte(s) => format!("{s:?}"),
            Expr::Var(v) if self.params.contains(v) => v.clone(),
            Expr::Var(v) => format!("{v}.as_str()"),
            Expr::Case(v, i) if self.t.get(v)? == &T::LS => format!("{v}[{}].as_str()", self.indice(i)?),
            _ => format!("{}.as_str()", self.texte_a_soi(x)?),
        })
    }

    /// Un texte à soi (Rust : `String`).
    fn texte_a_soi(&self, x: &Expr) -> Option<String> {
        let l = self.l;
        Some(match x {
            Expr::Texte(s) => match l {
                "rust" if s.is_empty() => "String::new()".into(),
                "rust" => format!("{s:?}.to_string()"),
                "php" => format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('$', "\\$")),
                _ => format!("{s:?}"),
            },
            Expr::Var(v) if self.t.get(v)? == &T::S => match l {
                "rust" if self.params.contains(v) => format!("{v}.to_string()"),
                "rust" => format!("{v}.clone()"),
                _ => self.v(v),
            },
            Expr::Case(v, i) => {
                let (n, i, texte) = (self.v(v), self.indice(i)?, self.t.get(v)? == &T::S);
                match l {
                    "php" if texte => format!("mb_substr({n}, {i}, 1)"),
                    "rust" if texte => format!("{n}.chars().nth({i}).map(String::from).unwrap_or_default()"),
                    "rust" => format!("{n}[{i}].clone()"),
                    "go" if texte => format!("string([]rune({n})[{i}])"),
                    "csharp" if texte => format!("{n}[{i}].ToString()"),
                    _ => format!("{n}[{i}]"),
                }
            }
            Expr::Op("+", a, c) => match l {
                "rust" => format!("format!(\"{{}}{{}}\", {}, {})", self.texte(a)?, self.texte(c)?),
                "php" => format!("{} . {}", self.texte(a)?, self.texte(c)?),
                _ => format!("{} + {}", self.texte(a)?, self.texte(c)?),
            },
            Expr::Appel(f, a) => {
                let s = |i: usize| self.texte(a.get(i)?);
                // Le point qui suit un texte composé veut des parenthèses.
                let point = |i: usize| Some(match a.get(i)? { Expr::Op(..) if l != "rust" => format!("({})", self.texte(a.get(i)?)?), y => self.texte(y)? });
                match (f.as_str(), l) {
                    ("upper", "python") => format!("{}.upper()", point(0)?),
                    ("upper", "javascript") => format!("{}.toUpperCase()", point(0)?),
                    ("upper", "php") => format!("mb_strtoupper({})", s(0)?),
                    ("upper", "rust") => format!("{}.to_uppercase()", s(0)?),
                    ("upper", "go") => format!("strings.ToUpper({})", s(0)?),
                    ("upper", "csharp") => format!("{}.ToUpperInvariant()", point(0)?),
                    ("lower", "python") => format!("{}.lower()", point(0)?),
                    ("lower", "javascript") => format!("{}.toLowerCase()", point(0)?),
                    ("lower", "php") => format!("mb_strtolower({})", s(0)?),
                    ("lower", "rust") => format!("{}.to_lowercase()", s(0)?),
                    ("lower", "go") => format!("strings.ToLower({})", s(0)?),
                    ("lower", "csharp") => format!("{}.ToLowerInvariant()", point(0)?),
                    ("rev", "python") => format!("{}[::-1]", point(0)?),
                    ("rev", "javascript") => format!("[...{}].reverse().join(\"\")", s(0)?),
                    ("rev", "php") => format!("implode(\"\", array_reverse(mb_str_split({})))", s(0)?),
                    ("rev", "rust") => format!("{}.chars().rev().collect::<String>()", s(0)?),
                    ("rev", "go") => format!("aLEnvers({})", s(0)?),
                    ("rev", "csharp") => format!("new string({}.Reverse().ToArray())", point(0)?),
                    ("join", _) => {
                        let Expr::Var(v) = a.first()? else { return None };
                        if !matches!(self.t.get(v)?, T::LS) {
                            return None;
                        }
                        let (n, e) = (self.v(v), s(1)?);
                        match l {
                            "python" => format!("{e}.join({n})"),
                            "javascript" | "rust" => format!("{n}.join({e})"),
                            "php" => format!("implode({e}, {n})"),
                            "go" => format!("strings.Join({n}, {e})"),
                            "csharp" => format!("string.Join({e}, {n})"),
                            _ => return None,
                        }
                    }
                    ("sub", _) => {
                        let (Expr::N(i), Expr::N(j)) = (a.get(1)?, a.get(2)?) else { return None };
                        match l {
                            "python" => format!("{}[{i}:{j}]", point(0)?),
                            "javascript" => format!("{}.slice({i}, {j})", point(0)?),
                            "php" => format!("mb_substr({}, {i}, {})", s(0)?, j - i),
                            "rust" if *i == 0 => format!("{}.chars().take({j}).collect::<String>()", s(0)?),
                            "rust" => format!("{}.chars().skip({i}).take({}).collect::<String>()", s(0)?, j - i),
                            "go" => format!("string([]rune({})[{i}:{j}])", s(0)?),
                            "csharp" => format!("{}.Substring({i}, {})", point(0)?, j - i),
                            _ => return None,
                        }
                    }
                    ("today", "python") => "datetime.date.today().isoformat()".into(),
                    ("today", "javascript") => "new Date().toLocaleDateString(\"sv-SE\")".into(),
                    ("today", "php") => "date(\"Y-m-d\")".into(),
                    ("today", "rust") => "date_du_jour()".into(),
                    ("today", "go") => "time.Now().Format(\"2006-01-02\")".into(),
                    ("today", "csharp") => "DateTime.Today.ToString(\"yyyy-MM-dd\")".into(),
                    _ => return None,
                }
            }
            _ => return None,
        })
    }

    /// Une liste à soi.
    fn liste(&self, x: &Expr, t: T) -> Option<String> {
        let l = self.l;
        Some(match x {
            Expr::Vide => match l {
                "rust" => "Vec::new()".into(),
                "go" => format!("{}{{}}", self.nom_type(t)?),
                "csharp" => format!("new {}()", self.nom_type(t)?),
                _ => "[]".into(),
            },
            Expr::Var(v) | Expr::Copie(v) => match l {
                "python" => format!("list({v})"),
                "javascript" => format!("[...{v}]"),
                "php" => format!("${v}"),
                "rust" => format!("{v}.to_vec()"),
                "go" => format!("append({}(nil), {v}...)", self.nom_type(t)?),
                "csharp" => format!("new {}({v})", self.nom_type(t)?),
                _ => return None,
            },
            Expr::Appel(f, a) if f == "words" => {
                let s = self.texte(a.first()?)?;
                match l {
                    "python" => format!("{s}.split()"),
                    "javascript" => format!("{s}.split(/\\s+/).filter(Boolean)"),
                    "php" => format!("preg_split('/\\s+/u', {s}, -1, PREG_SPLIT_NO_EMPTY)"),
                    "rust" => format!("{s}.split_whitespace().map(String::from).collect()"),
                    "go" => format!("strings.Fields({s})"),
                    "csharp" => format!("{s}.Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries).ToList()"),
                    _ => return None,
                }
            }
            Expr::Appel(f, a) if f == "cut" => {
                let (s, e) = (self.texte(a.first()?)?, self.texte(a.get(1)?)?);
                match l {
                    "python" | "javascript" => format!("{s}.split({e})"),
                    "php" => format!("explode({e}, {s})"),
                    "rust" => format!("{s}.split({e}).map(String::from).collect()"),
                    "go" => format!("strings.Split({s}, {e})"),
                    "csharp" => format!("{s}.Split({e}).ToList()"),
                    _ => return None,
                }
            }
            _ => return None,
        })
    }

    /// Une condition (ou un oui / non).
    fn condition(&self, x: &Expr, p: usize, droite: bool) -> Option<String> {
        let l = self.l;
        let py = l == "python";
        Some(match x {
            Expr::Vrai(v) => if py { majuscule(&v.to_string()) } else { v.to_string() },
            Expr::Var(v) if self.t.get(v)? == &T::B => self.v(v),
            Expr::Pas(y) => match (&**y, l) {
                (Expr::Dans(..), "python") => self.condition(y, 0, false)?.replacen(" in ", " not in ", 1),
                (_, "python") => format!("not {}", self.condition(y, 9, false)?),
                // « !f(x) === 1 » se lit « (!f(x)) === 1 » en PHP.
                (_, "php") => format!("!{}", self.condition(y, 9, false)?.trim_end_matches(" === 1")),
                _ => format!("!{}", self.condition(y, 9, false)?),
            },
            Expr::Dans(v, y) => {
                let (n, t) = (self.v(v), *self.t.get(v)?);
                match (t, l) {
                    (T::S | T::LS, "python") => format!("{} in {n}", self.texte(y)?),
                    (T::S | T::LS, "javascript") => format!("{n}.includes({})", self.texte(y)?),
                    (T::S, "php") => format!("str_contains({n}, {})", self.texte(y)?),
                    (T::LS, "php") => format!("in_array({}, {n}, true)", self.texte(y)?),
                    (T::S, "rust") => format!("{n}.contains({})", self.texte(y)?),
                    (T::LS, "rust") => format!("{n}.iter().any(|y| y == {})", self.texte(y)?),
                    (T::S, "go") => format!("strings.Contains({n}, {})", self.texte(y)?),
                    (T::LS, "go") => format!("slices.Contains({n}, {})", self.texte(y)?),
                    (T::S | T::LS, "csharp") => format!("{n}.Contains({})", self.texte(y)?),
                    (T::L, "python") => format!("{} in {n}", self.nombre(y, 3, false, false)?),
                    (T::L, "javascript") => format!("{n}.includes({})", self.nombre(y, 0, false, false)?),
                    (T::L, "php") => format!("in_array({}, {n}, true)", self.nombre(y, 0, false, false)?),
                    (T::L, "rust") => format!("{n}.contains(&{})", self.nombre(y, 9, false, false)?),
                    (T::L, "go") => format!("slices.Contains({n}, {})", self.nombre(y, 0, false, false)?),
                    (T::L, "csharp") => format!("{n}.Contains({})", self.nombre(y, 0, false, false)?),
                    _ => return None,
                }
            }
            Expr::Appel(f, a) => {
                let y = a.first()?;
                let s = self.texte(y)?;
                // Une lettre lue dans un texte n'est jamais vide.
                let lettre = matches!(y, Expr::Var(v) if self.lettres.contains(v));
                let motif = match f.as_str() { "isvowel" => "[aeiouAEIOU]", "isalpha" => "\\p{L}", "isdigit" => "[0-9]", _ => "\\s" };
                match (f.as_str(), l) {
                    ("isvowel", "python") => format!("{s} in \"aeiouAEIOU\""),
                    (_, "python") => format!("{s}.{f}()"),
                    ("isupper", "javascript") => format!("({s} !== {s}.toLowerCase() && {s} === {s}.toUpperCase())"),
                    ("islower", "javascript") => format!("({s} !== {s}.toUpperCase() && {s} === {s}.toLowerCase())"),
                    ("isvowel", "javascript") => format!("\"aeiouAEIOU\".includes({s})"),
                    (_, "javascript") => format!("/^{motif}+$/u.test({s})"),
                    ("isupper", "php") => format!("(mb_strtolower({s}) !== {s} && mb_strtoupper({s}) === {s})"),
                    ("islower", "php") => format!("(mb_strtoupper({s}) !== {s} && mb_strtolower({s}) === {s})"),
                    ("isvowel", "php") if lettre => format!("str_contains(\"aeiouAEIOU\", {s})"),
                    (_, "php") => format!("preg_match('/^{motif}+$/Du', {s}) === 1"),
                    ("isupper", "rust") => format!("({s} != {s}.to_lowercase() && {s} == {s}.to_uppercase())"),
                    ("islower", "rust") => format!("({s} != {s}.to_uppercase() && {s} == {s}.to_lowercase())"),
                    ("isvowel", "rust") if lettre => format!("\"aeiouAEIOU\".contains({s})"),
                    (_, "rust") => {
                        let c = match f.as_str() { "isvowel" => "|c| \"aeiouAEIOU\".contains(c)", "isalpha" => "char::is_alphabetic", "isdigit" => "|c| c.is_ascii_digit()", _ => "char::is_whitespace" };
                        if lettre { format!("{s}.chars().all({c})") } else { format!("(!{s}.is_empty() && {s}.chars().all({c}))") }
                    }
                    ("isupper", "go") => format!("({s} != strings.ToLower({s}) && {s} == strings.ToUpper({s}))"),
                    ("islower", "go") => format!("({s} != strings.ToUpper({s}) && {s} == strings.ToLower({s}))"),
                    ("isvowel", "go") if lettre => format!("strings.Contains(\"aeiouAEIOU\", {s})"),
                    ("isvowel", "go") => format!("seulement({s}, func(c rune) bool {{ return strings.ContainsRune(\"aeiouAEIOU\", c) }})"),
                    ("isdigit", "go") => format!("seulement({s}, func(c rune) bool {{ return c >= '0' && c <= '9' }})"),
                    ("isalpha", "go") => format!("seulement({s}, unicode.IsLetter)"),
                    ("isspace", "go") => format!("seulement({s}, unicode.IsSpace)"),
                    ("isupper", "csharp") => format!("({s} != {s}.ToLowerInvariant() && {s} == {s}.ToUpperInvariant())"),
                    ("islower", "csharp") => format!("({s} != {s}.ToUpperInvariant() && {s} == {s}.ToLowerInvariant())"),
                    ("isvowel", "csharp") if lettre => format!("\"aeiouAEIOU\".Contains({s})"),
                    (_, "csharp") => {
                        let c = match f.as_str() { "isvowel" => "c => \"aeiouAEIOU\".Contains(c)", "isalpha" => "char.IsLetter", "isdigit" => "char.IsAsciiDigit", _ => "char.IsWhiteSpace" };
                        if lettre { format!("{s}.All({c})") } else { format!("({s}.Length > 0 && {s}.All({c}))") }
                    }
                    _ => return None,
                }
            }
            Expr::Op(op @ ("&&" | "||"), a, c) => {
                let k = priorite(op);
                let signe = match (*op, py) { ("&&", true) => "and", ("||", true) => "or", _ => op };
                let s = format!("{} {signe} {}", self.condition(a, k, false)?, self.condition(c, k, true)?);
                if k < p || (k == p && droite) || (k == 1 && p == 0 && droite) { format!("({s})") } else { s }
            }
            Expr::Op(op @ ("==" | "!=" | "<" | ">" | "<=" | ">="), a, c) => {
                let signe = match (*op, l) { ("==", "javascript" | "php") => "===", ("!=", "javascript" | "php") => "!==", _ => op };
                let s = if self.ty(a)? == T::S {
                    let (a, c) = (self.texte(a)?, self.texte(c)?);
                    match (*op, l) {
                        ("<" | ">" | "<=" | ">=", "php") => format!("strcmp({a}, {c}) {op} 0"),
                        ("<" | ">" | "<=" | ">=", "csharp") => format!("string.CompareOrdinal({a}, {c}) {op} 0"),
                        _ => format!("{a} {signe} {c}"),
                    }
                } else {
                    let reel = self.ty(a)? == T::D || self.ty(c)? == T::D;
                    // PHP : 1 === 1.0 est faux.
                    let signe = if reel && l == "php" { op } else { signe };
                    format!("{} {signe} {}", self.nombre(a, 2, false, reel)?, self.nombre(c, 2, true, reel)?)
                };
                if p > 2 || (p == 2 && droite) { format!("({s})") } else { s }
            }
            _ => return None,
        })
    }

    /// Une valeur de type `t`, à soi.
    fn valeur(&self, x: &Expr, t: T) -> Option<String> {
        match t {
            T::N => self.nombre(x, 0, false, false),
            T::D => self.nombre(x, 0, false, true),
            T::B => self.condition(x, 0, false),
            T::S => self.texte_a_soi(x),
            _ => self.liste(x, t),
        }
    }

    fn nom_type(&self, t: T) -> Option<String> {
        let une = || self.fiche.map(|f| if self.anglais { f.une.1 } else { f.une.0 });
        Some(match (self.l, t) {
            ("javascript", T::N | T::D) => "number".into(),
            ("javascript", T::B) => "boolean".into(),
            ("javascript", T::S) => "string".into(),
            ("javascript", T::L | T::LD) => "number[]".into(),
            ("javascript", T::LS) => "string[]".into(),
            ("javascript", T::F) => format!("{}[]", une()?),
            ("rust", T::N) => "i64".into(),
            ("rust", T::D) => "f64".into(),
            ("rust", T::B) => "bool".into(),
            ("rust", T::S) => "String".into(),
            ("rust", T::L) => "Vec<i64>".into(),
            ("rust", T::LD) => "Vec<f64>".into(),
            ("rust", T::LS) => "Vec<String>".into(),
            ("rust", T::F) => format!("Vec<{}>", une()?),
            ("go", T::N) => "int".into(),
            ("go", T::D) => "float64".into(),
            ("go", T::B) => "bool".into(),
            ("go", T::S) => "string".into(),
            ("go", T::L) => "[]int".into(),
            ("go", T::LD) => "[]float64".into(),
            ("go", T::LS) => "[]string".into(),
            ("go", T::F) => format!("[]{}", une()?),
            ("csharp", T::N) => "long".into(),
            ("csharp", T::D) => "double".into(),
            ("csharp", T::B) => "bool".into(),
            ("csharp", T::S) => "string".into(),
            ("csharp", T::L) => "List<long>".into(),
            ("csharp", T::LD) => "List<double>".into(),
            ("csharp", T::LS) => "List<string>".into(),
            ("csharp", T::F) => format!("List<{}>", une()?),
            ("c", T::N) => "long long".into(),
            ("c", T::D) => "double".into(),
            ("c", T::B) => "bool".into(),
            _ => return None,
        })
    }

    // ——— Les instructions ———

    fn bloc(&self, v: &[Instr], n: usize, connus: &mut HashSet<String>, o: &mut String) -> Option<()> {
        let l = self.l;
        let py = l == "python";
        let fin = if py || l == "go" { "" } else { ";" };
        let r = match l { "javascript" => "  ", "go" => "\t", _ => "    " }.repeat(n);
        let ferme = |o: &mut String| if !py { *o += &format!("{r}}}\n") };
        for i in v {
            match i {
                Instr::Rend(x) => {
                    // Une variable de la fonction est donnée telle quelle, sans copie.
                    let s = match x {
                        Expr::Var(k) if !self.params.contains(k) && !self.pretes.contains(k) || l != "rust" && !matches!(self.rend, T::L | T::LD | T::LS | T::F) => self.v(k),
                        _ => self.valeur(x, self.rend)?,
                    };
                    *o += &format!("{r}return {s}{fin}\n");
                }
                Instr::Pose(k, x) => {
                    let t = *self.t.get(k)?;
                    // « r = r + x » sur un texte : ajouté au bout.
                    if t == T::S
                        && let Expr::Op("+", a, c) = x
                        && matches!(&**a, Expr::Var(v) if v == k)
                        && connus.contains(k)
                    {
                        *o += &match l {
                            "rust" => format!("{r}{k}.push_str({});\n", self.texte(c)?),
                            "php" => format!("{r}${k} .= {};\n", self.texte(c)?),
                            _ => format!("{r}{k} += {}{fin}\n", self.texte(c)?),
                        };
                        continue;
                    }
                    let neuf = connus.insert(k.clone());
                    let seul = self.compte.get(k) == Some(&1);
                    let s = self.valeur(x, t)?;
                    *o += &match (l, neuf) {
                        ("go", true) => {
                            // « c := 0 » serait un entier : le type est écrit pour un décimal.
                            if t == T::D && matches!(x, Expr::N(_)) { format!("{r}var {k} float64 = {s}\n") } else { format!("{r}{k} := {s}\n") }
                        }
                        ("rust", true) => {
                            let ty = if matches!(x, Expr::Vide | Expr::Appel(..)) && matches!(t, T::L | T::LS | T::LD) { format!(": {}", self.nom_type(t)?) } else { String::new() };
                            format!("{r}let {}{k}{ty} = {s};\n", if seul { "" } else { "mut " })
                        }
                        ("javascript", true) => {
                            let ty = if self.ts && matches!(x, Expr::Vide) { format!(": {}", self.nom_type(t)?) } else { String::new() };
                            format!("{r}{} {k}{ty} = {s};\n", if seul || matches!(t, T::L | T::LS | T::LD | T::F) { "const" } else { "let" })
                        }
                        ("csharp" | "c", true) => format!("{r}{} {k} = {s};\n", self.nom_type(t)?),
                        _ => format!("{r}{} = {s}{fin}\n", self.v(k)),
                    };
                }
                Instr::Ajoute(k, x) => {
                    let s = self.valeur(x, match self.t.get(k)? { T::LS => T::S, T::LD => T::D, _ => T::N })?;
                    *o += &match l {
                        "python" => format!("{r}{k}.append({s})\n"),
                        "php" => format!("{r}${k}[] = {s};\n"),
                        "go" => format!("{r}{k} = append({k}, {s})\n"),
                        "csharp" => format!("{r}{k}.Add({s});\n"),
                        "javascript" | "rust" => format!("{r}{k}.push({s});\n"),
                        _ => return None,
                    };
                }
                Instr::Trie(k) => {
                    let t = *self.t.get(k)?;
                    *o += &match l {
                        "python" => format!("{r}{k}.sort()\n"),
                        "javascript" if t == T::LS => format!("{r}{k}.sort();\n"),
                        "javascript" => format!("{r}{k}.sort((a, b) => a - b);\n"),
                        "php" if t == T::LS => format!("{r}sort(${k}, SORT_STRING);\n"),
                        "php" => format!("{r}sort(${k});\n"),
                        "rust" if t == T::LD => format!("{r}{k}.sort_by(f64::total_cmp);\n"),
                        "rust" => format!("{r}{k}.sort();\n"),
                        "go" => format!("{r}slices.Sort({k})\n"),
                        "csharp" if t == T::LS => format!("{r}{k}.Sort(string.CompareOrdinal);\n"),
                        "csharp" => format!("{r}{k}.Sort();\n"),
                        _ => return None,
                    };
                }
                Instr::TriePar(k, c, inverse) => {
                    let (c, t) = champ(self.fiche?, c, self.anglais)?;
                    let (a, b) = if *inverse { ("b", "a") } else { ("a", "b") };
                    *o += &match l {
                        "python" => format!("{r}{k}.sort(key=lambda x: x[\"{c}\"]{})\n", if *inverse { ", reverse=True" } else { "" }),
                        "javascript" if t == T::S => format!("{r}{k}.sort((a, b) => ({a}.{c} < {b}.{c} ? -1 : {a}.{c} > {b}.{c} ? 1 : 0));\n"),
                        "javascript" => format!("{r}{k}.sort((a, b) => {a}.{c} - {b}.{c});\n"),
                        "php" if t == T::S => format!("{r}usort(${k}, fn ($a, $b) => strcmp(${a}[\"{c}\"], ${b}[\"{c}\"]));\n"),
                        "php" => format!("{r}usort(${k}, fn ($a, $b) => ${a}[\"{c}\"] <=> ${b}[\"{c}\"]);\n"),
                        "rust" => format!("{r}{k}.sort_by(|a, b| {a}.{c}.{}(&{b}.{c}));\n", if t == T::D { "total_cmp" } else { "cmp" }),
                        "go" => format!("{r}sort.SliceStable({k}, func(i, j int) bool {{ return {k}[i].{0} {1} {k}[j].{0} }})\n", majuscule(c), if *inverse { ">" } else { "<" }),
                        "csharp" => format!("{r}{k} = {k}.OrderBy{}(x => x.{}{}).ToList();\n", if *inverse { "Descending" } else { "" }, majuscule(c), if t == T::S { ", StringComparer.Ordinal" } else { "" }),
                        _ => return None,
                    };
                }
                Instr::Pour(k, t, b) => {
                    let ty = *self.t.get(t)?;
                    let marge = format!("{r}{}", if l == "javascript" { "  " } else if l == "go" { "\t" } else { "    " });
                    *o += &match (l, ty) {
                        (_, T::F) => return None,
                        ("python", _) => format!("{r}for {k} in {t}:\n"),
                        ("javascript", _) => format!("{r}for (const {k} of {t}) {{\n"),
                        ("php", T::S) => format!("{r}foreach (mb_str_split(${t}) as ${k}) {{\n"),
                        ("php", _) => format!("{r}foreach (${t} as ${k}) {{\n"),
                        ("rust", T::S) => format!("{r}for {k} in {t}.chars().map(String::from) {{\n"),
                        ("rust", T::LS) => format!("{r}for {k} in {t}.iter() {{\n"),
                        ("rust", _) => format!("{r}for &{k} in {t}.iter() {{\n"),
                        ("go", T::S) => format!("{r}for _, lettre{0} := range {t} {{\n{marge}{k} := string(lettre{0})\n", majuscule(k)),
                        ("go", _) => format!("{r}for _, {k} := range {t} {{\n"),
                        ("csharp", T::S) => format!("{r}foreach (char lettre{} in {t}) {{\n{marge}string {k} = lettre{0}.ToString();\n", majuscule(k)),
                        ("csharp", _) => format!("{r}foreach ({} {k} in {t}) {{\n", self.nom_type(match ty { T::LS => T::S, T::LD => T::D, _ => T::N })?),
                        _ => return None,
                    };
                    let mut c = connus.clone();
                    c.insert(k.clone());
                    self.bloc(b, n + 1, &mut c, o)?;
                    ferme(o);
                }
                Instr::Si(c, a, d) => {
                    let c = self.condition(c, 0, false)?;
                    *o += &match l {
                        "python" => format!("{r}if {c}:\n"),
                        "rust" | "go" => format!("{r}if {} {{\n", sans_parentheses(&c)),
                        _ => format!("{r}if ({}) {{\n", sans_parentheses(&c)),
                    };
                    self.bloc(a, n + 1, &mut connus.clone(), o)?;
                    if !d.is_empty() {
                        *o += &if py { format!("{r}else:\n") } else { format!("{r}}} else {{\n") };
                        self.bloc(d, n + 1, &mut connus.clone(), o)?;
                    }
                    ferme(o);
                }
                Instr::Tant(c, a) => {
                    let c = self.condition(c, 0, false)?;
                    *o += &match l {
                        "python" => format!("{r}while {c}:\n"),
                        "rust" => format!("{r}while {} {{\n", sans_parentheses(&c)),
                        "go" => format!("{r}for {} {{\n", sans_parentheses(&c)),
                        _ => format!("{r}while ({}) {{\n", sans_parentheses(&c)),
                    };
                    self.bloc(a, n + 1, &mut connus.clone(), o)?;
                    ferme(o);
                }
            }
        }
        Some(())
    }
}

/// « (a && b) » → « a && b », si la première parenthèse ferme bien à la fin.
fn sans_parentheses(s: &str) -> &str {
    if !s.starts_with('(') || !s.ends_with(')') {
        return s;
    }
    let mut p = 0;
    for (i, c) in s.char_indices() {
        match c {
            '(' => p += 1,
            ')' => p -= 1,
            _ => {}
        }
        if p == 0 && i + 1 < s.len() {
            return s;
        }
    }
    &s[1..s.len() - 1]
}

/// Ce dont une fonction se sert parfois : (langage, marque dans le code, aide).
const AIDES: &[(&str, &str, &str)] = &[
    ("go", "seulement(", "\nfunc seulement(s string, accepte func(rune) bool) bool {\n\tfor _, c := range s {\n\t\tif !accepte(c) {\n\t\t\treturn false\n\t\t}\n\t}\n\treturn s != \"\"\n}\n"),
    ("go", "aLEnvers(", "\nfunc aLEnvers(s string) string {\n\tlettres := []rune(s)\n\tslices.Reverse(lettres)\n\treturn string(lettres)\n}\n"),
    ("go", "entier(", "\nfunc entier(s string) int {\n\tn, _ := strconv.Atoi(s)\n\treturn n\n}\n"),
    ("go", " abs(", "\nfunc abs(x int) int {\n\tif x < 0 {\n\t\treturn -x\n\t}\n\treturn x\n}\n"),
    (
        "rust",
        "date_du_jour(",
        "\nfn date_du_jour() -> String {\n    let secondes = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);\n    let z = secondes / 86400 + 719468;\n    let siecle = z / 146097;\n    let jour = z - siecle * 146097;\n    let an = (jour - jour / 1460 + jour / 36524 - jour / 146096) / 365;\n    let reste = jour - (365 * an + an / 4 - an / 100);\n    let m = (5 * reste + 2) / 153;\n    let mois = if m < 10 { m + 3 } else { m - 9 };\n    let annee = an + siecle * 400 + i64::from(mois <= 2);\n    format!(\"{annee:04}-{mois:02}-{:02}\", reste - (153 * m + 2) / 5 + 1)\n}\n",
    ),
];

/// Les bibliothèques : (langage, marque dans le code, ligne).
const IMPORTS: &[(&str, &str, &str)] = &[
    ("python", "datetime.", "import datetime"),
    ("go", "math.", "math"),
    ("go", "slices.", "slices"),
    ("go", "sort.", "sort"),
    ("go", "strconv.", "strconv"),
    ("go", "strings.", "strings"),
    ("go", "time.", "time"),
    ("go", "unicode.", "unicode"),
    ("go", "utf8.", "unicode/utf8"),
    ("c", "round(", "#include <math.h>"),
    ("c", "fabs(", "#include <math.h>"),
    ("c", "bool", "#include <stdbool.h>"),
    ("c", "llabs(", "#include <stdlib.h>"),
];

/// Ce que cette recette demande au petit langage depuis le 10/12 : l'ancienne traduction ne la connaît pas.
pub fn neuve(r: &Recette) -> bool {
    matches!(r.rend, T::D | T::LD | T::F) || r.types().iter().any(|t| matches!(t, T::D | T::LD | T::F)) || ["num(", "sub(", "today(", "cut(", "round2(", "sortby(", "sortdesc("].iter().any(|m| r.corps.contains(m))
}

/// La recette en `langage` (python, javascript, typescript, php, go, rust, csharp, et c pour les seuls nombres).
pub fn traduire(r: &Recette, langage: &str, nom: &str, params: &[String], entete: Option<&str>, anglais: bool) -> Option<String> {
    let ts = langage == "typescript";
    let l = if ts { "javascript" } else { langage };
    // Une signature déjà écrite : seulement là où les types n'ont pas à être relus.
    if entete.is_some() && !matches!(l, "python" | "javascript" | "php") {
        return None;
    }
    if params.iter().any(|p| ["len", "list", "abs", "range", "round", "int", "math", "datetime", "strings", "sort", "slices", "time", "unicode", "utf8", "string", "Math", "Number"].contains(&p.as_str())) {
        return None;
    }
    let (v, types, _) = preparer(r, nom, params)?;
    if l == "c" && types.values().any(|t| !matches!(t, T::N | T::D | T::B)) {
        return None;
    }
    let mut compte = HashMap::new();
    poses(&v, &mut compte, false);
    let compte = compte.into_iter().map(|(k, n)| (k.to_string(), n)).collect();
    let (mut lettres, mut pretes) = (HashSet::new(), HashSet::new());
    parcours(&v, &types, T::S, &mut lettres);
    parcours(&v, &types, T::LS, &mut pretes);
    let fiche = r.params.iter().find_map(|p| fiche(p));
    let e = Ecrit { l, ts, t: &types, params, lettres, pretes, compte, fiche, anglais, rend: r.rend };
    let mut connus: HashSet<String> = params.iter().cloned().collect();
    let mut corps = String::new();
    e.bloc(&v, 1, &mut connus, &mut corps)?;

    let emprunt = |t: T| -> Option<String> {
        Some(match (l, t) {
            ("rust", T::S) => "&str".into(),
            ("rust", T::L) => "&[i64]".into(),
            ("rust", T::LD) => "&[f64]".into(),
            ("rust", T::LS) => "&[String]".into(),
            ("rust", T::F) => format!("&[{}]", if anglais { fiche?.une.1 } else { fiche?.une.0 }),
            _ => e.nom_type(t)?,
        })
    };
    let ps: Option<Vec<String>> = params
        .iter()
        .zip(r.types())
        .map(|(p, t)| {
            Some(match l {
                "python" => p.clone(),
                "javascript" if !ts => p.clone(),
                "php" => format!("${p}"),
                "go" => format!("{p} {}", emprunt(t)?),
                "csharp" | "c" => format!("{} {p}", emprunt(t)?),
                _ => format!("{p}: {}", emprunt(t)?),
            })
        })
        .collect();
    let ps = ps?.join(", ");
    let tete = match (entete, l) {
        (Some(x), _) => x.trim_end().trim_end_matches(['{', ':']).trim_end().to_string(),
        (_, "python") => format!("def {nom}({ps})"),
        (_, "javascript") if ts => format!("function {nom}({ps}): {}", e.nom_type(r.rend)?),
        (_, "javascript" | "php") => format!("function {nom}({ps})"),
        (_, "go") => format!("func {nom}({ps}) {}", e.nom_type(r.rend)?),
        (_, "rust") => format!("fn {nom}({ps}) -> {}", e.nom_type(r.rend)?),
        (_, "csharp") => format!("static {} {nom}({ps})", e.nom_type(r.rend)?),
        (_, "c") => format!("{} {nom}({ps})", e.nom_type(r.rend)?),
        _ => return None,
    };
    let py = l == "python";
    let marge = match l { "javascript" => "  ", "go" => "\t", _ => "    " };
    let notes: String = remarques(r, anglais).iter().map(|x| format!("{marge}{} {x}\n", if py { "#" } else { "//" })).collect();
    let mut o = format!("{tete}{}\n{notes}{corps}{}", if py { ":" } else { " {" }, if py { "" } else { "}\n" });
    for (_, marque, aide) in AIDES.iter().filter(|a| a.0 == l) {
        if o.contains(marque) {
            o += aide;
        }
    }
    let sorte = match fiche { Some(f) => structure(f, l, ts, anglais).unwrap_or_default(), None => String::new() };
    let mut imports: Vec<&str> = IMPORTS.iter().filter(|(x, m, _)| *x == l && o.contains(m)).map(|x| x.2).collect();
    imports.dedup();
    let imports = match (l, imports.len()) {
        (_, 0) => String::new(),
        ("go", 1) => format!("import \"{}\"\n\n", imports[0]),
        ("go", _) => format!("import (\n{})\n\n", imports.iter().map(|x| format!("\t\"{x}\"\n")).collect::<String>()),
        ("python", _) => format!("{}\n\n\n", imports.join("\n")),
        _ => format!("{}\n\n", imports.join("\n")),
    };
    Some(format!("{imports}{sorte}{o}"))
}

/// Les remarques à écrire dans la fonction.
pub fn remarques(r: &Recette, anglais: bool) -> Vec<&'static str> {
    let mut v = Vec::new();
    let mut dit = |fr: &'static str, en: &'static str| v.push(if anglais { en } else { fr });
    if r.plein {
        dit("La liste ne doit pas être vide.", "The list must not be empty.");
    }
    if r.params.contains(&"taux") || r.params.contains(&"pourcentage") {
        dit("Le taux est en pourcentage : 20 pour 20 %.", "The rate is a percentage: 20 means 20%.");
    }
    if r.params.contains(&"cours") {
        dit("Le cours du jour est à donner : il change sans cesse.", "Pass today's exchange rate: it changes all the time.");
    }
    let dates = ["naissance", "debut", "fin", "echeance", "jour"];
    if r.params.iter().any(|p| dates.contains(p)) || r.params.iter().any(|p| fiche(p).is_some_and(|f| f.champs.iter().any(|c| matches!(c.0, "date" | "embauche" | "echeance") && r.corps.contains(&format!("\"{}\"", c.0))))) {
        dit("Les dates sont écrites AAAA-MM-JJ.", "Dates are written YYYY-MM-DD.");
    }
    v
}

fn structure(f: &Fiche, l: &str, ts: bool, anglais: bool) -> Option<String> {
    let nom = if anglais { f.une.1 } else { f.une.0 };
    let ty = |t: T| match (l, t) {
        ("javascript", T::S) => "string",
        ("javascript", _) => "number",
        ("rust", T::S) => "String",
        ("rust", T::D) => "f64",
        ("rust", _) => "i64",
        ("go", T::S) => "string",
        ("go", T::D) => "float64",
        ("go", _) => "int",
        (_, T::S) => "string",
        (_, T::D) => "double",
        _ => "long",
    };
    let champs = |f2: &dyn Fn(&str, &str) -> String| f.champs.iter().map(|c| f2(if anglais { c.1 } else { c.0 }, ty(c.2))).collect::<String>();
    Some(match l {
        "javascript" if ts => format!("interface {nom} {{\n{}}}\n\n", champs(&|n, t| format!("  {n}: {t};\n"))),
        "rust" => format!("#[derive(Clone, Debug)]\nstruct {nom} {{\n{}}}\n\n", champs(&|n, t| format!("    {n}: {t},\n"))),
        "go" => format!("type {nom} struct {{\n{}}}\n\n", champs(&|n, t| format!("\t{} {t}\n", majuscule(n)))),
        "csharp" => format!("record {nom}({});\n\n", champs(&|n, t| format!("{t} {}, ", majuscule(n))).trim_end_matches(", ")),
        _ => return None,
    })
}

/// Les variables qui parcourent quelque chose de type `quoi`.
fn parcours(v: &[Instr], t: &Types, quoi: T, s: &mut HashSet<String>) {
    for i in v {
        match i {
            Instr::Pour(k, l, b) => {
                if t.get(l) == Some(&quoi) {
                    s.insert(k.clone());
                }
                parcours(b, t, quoi, s);
            }
            Instr::Si(_, a, b) => {
                parcours(a, t, quoi, s);
                parcours(b, t, quoi, s);
            }
            Instr::Tant(_, a) => parcours(a, t, quoi, s),
            _ => {}
        }
    }
}
