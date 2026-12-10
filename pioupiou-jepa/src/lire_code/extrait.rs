// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Un petit extrait de code dans la demande (« Explique ce code : … », « Traduis ce code en Go : … ») :
//! le lire en instructions simples (boucle, affectation, somme, fonction d'une ligne, fichier à supprimer,
//! requête groupée), puis l'expliquer ou l'écrire dans un autre langage. Python, Rust, JavaScript,
//! TypeScript, PHP, Go, Bash et SQL. Rien n'est exécuté.

/// Les langages que l'extrait sait lire et écrire, avec leur nom affiché.
pub const LANGAGES: &[(&str, &str)] = &[
    ("python", "Python"),
    ("rust", "Rust"),
    ("javascript", "JavaScript"),
    ("typescript", "TypeScript"),
    ("php", "PHP"),
    ("go", "Go"),
    ("bash", "Bash"),
    ("sql", "SQL"),
];

fn nom_langage(l: &str) -> &'static str {
    LANGAGES.iter().find(|x| x.0 == l).map_or("?", |x| x.1)
}

// ───────────────────────── Jetons ─────────────────────────

#[derive(Clone, Debug, PartialEq)]
enum Sorte {
    Nom,
    Nb,
    Txt,
    Op,
}

#[derive(Clone, Debug)]
struct Jeton {
    s: Sorte,
    t: String,
    a: usize,
    b: usize,
}

const OPS2: &[&str] = &["**", "==", "!=", "<=", ">=", "=>", "->", "::", "..", "&&", "||", "+=", "-=", "*=", "/=", ":=", "++", "--"];

fn jetons(code: &str) -> Vec<Jeton> {
    let c: Vec<(usize, char)> = code.char_indices().collect();
    let fin = |i: usize| c.get(i).map_or(code.len(), |x| x.0);
    let mut v = Vec::new();
    let mut i = 0;
    while i < c.len() {
        let (a, x) = c[i];
        if x.is_whitespace() {
            i += 1;
            continue;
        }
        if x.is_alphabetic() || x == '_' || (x == '$' && c.get(i + 1).is_some_and(|y| y.1.is_alphabetic() || y.1 == '_')) {
            let d = if x == '$' { i + 1 } else { i };
            let mut j = d;
            while j < c.len() && (c[j].1.is_alphanumeric() || c[j].1 == '_') {
                j += 1;
            }
            v.push(Jeton { s: Sorte::Nom, t: code[fin(d)..fin(j)].to_string(), a, b: fin(j) });
            i = j;
            continue;
        }
        if x.is_ascii_digit() {
            let mut j = i;
            while j < c.len() && (c[j].1.is_ascii_digit() || (c[j].1 == '.' && c.get(j + 1).is_some_and(|y| y.1.is_ascii_digit()))) {
                j += 1;
            }
            v.push(Jeton { s: Sorte::Nb, t: code[a..fin(j)].to_string(), a, b: fin(j) });
            i = j;
            continue;
        }
        if x == '"' || x == '\'' || x == '`' {
            let mut j = i + 1;
            while j < c.len() && c[j].1 != x {
                j += if c[j].1 == '\\' { 2 } else { 1 };
            }
            let j = j.min(c.len().saturating_sub(1));
            v.push(Jeton { s: Sorte::Txt, t: code[fin(i + 1)..fin(j)].to_string(), a, b: fin(j + 1) });
            i = j + 1;
            continue;
        }
        let deux: String = c[i..(i + 2).min(c.len())].iter().map(|y| y.1).collect();
        if OPS2.contains(&deux.as_str()) {
            v.push(Jeton { s: Sorte::Op, t: deux, a, b: fin(i + 2) });
            i += 2;
            continue;
        }
        v.push(Jeton { s: Sorte::Op, t: x.to_string(), a, b: fin(i + 1) });
        i += 1;
    }
    v
}

// ───────────────────────── Expressions ─────────────────────────

/// Une expression lue.
#[derive(Clone, Debug, PartialEq)]
pub enum Ex {
    Nb(String),
    Var(String),
    Txt(String),
    Op(Box<Ex>, String, Box<Ex>),
    Neg(Box<Ex>),
    /// La somme des éléments d'une liste.
    Somme(String),
    /// Arrondi à n décimales.
    Arrondi(Box<Ex>, u32),
    Appel(String, Vec<Ex>),
    Meth(Box<Ex>, String, Vec<Ex>),
}

struct Lecteur<'a> {
    j: &'a [Jeton],
    i: usize,
}

impl Lecteur<'_> {
    fn voit(&self, t: &str) -> bool {
        self.j.get(self.i).is_some_and(|x| x.t == t && x.s != Sorte::Txt)
    }
    fn prend(&mut self, t: &str) -> bool {
        let ok = self.voit(t);
        if ok {
            self.i += 1;
        }
        ok
    }
    fn nom(&mut self) -> Option<String> {
        let x = self.j.get(self.i)?;
        (x.s == Sorte::Nom).then(|| {
            self.i += 1;
            x.t.clone()
        })
    }
    fn prio(op: &str) -> Option<u8> {
        Some(match op {
            "||" | "or" | "OR" => 1,
            "&&" | "and" | "AND" => 2,
            "==" | "!=" | "<" | ">" | "<=" | ">=" | "===" => 3,
            "+" | "-" | "." => 4,
            "*" | "/" | "%" => 5,
            "**" => 6,
            _ => return None,
        })
    }
    fn expr(&mut self, p: u8) -> Option<Ex> {
        let mut g = self.unaire()?;
        loop {
            let Some(x) = self.j.get(self.i) else { break };
            if x.s != Sorte::Op && !(x.s == Sorte::Nom && matches!(x.t.as_str(), "and" | "or" | "AND" | "OR")) {
                break;
            }
            // « === » arrive en « == » puis « = ».
            let mut op = x.t.clone();
            let Some(k) = Self::prio(&op) else { break };
            if k < p || op == "." {
                break;
            }
            self.i += 1;
            if op == "==" && self.voit("=") {
                self.i += 1;
            }
            if op == "!=" && self.voit("=") {
                self.i += 1;
            }
            if op == "and" || op == "AND" {
                op = "&&".into();
            }
            if op == "or" || op == "OR" {
                op = "||".into();
            }
            let d = self.expr(if op == "**" { k } else { k + 1 })?;
            g = Ex::Op(Box::new(g), op, Box::new(d));
        }
        Some(g)
    }
    fn args(&mut self, ferme: &str) -> Option<Vec<Ex>> {
        let mut a = Vec::new();
        while !self.prend(ferme) {
            // Une fonction fléchée en argument (« (a, b) => a + b ») : gardée comme un nom.
            if self.voit("(") && self.j[self.i..].iter().position(|x| x.t == ")").is_some_and(|k| self.j.get(self.i + k + 1).is_some_and(|y| y.t == "=>")) {
                let k = self.j[self.i..].iter().position(|x| x.t == ")")?;
                self.i += k + 2;
                let _ = self.expr(0)?;
                a.push(Ex::Var("=>".into()));
            } else {
                a.push(self.expr(0)?);
            }
            if !self.prend(",") && !self.voit(ferme) {
                return None;
            }
        }
        Some(a)
    }
    fn unaire(&mut self) -> Option<Ex> {
        if self.prend("-") {
            return Some(Ex::Neg(Box::new(self.unaire()?)));
        }
        let x = self.j.get(self.i)?.clone();
        self.i += 1;
        let mut e = match x.s {
            Sorte::Nb => Ex::Nb(x.t),
            Sorte::Txt => Ex::Txt(x.t),
            Sorte::Op if x.t == "(" => {
                let e = self.expr(0)?;
                if !self.prend(")") {
                    return None;
                }
                e
            }
            Sorte::Op => return None,
            Sorte::Nom => {
                let mut n = x.t;
                // « Math.round », « fmt.Println », « std::fs::remove_file » : un seul nom.
                while (self.voit("::") || (self.voit(".") && ["Math", "fmt", "math", "os", "fs", "console", "std", "path", "Path", "strings", "sort"].contains(&n.split(['.', ':']).next_back().unwrap_or(""))))
                    && self.j.get(self.i + 1).is_some_and(|y| y.s == Sorte::Nom)
                {
                    let sep = self.j[self.i].t.clone();
                    self.i += 1;
                    n = format!("{n}{sep}{}", self.j[self.i].t);
                    self.i += 1;
                }
                let macro_ = self.prend("!");
                if self.prend("(") {
                    let a = self.args(")")?;
                    let n = if macro_ { format!("{n}!") } else { n };
                    Ex::Appel(n, a)
                } else {
                    Ex::Var(n)
                }
            }
        };
        loop {
            if self.voit(".") && self.j.get(self.i + 1).is_some_and(|y| y.s == Sorte::Nom) {
                self.i += 1;
                let m = self.nom()?;
                // « sum::<f64>() » : le type est passé.
                if self.prend("::") && self.prend("<") {
                    while !self.prend(">") {
                        self.i += 1;
                        if self.i >= self.j.len() {
                            return None;
                        }
                    }
                }
                let a = if self.prend("(") { self.args(")")? } else { Vec::new() };
                e = Ex::Meth(Box::new(e), m, a);
            } else if self.prend("[") {
                let k = self.expr(0)?;
                if !self.prend("]") {
                    return None;
                }
                e = Ex::Appel("[]".into(), vec![e, k]);
            } else {
                break;
            }
        }
        Some(net(e))
    }
}

/// Les formes connues ramenées à une seule : somme, arrondi.
fn net(e: Ex) -> Ex {
    match e {
        Ex::Meth(r, m, a) if m == "sum" || (m == "reduce" && a.first() == Some(&Ex::Var("=>".into()))) => match *r {
            Ex::Meth(x, it, _) if it == "iter" || it == "into_iter" => match *x {
                Ex::Var(v) => Ex::Somme(v),
                autre => Ex::Meth(Box::new(Ex::Meth(Box::new(autre), it, vec![])), m, a),
            },
            Ex::Var(v) => Ex::Somme(v),
            autre => Ex::Meth(Box::new(autre), m, a),
        },
        Ex::Appel(f, a) if (f == "sum" || f == "array_sum") && a.len() == 1 => match &a[0] {
            Ex::Var(v) => Ex::Somme(v.clone()),
            _ => Ex::Appel(f, a),
        },
        Ex::Appel(f, a) if (f == "round" || f == "ROUND") && a.len() == 2 => match &a[1] {
            Ex::Nb(n) => Ex::Arrondi(Box::new(a[0].clone()), n.parse().unwrap_or(2)),
            _ => Ex::Appel(f, a),
        },
        autre => autre,
    }
}

