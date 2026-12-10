// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Le petit langage des recettes traduit en Bash (3.2 et plus) et en SQL (PostgreSQL, PL/pgSQL) (10/12 : une
//! demande en Bash ou en SQL recevait une fonction Python).
//!
//! Aucune réponse toute faite ici : le JEPA choisit la recette ou l'assemblage, ce fichier l'écrit dans le langage
//! demandé, instruction par instruction. Les deux langages ont besoin des types (un nombre, un texte, une liste ne
//! s'y écrivent pas pareil) : ils sont déduits des paramètres. `None` : une tournure que la traduction ne sait pas
//! écrire. `jepa_fonctions verifier-bash-sql` exécute toutes les fonctions et les compare à l'interprète.
//!
//! En Bash, une liste de nombres est un seul argument (« 3 1 2 »), une liste de textes a un élément par ligne, et le
//! résultat est affiché. En SQL, les listes sont des tableaux.

use super::typees::{champ, fiche, remarques, Fiche};
use super::{analyser, locales, priorite, renommer, Expr, Instr, Recette, T};
use std::collections::{HashMap, HashSet};

pub(super) type Types = HashMap<String, T>;

/// Le type d'une expression ; `None` tant qu'une variable n'est pas connue, ou pour une liste vide.
pub(super) fn type_de(x: &Expr, t: &Types) -> Option<T> {
    Some(match x {
        Expr::D(_) => T::D,
        Expr::Abs(x) => type_de(x, t)?,
        Expr::N(_) | Expr::Taille(_) => T::N,
        Expr::Vrai(_) | Expr::Dans(..) | Expr::Pas(_) => T::B,
        Expr::Texte(_) => T::S,
        Expr::Vide => return None,
        Expr::Var(v) | Expr::Copie(v) => *t.get(v)?,
        Expr::Case(v, _) => match *t.get(v)? { T::L => T::N, T::LD => T::D, _ => T::S },
        Expr::Appel(f, _) => match f.as_str() {
            "words" | "cut" => T::LS,
            "upper" | "lower" | "join" | "rev" | "sub" | "today" => T::S,
            "num" => T::N,
            "round2" => T::D,
            _ => T::B,
        },
        Expr::Op("+" | "-" | "*" | "/" | "%", a, c) => match (type_de(a, t)?, type_de(c, t)) {
            (T::D, _) | (_, Some(T::D)) => T::D,
            (x, _) => x,
        },
        Expr::Op(..) => T::B,
    })
}

fn deduire(v: &[Instr], t: &mut Types) {
    for i in v {
        match i {
            Instr::Pose(k, x) => {
                if let Some(y) = type_de(x, t) {
                    t.entry(k.clone()).or_insert(y);
                }
            }
            Instr::Ajoute(k, x) => {
                if let Some(y) = type_de(x, t) {
                    t.entry(k.clone()).or_insert(match y { T::S => T::LS, T::D => T::LD, _ => T::L });
                }
            }
            Instr::Pour(k, l, b) => {
                if let Some(y) = t.get(l).copied() {
                    t.entry(k.clone()).or_insert(match y { T::L => T::N, T::LD => T::D, _ => T::S });
                }
                deduire(b, t);
            }
            Instr::Si(_, a, b) => {
                deduire(a, t);
                deduire(b, t);
            }
            Instr::Tant(_, a) => deduire(a, t),
            Instr::Rend(_) | Instr::Trie(_) | Instr::TriePar(..) => {}
        }
    }
}

/// La recette lue, avec ces noms : ses instructions, le type de chaque variable, et les variables de la fonction.
pub(super) fn preparer(r: &Recette, nom: &str, params: &[String]) -> Option<(Vec<Instr>, Types, HashSet<String>)> {
    if params.len() != r.params.len() || params.iter().any(|p| p == nom) {
        return None;
    }
    let mut v = analyser(r.corps);
    let mut t: HashMap<String, String> = r.params.iter().zip(params).map(|(a, c)| (a.to_string(), c.clone())).collect();
    let mut loc = HashSet::new();
    locales(&v, &mut loc, &mut HashSet::new());
    for k in loc {
        if params.contains(&k) || nom == k {
            t.insert(k.clone(), format!("{k}_local"));
        }
    }
    renommer(&mut v, &t);
    let mut types: Types = params.iter().cloned().zip(r.types()).collect();
    // Trois passages : une liste vide prend son type au premier ajout, qui peut venir plus loin.
    for _ in 0..3 {
        deduire(&v, &mut types);
    }
    let mut loc = HashSet::new();
    locales(&v, &mut loc, &mut HashSet::new());
    for k in &loc {
        types.entry(k.clone()).or_insert(if matches!(r.rend, T::LS | T::LD) { r.rend } else { T::L });
    }
    Some((v, types, loc))
}