fn lire_expr(j: &[Jeton]) -> Option<Ex> {
    let mut l = Lecteur { j, i: 0 };
    let e = l.expr(0)?;
    (l.i == j.len()).then_some(e)
}

// ───────────────────────── Instructions ─────────────────────────

/// Une instruction lue.
#[derive(Clone, Debug, PartialEq)]
pub enum St {
    /// Une boucle « pour v de debut à fin (exclue) ».
    Pour { var: String, debut: Ex, fin: Ex, corps: Vec<St> },
    /// Une boucle sur les éléments d'une liste.
    Chaque { var: String, liste: String, corps: Vec<St> },
    Afficher(Ex),
    /// Une variable reçoit une valeur ; `ty` : le type écrit (« f64 », « number »…).
    Pose { nom: String, ty: Option<String>, val: Ex, constante: bool },
    /// Une fonction qui rend une expression.
    Fonction { nom: String, params: Vec<String>, rend: Ex },
    Rendre(Ex),
    /// « si le fichier existe, alors … ».
    SiFichier { fichier: String, alors: Vec<St> },
    Si { cond: Ex, alors: Vec<St> },
    Supprimer(String),
    /// SELECT cle, SUM(valeur) FROM table GROUP BY cle.
    Groupe { cle: String, somme: String, table: String },
    /// SELECT colonnes FROM table [WHERE …].
    Choisir { colonnes: Vec<String>, table: String, condition: Option<String> },
    /// Une ligne que l'extrait ne sait pas lire.
    Brut(String),
}

/// Le langage d'un extrait, d'après son texte.
pub fn langage_extrait(code: &str) -> &'static str {
    let t = code.trim();
    let bas = t.to_lowercase();
    let mots: Vec<&str> = bas.split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|m| !m.is_empty()).collect();
    let a = |m: &str| mots.contains(&m);
    if ["select ", "insert ", "update ", "delete from", "create table", "with "].iter().any(|m| bas.starts_with(m)) {
        return "sql";
    }
    if (a("then") && a("fi")) || (a("do") && a("done")) || bas.contains("[ -") || bas.contains("$((") || bas.starts_with("echo ") || bas.starts_with("rm ") || bas.starts_with("#!/bin/") {
        return "bash";
    }
    if t.contains("<?php") || (t.contains('$') && t.contains(';') && !t.contains("${") && !t.contains("$(")) {
        return "php";
    }
    if t.contains(":=") || a("func") || t.contains("fmt.") {
        return "go";
    }
    if a("fn") || t.contains("println!") || t.contains(".iter()") || t.contains("::") || [": f64", ": f32", ": i32", ": i64", ": u32", ": usize", ": &str", ": String", ": Vec<", "let mut "].iter().any(|m| t.contains(m)) {
        return "rust";
    }
    if [": number", ": string", ": boolean", ": any", "interface ", ": number[]", "): number"].iter().any(|m| t.contains(m)) {
        return "typescript";
    }
    if a("const") || a("let") || a("var") || a("function") || t.contains("console.") || t.contains("=>") || t.contains("===") {
        return "javascript";
    }
    "python"
}

/// Coupe le jeton du texte d'après les séparateurs du haut niveau (hors parenthèses).
fn couper(j: &[Jeton], sep: &str) -> Vec<Vec<Jeton>> {
    let mut v = vec![Vec::new()];
    let mut prof = 0i32;
    for x in j {
        if x.s == Sorte::Op {
            match x.t.as_str() {
                "(" | "[" | "{" => prof += 1,
                ")" | "]" | "}" => prof -= 1,
                _ => {}
            }
        }
        if prof == 0 && x.s == Sorte::Op && x.t == sep {
            v.push(Vec::new());
        } else if let Some(d) = v.last_mut() {
            d.push(x.clone());
        }
    }
    v.retain(|x| !x.is_empty());
    v
}

/// Le bloc entre accolades qui commence à `i` (jeton « { ») : son contenu et l'indice après « } ».
fn bloc(j: &[Jeton], i: usize) -> Option<(&[Jeton], usize)> {
    if j.get(i)?.t != "{" {
        return None;
    }
    let mut p = 0;
    for (k, x) in j.iter().enumerate().skip(i) {
        if x.s == Sorte::Op && x.t == "{" {
            p += 1;
        }
        if x.s == Sorte::Op && x.t == "}" {
            p -= 1;
            if p == 0 {
                return Some((&j[i + 1..k], k + 1));
            }
        }
    }
    None
}

fn brut(code: &str, j: &[Jeton]) -> St {
    St::Brut(j.first().zip(j.last()).map_or(String::new(), |(a, b)| code[a.a..b.b].trim().to_string()))
}

/// Les instructions d'un extrait en accolades et points-virgules (Rust, JS, TS, PHP, Go).
fn instructions(code: &str, j: &[Jeton]) -> Vec<St> {
    let mut v = Vec::new();
    let mut i = 0;
    while i < j.len() {
        let t = j[i].t.as_str();
        if j[i].s == Sorte::Op && (t == ";" || t == "}") {
            i += 1;
            continue;
        }
        // Les mots qui ouvrent un bloc : for, if, fn, function, func.
        if j[i].s == Sorte::Nom && ["for", "if", "fn", "function", "func", "foreach"].contains(&t) {
            let Some(k) = j[i..].iter().position(|x| x.s == Sorte::Op && x.t == "{").map(|k| k + i) else {
                v.push(brut(code, &j[i..]));
                break;
            };
            let Some((corps, apres)) = bloc(j, k) else {
                v.push(brut(code, &j[i..]));
                break;
            };
            v.push(ouvrante(code, &j[i..k], corps).unwrap_or_else(|| brut(code, &j[i..apres])));
            i = apres;
            continue;
        }
        let k = j[i..].iter().position(|x| x.s == Sorte::Op && x.t == ";").map_or(j.len(), |k| k + i);
        v.push(simple(code, &j[i..k]));
        i = k + 1;
    }
    v
}

/// for / if / fn / function / func : la tête jusqu'à « { » et le corps.
fn ouvrante(code: &str, tete: &[Jeton], corps: &[Jeton]) -> Option<St> {
    let mot = tete.first()?.t.as_str();
    let dedans = instructions(code, corps);
    match mot {
        "for" => {
            let t: Vec<&Jeton> = tete[1..].iter().filter(|x| !(x.s == Sorte::Op && (x.t == "(" || x.t == ")")) || true).collect();
            let t: Vec<Jeton> = t.into_iter().cloned().collect();
            // Rust : for i in a..b
            if let Some(p) = t.iter().position(|x| x.t == "in") {
                let var = t.first()?.t.clone();
                let reste = &t[p + 1..];
                if let Some(q) = reste.iter().position(|x| x.t == "..") {
                    let inclus = reste.get(q + 1).is_some_and(|x| x.t == "=");
                    let debut = lire_expr(&reste[..q])?;
                    let fin = lire_expr(&reste[q + 1 + usize::from(inclus)..])?;
                    let fin = if inclus { Ex::Op(Box::new(fin), "+".into(), Box::new(Ex::Nb("1".into()))) } else { fin };
                    return Some(St::Pour { var, debut, fin, corps: dedans });
                }
                let liste = reste.iter().rev().find(|x| x.s == Sorte::Nom)?.t.clone();
                return Some(St::Chaque { var: var.trim_start_matches('&').to_string(), liste, corps: dedans });
            }
            // Go : for _, x := range liste
            if let Some(p) = t.iter().position(|x| x.t == "range") {
                let var = t[..p].iter().rev().find(|x| x.s == Sorte::Nom)?.t.clone();
                let liste = t.get(p + 1)?.t.clone();
                return Some(St::Chaque { var, liste, corps: dedans });
            }
            // C, JS, PHP, Go : for (init; cond; pas)
            let t: Vec<Jeton> = if t.first().is_some_and(|x| x.t == "(") { t[1..t.len().saturating_sub(1)].to_vec() } else { t };
            let morceaux: Vec<Vec<Jeton>> = {
                let mut m = vec![Vec::new()];
                for x in t {
                    if x.s == Sorte::Op && x.t == ";" {
                        m.push(Vec::new());
                    } else if let Some(d) = m.last_mut() {
                        d.push(x);
                    }
                }
                m
            };
            if morceaux.len() == 3 {
                let init: Vec<Jeton> = morceaux[0].iter().filter(|x| !["let", "var", "int", "const"].contains(&x.t.as_str())).cloned().collect();
                let p = init.iter().position(|x| x.t == "=" || x.t == ":=")?;
                let var = init.first()?.t.clone();
                let debut = lire_expr(&init[p + 1..])?;
                let c = &morceaux[1];
                let q = c.iter().position(|x| x.t == "<" || x.t == "<=")?;
                let fin = lire_expr(&c[q + 1..])?;
                let fin = if c[q].t == "<=" { Ex::Op(Box::new(fin), "+".into(), Box::new(Ex::Nb("1".into()))) } else { fin };
                return Some(St::Pour { var, debut, fin, corps: dedans });
            }
            if let [a] = &morceaux[..]
                && let Some(p) = a.iter().position(|x| x.t == "as")
            {
                // PHP : foreach ($liste as $x)
                return Some(St::Chaque { var: a.get(p + 1)?.t.clone(), liste: a.get(p - 1)?.t.clone(), corps: dedans });
            }
            None
        }
        "foreach" => {
            let p = tete.iter().position(|x| x.t == "as")?;
            Some(St::Chaque { var: tete.get(p + 1)?.t.clone(), liste: tete.get(p - 1)?.t.clone(), corps: dedans })
        }
        "if" => {
            let mut c = &tete[1..];
            if c.first().is_some_and(|x| x.t == "(") && c.last().is_some_and(|x| x.t == ")") {
                c = &c[1..c.len() - 1];
            }
            let cond = lire_expr(c)?;
            if let Some(f) = fichier_teste(&cond) {
                return Some(St::SiFichier { fichier: f, alors: dedans });
            }
            Some(St::Si { cond, alors: dedans })
        }
        _ => {
            // fn / function / func nom(params) [-> type | : type | type] { [return] expr }
            let nom = tete.get(1).filter(|x| x.s == Sorte::Nom)?.t.clone();
            let o = tete.iter().position(|x| x.t == "(")?;
            let f = tete.iter().rposition(|x| x.t == ")")?;
            let params: Vec<String> = couper(&tete[o + 1..f], ",").iter().filter_map(|p| p.first().filter(|x| x.s == Sorte::Nom).map(|x| x.t.clone())).collect();
            let rend = match dedans.as_slice() {
                [St::Rendre(e)] => e.clone(),
                [St::Brut(_)] | [] => return None,
                _ => {
                    // Rust : la dernière expression sans point-virgule.
                    let k = corps.iter().rposition(|x| x.t == "return").map_or(0, |k| k + 1);
                    let fin = corps.iter().rposition(|x| x.t == ";").map_or(corps.len(), |k| if k + 1 == corps.len() { k } else { corps.len() });
                    lire_expr(&corps[k..fin])?
                }
            };
            Some(St::Fonction { nom, params, rend })
        }
    }
}

/// Le fichier testé par une condition (« os.path.isfile(f) », « fs.existsSync(f) », « file_exists($f) »…).
fn fichier_teste(c: &Ex) -> Option<String> {
    let texte = |e: &Ex| match e {
        Ex::Txt(t) => Some(t.clone()),
        Ex::Var(v) => Some(v.clone()),
        _ => None,
    };
    match c {
        Ex::Appel(f, a) if ["os.path.isfile", "os.path.exists", "fs.existsSync", "file_exists", "is_file"].contains(&f.as_str()) => texte(a.first()?),
        Ex::Meth(r, m, _) if m == "exists" || m == "is_file" => match &**r {
            Ex::Appel(f, a) if f.ends_with("Path::new") => texte(a.first()?),
            _ => None,
        },
        _ => None,
    }
}

/// Une instruction simple (sans bloc).
fn simple(code: &str, j: &[Jeton]) -> St {
    let mut j = j;
    if j.is_empty() {
        return St::Brut(String::new());
    }
    let t0 = j[0].t.as_str();
    if t0 == "return" {
        return lire_expr(&j[1..]).map_or_else(|| brut(code, j), St::Rendre);
    }
    if t0 == "echo" || t0 == "print" && j.get(1).is_some_and(|x| x.t != "(") {
        let mut r = &j[1..];
        // « echo $x . PHP_EOL » / « echo … . "\n" »
        if r.len() >= 2 && r[r.len() - 2].t == "." && matches!(r[r.len() - 1].t.as_str(), "PHP_EOL" | "\n") {
            r = &r[..r.len() - 2];
        }
        return lire_expr(r).map_or_else(|| brut(code, j), St::Afficher);
    }
    let constante = t0 == "const";
    if ["let", "const", "var"].contains(&t0) {
        j = &j[1..];
        if j.first().is_some_and(|x| x.t == "mut") {
            j = &j[1..];
        }
    }
    // nom [: type] = expr  /  nom := expr  /  var nom type = expr
    if let Some(p) = j.iter().position(|x| x.s == Sorte::Op && (x.t == "=" || x.t == ":=")) {
        if p >= 1 && j[0].s == Sorte::Nom {
            let nom = j[0].t.clone();
            let ty = if p >= 3 && j[1].t == ":" { Some(code[j[2].a..j[p - 1].b].trim().to_string()) } else if p == 2 { Some(j[1].t.clone()) } else { None };
            if let Some(val) = lire_expr(&j[p + 1..]) {
                return St::Pose { nom, ty, val, constante };
            }
        }
        return brut(code, j);
    }
    match lire_expr(j) {
        Some(Ex::Appel(f, a)) if ["print", "console.log", "println!", "fmt.Println", "print!", "printf"].contains(&f.as_str()) => {
            let a: Vec<Ex> = a.into_iter().filter(|x| !matches!(x, Ex::Txt(t) if t.contains("{}") || t.contains('%'))).collect();
            match a.as_slice() {
                [e] => St::Afficher(e.clone()),
                _ => brut(code, j),
            }
        }
        Some(Ex::Appel(f, a)) if ["os.remove", "unlink", "fs.unlinkSync", "std::fs::remove_file", "fs::remove_file", "os.Remove"].contains(&f.as_str()) => match a.first() {
            Some(Ex::Txt(t) | Ex::Var(t)) => St::Supprimer(t.clone()),
            _ => brut(code, j),
        },
        Some(Ex::Meth(r, m, _)) if m == "unwrap" || m == "expect" => simple_ex(*r).unwrap_or_else(|| brut(code, j)),
        _ => brut(code, j),
    }
}

fn simple_ex(e: Ex) -> Option<St> {
    match e {
        Ex::Appel(f, a) if f.ends_with("remove_file") => match a.first()? {
            Ex::Txt(t) | Ex::Var(t) => Some(St::Supprimer(t.clone())),
            _ => None,
        },
        _ => None,
    }
}

/// Python : lignes et indentation ; « for i in range(10): print(i) » sur une ligne aussi.
fn instructions_python(code: &str) -> Vec<St> {
    let lignes: Vec<&str> = code.lines().filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#')).collect();
    let marge = |l: &str| l.len() - l.trim_start().len();
    let mut v = Vec::new();
    let mut i = 0;
    while i < lignes.len() {
        let l = lignes[i].trim();
        let m = marge(lignes[i]);
        let mut k = i + 1;
        while k < lignes.len() && marge(lignes[k]) > m {
            k += 1;
        }
        let dessous = lignes[i + 1..k].join("\n");
        v.push(ligne_python(l, &dessous));
        i = k;
    }
    v
}

fn ligne_python(l: &str, dessous: &str) -> St {
    // La tête « for … : », « def … : », « if … : » et le corps (même ligne ou en dessous).
    let tete_et_corps = |l: &str| -> Option<(String, String)> {
        let j = jetons(l);
        let mut p = 0i32;
        for x in &j {
            match x.t.as_str() {
                "(" | "[" | "{" => p += 1,
                ")" | "]" | "}" => p -= 1,
                ":" if p == 0 && x.s == Sorte::Op => {
                    let corps = l[x.b..].trim();
                    let corps = if corps.is_empty() { dessous.to_string() } else { corps.to_string() };
                    return Some((l[..x.a].trim().to_string(), corps));
                }
                _ => {}
            }
        }
        None
    };
    let j = jetons(l);
    let mot = j.first().map(|x| x.t.as_str()).unwrap_or("");
    if ["for", "def", "if"].contains(&mot)
        && let Some((tete, corps)) = tete_et_corps(l)
    {
        let tj = jetons(&tete);
        let dedans = instructions_python(&corps.split(';').map(str::trim).collect::<Vec<_>>().join("\n"));
        match mot {
            "for" => {
                let var = tj.get(1).map(|x| x.t.clone()).unwrap_or_default();
                if let Some(Ex::Appel(f, a)) = tj.iter().position(|x| x.t == "in").and_then(|p| lire_expr(&tj[p + 1..])) {
                    if f == "range" {
                        let (debut, fin) = match a.as_slice() {
                            [b] => (Ex::Nb("0".into()), b.clone()),
                            [a, b, ..] => (a.clone(), b.clone()),
                            _ => return St::Brut(l.into()),
                        };
                        return St::Pour { var, debut, fin, corps: dedans };
                    }
                }
                if let Some(p) = tj.iter().position(|x| x.t == "in")
                    && let [x] = &tj[p + 1..]
                {
                    return St::Chaque { var, liste: x.t.clone(), corps: dedans };
                }
            }
            "def" => {
                let nom = tj.get(1).map(|x| x.t.clone()).unwrap_or_default();
                let params: Vec<String> = tj.iter().skip(2).filter(|x| x.s == Sorte::Nom).map(|x| x.t.clone()).collect();
                if let [St::Rendre(e)] = dedans.as_slice() {
                    return St::Fonction { nom, params, rend: e.clone() };
                }
            }
            _ => {
                if let Some(cond) = lire_expr(&tj[1..]) {
                    return match fichier_teste(&cond) {
                        Some(f) => St::SiFichier { fichier: f, alors: dedans },
                        None => St::Si { cond, alors: dedans },
                    };
                }
            }
        }
        return St::Brut(l.into());
    }
    simple(l, &j)
}

/// Bash : « if [ -f x ]; then …; fi », « for i in $(seq 1 10); do …; done », « x=$((…)) », « rm x », « echo … ».
fn instructions_bash(code: &str) -> Vec<St> {
    let mut v = Vec::new();
    let parties: Vec<String> = code.split(['\n', ';']).map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && !s.starts_with("#!")).collect();
    let mut i = 0;
    while i < parties.len() {
        let p = &parties[i];
        let fin_de = |ouvre: &str, ferme: &str, i: usize| -> usize {
            let mut n = 0;
            for (k, x) in parties.iter().enumerate().skip(i) {
                let premier = x.split_whitespace().next().unwrap_or("");
                if premier == ouvre {
                    n += 1;
                }
                if premier == ferme {
                    n -= 1;
                    if n == 0 {
                        return k;
                    }
                }
            }
            parties.len()
        };
        if p.starts_with("if ") {
            let f = fin_de("if", "fi", i);
            let cond = p.trim_start_matches("if ").trim();
            let corps: Vec<String> = parties[i + 1..f.min(parties.len())].iter().map(|x| x.trim_start_matches("then ").trim_start_matches("then").trim().to_string()).filter(|x| !x.is_empty()).collect();
            let dedans = instructions_bash(&corps.join("\n"));
            let c = cond.trim_start_matches('[').trim_end_matches(']').trim();
            let mots: Vec<&str> = c.split_whitespace().collect();
            if let ["-f" | "-e", x] = mots.as_slice() {
                v.push(St::SiFichier { fichier: x.trim_matches('"').to_string(), alors: dedans });
            } else {
                v.push(St::Brut(parties[i..=f.min(parties.len() - 1)].join("; ")));
            }
            i = f + 1;
            continue;
        }
        if p.starts_with("for ") {
            let f = fin_de("for", "done", i);
            let mots: Vec<&str> = p.split_whitespace().collect();
            let corps: Vec<String> = parties[i + 1..f.min(parties.len())].iter().map(|x| x.trim_start_matches("do ").trim_start_matches("do").trim().to_string()).filter(|x| !x.is_empty()).collect();
            let dedans = instructions_bash(&corps.join("\n"));
            let var = mots.get(1).unwrap_or(&"i").to_string();
            let reste = mots.get(3..).map(|x| x.join(" ")).unwrap_or_default();
            let seq: Vec<&str> = reste.trim_start_matches("$(seq").trim_end_matches(')').split_whitespace().collect();
            let accolades: Vec<&str> = reste.trim_matches(['{', '}']).split("..").collect();
            let bornes = if reste.starts_with("$(seq") { if seq.len() == 1 { Some(("1".to_string(), seq[0].to_string())) } else { seq.first().zip(seq.last()).map(|(a, b)| (a.to_string(), b.to_string())) } } else if accolades.len() == 2 { Some((accolades[0].to_string(), accolades[1].to_string())) } else { None };
            match bornes {
                Some((a, b)) => v.push(St::Pour { var, debut: Ex::Nb(a), fin: Ex::Op(Box::new(Ex::Nb(b)), "+".into(), Box::new(Ex::Nb("1".into()))), corps: dedans }),
                None => v.push(St::Chaque { var, liste: reste.trim_start_matches("\"${").trim_end_matches("[@]}\"").to_string(), corps: dedans }),
            }
            i = f + 1;
            continue;
        }
        if let Some(x) = p.strip_prefix("rm ") {
            let x = x.split_whitespace().filter(|m| !m.starts_with('-')).collect::<Vec<_>>().join(" ");
            v.push(St::Supprimer(x.trim_matches('"').to_string()));
        } else if let Some(x) = p.strip_prefix("echo ") {
            let x = x.trim().trim_matches('"');
            let e = x.strip_prefix("$((").and_then(|y| y.strip_suffix("))")).and_then(|y| lire_expr(&jetons(y))).or_else(|| lire_expr(&jetons(x)));
            v.push(e.map_or_else(|| St::Afficher(Ex::Txt(x.to_string())), St::Afficher));
        } else if let Some((nom, val)) = p.split_once('=').filter(|(n, _)| n.chars().all(|c| c.is_alphanumeric() || c == '_') && !n.is_empty()) {
            let val = val.trim().trim_matches('"');
            let e = val.strip_prefix("$((").and_then(|y| y.strip_suffix("))")).and_then(|y| lire_expr(&jetons(y))).or_else(|| lire_expr(&jetons(val)));
            v.push(e.map_or_else(|| St::Brut(p.clone()), |val| St::Pose { nom: nom.to_string(), ty: None, val, constante: false }));
        } else {
            v.push(St::Brut(p.clone()));
        }
        i += 1;
    }
    v
}