/// Entre guillemets dans un texte Bash.
fn echappe(s: &str) -> String {
    s.chars().flat_map(|c| if matches!(c, '"' | '\\' | '$' | '`') { vec!['\\', c] } else { vec![c] }).collect()
}

// ——— Bash ———

struct Bash<'a> {
    t: &'a Types,
    rend: T,
}

impl Bash<'_> {
    fn ty(&self, x: &Expr) -> Option<T> {
        type_de(x, self.t)
    }

    /// Un calcul, tel qu'il s'écrit dans `(( … ))`.
    fn calcul(&self, x: &Expr, p: usize, droite: bool) -> Option<String> {
        Some(match x {
            // « 08 » serait lu en octal : la base est écrite.
            Expr::Appel(f, a) if f == "num" => format!("10#{}", self.dedans(a.first()?)?),
            Expr::N(k) => k.to_string(),
            Expr::Var(v) if self.t.get(v) == Some(&T::N) => v.clone(),
            Expr::Taille(v) => if self.t.get(v)? == &T::S { format!("${{#{v}}}") } else { format!("${{#{v}[@]}}") },
            Expr::Case(v, i) if self.t.get(v) == Some(&T::L) => format!("{v}[{}]", self.calcul(i, 0, false)?),
            Expr::Abs(y) => {
                let s = self.calcul(y, 9, false)?;
                format!("({s} < 0 ? -{s} : {s})")
            }
            Expr::Pas(y) => format!("!({})", self.calcul(y, 0, false)?),
            Expr::Op("-", z, y) if matches!(**z, Expr::N(0)) && matches!(**y, Expr::Var(_) | Expr::N(_)) => format!("-{}", self.calcul(y, 9, false)?),
            Expr::Op(op, a, c) => {
                if !matches!(*op, "&&" | "||") && (self.ty(a)? != T::N || self.ty(c)? != T::N) {
                    return None;
                }
                let k = priorite(op);
                let s = format!("{} {op} {}", self.calcul(a, k, false)?, self.calcul(c, k, true)?);
                if k < p || (k == p && droite) || (k == 1 && p == 0 && droite) { format!("({s})") } else { s }
            }
            _ => return None,
        })
    }

    /// Un calcul à virgule, tel que l'aide `calc` le donne à awk.
    fn virgule(&self, x: &Expr, p: usize, droite: bool) -> Option<String> {
        Some(match x {
            Expr::D(s) => s.clone(),
            Expr::N(k) => k.to_string(),
            Expr::Op("/", a, c) if self.ty(a)? == T::N && self.ty(c)? == T::N => return None,
            Expr::Op(op, a, c) if !matches!(*op, "&&" | "||") => {
                let k = priorite(op);
                let s = format!("{} {op} {}", self.virgule(a, k, false)?, self.virgule(c, k, true)?);
                if k < p || (k == p && droite) { format!("({s})") } else { s }
            }
            _ => self.dedans(x)?,
        })
    }

    /// Ce qui s'écrit à l'intérieur de guillemets doubles.
    fn dedans(&self, x: &Expr) -> Option<String> {
        Some(match (x, self.ty(x)?) {
            (Expr::N(k), _) => k.to_string(),
            (Expr::D(s), _) => s.clone(),
            (Expr::Texte(s), _) => echappe(s),
            (Expr::Var(v), T::N | T::S | T::D) => format!("${{{v}}}"),
            (Expr::Case(v, i), T::D) => format!("${{{v}[{}]}}", self.calcul(i, 0, false)?),
            (Expr::Appel(f, a), T::D) if f == "round2" => format!("$(arrondi \"{}\")", self.virgule(a.first()?, 0, false)?),
            (_, T::D) => format!("$(calc \"{}\")", self.virgule(x, 0, false)?),
            (_, T::N) => format!("$(( {} ))", self.calcul(x, 0, false)?),
            (Expr::Case(v, i), _) if self.t.get(v) == Some(&T::S) => format!("${{{v}:{}:1}}", self.calcul(i, 0, false)?),
            (Expr::Case(v, i), _) => format!("${{{v}[{}]}}", self.calcul(i, 0, false)?),
            (Expr::Op("+", a, c), T::S) => format!("{}{}", self.dedans(a)?, self.dedans(c)?),
            (Expr::Appel(f, a), T::S) => match f.as_str() {
                "upper" => format!("$(tr '[:lower:]' '[:upper:]' <<< {})", self.mot(a.first()?)?),
                "lower" => format!("$(tr '[:upper:]' '[:lower:]' <<< {})", self.mot(a.first()?)?),
                "rev" => format!("$(rev <<< {})", self.mot(a.first()?)?),
                "today" => "$(date +%F)".into(),
                "sub" => {
                    let (Expr::Var(v), Expr::N(i), Expr::N(j)) = (a.first()?, a.get(1)?, a.get(2)?) else { return None };
                    format!("${{{v}:{i}:{}}}", j - i)
                }
                "join" => {
                    let Expr::Var(v) = a.first()? else { return None };
                    format!("$(joindre {} \"${{{v}[@]}}\")", self.mot(a.get(1)?)?)
                }
                _ => return None,
            },
            _ => return None,
        })
    }

    /// Une valeur écrite comme un mot de commande.
    fn mot(&self, x: &Expr) -> Option<String> {
        Some(match (x, self.ty(x)?) {
            (Expr::Var(v), T::N | T::S | T::D) => format!("\"${v}\""),
            (_, T::N) => self.dedans(x)?,
            (Expr::D(_) | Expr::N(_), T::D) => self.dedans(x)?,
            // Les guillemets de la commande sont les siens : « $(calc "…") ».
            (Expr::Op(..) | Expr::Appel(..), T::D) => self.dedans(x)?,
            _ => format!("\"{}\"", self.dedans(x)?),
        })
    }

    /// Une condition, écrite comme une commande.
    fn condition(&self, x: &Expr) -> Option<String> {
        if let Expr::Op(op @ ("==" | "!=" | "<" | ">" | "<=" | ">="), a, c) = x
            && (self.ty(a)? == T::D || self.ty(c)? == T::D)
        {
            return Some(format!("[[ $(calc \"({} {op} {})\") == 1 ]]", self.virgule(a, 3, false)?, self.virgule(c, 3, true)?));
        }
        if let Expr::Op(..) = x
            && let Some(s) = self.calcul(x, 0, false)
        {
            return Some(format!("(( {s} ))"));
        }
        Some(match x {
            Expr::Vrai(v) => v.to_string(),
            Expr::Var(v) => format!("[[ ${v} == true ]]"),
            Expr::Pas(y) => {
                let c = self.condition(y)?;
                if matches!(**y, Expr::Op("&&" | "||", ..)) { format!("! {{ {c}; }}") } else { format!("! {c}") }
            }
            Expr::Dans(v, y) if self.t.get(v) == Some(&T::S) => format!("[[ ${v} == *{}* ]]", self.mot(y)?),
            Expr::Dans(v, y) => format!("contient {} \"${{{v}[@]}}\"", self.mot(y)?),
            Expr::Appel(f, a) => {
                let s = match a.first()? {
                    Expr::Var(v) => format!("${v}"),
                    y => self.mot(y)?,
                };
                match f.as_str() {
                    "isupper" => format!("[[ {s} == *[[:upper:]]* && {s} != *[[:lower:]]* ]]"),
                    "islower" => format!("[[ {s} == *[[:lower:]]* && {s} != *[[:upper:]]* ]]"),
                    "isalpha" => format!("[[ {s} =~ ^[[:alpha:]]+$ ]]"),
                    "isdigit" => format!("[[ {s} =~ ^[0-9]+$ ]]"),
                    "isspace" => format!("[[ {s} =~ ^[[:space:]]+$ ]]"),
                    "isvowel" => format!("[[ {s} =~ ^[aeiouAEIOU]+$ ]]"),
                    _ => return None,
                }
            }
            Expr::Op(op @ ("&&" | "||"), a, c) => {
                let cote = |y: &Expr| -> Option<String> {
                    let s = self.condition(y)?;
                    Some(if matches!(y, Expr::Op("&&" | "||", ..)) && !s.starts_with("((") { format!("{{ {s}; }}") } else { s })
                };
                format!("{} {op} {}", cote(a)?, cote(c)?)
            }
            Expr::Op(op @ ("==" | "!=" | "<" | ">"), a, c) if self.ty(a)? == T::S => format!("[[ {} {op} {} ]]", self.mot(a)?, self.mot(c)?),
            _ => return None,
        })
    }

    fn rendre(&self, x: &Expr, r: &str, o: &mut String) -> Option<()> {
        *o += &match (self.rend, x) {
            (T::B, Expr::Vrai(v)) => format!("{r}echo {v}\n"),
            (T::B, _) => format!("{r}if {}; then\n{r}    echo true\n{r}else\n{r}    echo false\n{r}fi\n", self.condition(x)?),
            (T::N, _) => format!("{r}echo {}\n", self.mot(x)?),
            (T::D, Expr::Appel(f, a)) if f == "round2" => format!("{r}arrondi \"{}\"\n", self.virgule(a.first()?, 0, false)?),
            (T::D, Expr::Op(..)) => format!("{r}calc \"{}\"\n", self.virgule(x, 0, false)?),
            (T::D, _) => format!("{r}echo {}\n", self.mot(x)?),
            (T::S, _) => format!("{r}printf '%s\\n' {}\n", self.mot(x)?),
            (T::L | T::LD, Expr::Var(v) | Expr::Copie(v)) => format!("{r}echo \"${{{v}[*]}}\"\n"),
            (T::LS, Expr::Var(v) | Expr::Copie(v)) => format!("{r}(( ${{#{v}[@]}} == 0 )) || printf '%s\\n' \"${{{v}[@]}}\"\n"),
            (T::L | T::LD | T::LS, Expr::Vide) => format!("{r}echo\n"),
            _ => return None,
        };
        Some(())
    }

    /// `fin` : rien ne suit ce bloc dans la fonction (pas besoin de `return` après le résultat).
    fn bloc(&self, v: &[Instr], n: usize, connus: &mut HashSet<String>, fin: bool, o: &mut String) -> Option<()> {
        let r = "    ".repeat(n);
        for (i, instr) in v.iter().enumerate() {
            let dernier = fin && i + 1 == v.len();
            match instr {
                Instr::Rend(x) => {
                    self.rendre(x, &r, o)?;
                    if !dernier {
                        *o += &format!("{r}return\n");
                    }
                }
                Instr::Pose(k, x) => {
                    let d = if connus.insert(k.clone()) { "local " } else { "" };
                    *o += &match (x, self.t.get(k)?) {
                        (Expr::Vide, _) => format!("{r}{d}{k}=()\n"),
                        (Expr::Copie(v) | Expr::Var(v), T::L | T::LD | T::LS) => format!("{r}{d}{k}=(\"${{{v}[@]}}\")\n"),
                        (Expr::Appel(f, a), T::LS) if f == "words" => {
                            let pose = if d.is_empty() { String::new() } else { format!("{r}local {k}=()\n") };
                            format!("{pose}{r}read -r -d '' -a {k} <<< {} || true\n", self.mot(a.first()?)?)
                        }
                        (Expr::Appel(f, a), T::LS) if f == "cut" => format!("{r}decouper {} {}\n{r}{d}{k}=(\"${{morceaux[@]}}\")\n", self.mot(a.first()?)?, self.mot(a.get(1)?)?),
                        (Expr::Vrai(b), T::B) => format!("{r}{d}{k}={b}\n"),
                        (_, T::B) => format!("{r}{d}{k}=false\n{r}if {}; then\n{r}    {k}=true\n{r}fi\n", self.condition(x)?),
                        (_, T::N) => format!("{r}{d}{k}={}\n", self.mot(x)?.trim_matches('"')),
                        (_, T::S | T::D) => format!("{r}{d}{k}={}\n", self.mot(x)?),
                        _ => return None,
                    };
                }
                Instr::Ajoute(k, x) => *o += &format!("{r}{k}+=({})\n", self.mot(x)?),
                Instr::TriePar(..) => return None,
                Instr::Trie(k) if self.t.get(k) == Some(&T::LD) => *o += &format!("{r}{k}=($(printf '%s\\n' \"${{{k}[@]}}\" | LC_ALL=C sort -n))\n"),
                Instr::Trie(k) if self.t.get(k) == Some(&T::L) => *o += &format!("{r}{k}=($(printf '%s\\n' \"${{{k}[@]}}\" | sort -n))\n"),
                Instr::Trie(k) => {
                    *o += &format!("{r}if (( ${{#{k}[@]}} > 0 )); then\n{r}    local triee=() element\n{r}    while IFS= read -r element; do\n{r}        triee+=(\"$element\")\n{r}    done < <(printf '%s\\n' \"${{{k}[@]}}\" | LC_ALL=C sort)\n{r}    {k}=(\"${{triee[@]}}\")\n{r}fi\n");
                }
                Instr::Pour(k, l, b) => {
                    let texte = self.t.get(l)? == &T::S;
                    if connus.insert(k.clone()) {
                        *o += &if texte { format!("{r}local {k} i_{k}\n") } else { format!("{r}local {k}\n") };
                    }
                    *o += &if texte { format!("{r}for (( i_{k} = 0; i_{k} < ${{#{l}}}; i_{k}++ )); do\n{r}    {k}=${{{l}:i_{k}:1}}\n") } else { format!("{r}for {k} in \"${{{l}[@]}}\"; do\n") };
                    self.bloc(b, n + 1, &mut connus.clone(), false, o)?;
                    *o += &format!("{r}done\n");
                }
                Instr::Si(c, a, b) => {
                    *o += &format!("{r}if {}; then\n", self.condition(c)?);
                    self.bloc(a, n + 1, &mut connus.clone(), dernier, o)?;
                    if !b.is_empty() {
                        *o += &format!("{r}else\n");
                        self.bloc(b, n + 1, &mut connus.clone(), dernier, o)?;
                    }
                    *o += &format!("{r}fi\n");
                }
                Instr::Tant(c, a) => {
                    *o += &format!("{r}while {}; do\n", self.condition(c)?);
                    self.bloc(a, n + 1, &mut connus.clone(), false, o)?;
                    *o += &format!("{r}done\n");
                }
            }
        }
        Some(())
    }
}