/// SQL : SELECT cle, SUM(valeur) FROM table GROUP BY cle ; SELECT a, b FROM t [WHERE …].
fn instructions_sql(code: &str) -> Vec<St> {
    let mut v = Vec::new();
    for r in code.split(';').map(str::trim).filter(|x| !x.is_empty()) {
        let bas = r.to_lowercase();
        let (Some(s), Some(f)) = (bas.find("select "), bas.find(" from ")) else {
            v.push(St::Brut(r.into()));
            continue;
        };
        let colonnes: Vec<String> = r[s + 7..f].split(',').map(|c| c.trim().to_string()).collect();
        let apres = &r[f + 6..];
        let ba = apres.to_lowercase();
        let fin_table = [" where ", " group by ", " order by ", " limit "].iter().filter_map(|m| ba.find(m)).min().unwrap_or(apres.len());
        let table = apres[..fin_table].trim().to_string();
        let condition = ba.find(" where ").map(|w| {
            let reste = &apres[w + 7..];
            let rb = reste.to_lowercase();
            let fin = [" group by ", " order by ", " limit "].iter().filter_map(|m| rb.find(m)).min().unwrap_or(reste.len());
            reste[..fin].trim().to_string()
        });
        if let Some(g) = ba.find(" group by ") {
            let cle = apres[g + 10..].split_whitespace().next().unwrap_or("").trim_end_matches(',').to_string();
            let somme = colonnes.iter().find_map(|c| {
                let cb = c.to_lowercase();
                cb.starts_with("sum(").then(|| c[4..c.find(')').unwrap_or(c.len())].trim().to_string())
            });
            if let Some(somme) = somme
                && condition.is_none()
            {
                v.push(St::Groupe { cle, somme, table });
                continue;
            }
        }
        v.push(St::Choisir { colonnes, table, condition });
    }
    v
}

/// Les instructions d'un extrait dans son langage.
pub fn lire(code: &str, l: &str) -> Vec<St> {
    match l {
        "python" => instructions_python(code),
        "bash" => instructions_bash(code),
        "sql" => instructions_sql(code),
        _ => {
            let j = jetons(code);
            // Une fonction fléchée : const f = (x) => expr;
            instructions(code, &j)
                .into_iter()
                .map(|s| match s {
                    St::Brut(b) => fleche(&b).unwrap_or(St::Brut(b)),
                    autre => autre,
                })
                .collect()
        }
    }
}

fn fleche(b: &str) -> Option<St> {
    let j = jetons(b);
    let p = j.iter().position(|x| x.t == "=>")?;
    let e = j.iter().position(|x| x.t == "=")?;
    let nom = j[..e].iter().rev().find(|x| x.s == Sorte::Nom)?.t.clone();
    let params = j[e + 1..p].iter().filter(|x| x.s == Sorte::Nom && !["number", "string"].contains(&x.t.as_str())).map(|x| x.t.clone()).collect();
    let corps = &j[p + 1..];
    let corps = if corps.first().is_some_and(|x| x.t == "{") { &corps[1..corps.len() - 1] } else { corps };
    let corps = if corps.first().is_some_and(|x| x.t == "return") { &corps[1..] } else { corps };
    let corps = if corps.last().is_some_and(|x| x.t == ";") { &corps[..corps.len() - 1] } else { corps };
    Some(St::Fonction { nom, params, rend: lire_expr(corps)? })
}

// ───────────────────────── Types ─────────────────────────

fn a_virgule(e: &Ex) -> bool {
    match e {
        Ex::Nb(n) => n.contains('.'),
        Ex::Op(a, o, b) => o == "/" || a_virgule(a) || a_virgule(b),
        Ex::Neg(a) => a_virgule(a),
        Ex::Arrondi(..) => true,
        Ex::Somme(_) => false,
        Ex::Appel(_, a) | Ex::Meth(_, _, a) => a.iter().any(a_virgule),
        _ => false,
    }
}

fn type_virgule(ty: &Option<String>) -> bool {
    ty.as_deref().is_some_and(|t| ["f64", "f32", "float", "float64", "double", "number"].contains(&t))
}

// ───────────────────────── Écrire ─────────────────────────

struct Ecrivain<'a> {
    l: &'a str,
    /// Nombres à virgule (sinon entiers) pour les langages typés.
    virgule: bool,
    imports: std::collections::BTreeSet<&'static str>,
    anglais: bool,
}

fn nombre_rust(n: &str, virgule: bool) -> String {
    if virgule && !n.contains('.') { format!("{n}.0") } else { n.to_string() }
}

impl Ecrivain<'_> {
    fn var(&self, v: &str) -> String {
        match self.l {
            "php" | "bash" => format!("${v}"),
            _ => v.to_string(),
        }
    }

    fn ex(&mut self, e: &Ex) -> String {
        self.ex_p(e, 0)
    }

    fn ex_p(&mut self, e: &Ex, p: u8) -> String {
        let l = self.l;
        match e {
            Ex::Nb(n) => if matches!(l, "rust") { nombre_rust(n, self.virgule) } else { n.clone() },
            Ex::Var(v) => self.var(v),
            Ex::Txt(t) => match l {
                "php" | "sql" => format!("'{t}'"),
                _ => format!("\"{t}\""),
            },
            Ex::Neg(a) => format!("-{}", self.ex_p(a, 9)),
            Ex::Somme(v) => match l {
                "python" => format!("sum({v})"),
                "rust" => format!("{v}.iter().sum::<{}>()", if self.virgule { "f64" } else { "i64" }),
                "javascript" | "typescript" => format!("{v}.reduce((a, b) => a + b, 0)"),
                "php" => format!("array_sum(${v})"),
                "sql" => format!("SUM({v})"),
                _ => format!("somme({v})"),
            },
            Ex::Arrondi(a, n) => {
                let k = 10u64.pow(*n);
                match l {
                    "python" | "php" => format!("round({}, {n})", self.ex(a)),
                    "sql" => format!("ROUND({}, {n})", self.ex(a)),
                    "rust" => format!("({} * {k}.0).round() / {k}.0", self.ex_p(a, 5)),
                    "go" => {
                        self.imports.insert("math");
                        format!("math.Round({}*{k}) / {k}", self.ex_p(a, 5))
                    }
                    _ => format!("Math.round({} * {k}) / {k}", self.ex_p(a, 5)),
                }
            }
            Ex::Op(a, o, b) => {
                let k = Lecteur::prio(o).unwrap_or(4);
                let (ga, gb) = (self.ex_p(a, k), self.ex_p(b, k + 1));
                let s = match (o.as_str(), l) {
                    ("**", "rust") => format!("{ga}.powf({gb})"),
                    ("**", "go") => {
                        self.imports.insert("math");
                        format!("math.Pow({ga}, {gb})")
                    }
                    ("**", "sql") => format!("POWER({ga}, {gb})"),
                    ("&&", "python") => format!("{ga} and {gb}"),
                    ("||", "python") => format!("{ga} or {gb}"),
                    ("&&", "sql") => format!("{ga} AND {gb}"),
                    ("||", "sql") => format!("{ga} OR {gb}"),
                    ("==", "javascript" | "typescript" | "php") => format!("{ga} === {gb}"),
                    ("!=", "javascript" | "typescript" | "php") => format!("{ga} !== {gb}"),
                    ("==", "sql") => format!("{ga} = {gb}"),
                    (".", "php") => format!("{ga} . {gb}"),
                    _ => format!("{ga} {o} {gb}"),
                };
                if k < p { format!("({s})") } else { s }
            }
            Ex::Appel(f, a) if f == "[]" && a.len() == 2 => {
                let (x, i) = (self.ex_p(&a[0], 9), self.ex(&a[1]));
                format!("{x}[{i}]")
            }
            Ex::Appel(f, a) => {
                let args: Vec<String> = a.iter().map(|x| self.ex(x)).collect();
                format!("{f}({})", args.join(", "))
            }
            Ex::Meth(r, m, a) => {
                let x = self.ex_p(r, 9);
                let args: Vec<String> = a.iter().map(|y| self.ex(y)).collect();
                if l == "php" { format!("{x}->{m}({})", args.join(", ")) } else { format!("{x}.{m}({})", args.join(", ")) }
            }
        }
    }

    /// Une expression en Bash : $(( )) pour les entiers, bc pour les nombres à virgule.
    fn bash_ex(&mut self, e: &Ex) -> String {
        if let Ex::Somme(_) = e {
            return String::new();
        }
        let l = self.l;
        self.l = "python";
        let mut s = self.ex(e);
        self.l = l;
        for v in vars(e) {
            s = remplacer_mot(&s, &v, &format!("${v}"));
        }
        if a_virgule(e) { format!("$(echo \"{s}\" | bc -l)") } else { format!("$(({}))", s.replace('$', "")) }
    }

    fn st(&mut self, s: &St, n: usize, o: &mut String) {
        let l = self.l;
        let pas = match l {
            "go" => "\t",
            "javascript" | "typescript" | "bash" => "  ",
            _ => "    ",
        };
        let r = pas.repeat(n);
        let pv = if matches!(l, "python" | "go" | "bash") { "" } else { ";" };
        match s {
            St::Brut(b) => {
                let c = if matches!(l, "python" | "bash") { "#" } else if l == "sql" { "--" } else { "//" };
                *o += &format!("{r}{c} {} {b}\n", if self.anglais { "not translated:" } else { "non traduit :" });
            }
            St::Afficher(e) => {
                *o += &match l {
                    "python" => format!("{r}print({})\n", self.ex(e)),
                    "rust" => format!("{r}println!(\"{{}}\", {});\n", self.ex(e)),
                    "javascript" | "typescript" => format!("{r}console.log({});\n", self.ex(e)),
                    "php" => format!("{r}echo {} . PHP_EOL;\n", self.ex_p(e, 5)),
                    "go" => {
                        self.imports.insert("fmt");
                        format!("{r}fmt.Println({})\n", self.ex(e))
                    }
                    "bash" => match e {
                        Ex::Txt(t) => format!("{r}echo \"{t}\"\n"),
                        Ex::Var(v) => format!("{r}echo \"${v}\"\n"),
                        _ => format!("{r}echo \"{}\"\n", self.bash_ex(e)),
                    },
                    _ => format!("{r}SELECT {};\n", self.ex(e)),
                };
            }
            St::Rendre(e) => {
                *o += &match l {
                    "bash" => format!("{r}echo \"{}\"\n", self.bash_ex(e)),
                    "sql" => format!("{r}SELECT {};\n", self.ex(e)),
                    _ => format!("{r}return {}{pv}\n", self.ex(e)),
                };
            }
            St::Pose { nom, ty, val, constante } => {
                let virgule = type_virgule(ty) || a_virgule(val);
                let avant = self.virgule;
                self.virgule = virgule || (avant && matches!(val, Ex::Somme(_)));
                let tyf = if self.virgule { "f64" } else { "i64" };
                if let Ex::Somme(liste) = val
                    && matches!(l, "go" | "bash" | "sql")
                {
                    *o += &match l {
                        "go" => format!("{r}{nom} := {}\n{r}for _, x := range {liste} {{\n{r}\t{nom} += x\n{r}}}\n", if self.virgule { "0.0" } else { "0" }),
                        "bash" => format!("{r}{nom}=0\n{r}for x in \"${{{liste}[@]}}\"; do\n{r}  {nom}=$(echo \"${nom} + $x\" | bc -l)\n{r}done\n"),
                        _ => format!("{r}SELECT SUM(valeur) AS {nom} FROM {liste};\n"),
                    };
                    self.virgule = avant;
                    return;
                }
                let v = match l {
                    "bash" => match val {
                        Ex::Nb(x) => x.clone(),
                        Ex::Txt(t) => format!("\"{t}\""),
                        _ => format!("{}", self.bash_ex(val)),
                    },
                    _ => self.ex(val),
                };
                *o += &match l {
                    "python" => format!("{r}{nom} = {v}\n"),
                    "rust" => format!("{r}let {nom}{} = {v};\n", ty.as_ref().map_or(String::new(), |_| format!(": {tyf}"))),
                    "javascript" => format!("{r}{} {nom} = {v};\n", if *constante || n == 0 { "const" } else { "let" }),
                    "typescript" => format!("{r}{} {nom}: {} = {v};\n", if *constante || n == 0 { "const" } else { "let" }, if matches!(val, Ex::Txt(_)) { "string" } else { "number" }),
                    "php" => format!("{r}${nom} = {v};\n"),
                    "go" => format!("{r}{nom} := {v}\n"),
                    "bash" => format!("{r}{nom}={v}\n"),
                    _ => format!("{r}SELECT {v} AS {nom};\n"),
                };
                self.virgule = avant;
            }
            St::Pour { var, debut, fin, corps } => {
                let (a, b) = (self.ex(debut), self.ex(fin));
                if l == "sql" {
                    let mut c = String::new();
                    for x in corps {
                        if let St::Afficher(e) = x {
                            c = self.ex(e);
                        }
                    }
                    let derniere = match fin {
                        Ex::Op(x, o, y) if o == "+" && **y == Ex::Nb("1".into()) => self.ex(x),
                        Ex::Nb(k) => k.parse::<i64>().map_or(format!("{b} - 1"), |k| (k - 1).to_string()),
                        _ => format!("{b} - 1"),
                    };
                    *o += &format!("{r}WITH RECURSIVE suite({var}) AS (\n{r}    SELECT {a}\n{r}    UNION ALL\n{r}    SELECT {var} + 1 FROM suite WHERE {var} < {derniere}\n{r})\n{r}SELECT {} FROM suite;\n", if c.is_empty() { var.clone() } else { c });
                    return;
                }
                *o += &match l {
                    "python" => if a == "0" { format!("{r}for {var} in range({b}):\n") } else { format!("{r}for {var} in range({a}, {b}):\n") },
                    "rust" => format!("{r}for {var} in {a}..{b} {{\n"),
                    "javascript" | "typescript" => format!("{r}for (let {var} = {a}; {var} < {b}; {var}++) {{\n"),
                    "php" => format!("{r}for (${var} = {a}; ${var} < {b}; ${var}++) {{\n"),
                    "go" => format!("{r}for {var} := {a}; {var} < {b}; {var}++ {{\n"),
                    _ => {
                        let derniere = match fin {
                            Ex::Op(x, o, y) if o == "+" && **y == Ex::Nb("1".into()) => self.ex(x),
                            Ex::Nb(k) => k.parse::<i64>().map_or(format!("$(({b} - 1))"), |k| (k - 1).to_string()),
                            _ => format!("$(({b} - 1))"),
                        };
                        format!("{r}for {var} in $(seq {a} {derniere}); do\n")
                    }
                };
                let avant = self.virgule;
                self.virgule = false;
                for x in corps {
                    self.st(x, n + 1, o);
                }
                self.virgule = avant;
                *o += &fin_bloc(l, &r);
            }
            St::Chaque { var, liste, corps } => {
                *o += &match l {
                    "python" => format!("{r}for {var} in {liste}:\n"),
                    "rust" => format!("{r}for {var} in &{liste} {{\n"),
                    "javascript" | "typescript" => format!("{r}for (const {var} of {liste}) {{\n"),
                    "php" => format!("{r}foreach (${liste} as ${var}) {{\n"),
                    "go" => format!("{r}for _, {var} := range {liste} {{\n"),
                    "bash" => format!("{r}for {var} in \"${{{liste}[@]}}\"; do\n"),
                    _ => format!("{r}SELECT {var} FROM {liste};\n"),
                };
                if l == "sql" {
                    return;
                }
                for x in corps {
                    self.st(x, n + 1, o);
                }
                *o += &fin_bloc(l, &r);
            }
            St::Fonction { nom, params, rend } => {
                let virgule = a_virgule(rend) || self.virgule;
                let (tn, tr) = match (l, virgule) {
                    ("rust", true) => ("f64", "f64"),
                    ("rust", false) => ("i64", "i64"),
                    ("go", true) => ("float64", "float64"),
                    ("go", false) => ("int", "int"),
                    ("sql", _) => ("NUMERIC", "NUMERIC"),
                    _ => ("number", "number"),
                };
                let avant = self.virgule;
                self.virgule = virgule;
                let corps = if l == "bash" { String::new() } else { self.ex(rend) };
                let ps = |f: &dyn Fn(&String) -> String| params.iter().map(f).collect::<Vec<_>>().join(", ");
                *o += &match l {
                    "python" => format!("{r}def {nom}({}):\n{r}    return {corps}\n", params.join(", ")),
                    "rust" => format!("{r}fn {nom}({}) -> {tr} {{\n{r}    {corps}\n{r}}}\n", ps(&|p| format!("{p}: {tn}"))),
                    "javascript" => format!("{r}function {nom}({}) {{\n{r}  return {corps};\n{r}}}\n", params.join(", ")),
                    "typescript" => format!("{r}function {nom}({}): {tr} {{\n{r}  return {corps};\n{r}}}\n", ps(&|p| format!("{p}: {tn}"))),
                    "php" => format!("{r}function {nom}({}) {{\n{r}    return {corps};\n{r}}}\n", ps(&|p| format!("${p}"))),
                    "go" => format!("{r}func {nom}({}) {tr} {{\n{r}\treturn {corps}\n{r}}}\n", ps(&|p| format!("{p} {tn}"))),
                    "bash" => {
                        let mut locaux = String::new();
                        for (k, p) in params.iter().enumerate() {
                            locaux += &format!("{r}  local {p}=${}\n", k + 1);
                        }
                        let calcul = match rend {
                            Ex::Arrondi(x, d) => {
                                let c = self.bash_ex(x);
                                format!("{r}  printf '%.{d}f\\n' \"{c}\"\n")
                            }
                            _ => format!("{r}  echo \"{}\"\n", self.bash_ex(rend)),
                        };
                        format!("{r}{nom}() {{\n{locaux}{calcul}{r}}}\n")
                    }
                    _ => format!("{r}CREATE FUNCTION {nom}({}) RETURNS {tr} AS $$\n{r}    SELECT {corps}\n{r}$$ LANGUAGE SQL;\n", ps(&|p| format!("{p} {tn}"))),
                };
                self.virgule = avant;
            }
            St::SiFichier { fichier, alors } => {
                let f = fichier.clone();
                let q = format!("\"{f}\"");
                let tete = match l {
                    "python" => {
                        self.imports.insert("os");
                        format!("{r}if os.path.isfile({q}):\n")
                    }
                    "rust" => format!("{r}if std::path::Path::new({q}).is_file() {{\n"),
                    "javascript" | "typescript" => {
                        self.imports.insert("fs");
                        format!("{r}if (fs.existsSync({q})) {{\n")
                    }
                    "php" => format!("{r}if (is_file('{f}')) {{\n"),
                    "go" => {
                        self.imports.insert("os");
                        format!("{r}if info, err := os.Stat({q}); err == nil && info.Mode().IsRegular() {{\n")
                    }
                    "bash" => format!("{r}if [ -f \"{f}\" ]; then\n"),
                    _ => {
                        *o += &format!(
                            "{r}-- {}\n",
                            if self.anglais { "SQL cannot test or delete a file on disk: do it from the operating system or the application." } else { "SQL ne peut ni tester ni supprimer un fichier du disque : cela se fait depuis le système ou l'application." }
                        );
                        return;
                    }
                };
                *o += &tete;
                for x in alors {
                    self.st(x, n + 1, o);
                }
                *o += &fin_bloc(l, &r);
            }
            St::Si { cond, alors } => {
                let c = self.ex(cond);
                *o += &match l {
                    "python" => format!("{r}if {c}:\n"),
                    "rust" | "go" => format!("{r}if {c} {{\n"),
                    "bash" => format!("{r}if (( {} )); then\n", c.replace('$', "")),
                    "sql" => format!("{r}-- WHERE {c}\n"),
                    _ => format!("{r}if ({c}) {{\n"),
                };
                if l == "sql" {
                    return;
                }
                for x in alors {
                    self.st(x, n + 1, o);
                }
                *o += &fin_bloc(l, &r);
            }
            St::Supprimer(f) => {
                *o += &match l {
                    "python" => {
                        self.imports.insert("os");
                        format!("{r}os.remove(\"{f}\")\n")
                    }
                    "rust" => format!("{r}std::fs::remove_file(\"{f}\").expect(\"{}\");\n", if self.anglais { "cannot delete the file" } else { "suppression impossible" }),
                    "javascript" | "typescript" => {
                        self.imports.insert("fs");
                        format!("{r}fs.unlinkSync(\"{f}\");\n")
                    }
                    "php" => format!("{r}unlink('{f}');\n"),
                    "go" => {
                        self.imports.insert("os");
                        format!("{r}os.Remove(\"{f}\")\n")
                    }
                    "bash" => format!("{r}rm \"{f}\"\n"),
                    _ => format!("{r}-- rm {f}\n"),
                };
            }
            St::Groupe { cle, somme, table } => {
                let virgule = if self.virgule { "0.0" } else { "0" };
                *o += &match l {
                    "python" => format!("{r}totaux = {{}}\n{r}for ligne in {table}:\n{r}    totaux[ligne[\"{cle}\"]] = totaux.get(ligne[\"{cle}\"], 0) + ligne[\"{somme}\"]\n{r}for {cle}, total in totaux.items():\n{r}    print({cle}, total)\n"),
                    "rust" => {
                        let _ = virgule;
                        format!("{r}use std::collections::HashMap;\n\n{r}let mut totaux: HashMap<&str, f64> = HashMap::new();\n{r}for f in &{table} {{\n{r}    *totaux.entry(f.{cle}.as_str()).or_insert(0.0) += f.{somme};\n{r}}}\n{r}for ({cle}, total) in &totaux {{\n{r}    println!(\"{{}} {{}}\", {cle}, total);\n{r}}}\n")
                    }
                    "javascript" => format!("{r}const totaux = {{}};\n{r}for (const f of {table}) {{\n{r}  totaux[f.{cle}] = (totaux[f.{cle}] ?? 0) + f.{somme};\n{r}}}\n{r}console.log(totaux);\n"),
                    "typescript" => format!("{r}const totaux: Record<string, number> = {{}};\n{r}for (const f of {table}) {{\n{r}  totaux[f.{cle}] = (totaux[f.{cle}] ?? 0) + f.{somme};\n{r}}}\n{r}console.log(totaux);\n"),
                    "php" => format!("{r}$totaux = [];\n{r}foreach (${table} as $f) {{\n{r}    $totaux[$f['{cle}']] = ($totaux[$f['{cle}']] ?? 0) + $f['{somme}'];\n{r}}}\n{r}print_r($totaux);\n"),
                    "go" => {
                        self.imports.insert("fmt");
                        let (c, s) = (majuscule(cle), majuscule(somme));
                        format!("{r}totaux := map[string]float64{{}}\n{r}for _, f := range {table} {{\n{r}\ttotaux[f.{c}] += f.{s}\n{r}}}\n{r}fmt.Println(totaux)\n")
                    }
                    "bash" => format!("{r}# {table}.csv : {cle},{somme} {}\n{r}awk -F, '{{ totaux[$1] += $2 }} END {{ for (c in totaux) print c, totaux[c] }}' {table}.csv\n", if self.anglais { "on each line" } else { "sur chaque ligne" }),
                    _ => format!("{r}SELECT {cle}, SUM({somme}) FROM {table} GROUP BY {cle};\n"),
                };
            }
            St::Choisir { colonnes, table, condition } => {
                let cond = condition.clone().unwrap_or_default();
                let tout = colonnes.len() == 1 && colonnes[0] == "*";
                let cols = colonnes.join(", ");
                *o += &match l {
                    "python" => format!(
                        "{r}for ligne in {table}:\n{}{r}    print({})\n",
                        if cond.is_empty() { String::new() } else { format!("{r}    if not ({}):\n{r}        continue\n", cond.replace(" = ", " == ").replace(" AND ", " and ").replace(" OR ", " or ")) },
                        if tout { "ligne".into() } else { colonnes.iter().map(|c| format!("ligne[\"{c}\"]")).collect::<Vec<_>>().join(", ") }
                    ),
                    "javascript" | "typescript" => format!(
                        "{r}for (const ligne of {table}{}) {{\n{r}  console.log({});\n{r}}}\n",
                        if cond.is_empty() { String::new() } else { format!(".filter((ligne) => {})", cond.replace(" = ", " === ").replace(" AND ", " && ").replace(" OR ", " || ")) },
                        if tout { "ligne".into() } else { colonnes.iter().map(|c| format!("ligne.{c}")).collect::<Vec<_>>().join(", ") }
                    ),
                    "sql" => format!("{r}SELECT {cols} FROM {table}{};\n", if cond.is_empty() { String::new() } else { format!(" WHERE {cond}") }),
                    _ => format!("{r}// SELECT {cols} FROM {table}{}\n", if cond.is_empty() { String::new() } else { format!(" WHERE {cond}") }),
                };
            }
        }
    }
}