/// Ce dont une fonction Bash se sert parfois.
const AIDES_BASH: &[(&str, &str)] = &[
    // Bash ne calcule qu'en entiers : awk fait les virgules.
    ("calc ", "calc() {\n    LC_ALL=C awk \"BEGIN { printf \\\"%.15g\\n\\\", $1 }\"\n}\n\n"),
    ("arrondi ", "arrondi() {\n    LC_ALL=C awk \"BEGIN { printf \\\"%.2f\\n\\\", $1 }\"\n}\n\n"),
    ("decouper ", "decouper() {\n    local reste=$1\n    morceaux=()\n    while [[ $reste == *\"$2\"* ]]; do\n        morceaux+=(\"${reste%%\"$2\"*}\")\n        reste=${reste#*\"$2\"}\n    done\n    morceaux+=(\"$reste\")\n}\n\n"),
    ("contient ", "contient() {\n    local cherche=$1 element\n    shift\n    for element in \"$@\"; do\n        [[ $element == \"$cherche\" ]] && return 0\n    done\n    return 1\n}\n\n"),
    ("$(joindre ", "joindre() {\n    local entre=$1 resultat=$2 element\n    shift\n    (( $# == 0 )) || shift\n    for element in \"$@\"; do\n        resultat+=$entre$element\n    done\n    printf '%s' \"$resultat\"\n}\n\n"),
];