fn majuscule(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |p| p.to_uppercase().chain(c).collect())
}

fn fin_bloc(l: &str, r: &str) -> String {
    match l {
        "python" => String::new(),
        "bash" => {
            // « fi » ou « done » : décidé par l'appelant d'après la tête ; ici, la plus courante.
            format!("{r}__FIN__\n")
        }
        _ => format!("{r}}}\n"),
    }
}

fn remplacer_mot(s: &str, mot: &str, par: &str) -> String {
    let mut o = String::new();
    let c: Vec<char> = s.chars().collect();
    let m: Vec<char> = mot.chars().collect();
    let mut i = 0;
    while i < c.len() {
        let bord_g = i == 0 || !(c[i - 1].is_alphanumeric() || c[i - 1] == '_' || c[i - 1] == '$');
        if bord_g && c[i..].starts_with(&m) && c.get(i + m.len()).is_none_or(|x| !(x.is_alphanumeric() || *x == '_')) {
            o += par;
            i += m.len();
        } else {
            o.push(c[i]);
            i += 1;
        }
    }
    o
}

/// Les variables d'une expression, dans l'ordre.
fn vars(e: &Ex) -> Vec<String> {
    let mut v = Vec::new();
    fn f(e: &Ex, v: &mut Vec<String>) {
        match e {
            Ex::Var(x) | Ex::Somme(x) => {
                if !v.contains(x) {
                    v.push(x.clone());
                }
            }
            Ex::Op(a, _, b) => {
                f(a, v);
                f(b, v);
            }
            Ex::Neg(a) | Ex::Arrondi(a, _) => f(a, v),
            Ex::Appel(_, a) => a.iter().for_each(|x| f(x, v)),
            Ex::Meth(r, _, a) => {
                f(r, v);
                a.iter().for_each(|x| f(x, v));
            }
            _ => {}
        }
    }
    f(e, &mut v);
    v
}

/// Écrit les instructions dans le langage `l`.
pub fn ecrire(st: &[St], l: &str, anglais: bool) -> String {
    let virgule = st.iter().any(|s| matches!(s, St::Pose { ty, val, .. } if type_virgule(ty) || a_virgule(val)));
    let mut e = Ecrivain { l, virgule, imports: Default::default(), anglais };
    let mut o = String::new();
    for s in st {
        e.st(s, 0, &mut o);
    }
    // Bash : la fin de bloc dépend de la tête (if → fi, for → done).
    if l == "bash" {
        let mut pile: Vec<&str> = Vec::new();
        let mut r = String::new();
        for ligne in o.lines() {
            let t = ligne.trim_start();
            if t.starts_with("if ") {
                pile.push("fi");
            } else if t.starts_with("for ") {
                pile.push("done");
            }
            if t == "__FIN__" {
                r += &ligne.replace("__FIN__", pile.pop().unwrap_or("fi"));
            } else {
                r += ligne;
            }
            r.push('\n');
        }
        o = r;
    }
    let imports: Vec<&str> = e.imports.iter().copied().collect();
    let tete = match l {
        "python" => imports.iter().map(|i| format!("import {i}\n")).collect::<String>(),
        "javascript" => imports.iter().map(|i| format!("const {i} = require(\"{i}\");\n")).collect(),
        "typescript" => imports.iter().map(|i| format!("import * as {i} from \"{i}\";\n")).collect(),
        "go" if !imports.is_empty() => {
            if imports.len() == 1 { format!("import \"{}\"\n", imports[0]) } else { format!("import (\n{})\n", imports.iter().map(|i| format!("\t\"{i}\"\n")).collect::<String>()) }
        }
        _ => String::new(),
    };
    if tete.is_empty() { o } else { format!("{tete}\n{o}") }
}

// ───────────────────────── Expliquer ─────────────────────────

fn nombre_fr(n: &str, anglais: bool) -> String {
    if anglais { n.to_string() } else { n.replace('.', ",") }
}