// ——— SQL (PostgreSQL) ———

struct Sql<'a> {
    t: &'a Types,
}

/// Un nom déjà pris par SQL s'écrit entre guillemets.
fn nom_sql(x: &str) -> String {
    const PRIS: &[&str] = &[
        "all", "and", "any", "array", "as", "asc", "begin", "between", "case", "check", "column", "constraint", "create", "declare", "default", "desc", "distinct", "do", "else", "end", "except", "exit", "false", "for",
        "foreach", "from", "grant", "group", "having", "if", "in", "into", "is", "join", "left", "like", "limit", "loop", "not", "null", "offset", "on", "or", "order", "primary", "references", "return", "right", "select",
        "some", "table", "then", "to", "true", "union", "unique", "user", "using", "when", "where", "while", "window", "with",
    ];
    // Une majuscule serait perdue sans guillemets.
    if PRIS.contains(&x.to_lowercase().as_str()) || x.chars().any(char::is_uppercase) { format!("\"{x}\"") } else { x.to_string() }
}

fn type_sql(t: T) -> &'static str {
    match t {
        T::N => "bigint",
        T::D => "numeric",
        T::LD => "numeric[]",
        // Des fiches sont une table (`table_triee`).
        T::F => "record",
        T::B => "boolean",
        T::L => "bigint[]",
        T::S => "text",
        T::LS => "text[]",
    }
}

impl Sql<'_> {
    fn indice(&self, i: &Expr) -> Option<String> {
        Some(match i {
            Expr::N(k) => (k + 1).to_string(),
            // « i - 1 » : la case i.
            Expr::Op("-", a, c) if matches!(**c, Expr::N(1)) => self.expr(a, 0, false)?,
            _ => format!("{} + 1", self.expr(i, 3, false)?),
        })
    }

    fn expr(&self, x: &Expr, p: usize, droite: bool) -> Option<String> {
        Some(match x {
            Expr::N(k) => k.to_string(),
            Expr::D(s) => s.clone(),
            Expr::Vrai(v) => v.to_string(),
            Expr::Var(v) | Expr::Copie(v) => nom_sql(v),
            Expr::Appel(f, _) if f == "today" => "current_date::text".into(),
            Expr::Texte(s) => format!("'{}'", s.replace('\'', "''")),
            Expr::Vide => "'{}'".into(),
            Expr::Taille(v) => if self.t.get(v)? == &T::S { format!("length({})", nom_sql(v)) } else { format!("cardinality({})", nom_sql(v)) },
            Expr::Abs(y) => format!("abs({})", self.expr(y, 0, false)?),
            Expr::Case(v, i) if self.t.get(v)? == &T::S => format!("substr({}, ({})::int, 1)", nom_sql(v), self.indice(i)?),
            Expr::Case(v, i) => format!("{}[{}]", nom_sql(v), self.indice(i)?),
            Expr::Dans(v, y) if self.t.get(v)? == &T::S => format!("strpos({}, {}) > 0", nom_sql(v), self.expr(y, 0, false)?),
            Expr::Dans(v, y) => format!("{} = ANY ({})", self.expr(y, 3, false)?, nom_sql(v)),
            Expr::Pas(y) => format!("NOT ({})", self.expr(y, 0, false)?),
            Expr::Appel(f, a) => {
                let s = self.expr(a.first()?, 9, false)?;
                match f.as_str() {
                    "upper" | "lower" => format!("{f}({s})"),
                    "rev" => format!("reverse({s})"),
                    "num" => format!("{s}::bigint"),
                    "round2" => format!("round({}, 2)", self.expr(a.first()?, 0, false)?),
                    "cut" => format!("string_to_array({s}, {})", self.expr(a.get(1)?, 0, false)?),
                    "sub" => {
                        let (Expr::N(i), Expr::N(j)) = (a.get(1)?, a.get(2)?) else { return None };
                        format!("substr({s}, {}, {})", i + 1, j - i)
                    }
                    "words" => format!("ARRAY(SELECT trouve[1] FROM regexp_matches({s}, '\\S+', 'g') AS trouve)"),
                    "join" => format!("array_to_string({s}, {})", self.expr(a.get(1)?, 0, false)?),
                    "isupper" => format!("({s} ~ '[[:upper:]]' AND {s} !~ '[[:lower:]]')"),
                    "islower" => format!("({s} ~ '[[:lower:]]' AND {s} !~ '[[:upper:]]')"),
                    "isalpha" => format!("{s} ~ '^[[:alpha:]]+$'"),
                    "isdigit" => format!("{s} ~ '^[0-9]+$'"),
                    "isspace" => format!("{s} ~ '^\\s+$'"),
                    "isvowel" => format!("{s} ~ '^[aeiouAEIOU]+$'"),
                    _ => return None,
                }
            }
            Expr::Op("-", z, y) if matches!(**z, Expr::N(0)) && matches!(**y, Expr::Var(_) | Expr::N(_)) => format!("-{}", self.expr(y, 9, false)?),
            Expr::Op(op, a, c) => {
                let k = priorite(op);
                let texte = type_de(a, self.t) == Some(T::S);
                let signe = match *op {
                    "&&" => "AND",
                    "||" => "OR",
                    "==" => "=",
                    "!=" => "<>",
                    "+" if texte => "||",
                    _ => op,
                };
                let ordre = if texte && matches!(*op, "<" | ">" | "<=" | ">=") { " COLLATE \"C\"" } else { "" };
                let s = format!("{}{ordre} {signe} {}", self.expr(a, k, false)?, self.expr(c, k, true)?);
                if k < p || (k == p && droite) || (k == 1 && p == 0 && droite) { format!("({s})") } else { s }
            }
        })
    }

    fn bloc(&self, v: &[Instr], n: usize, o: &mut String) -> Option<()> {
        let r = "    ".repeat(n);
        for i in v {
            match i {
                Instr::Rend(x) => *o += &format!("{r}RETURN {};\n", self.expr(x, 0, false)?),
                Instr::Pose(k, x) => *o += &format!("{r}{} := {};\n", nom_sql(k), self.expr(x, 0, false)?),
                Instr::Ajoute(k, x) => {
                    let (k, s) = (nom_sql(k), self.expr(x, 0, false)?);
                    *o += &if type_de(x, self.t)? == T::N && !matches!(x, Expr::Var(_)) { format!("{r}{k} := array_append({k}, ({s})::bigint);\n") } else { format!("{r}{k} := array_append({k}, {s});\n") };
                }
                Instr::TriePar(..) => return None,
                Instr::Trie(k) => {
                    let ordre = if self.t.get(k)? == &T::LS { " COLLATE \"C\"" } else { "" };
                    let k = nom_sql(k);
                    *o += &format!("{r}{k} := ARRAY(SELECT element FROM unnest({k}) AS element ORDER BY element{ordre});\n");
                }
                Instr::Pour(k, l, b) => {
                    let (nk, nl) = (nom_sql(k), nom_sql(l));
                    *o += &if self.t.get(l)? == &T::S { format!("{r}FOR i_{k} IN 1..length({nl}) LOOP\n{r}    {nk} := substr({nl}, i_{k}, 1);\n") } else { format!("{r}FOREACH {nk} IN ARRAY {nl} LOOP\n") };
                    self.bloc(b, n + 1, o)?;
                    *o += &format!("{r}END LOOP;\n");
                }
                Instr::Si(c, a, b) => {
                    *o += &format!("{r}IF {} THEN\n", self.expr(c, 0, false)?);
                    self.bloc(a, n + 1, o)?;
                    if !b.is_empty() {
                        *o += &format!("{r}ELSE\n");
                        self.bloc(b, n + 1, o)?;
                    }
                    *o += &format!("{r}END IF;\n");
                }
                Instr::Tant(c, a) => {
                    *o += &format!("{r}WHILE {} LOOP\n", self.expr(c, 0, false)?);
                    self.bloc(a, n + 1, o)?;
                    *o += &format!("{r}END LOOP;\n");
                }
            }
        }
        Some(())
    }
}