/// Une expression en mots.
fn dire(e: &Ex, en: bool) -> String {
    match e {
        Ex::Nb(n) => nombre_fr(n, en),
        Ex::Var(v) => v.clone(),
        Ex::Txt(t) => format!("« {t} »"),
        Ex::Neg(a) => format!("-{}", dire(a, en)),
        Ex::Somme(v) => if en { format!("the sum of all the items of {v}") } else { format!("la somme de tous les éléments de {v}") },
        Ex::Arrondi(a, n) => if en { format!("{} rounded to {n} decimals", dire(a, en)) } else { format!("{} arrondi à {n} décimales", dire(a, en)) },
        Ex::Op(a, o, b) => {
            // × 1,2 : + 20 % ; × 0,2 : 20 %.
            if o == "*"
                && let Ex::Nb(k) = &**b
                && let Ok(x) = k.parse::<f64>()
            {
                let p = ((x - 1.0) * 100.0).round();
                if x > 1.0 && x < 2.0 && ((x - 1.0) * 100.0 - p).abs() < 1e-9 {
                    return if en { format!("{} plus {p} % (× {k})", dire(a, en)) } else { format!("{} augmenté de {p} % (× {})", dire(a, en), nombre_fr(k, en)) };
                }
                let q = (x * 100.0).round();
                if x > 0.0 && x < 1.0 && (x * 100.0 - q).abs() < 1e-9 {
                    return if en { format!("{q} % of {}", dire(a, en)) } else { format!("{q} % de {}", dire(a, en)) };
                }
            }
            let mot = match (o.as_str(), en) {
                ("*", false) => "fois",
                ("*", true) => "times",
                ("/", false) => "divisé par",
                ("/", true) => "divided by",
                ("+", false) => "plus",
                ("+", true) => "plus",
                ("-", false) => "moins",
                ("-", true) => "minus",
                ("%", false) => "modulo",
                ("%", true) => "modulo",
                ("**", false) => "puissance",
                ("**", true) => "to the power of",
                (x, _) => x,
            };
            format!("{} {mot} {}", dire(a, en), dire(b, en))
        }
        Ex::Appel(f, a) => format!("{f}({})", a.iter().map(|x| dire(x, en)).collect::<Vec<_>>().join(", ")),
        Ex::Meth(r, m, a) => format!("{}.{m}({})", dire(r, en), a.iter().map(|x| dire(x, en)).collect::<Vec<_>>().join(", ")),
    }
}

/// La valeur d'une expression, les variables valant `v`.
fn valeur(e: &Ex, v: &[(String, f64)]) -> Option<f64> {
    Some(match e {
        Ex::Nb(n) => n.parse().ok()?,
        Ex::Var(x) => v.iter().find(|y| y.0 == *x)?.1,
        Ex::Neg(a) => -valeur(a, v)?,
        Ex::Arrondi(a, n) => {
            let k = 10f64.powi(*n as i32);
            (valeur(a, v)? * k).round() / k
        }
        Ex::Op(a, o, b) => {
            let (x, y) = (valeur(a, v)?, valeur(b, v)?);
            match o.as_str() {
                "+" => x + y,
                "-" => x - y,
                "*" => x * y,
                "/" if y != 0.0 => x / y,
                "%" if y != 0.0 => x % y,
                "**" => x.powf(y),
                _ => return None,
            }
        }
        _ => return None,
    })
}

fn joli(x: f64, en: bool) -> String {
    let s = if (x - x.round()).abs() < 1e-9 { format!("{}", x.round() as i64) } else { format!("{:.2}", x).trim_end_matches('0').to_string() };
    nombre_fr(&s, en)
}

fn decrire(s: &St, en: bool, o: &mut Vec<String>, marge: &str) {
    match s {
        St::Pour { var, debut, fin, corps } => {
            let derniere = match fin {
                Ex::Op(x, op, y) if op == "+" && **y == Ex::Nb("1".into()) => dire(x, en),
                Ex::Nb(k) => k.parse::<i64>().map_or(format!("{} - 1", dire(fin, en)), |k| (k - 1).to_string()),
                _ => format!("{} - 1", dire(fin, en)),
            };
            o.push(if en { format!("{marge}A loop: {var} goes from {} to {derniere}, one by one.", dire(debut, en)) } else { format!("{marge}Une boucle : {var} va de {} à {derniere}, un par un.", dire(debut, en)) });
            for x in corps {
                decrire(x, en, o, &format!("{marge}  "));
            }
            // Ce qui sort : les premières valeurs affichées.
            if let ([St::Afficher(e)], Some(a), Some(b)) = (corps.as_slice(), valeur(debut, &[]), valeur(fin, &[])) {
                let vals: Vec<String> = ((a as i64)..(b as i64)).take(6).filter_map(|k| valeur(e, &[(var.clone(), k as f64)]).map(|x| joli(x, en))).collect();
                if !vals.is_empty() {
                    let suite = if (b - a) as usize > vals.len() { ", …" } else { "" };
                    o.push(if en { format!("{marge}It prints: {}{suite}", vals.join(", ")) } else { format!("{marge}Il affiche : {}{suite}", vals.join(", ")) });
                }
            }
        }
        St::Chaque { var, liste, corps } => {
            o.push(if en { format!("{marge}For each item {var} of {liste}:") } else { format!("{marge}Pour chaque élément {var} de {liste} :") });
            for x in corps {
                decrire(x, en, o, &format!("{marge}  "));
            }
        }
        St::Afficher(e) => o.push(if en { format!("{marge}Prints {}.", dire(e, en)) } else { format!("{marge}Affiche {}.", dire(e, en)) }),
        St::Rendre(e) => o.push(if en { format!("{marge}Returns {}.", dire(e, en)) } else { format!("{marge}Renvoie {}.", dire(e, en)) }),
        St::Pose { nom, ty, val, constante } => {
            let quoi = if *constante {
                if en { " (a constant: it will not change)" } else { " (une constante : elle ne changera plus)" }
            } else {
                ""
            };
            let t = match ty.as_deref() {
                Some("f64" | "f32" | "float" | "float64" | "double") => if en { ", a decimal number" } else { ", un nombre à virgule" },
                Some("i32" | "i64" | "int" | "usize" | "u32") => if en { ", an integer" } else { ", un nombre entier" },
                Some("number") => if en { ", a number" } else { ", un nombre" },
                Some(_) | None => "",
            };
            o.push(if en { format!("{marge}Computes {} and stores it in {nom}{t}{quoi}.", dire(val, en)) } else { format!("{marge}Calcule {} et le range dans {nom}{t}{quoi}.", dire(val, en)) });
            let vs = vars(val);
            if let [x] = vs.as_slice()
                && !matches!(val, Ex::Somme(_))
                && let Some(r) = valeur(val, &[(x.clone(), 100.0)])
            {
                o.push(if en { format!("{marge}For example, with {x} = 100, {nom} = {}.", joli(r, en)) } else { format!("{marge}Par exemple, avec {x} = 100, {nom} = {}.", joli(r, en)) });
            }
            if let Ex::Somme(l) = val {
                o.push(if en { format!("{marge}For example, with {l} = [10, 20.5, 4], {nom} = 34.5.") } else { format!("{marge}Par exemple, avec {l} = [10, 20,5, 4], {nom} = 34,5.") });
            }
        }
        St::Fonction { nom, params, rend } => {
            o.push(if en { format!("{marge}Defines the function {nom}({}), which returns {}.", params.join(", "), dire(rend, en)) } else { format!("{marge}Définit la fonction {nom}({}), qui renvoie {}.", params.join(", "), dire(rend, en)) });
            if let [x] = params.as_slice()
                && let Some(r) = valeur(rend, &[(x.clone(), 100.0)])
            {
                o.push(if en { format!("{marge}For example, {nom}(100) gives {}.", joli(r, en)) } else { format!("{marge}Par exemple, {nom}(100) donne {}.", joli(r, en)) });
            }
        }
        St::SiFichier { fichier, alors } => {
            o.push(if en { format!("{marge}If the file {fichier} exists (a regular file):") } else { format!("{marge}Si le fichier {fichier} existe (un fichier ordinaire) :") });
            for x in alors {
                decrire(x, en, o, &format!("{marge}  "));
            }
            o.push(if en { format!("{marge}Otherwise, nothing happens: no error if it is missing.") } else { format!("{marge}Sinon, il ne se passe rien : pas d'erreur s'il manque.") });
        }
        St::Si { cond, alors } => {
            o.push(if en { format!("{marge}If {}:", dire(cond, en)) } else { format!("{marge}Si {} :", dire(cond, en)) });
            for x in alors {
                decrire(x, en, o, &format!("{marge}  "));
            }
        }
        St::Supprimer(f) => o.push(if en { format!("{marge}Deletes the file {f} (for good, it does not go to the trash).") } else { format!("{marge}Supprime le fichier {f} (définitivement, il ne passe pas par la corbeille).") }),
        St::Groupe { cle, somme, table } => {
            o.push(if en { format!("{marge}Reads the table {table} and groups its rows by {cle}.") } else { format!("{marge}Lit la table {table} et regroupe ses lignes par {cle}.") });
            o.push(if en { format!("{marge}For each {cle}, adds up the {somme} column: one result row per {cle}, with its total.") } else { format!("{marge}Pour chaque {cle}, additionne la colonne {somme} : une ligne de résultat par {cle}, avec son total.") });
        }
        St::Choisir { colonnes, table, condition } => {
            let cols = if colonnes.len() == 1 && colonnes[0] == "*" { if en { "all the columns".to_string() } else { "toutes les colonnes".to_string() } } else { colonnes.join(", ") };
            o.push(if en { format!("{marge}Reads {cols} from the table {table}.") } else { format!("{marge}Lit {cols} dans la table {table}.") });
            if let Some(c) = condition {
                o.push(if en { format!("{marge}Keeps only the rows where {c}.") } else { format!("{marge}Ne garde que les lignes où {c}.") });
            }
        }
        St::Brut(b) => o.push(if en { format!("{marge}Then: {b}") } else { format!("{marge}Puis : {b}") }),
    }
}

/// L'explication d'un extrait, ligne par ligne.
pub fn expliquer(code: &str, anglais: bool) -> Option<String> {
    let l = langage_extrait(code);
    let st = lire(code, l);
    let bruts = st.iter().filter(|s| matches!(s, St::Brut(_))).count();
    // Plus de lignes illisibles que lues : du texte, pas du code (un document joint).
    if st.is_empty() || bruts * 2 > st.len() {
        return None;
    }
    let mut o = Vec::new();
    for s in &st {
        decrire(s, anglais, &mut o, "");
    }
    let tete = if anglais { format!("This {} code:", nom_langage(l)) } else { format!("Ce code {} :", nom_langage(l)) };
    Some(format!("{tete}\n{}", o.iter().map(|x| format!("• {}", x.trim_start())).collect::<Vec<_>>().join("\n")))
}