// ——— La fonction entière ———

/// La recette en `langage` (« bash » ou « sql »), avec ces noms de fonction et de paramètres.
pub fn traduire(r: &Recette, langage: &str, nom: &str, params: &[String], anglais: bool) -> Option<String> {
    let bash = langage == "bash";
    // Des noms que Bash garde pour lui (PATH, IFS…), ou dont les aides se servent.
    if bash && params.iter().any(|p| p.chars().all(|c| !c.is_lowercase())) {
        return None;
    }
    let (v, types, loc) = preparer(r, nom, params)?;
    // Des fiches : une table en SQL, des lignes « a;b;c » en Bash ; une seule instruction, le tri.
    if let Some(f) = r.params.iter().find_map(|p| fiche(p)) {
        return fiches_triees(r, &v, f, bash, nom, &params[0], anglais);
    }
    let signe = if bash { "#" } else { "--" };
    let marge = "    ";
    let mut notes = String::new();
    let mut dit = |fr: &str, en: &str| notes += &format!("{marge}{signe} {}\n", if anglais { en } else { fr });
    if r.grand {
        dit("Exact tant que le résultat reste sous 2^63.", "Exact as long as the result stays below 2^63.");
    }
    if ["kieme_plus_petit", "kieme_plus_grand"].contains(&r.nom) {
        dit("Le rang va de 1 au nombre d'éléments de la liste.", "The rank goes from 1 to the number of elements in the list.");
    }
    for x in remarques(r, anglais) {
        notes += &format!("{marge}{signe} {x}\n");
    }
    let exemple = |t: &T| match (t, bash) {
        (T::N, _) => "5",
        (T::D, _) => "19.99",
        (T::LD, true) => "\"19.99 5.5\"",
        (T::LD, false) => "ARRAY[19.99, 5.5]",
        (T::F, _) => "",
        (T::L, true) => "\"3 1 2\"",
        (T::L, false) => "ARRAY[3, 1, 2]",
        (T::S, true) => "\"abc\"",
        (T::S, false) => "'abc'",
        (T::LS, true) => "$'un\\ndeux'",
        (T::LS, false) => "ARRAY['un', 'deux']",
        (T::B, _) => "true",
    };
    let exemples: Vec<&str> = r.params.iter().zip(r.types()).map(|(p, t)| exemple_parlant(p, bash).unwrap_or_else(|| exemple(&t))).collect();
    if bash {
        // Une fonction qui porterait le nom d'une commande dont elle se sert s'appellerait elle-même.
        let nom = if ["tr", "rev", "sort", "printf", "echo", "read", "local", "return", "shift", "test", "contient", "joindre", "calc", "arrondi", "decouper", "date", "true", "false"].contains(&nom) { format!("{nom}_f") } else { nom.to_string() };
        let mut connus: HashSet<String> = params.iter().cloned().collect();
        let mut corps = String::new();
        Bash { t: &types, rend: r.rend }.bloc(&v, 1, &mut connus, true, &mut corps)?;
        let mut tete = String::new();
        for (i, (p, ty)) in params.iter().zip(r.types()).enumerate() {
            let k = i + 1;
            tete += &match ty {
                T::L | T::LD => format!("{marge}local {p}=(${k})\n"),
                T::LS => format!("{marge}local {p}=() ligne\n{marge}while IFS= read -r ligne; do\n{marge}    [[ -z $ligne ]] || {p}+=(\"$ligne\")\n{marge}done <<< \"${k}\"\n"),
                _ => format!("{marge}local {p}=${k}\n"),
            };
        }
        if corps.contains(" < \"") || corps.contains(" > \"") {
            tete += &format!("{marge}local LC_COLLATE=C\n");
        }
        let aides: String = AIDES_BASH.iter().filter(|(m, _)| corps.contains(m)).map(|(_, a)| *a).collect();
        let usage = format!("# {} {nom} {}\n", if anglais { "Usage:" } else { "Appel :" }, exemples.join(" "));
        return Some(format!("{aides}{usage}{nom}() {{\n{notes}{tete}{corps}}}\n"));
    }
    let mut corps = String::new();
    Sql { t: &types }.bloc(&v, 1, &mut corps)?;
    let mut decl: Vec<String> = loc.iter().filter(|k| !params.contains(k)).map(|k| format!("{marge}{} {};\n", nom_sql(k), type_sql(types[k]))).collect();
    decl.sort();
    let decl = if decl.is_empty() { String::new() } else { format!("DECLARE\n{}", decl.concat()) };
    let ps: Vec<String> = params.iter().zip(r.types()).map(|(p, t)| format!("{} {}", nom_sql(p), type_sql(t))).collect();
    let usage = format!("-- PostgreSQL. {} SELECT {}({});\n", if anglais { "Usage:" } else { "Appel :" }, nom_sql(nom), exemples.join(", "));
    Some(format!("{usage}CREATE FUNCTION {}({}) RETURNS {} AS $$\n{decl}BEGIN\n{notes}{corps}END;\n$$ LANGUAGE plpgsql {};\n", nom_sql(nom), ps.join(", "), type_sql(r.rend), if corps.contains("current_date") { "STABLE" } else { "IMMUTABLE" }))
}

/// Un exemple d'appel qui ressemble à la vraie valeur.
fn exemple_parlant(p: &str, bash: bool) -> Option<&'static str> {
    Some(match (p, bash) {
        ("taux" | "pourcentage", _) => "20",
        ("cours", _) => "1.08",
        ("annees", _) => "3",
        ("capital", _) => "1000",
        ("naissance" | "debut", true) => "1990-05-12",
        ("naissance" | "debut", false) => "'1990-05-12'",
        ("fin" | "echeance" | "jour", true) => "2026-12-31",
        ("fin" | "echeance" | "jour", false) => "'2026-12-31'",
        ("adresse", true) => "jeanne@exemple.fr",
        ("adresse", false) => "'jeanne@exemple.fr'",
        _ => return None,
    })
}

/// Trier des fiches : `SELECT … ORDER BY` sur une table, ou `sort` sur des lignes « a;b;c ».
fn fiches_triees(r: &Recette, v: &[Instr], f: &Fiche, bash: bool, nom: &str, param: &str, anglais: bool) -> Option<String> {
    let [Instr::Pose(_, Expr::Copie(_)), Instr::TriePar(_, c, inverse), Instr::Rend(_)] = v else { return None };
    let (k, t) = champ(f, c, anglais)?;
    let colonnes: Vec<&str> = f.champs.iter().map(|c| if anglais { c.1 } else { c.0 }).collect();
    let notes = |m: &str, signe: &str| remarques(r, anglais).iter().map(|x| format!("{m}{signe} {x}\n")).collect::<String>();
    if bash {
        let rang = f.champs.iter().position(|x| x.0 == c)? + 1;
        let sorte = format!("{}{}", if t == T::S { "" } else { "n" }, if *inverse { "r" } else { "" });
        let (une, appel) = if anglais { ("One line each", "Usage:") } else { ("Une ligne par élément", "Appel :") };
        return Some(format!("# {une} : {}\n# {appel} {nom} \"$(cat {param}.csv)\"\n{nom}() {{\n{}    LC_ALL=C sort -s -t ';' -k{rang},{rang}{sorte} <<< \"$1\"\n}}\n", colonnes.join(";"), notes("    ", "#")).replace("each :", "each:"));
    }
    let table = if anglais { f.liste.1 } else { f.liste.0 };
    let dit = if anglais { format!("-- PostgreSQL. Table {table} ({}). Usage: SELECT * FROM {nom}();", colonnes.join(", ")) } else { format!("-- PostgreSQL. Table {table} ({}). Appel : SELECT * FROM {nom}();", colonnes.join(", ")) };
    Some(format!("{dit}\nCREATE FUNCTION {}() RETURNS SETOF {table} AS $$\n    SELECT * FROM {table} ORDER BY {k}{};\n$$ LANGUAGE sql STABLE;\n", nom_sql(nom), if *inverse { " DESC" } else { "" }))
}

#[cfg(test)]
mod essais {
    use super::super::{combiner::Combinaison, RECETTES};

    #[test]
    fn toutes_les_recettes_s_ecrivent() {
        for l in ["bash", "sql"] {
            for r in RECETTES.iter().chain(Combinaison::toutes().iter().map(|c| c.recette(None, false))) {
                let p: Vec<String> = r.params.iter().map(|x| x.to_string()).collect();
                assert!(super::traduire(r, l, r.nom, &p, true).is_some(), "{l} : {}", r.nom);
            }
        }
    }

    #[test]
    fn une_fonction_lisible() {
        let r = RECETTES.iter().find(|r| r.nom == "somme_liste").unwrap();
        let b = super::traduire(r, "bash", "somme", &["liste".into()], false).unwrap();
        assert!(b.contains("somme() {") && b.contains("local liste=($1)") && !b.contains("def "), "{b}");
        let s = super::traduire(r, "sql", "somme", &["order".into()], false).unwrap();
        assert!(s.contains("CREATE FUNCTION somme(\"order\" bigint[]) RETURNS bigint"), "{s}");
    }
}