/// L'extrait écrit dans le langage `cible`.
pub fn traduire(code: &str, cible: &str) -> Option<(String, &'static str)> {
    traduire_en(code, cible, false)
}

fn traduire_en(code: &str, cible: &str, anglais: bool) -> Option<(String, &'static str)> {
    let l = langage_extrait(code);
    let st = lire(code, l);
    let bruts = st.iter().filter(|s| matches!(s, St::Brut(_))).count();
    // Plus de lignes illisibles que lues : du texte, pas du code (un document joint).
    if st.is_empty() || bruts * 2 > st.len() || !LANGAGES.iter().any(|x| x.0 == cible) {
        return None;
    }
    Some((ecrire(&st, cible, anglais), l))
}

// ───────────────────────── La demande ─────────────────────────

/// Le langage cible nommé dans la consigne.
pub fn langage_cible(consigne: &str) -> Option<&'static str> {
    let b = consigne.to_lowercase();
    let mots: Vec<&str> = b.split(|c: char| !(c.is_alphanumeric() || c == '#' || c == '+')).filter(|m| !m.is_empty()).collect();
    let apres = |m: &str| mots.windows(2).any(|w| ["en", "in", "into", "to", "vers"].contains(&w[0]) && w[1] == m);
    for (m, l) in [("python", "python"), ("rust", "rust"), ("typescript", "typescript"), ("ts", "typescript"), ("javascript", "javascript"), ("js", "javascript"), ("node", "javascript"), ("php", "php"), ("golang", "go"), ("bash", "bash"), ("shell", "bash"), ("sh", "bash"), ("sql", "sql")] {
        if mots.contains(&m) {
            return Some(l);
        }
    }
    apres("go").then_some("go")
}

/// La consigne (avant le code) et le code d'une demande « … ce code : <code> ».
pub fn consigne_et_code(demande: &str) -> Option<(String, String)> {
    if let Some(a) = demande.find("```") {
        let reste = &demande[a + 3..];
        let reste = reste.split_once('\n').map_or(reste, |(p, r)| if p.trim().chars().all(|c| c.is_alphanumeric()) { r } else { reste });
        return Some((demande[..a].to_string(), reste.split("```").next().unwrap_or(reste).trim().to_string()));
    }
    let bas = demande.to_lowercase();
    // Le mot qui demande, puis le premier « : » ou « ? » après lui.
    const MOTS: &[&str] = &["explique", "que fait", "qu'est-ce que fait", "à quoi sert", "explain", "what does", "tradui", "réécri", "reecri", "translate", "rewrite", "convert", "port this", "porte ce"];
    let m = MOTS.iter().filter_map(|m| bas.find(m)).min()?;
    let s = demande[m..].find([':', '?']).map(|k| k + m)?;
    let consigne = demande[..s].to_string();
    let mut code = demande[s + 1..].trim().to_string();
    // Une phrase de politesse après le code (« C'est urgent. », « Merci d'avance. », « By tonight if possible. »).
    loop {
        let fins: Vec<usize> = code.char_indices().filter(|(_, c)| matches!(c, ';' | ')' | '}')).map(|(i, _)| i + 1).chain(code.match_indices(" fi").map(|(i, _)| i + 3)).collect();
        let mut coupe = None;
        for f in fins.into_iter().rev() {
            if f >= code.len() {
                continue;
            }
            let reste = code[f..].trim();
            let prose = reste.chars().next().is_some_and(|c| c.is_uppercase())
                && !reste.chars().any(|c| matches!(c, ';' | '(' | ')' | '=' | '{' | '}' | '[' | ']' | '$' | '*' | '+'))
                && reste.split_whitespace().count() >= 2
                // Une phrase finit par . ! ? et ne commence pas par un mot de SQL (« FROM factures GROUP BY client » une fois le « ; » retiré).
                && reste.ends_with(['.', '!', '?'])
                && !["FROM", "WHERE", "GROUP", "ORDER", "LIMIT", "JOIN", "AND", "OR", "THEN", "ELSE", "END", "AS", "HAVING", "SET", "VALUES"].contains(&reste.split_whitespace().next().unwrap_or(""));
            if prose {
                coupe = Some(f);
            }
            break;
        }
        match coupe {
            Some(f) => code = code[..f].trim().to_string(),
            None => break,
        }
    }
    (!code.is_empty()).then_some((consigne, code))
}

/// « Explique ce code : … » ou « Traduis ce code en X : … » : (action, texte), sinon `None`.
pub fn repondre(demande: &str) -> Option<(String, String)> {
    let (consigne, code) = consigne_et_code(demande)?;
    let b = consigne.to_lowercase();
    // Seulement « ce code », « this code »… : jamais une fonction à écrire dont la consigne dit « convertit » ou « explain »
    // (banc public code 30 → 26 à 15 h 22 : « This Python code: » à la place de la fonction).
    if ![" code", "ce programme", "this program", "cet extrait", "this snippet", "ce script", "this script", "cette requête", "this query"].iter().any(|m| b.contains(m)) {
        return None;
    }
    if ["écris", "ecris", "write", "crée", "create", "implémente", "implement", "code-moi", "code a "].iter().any(|m| b.trim_start().starts_with(m)) {
        return None;
    }
    let en = crate::jepa_code::fonctions::en_anglais(demande) || crate::outils::anglais(&consigne);
    let traduire = ["tradui", "réécri", "reecri", "translate", "rewrite", "convert", "port this", "porte ce"].iter().any(|m| b.contains(m));
    if traduire {
        let cible = langage_cible(&b)?;
        let (texte, source) = traduire_en(&code, cible, en)?;
        let (ns, nc) = (nom_langage(source), nom_langage(cible));
        let tete = if source == cible {
            if en { format!("This code is already {nc}. Here it is, rewritten:") } else { format!("Ce code est déjà du {nc}. Le voici réécrit :") }
        } else if en {
            format!("Here is this {ns} code in {nc}:")
        } else {
            format!("Voici ce code {ns} en {nc} :")
        };
        return Some(("code.traduire".into(), format!("{tete}\n```{cible}\n{}\n```", texte.trim_end())));
    }
    let texte = expliquer(&code, en)?;
    Some(("code.expliquer".into(), texte))
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn lit_et_traduit_les_extraits_courants() {
        let st = lire("for i in range(10): print(i * i)", "python");
        assert!(matches!(&st[..], [St::Pour { corps, .. }] if matches!(&corps[..], [St::Afficher(_)])), "{st:?}");
        assert_eq!(langage_extrait("let total: f64 = prix.iter().sum();"), "rust");
        let st = lire("let total: f64 = prix.iter().sum();", "rust");
        assert_eq!(st, vec![St::Pose { nom: "total".into(), ty: Some("f64".into()), val: Ex::Somme("prix".into()), constante: false }]);
        let (go, _) = traduire("let total: f64 = prix.iter().sum();", "go").unwrap();
        assert!(go.contains("for _, x := range prix"), "{go}");
        assert_eq!(langage_extrait("SELECT client, SUM(montant) FROM factures GROUP BY client;"), "sql");
        let (py, _) = traduire("SELECT client, SUM(montant) FROM factures GROUP BY client;", "python").unwrap();
        assert!(py.contains("totaux.get(ligne[\"client\"], 0) + ligne[\"montant\"]"), "{py}");
        let (rs, _) = traduire("if [ -f sauvegarde.tar ]; then rm sauvegarde.tar; fi", "rust").unwrap();
        assert!(rs.contains("is_file()") && rs.contains("remove_file(\"sauvegarde.tar\")"), "{rs}");
        let (sh, _) = traduire("for i in range(10): print(i * i)", "bash").unwrap();
        assert!(sh.contains("for i in $(seq 0 9); do") && sh.contains("done"), "{sh}");
        let (ts, _) = traduire("def tva(ht): return round(ht * 0.2, 2)", "typescript").unwrap();
        assert!(ts.contains("function tva(ht: number): number") && ts.contains("Math.round(ht * 0.2 * 100) / 100"), "{ts}");
        let (php, _) = traduire("const ttc = ht * 1.2;", "php").unwrap();
        assert_eq!(php.trim(), "$ttc = $ht * 1.2;");
    }

    #[test]
    fn explique_et_repond_a_la_demande() {
        // La politesse retirée en amont emporte le « ; » : la requête reste entière.
        assert!(repondre("Traduis ce code en PHP : SELECT client, SUM(montant) FROM factures GROUP BY client").is_some_and(|x| x.1.contains("totaux")));
        assert!(repondre("When you can, translate this code into Python: SELECT client, SUM(montant) FROM factures GROUP BY client; By tonight if possible.").is_some());
        assert!(repondre("Traduis ce code en PHP : SELECT client, SUM(montant) FROM factures GROUP BY client").is_some_and(|x| x.1.contains("totaux")));
        for d in ["Pour le cabinet, traduis ce code en PHP : SELECT client, SUM(montant) FROM factures GROUP BY client; C'est urgent.", "When you can, translate this code into Python: SELECT client, SUM(montant) FROM factures GROUP BY client; By tonight if possible.", "Stp, traduis ce code en Bash : SELECT client, SUM(montant) FROM factures GROUP BY client; Merci !"] {
            assert!(repondre(d).is_some(), "{d} : {:?}", consigne_et_code(d));
        }
        let (a, t) = repondre("Que fait ce code ? let total: f64 = prix.iter().sum(); C'est urgent.").unwrap();
        assert_eq!(a, "code.expliquer");
        assert!(t.contains("la somme de tous les éléments de prix"), "{t}");
        let (a, t) = repondre("Quick one: Translate this code into JavaScript: const ttc = ht * 1.2; By tonight if possible.").unwrap();
        assert_eq!(a, "code.traduire");
        assert!(t.contains("const ttc = ht * 1.2;"), "{t}");
        let (_, t) = repondre("Explain this code: def tva(ht): return round(ht * 0.2, 2)").unwrap();
        assert!(t.contains("tva(100) gives 20"), "{t}");
        let (_, t) = repondre("Explique ce code : for i in range(10): print(i * i)").unwrap();
        assert!(t.contains("0, 1, 4, 9, 16, 25, …"), "{t}");
        let (a, t) = repondre("Réécris ce code en SQL : if [ -f sauvegarde.tar ]; then rm sauvegarde.tar; fi").unwrap();
        assert_eq!(a, "code.traduire");
        assert!(t.contains("SQL ne peut ni tester"), "{t}");
    }
}
