// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Le calcul de Pioupiou : « combien font 125 × 8 », « 12 fois 7 », « 20 % de 350 € ».
//! Fait sur place, sans modèle de langage (Ricuicui l'appelle pour ses commandes).

/// La valeur d'un mot-nombre (français ou anglais), et s'il multiplie (« cent », « mille »).
fn mot_nombre(m: &str) -> Option<(u64, bool)> {
    let v = match m {
        "zéro" | "zero" => 0,
        "un" | "une" | "one" => 1,
        "deux" | "two" => 2,
        "trois" | "three" => 3,
        "quatre" | "four" => 4,
        "cinq" | "five" => 5,
        "six" => 6,
        "sept" | "seven" => 7,
        "huit" | "eight" => 8,
        "neuf" | "nine" => 9,
        "dix" | "ten" => 10,
        "onze" | "eleven" => 11,
        "douze" | "twelve" => 12,
        "treize" | "thirteen" => 13,
        "quatorze" | "fourteen" => 14,
        "quinze" | "fifteen" => 15,
        "seize" | "sixteen" => 16,
        "seventeen" => 17,
        "eighteen" => 18,
        "nineteen" => 19,
        "vingt" | "vingts" | "twenty" => 20,
        "trente" | "thirty" => 30,
        "quarante" | "forty" => 40,
        "cinquante" | "fifty" => 50,
        "soixante" | "sixty" => 60,
        "seventy" => 70,
        "eighty" => 80,
        "ninety" => 90,
        "cent" | "cents" | "hundred" => return Some((100, true)),
        "mille" | "thousand" => return Some((1000, true)),
        "million" | "millions" => return Some((1_000_000, true)),
        _ => return None,
    };
    Some((v, false))
}

/// Les nombres écrits en lettres remplacés par leurs chiffres : « deux multiplié par deux »
/// → « 2 multiplié par 2 », « mille neuf cent quatre-vingt-deux » → « 1982 », « twenty-one »
/// → « 21 ». « un » / « une » seuls ne changent pas (« une remise »), ni « pour cent ».
pub fn nombres_en_lettres(texte: &str) -> String {
    let mots: Vec<&str> = texte.split(' ').collect();
    let cle = |m: &str| m.trim_matches(|c: char| !c.is_alphanumeric() && c != '-').to_lowercase();
    // Un mot entièrement fait de mots-nombres (« quatre-vingt-deux », « twenty-one »).
    let parties = |m: &str| -> Option<Vec<(u64, bool)>> {
        let k = cle(m);
        if k.is_empty() {
            return None;
        }
        k.split('-').map(mot_nombre).collect()
    };
    let mut r: Vec<String> = Vec::new();
    let mut i = 0;
    while i < mots.len() {
        // La plus longue suite de mots-nombres (avec « et » / « and » entre deux).
        let mut j = i;
        let mut valeurs: Vec<(u64, bool)> = Vec::new();
        while j < mots.len() {
            let precedent = if j > 0 { cle(mots[j - 1]) } else { String::new() };
            if let Some(p) = parties(mots[j]) {
                // « pour cent », « per cent » : le signe %, pas cent.
                if matches!(precedent.as_str(), "pour" | "per") && p == [(100, true)] {
                    break;
                }
                valeurs.extend(p);
                j += 1;
            } else if j > i
                // « vingt et un », « soixante et onze » ; « one hundred and five ».
                && ((cle(mots[j]) == "et" && mots.get(j + 1).is_some_and(|m| matches!(cle(m).as_str(), "un" | "une" | "onze")))
                    || (cle(mots[j]) == "and" && matches!(precedent.as_str(), "hundred" | "thousand") && mots.get(j + 1).is_some_and(|m| parties(m).is_some())))
            {
                j += 1;
            } else {
                break;
            }
        }
        // « un » / « une » / « one » seuls restent des mots (« une remise », « one more »).
        let seul_un = j == i + 1 && valeurs == [(1, false)];
        if j == i || seul_un {
            r.push(mots[i].to_string());
            i += 1;
            continue;
        }
        let (mut total, mut courant) = (0u64, 0u64);
        for (v, multiplie) in valeurs {
            if multiplie && v >= 1000 {
                total += courant.max(1) * v;
                courant = 0;
            } else if multiplie {
                courant = courant.max(1) * v;
            } else if v == 20 && courant % 100 == 4 {
                courant = courant - 4 + 80; // quatre-vingt
            } else {
                courant += v;
            }
        }
        // La ponctuation collée au dernier mot reste (« deux ? »).
        let fin: String = mots[j - 1].chars().rev().take_while(|c| !c.is_alphanumeric()).collect::<Vec<_>>().into_iter().rev().collect();
        r.push(format!("{}{fin}", total + courant));
        i = j;
    }
    r.join(" ")
}

/// Les opérations dites en mots remplacées par leur signe : « 12 fois 7 » → « 12 × 7 ».
pub fn en_signes(texte: &str) -> String {
    let texte = &nombres_en_lettres(texte);
    const MOTS: &[(&str, &str)] = &[
        (" multiplié par ", " × "), (" multiplie par ", " × "), (" multiplied by ", " × "), (" divisé par ", " / "), (" divise par ", " / "),
        (" divided by ", " / "), (" fois ", " × "), (" times ", " × "), (" plus ", " + "), (" moins ", " - "), (" minus ", " - "),
    ];
    let mut t = texte.to_lowercase();
    for (mot, signe) in MOTS {
        // Seulement entre deux nombres (« 12 fois 7 », pas « une fois de plus »).
        while let Some(i) = t.find(mot).filter(|&i| {
            t[..i].trim_end().ends_with(|c: char| c.is_ascii_digit() || c == ')') && t[i + mot.len()..].trim_start().starts_with(|c: char| c.is_ascii_digit() || c == '(')
        }) {
            t.replace_range(i..i + mot.len(), signe);
        }
    }
    t
}

#[derive(Clone, Debug, PartialEq)]
enum Jeton {
    Nombre(f64),
    Op(char),
}

/// Lit un nombre à la française ou à l'anglaise : « 1 240,5 », « 1,240.5 », « 15 000 »,
/// « 1,000,000 ». Trois chiffres après une virgule : des milliers (« 7,892.45 »).
pub(crate) fn lire_nombre(c: &[char], i: &mut usize) -> f64 {
    lire_nombre_selon(c, i, None)
}

/// Comme `lire_nombre`, la langue en plus : en français (`Some(false)`), « 2,500 » vaut 2,5,
/// sauf s'il y a plusieurs groupes (« 1,000,000 ») ou un point décimal ensuite (« 1,250.5 ») ;
/// en anglais (`Some(true)`) ou sans langue (`None`), 2 500.
pub(crate) fn lire_nombre_selon(c: &[char], i: &mut usize, anglais: Option<bool>) -> f64 {
    lire_nombre_ou_montant(c, i, anglais, false)
}

/// Comme `lire_nombre_selon`. `montant` (10/12) : une somme écrite en français, où « 2.400 » vaut 2 400 (comme
/// `etoile::lire_montant`) ; « 0.125 » reste décimal. En anglais, « 2.400 » reste 2,4.
fn lire_nombre_ou_montant(c: &[char], i: &mut usize, anglais: Option<bool>, montant: bool) -> f64 {
    let montant = montant && anglais == Some(false);
    let chiffre = |j: usize| c.get(j).is_some_and(|x| x.is_ascii_digit());
    let groupe_de_trois = |j: usize| (j..j + 3).all(chiffre) && !chiffre(j + 3);
    let mut s = String::new();
    // Le séparateur de milliers déjà vu dans ce nombre : l'espace ou la virgule, pas les deux.
    let (mut espaces, mut virgules, mut points) = (false, false, false);
    while *i < c.len() {
        let x = c[*i];
        let entier = !s.contains('.');
        if x.is_ascii_digit() {
            s.push(x);
            *i += 1;
        } else if matches!(x, ' ' | '\u{a0}' | '\u{202f}') && entier && !virgules && groupe_de_trois(*i + 1) && (espaces || s.len() <= 3) {
            espaces = true;
            *i += 1; // « 1 240 »
        } else if x == ','
            && entier
            && !espaces
            && groupe_de_trois(*i + 1)
            && (virgules || s.len() <= 3)
            && (virgules || anglais != Some(false) || (matches!(c.get(*i + 4), Some(',' | '.')) && chiffre(*i + 5)))
        {
            virgules = true;
            *i += 1; // « 1,240 » à l'anglaise
        } else if x == '.'
            && entier
            && !espaces
            && !virgules
            && groupe_de_trois(*i + 1)
            && (points || s.len() <= 3)
            // « 1.240,50 » ou « 1.000.000 » : le point sépare les milliers (sans ambiguïté).
            && (points || (montant && !s.starts_with('0')) || (c.get(*i + 4) == Some(&',') && chiffre(*i + 5)) || (c.get(*i + 4) == Some(&'.') && groupe_de_trois(*i + 5)))
        {
            points = true;
            *i += 1;
        } else if (x == ',' || x == '.') && entier && chiffre(*i + 1) {
            s.push('.');
            *i += 1;
        } else {
            break;
        }
    }
    s.parse().unwrap_or(0.0)
}

/// Les jetons d'une expression ; `None` si un nombre est collé à une lettre (« 2.5k »,
/// « 14h30 », « F212 ») : ce n'est pas un calcul que Pioupiou sait lire.
fn jetons(expr: &str, anglais: bool, montant: bool) ->Option<Vec<Jeton>> {
    let c: Vec<char> = expr.chars().collect();
    let mut r = Vec::new();
    let mut i = 0;
    let lettre = |k: usize| c.get(k).is_some_and(|x| x.is_alphabetic() && !matches!(x, 'x' | 'X'));
    while i < c.len() {
        let x = c[i];
        if x.is_ascii_digit() {
            if i > 0 && lettre(i - 1) {
                return None;
            }
            r.push(Jeton::Nombre(lire_nombre_ou_montant(&c, &mut i, Some(anglais), montant)));
            if lettre(i) {
                return None;
            }
            continue;
        }
        match x {
            '+' | '-' | '−' | '(' | ')' => r.push(Jeton::Op(if x == '−' { '-' } else { x })),
            '^' => r.push(Jeton::Op('^')),
            '²' | '³' => {
                r.push(Jeton::Op('^'));
                r.push(Jeton::Nombre(if x == '²' { 2.0 } else { 3.0 }));
            }
            '*' | '×' | '·' => r.push(Jeton::Op('*')),
            'x' | 'X' if matches!(r.last(), Some(Jeton::Nombre(_)) | Some(Jeton::Op(')'))) => r.push(Jeton::Op('*')),
            '/' | '÷' | ':' => r.push(Jeton::Op('/')),
            _ => {}
        }
        i += 1;
    }
    Some(r)
}

/// Évalue une suite de jetons (priorités et parenthèses).
fn evaluer(j: &[Jeton]) -> Option<f64> {
    fn somme(j: &[Jeton], i: &mut usize) -> Option<f64> {
        let mut v = produit(j, i)?;
        while let Some(Jeton::Op(o @ ('+' | '-'))) = j.get(*i) {
            *i += 1;
            let w = produit(j, i)?;
            v = if *o == '+' { v + w } else { v - w };
        }
        Some(v)
    }
    fn produit(j: &[Jeton], i: &mut usize) -> Option<f64> {
        let mut v = facteur(j, i)?;
        while let Some(Jeton::Op(o @ ('*' | '/'))) = j.get(*i) {
            *i += 1;
            let w = facteur(j, i)?;
            v = if *o == '*' { v * w } else if w == 0.0 { return None } else { v / w };
        }
        Some(v)
    }
    // Une puissance : « 2^10 », « 3² » (de droite à gauche : 2^3^2 = 2^9).
    fn facteur(j: &[Jeton], i: &mut usize) -> Option<f64> {
        let base = atome(j, i)?;
        if j.get(*i) == Some(&Jeton::Op('^')) {
            *i += 1;
            let exposant = facteur(j, i)?;
            return Some(base.powf(exposant));
        }
        Some(base)
    }
    fn atome(j: &[Jeton], i: &mut usize) -> Option<f64> {
        match j.get(*i)? {
            Jeton::Nombre(n) => {
                *i += 1;
                Some(*n)
            }
            Jeton::Op('-') => {
                *i += 1;
                Some(-facteur(j, i)?)
            }
            Jeton::Op('(') => {
                *i += 1;
                let v = somme(j, i)?;
                if j.get(*i) == Some(&Jeton::Op(')')) {
                    *i += 1;
                }
                Some(v)
            }
            _ => None,
        }
    }
    let mut i = 0;
    let v = somme(j, &mut i)?;
    (i == j.len() && v.is_finite()).then_some(v)
}

/// Arrondi au centime, sans le bruit des nombres à virgule flottante : 50 × 8 791,63 vaut
/// 439 581,4999… en machine, mais 4 395,815 € s'arrondit bien à 4 395,82 €.
pub(crate) fn au_centime(v: f64) -> f64 {
    let centimes = v * 100.0;
    // Un demi-centime à quelques erreurs d'arrondi machine près (relatives à la taille du
    // nombre) compte comme un demi-centime exact : on arrondit alors en s'éloignant de zéro.
    let reste = (centimes - centimes.trunc()).abs();
    let bruit = (centimes.abs() * f64::EPSILON * 8.0 + 1e-9).min(0.05);
    let arrondi = if (reste - 0.5).abs() <= bruit { centimes.trunc() + 0.5_f64.copysign(centimes) } else { centimes };
    arrondi.round() / 100.0
}

/// Un nombre écrit à la française : « 1 626 », « 1 250,75 ».
pub fn ecrire_nombre(v: f64) -> String {
    // Au-delà de 100 milliards, la machine ne garde plus les centimes exacts : on n'en écrit pas.
    let arrondi = if v.abs() >= 1e11 { v.round() } else { au_centime(v) };
    let negatif = arrondi < 0.0;
    let entier = arrondi.abs().trunc() as u64;
    let centimes = ((arrondi.abs() - arrondi.abs().trunc()) * 100.0).round() as u64;
    let chiffres = entier.to_string();
    let mut s = String::new();
    for (k, ch) in chiffres.chars().enumerate() {
        if k > 0 && (chiffres.len() - k) % 3 == 0 {
            s.push('\u{202f}');
        }
        s.push(ch);
    }
    if centimes > 0 {
        s.push_str(&format!(",{:02}", centimes).trim_end_matches('0').to_string());
    }
    if negatif { format!("−{s}") } else { s }
}

/// Un résultat de calcul dans la langue de la question : « 58,5 » / « 58.5 ». En anglais, les
/// milliers gardent l'espace fine (usage international, « 1 626 ») : seul le séparateur
/// décimal change.
fn ecrire_resultat(v: f64, en: bool) -> String {
    if en { ecrire_nombre(v).replace(',', ".").replace('−', "-") } else { ecrire_nombre(v) }
}

/// Une somme d'argent : toujours deux chiffres après la virgule s'il y a des centimes.
/// « 1 339,50 € » en français, « €1,339.50 » en anglais ; sans devise, le nombre seul.
pub fn ecrire_somme(v: f64, devise: &str, en: bool) -> String {
    let centimes = ((v * 100.0).round() as i64).rem_euclid(100) != 0;
    let mut n = ecrire_nombre(v);
    if centimes && n.rsplit_once(',').is_some_and(|(_, d)| d.len() == 1) {
        n.push('0');
    }
    match (en, devise) {
        (false, "") => n,
        (false, d) => format!("{n} {d}"),
        (true, d) => {
            let n = n.replace(',', ".").replace('\u{202f}', ",");
            match n.strip_prefix('−') {
                Some(positif) => format!("-{d}{positif}"),
                None => format!("{d}{n}"),
            }
        }
    }
}

/// « Combien font 125 × 8 ? » → « 125 × 8 = 1 000 ». Il faut deux nombres et une opération.
pub fn calcul(texte: &str) -> Option<String> {
    let en = crate::outils::anglais(texte);
    let texte = &en_signes(texte);
    let mut debut = texte.find(|c: char| c.is_ascii_digit() || c == '(')?;
    // Un signe moins devant le premier nombre (« -5 + 3 »), pas un tiret collé à un mot.
    if let Some(m) = texte[..debut].chars().next_back().filter(|c| matches!(c, '-' | '−')) {
        let avant = texte[..debut - m.len_utf8()].chars().next_back();
        if avant.is_none_or(|c| c.is_whitespace() || c == ':' || c == '(') {
            debut -= m.len_utf8();
        } else if avant.is_some_and(char::is_alphanumeric) {
            return None; // « F-5 + 3 » : une référence, pas un calcul
        }
    } else if texte[..debut].chars().next_back().is_some_and(|c| c.is_alphabetic() && !matches!(c, 'x' | 'X')) {
        return None; // « A4 + 3 »
    }
    let fin = texte.rfind(|c: char| c.is_ascii_digit() || c == ')' || c == '²' || c == '³')?;
    let fin = fin + texte[fin..].chars().next().map_or(1, char::len_utf8);
    let expr = texte[debut..fin].trim();
    // « 2.400 € + 100 € » : une somme d'argent, le point sépare les milliers. Sans devise, « 1.240 » reste décimal.
    let j = jetons(expr, en, !devise(texte).is_empty())?;
    let puissance = j.contains(&Jeton::Op('^'));
    if j.iter().filter(|x| matches!(x, Jeton::Nombre(_))).count() < 2 && !puissance {
        return None;
    }
    Some(format!("{expr} = {}", ecrire_resultat(evaluer(&j)?, en)))
}

/// « 20 percent », « 20 pour cent » → « 20 % ».
fn signe_pourcent(texte: &str) -> String {
    let mut t = texte.to_string();
    for mot in [" pour cent", " pourcent", " per cent", " percent"] {
        // Le mot entier, juste après un nombre (« 3 percentile » reste tel quel).
        let trouve = |t: &str| {
            t.char_indices().map(|(i, _)| i).find(|&i| {
                t[..i].ends_with(|c: char| c.is_ascii_digit())
                    && t.get(i..i + mot.len()).is_some_and(|x| x.eq_ignore_ascii_case(mot))
                    && !t[i + mot.len()..].starts_with(char::is_alphanumeric)
            })
        };
        while let Some(i) = trouve(&t) {
            t.replace_range(i..i + mot.len(), " %");
        }
    }
    t
}

/// Une demande qui n'est qu'un calcul ou un pourcentage (« 12*7 = ? », « What's 12 x 7? »,
/// « Enlève 15 % à 1 240 € ») : la réponse, sans dépendre de l'aiguilleur, comme les
/// questions de date. Le moindre autre mot (« envoie », « facture »…) → `None`.
pub fn reponse_sure(texte: &str) -> Option<String> {
    const MOTS: &[&str] = &[
        // français
        "combien", "font", "fait", "faire", "fais", "calcule", "calculer", "calcul", "le", "la", "les", "l", "de", "du", "à", "a", "sur", "avec", "ça",
        "égal", "égale", "égalent", "quel", "quelle", "est", "résultat", "donne", "moi", "merci", "stp", "svp", "s", "il", "te", "plaît", "plait",
        "remise", "réduction", "rabais", "enlève", "enlever", "retire", "retirer", "ajoute", "ajouter", "tva", "ttc", "ht", "prix", "applique",
        "une", "un", "euros", "euro", "dollars", "dollar", "pour", "cent", "pourcent", "x", "fois", "divisé", "divise", "par", "plus", "moins",
        "multiplié", "multiplie",
        // anglais
        "what", "whats", "is", "how", "much", "calculate", "compute", "equals", "equal", "the", "result", "of", "please", "thanks", "times",
        "divided", "by", "multiplied", "minus", "percent", "per", "take", "off", "add", "apply", "discount", "vat", "to", "on", "an", "price",
        "tell", "me", "pounds", "eur", "usd", "gbp", "pourcentage", "percentage", "représente", "represente", "represent", "represents", "sur", "out", "baisse",
        "augmente", "increased", "decreased", "increase", "decrease", "diminue",
    ];
    let texte = &nombres_en_lettres(texte);
    let bas = texte.to_lowercase();
    let mots: Vec<&str> = bas.split(|c: char| !c.is_alphanumeric()).filter(|m| m.chars().any(char::is_alphabetic)).collect();
    if mots.iter().any(|m| !MOTS.contains(m)) {
        return None;
    }
    let t = signe_pourcent(texte);
    let part = ["pourcentage", "percentage"].iter().any(|m| bas.contains(m));
    if t.contains('%') || part { pourcentage(&t) } else { calcul(&t) }
}

/// La devise citée dans la demande (symbole ou nom), « » s'il n'y en a pas.
fn devise(texte: &str) -> &'static str {
    let mots: Vec<String> = texte.to_lowercase().split(|c: char| !c.is_alphanumeric()).map(String::from).collect();
    let mot = |l: &[&str]| mots.iter().any(|m| l.contains(&m.as_str()));
    if texte.contains('€') || mot(&["euro", "euros", "eur"]) {
        "€"
    } else if texte.contains('£') || mot(&["gbp", "sterling"]) {
        "£"
    } else if texte.contains('$') || mot(&["dollar", "dollars", "usd"]) {
        "$"
    } else {
        ""
    }
}

/// « 20 % de 350 € » → « 20 % de 350 € = 70 € » ; avec « remise » ou « TVA », le prix final
/// aussi. En anglais : « 20% of €565 = €113 → €452 ».
pub fn pourcentage(texte: &str) -> Option<String> {
    let en = crate::outils::anglais(texte);
    let texte = &signe_pourcent(&nombres_en_lettres(texte));
    let c: Vec<char> = texte.chars().collect();
    let mut nombres: Vec<(f64, usize)> = Vec::new();
    let mut i = 0;
    while i < c.len() {
        if c[i].is_ascii_digit() {
            // La base se lit comme un montant (« 12 % de 2.400 € ») ; un taux garde sa décimale (« 3.125 % »).
            let debut = i;
            let mut n = lire_nombre_ou_montant(&c, &mut i, Some(en), true);
            if c[i..].iter().find(|x| !x.is_whitespace()) == Some(&'%') {
                i = debut;
                n = lire_nombre_selon(&c, &mut i, Some(en));
            }
            nombres.push((n, i));
        } else {
            i += 1;
        }
    }
    if nombres.len() < 2 {
        return None;
    }
    // Le pourcentage : le nombre suivi de « % » (espaces permis).
    let est_pourcent = |fin: usize| c[fin..].iter().find(|x| !x.is_whitespace()) == Some(&'%');
    // « Quel pourcentage représente 30 sur 120 ? » : la part, en %.
    let bas0 = texte.to_lowercase();
    if !nombres.iter().any(|(_, f)| est_pourcent(*f))
        && ["pourcentage", "percentage", "what percent", "quel pourcent"].iter().any(|m| bas0.contains(m))
        && nombres.len() == 2
        && nombres[1].0 != 0.0
    {
        let (a, b) = (nombres[0].0, nombres[1].0);
        let p = a / b * 100.0;
        return Some(if en {
            format!("{} out of {} = {}%", ecrire_resultat(a, true), ecrire_resultat(b, true), ecrire_resultat(p, true))
        } else {
            format!("{} sur {} = {} %", ecrire_nombre(a), ecrire_nombre(b), ecrire_nombre(p))
        });
    }
    let ip = nombres.iter().position(|(_, fin)| est_pourcent(*fin))?;
    let p = nombres[ip].0;
    let m = nombres.iter().enumerate().find(|(k, _)| *k != ip).map(|(_, (n, _))| *n)?;
    let devise = devise(texte);
    // Une somme d'argent s'arrondit au centime, et le prix final se déduit de la part arrondie.
    let v = if devise.is_empty() { p * m / 100.0 } else { au_centime(p * m / 100.0) };
    let bas = texte.to_lowercase();
    let mots: Vec<&str> = bas.split(|c: char| !c.is_alphanumeric()).collect();
    let dit = |l: &[&str]| mots.iter().any(|m| l.contains(m));
    let somme = |x: f64| ecrire_somme(x, devise, en);
    let pc = if en { format!("{}%", ecrire_resultat(p, true)) } else { format!("{} %", ecrire_nombre(p)) };
    let base = format!("{pc} {} {} = {}", if en { "of" } else { "de" }, somme(m), somme(v));
    let final_ = if dit(&[
        "remise", "retire", "retirer", "enlève", "enlever", "moins", "réduction", "rabais", "discount", "off", "minus", "less", "deduct", "baisse", "baisser",
        "diminue", "diminuer", "diminution", "réduis", "réduire", "solde", "soldes", "decrease", "decreased", "reduce", "reduced", "lower", "cut",
    ]) {
        Some(m - v)
    } else if dit(&[
        "ajoute", "ajouter", "tva", "plus", "add", "majore", "majorer", "majoration", "augmente", "augmenter", "augmentation", "hausse", "vat", "increase",
        "increased", "raise", "raised",
    ]) {
        Some(m + v)
    } else {
        None
    };
    Some(match final_ {
        Some(f) => format!("{base} → {}", somme(f)),
        None => base,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calculs() {
        assert_eq!(calcul("Calcule 1 240 + 386."), Some("1 240 + 386 = 1\u{202f}626".into()));
        assert_eq!(calcul("(320 + 45) × 3"), Some("(320 + 45) × 3 = 1\u{202f}095".into()));
        assert_eq!(calcul("15 000 / 12"), Some("15 000 / 12 = 1\u{202f}250".into()));
        assert_eq!(calcul("78 - 19,5"), Some("78 - 19,5 = 58,5".into()));
        assert_eq!(calcul("What's 1,240 + 386?"), Some("1,240 + 386 = 1\u{202f}626".into()));
        assert_eq!(calcul("10 / 0"), None);
        assert_eq!(calcul("calcule ça"), None);
    }

    #[test]
    fn operations_en_mots() {
        assert_eq!(calcul("Combien font 12 fois 7 ?"), Some("12 × 7 = 84".into()));
        assert_eq!(calcul("100 divisé par 8"), Some("100 / 8 = 12,5".into()));
        assert_eq!(calcul("What is 45 times 3?"), Some("45 × 3 = 135".into()));
        assert_eq!(calcul("250 moins 75 plus 10"), Some("250 - 75 + 10 = 185".into()));
        assert_eq!(en_signes("une fois de plus"), "une fois de plus");
    }

    #[test]
    fn pourcentages() {
        assert_eq!(pourcentage("Combien font 20 % de 350 € ?"), Some("20 % de 350 € = 70 €".into()));
        assert_eq!(pourcentage("Applique une remise de 15 % sur 1 240 €."), Some("15 % de 1\u{202f}240 € = 186 € → 1\u{202f}054 €".into()));
        assert_eq!(pourcentage("Quelle est la TVA à 20 % sur 100 € ?"), Some("20 % de 100 € = 20 € → 120 €".into()));
    }

    /// Défaut corrigé : la virgule des milliers à l'anglaise était lue comme décimale dès qu'un
    /// espace précédait le nombre (« take 25% off €7,892.45 » → 7,89 €).
    #[test]
    fn milliers_a_l_anglaise() {
        assert_eq!(pourcentage("take 25% off €7,892.45"), Some("25% of €7,892.45 = €1,973.11 → €5,919.34".into()));
        assert_eq!(pourcentage("What is 15% of $1,200?"), Some("15% of $1,200 = $180".into()));
        assert_eq!(calcul("What's 1,250.5 + 3,000?"), Some("1,250.5 + 3,000 = 4\u{202f}250.5".into()));
        assert_eq!(calcul("What is 1,000,000 / 4?"), Some("1,000,000 / 4 = 250\u{202f}000".into()));
        // En français, la virgule est décimale (sauf « 1,000,000 »).
        assert_eq!(calcul("Combien font 2,500 × 4 ?"), Some("2,500 × 4 = 10".into()));
    }

    /// Défaut corrigé : réponse anglaise écrite à la française (« 58,5 », « 20 % de 565 € »).
    #[test]
    fn reponses_en_anglais() {
        assert_eq!(calcul("What's 78 - 19.5?"), Some("78 - 19.5 = 58.5".into()));
        assert_eq!(pourcentage("Take 20% off €565 thanks"), Some("20% of €565 = €113 → €452".into()));
        assert_eq!(pourcentage("Add 20% VAT to £49.90"), Some("20% of £49.90 = £9.98 → £59.88".into()));
    }

    /// Défaut corrigé : les centimes (« 1 339,5 € » → « 1 339,50 € »), et la remise arrondie au
    /// centime avant de calculer le prix final.
    #[test]
    fn centimes() {
        assert_eq!(pourcentage("Applique une remise de 15 % sur 8 930 €."), Some("15 % de 8\u{202f}930 € = 1\u{202f}339,50 € → 7\u{202f}590,50 €".into()));
        assert_eq!(pourcentage("applique une remise de 30 % sur 6 775,33 €"), Some("30 % de 6\u{202f}775,33 € = 2\u{202f}032,60 € → 4\u{202f}742,73 €".into()));
        assert_eq!(pourcentage("Ajoute 20 % de TVA à 49,90 €"), Some("20 % de 49,90 € = 9,98 € → 59,88 €".into()));
        assert_eq!(pourcentage("Combien font 20 % de 350 euros ?"), Some("20 % de 350 € = 70 €".into()));
        assert_eq!(ecrire_somme(-12.5, "€", true), "-€12.50");
    }

    /// Défaut corrigé (banc MASSIVE) : les nombres en lettres n'étaient pas lus
    /// (« calcule deux multiplié par deux » → l'IA).
    #[test]
    fn nombres_ecrits_en_lettres() {
        assert_eq!(nombres_en_lettres("mille neuf cent quatre-vingt-deux"), "1982");
        assert_eq!(nombres_en_lettres("soixante-dix-sept et vingt et un"), "77 et 21");
        assert_eq!(nombres_en_lettres("quatre-vingts ans"), "80 ans");
        assert_eq!(nombres_en_lettres("twenty-one plus one hundred and five"), "21 plus 105");
        assert_eq!(nombres_en_lettres("Fais une remise de vingt pour cent"), "Fais une remise de 20 pour cent");
        assert_eq!(nombres_en_lettres("deux ?"), "2 ?");
        assert_eq!(calcul("calcule deux multiplié par deux").as_deref(), Some("2 × 2 = 4"));
        assert_eq!(reponse_sure("calcule deux multiplié par deux").as_deref(), Some("2 × 2 = 4"));
        assert_eq!(reponse_sure("what is seven times six").as_deref(), Some("7 × 6 = 42"));
        assert_eq!(pourcentage("Combien font vingt pour cent de 350 € ?").as_deref(), Some("20 % de 350 € = 70 €"));
        assert_eq!(en_signes("une fois de plus"), "une fois de plus");
    }

    /// Défauts corrigés (chasse aux erreurs) : le moins de tête oublié (« -5 + 3 » = 8), un
    /// nombre collé à une lettre lu sans elle (« 2.5k + 300 » = 302,5) ; ajouts : puissances,
    /// part en pourcentage, « baisse » / « increased ».
    #[test]
    fn chasse_calcul() {
        assert_eq!(calcul("Combien font -5 + 3 ?").as_deref(), Some("-5 + 3 = −2"));
        assert_eq!(calcul("What is -5 + 3?").as_deref(), Some("-5 + 3 = -2"));
        assert_eq!(calcul("Calcule F-5 + 3"), None, "un tiret de référence n'est pas un moins");
        assert_eq!(calcul("What's 2.5k + 300?"), None);
        assert_eq!(calcul("Combien font 14h30 + 2 ?"), None);
        assert_eq!(calcul("Combien font 2^10 ?").as_deref(), Some("2^10 = 1\u{202f}024"));
        assert_eq!(calcul("Combien font 3² + 4² ?").as_deref(), Some("3² + 4² = 25"));
        assert_eq!(calcul("Combien font 2 x 3^2 ?").as_deref(), Some("2 x 3^2 = 18"));
        assert_eq!(pourcentage("Quel est le pourcentage de 30 sur 120 ?").as_deref(), Some("30 sur 120 = 25 %"));
        assert_eq!(reponse_sure("What percentage is 45 out of 60?").as_deref(), Some("45 out of 60 = 75%"));
        // Défaut corrigé (jojo, 03/12) : « EUR » écrit en code de devise faisait taire la calculatrice.
        assert_eq!(reponse_sure("Apply a 30% discount to 5851 EUR.").as_deref(), Some("30% of €5,851 = €1,755.30 → €4,095.70"));
        assert_eq!(reponse_sure("What is 15% of 1200 USD?").as_deref(), Some("15% of $1,200 = $180"));
        assert_eq!(pourcentage("Baisse de 20 % sur 50 €").as_deref(), Some("20 % de 50 € = 10 € → 40 €"));
        assert_eq!(pourcentage("What's 200 increased by 10%?").as_deref(), Some("10% of 200 = 20 → 220"));
    }

    /// Défaut corrigé (chasse aux erreurs) : 50 % de 8 791,63 € donnait 4 395,81 € (bruit
    /// flottant) au lieu de 4 395,82 €.
    #[test]
    fn arrondi_au_centime() {
        assert_eq!(pourcentage("Add 50% VAT to €8,791.63").as_deref(), Some("50% of €8,791.63 = €4,395.82 → €13,187.45"));
        assert_eq!(calcul("What is 781.77 × 216.5?").as_deref(), Some("781.77 × 216.5 = 169\u{202f}253.21"));
        assert_eq!(calcul("What is 82 + 425.53 / 2 + 44?").as_deref(), Some("82 + 425.53 / 2 + 44 = 338.77"));
        assert_eq!(au_centime(1.005), 1.01);
        assert_eq!(calcul("Combien font 325,5 × 281,93 * 97 783 ?").as_deref(), Some("325,5 × 281,93 * 97 783 = 8\u{202f}973\u{202f}371\u{202f}367,35"));
        assert_eq!(calcul("Combien font 9 × 61 254 / 8 × 726,3 ?").as_deref(), Some("9 × 61 254 / 8 × 726,3 = 50\u{202f}049\u{202f}877,73"));
        assert_eq!(calcul("Combien font 10 / 3 ?").as_deref(), Some("10 / 3 = 3,33"));
        assert_eq!(calcul("What is (604.3 - 68.3) × 32,344 * 94,604?").as_deref(), Some("(604.3 - 68.3) × 32,344 * 94,604 = 1\u{202f}640\u{202f}091\u{202f}271\u{202f}936"));
    }

    /// Ajout : « 1.240,50 € » et « 1.000.000 » (point des milliers) ; « 1.5 » reste décimal.
    #[test]
    fn point_des_milliers() {
        assert_eq!(pourcentage("Applique une remise de 10 % sur 1.240,50 €").as_deref(), Some("10 % de 1\u{202f}240,50 € = 124,05 € → 1\u{202f}116,45 €"));
        assert_eq!(calcul("Combien font 1.000.000 / 4 ?").as_deref(), Some("1.000.000 / 4 = 250\u{202f}000"));
        assert_eq!(calcul("What is 1.5 × 4?").as_deref(), Some("1.5 × 4 = 6"));
        assert_eq!(calcul("Combien font 1.240 + 1 ?").as_deref(), Some("1.240 + 1 = 2,24"), "ambigu : décimal");
    }

    /// Défaut corrigé (10/12) : « 12 % de 2.400 € » était lu 2,40 €. Mes propres montants.
    #[test]
    fn point_des_milliers_dans_un_montant() {
        assert_eq!(pourcentage("Combien font 12 % de 2.400 € ?").as_deref(), Some("12 % de 2\u{202f}400 € = 288 €"));
        assert_eq!(pourcentage("Combien font 10 % de 35.000 euros ?").as_deref(), Some("10 % de 35\u{202f}000 € = 3\u{202f}500 €"));
        assert_eq!(pourcentage("Combien font 10 % de 1.240,50 € ?").as_deref(), Some("10 % de 1\u{202f}240,50 € = 124,05 €"));
        assert_eq!(pourcentage("Combien font 3,5 % de 1 250,50 € ?").as_deref(), Some("3,5 % de 1\u{202f}250,50 € = 43,77 €"));
        assert_eq!(pourcentage("Combien font 10 % de 49.90 € ?").as_deref(), Some("10 % de 49,90 € = 4,99 €"));
        assert!(pourcentage("Combien font 3.125 % de 2.400 € ?").is_some_and(|r| r.ends_with("de 2\u{202f}400 € = 75 €")), "un taux garde sa décimale");
        assert_eq!(pourcentage("Combien font 10 % de 0.125 ?"), pourcentage("Combien font 10 % de 0,125 ?"));
        assert!(calcul("Combien font 2.400 € + 100 € ?").is_some_and(|r| r.ends_with("= 2\u{202f}500")));
        assert_eq!(pourcentage("What is 10% of $2.50?").as_deref(), Some("10% of $2.50 = $0.25"));
        assert_eq!(pourcentage("What is 10% of 2.400?"), pourcentage("What is 10% of 2.4?"), "en anglais, le point est décimal");
    }

    /// Cohérence : « 20 percent », « 20 pour cent » donnent la même réponse que « 20 % ».
    #[test]
    fn pourcent_en_toutes_lettres() {
        assert_eq!(pourcentage("How much is 20 percent of 350 euros?"), pourcentage("What is 20% of €350?"));
        assert_eq!(pourcentage("Combien font 20 pour cent de 350 € ?"), pourcentage("Combien font 20 % de 350 € ?"));
        assert_eq!(signe_pourcent("le 3 percentile"), "le 3 percentile", "pas au milieu d'un mot");
    }

    /// Cohérence : les variantes d'un même calcul ont la même réponse, sans dépendre de la
    /// confiance de l'aiguilleur ; ce qui n'est pas qu'un calcul est refusé.
    #[test]
    fn reponses_sures() {
        for q in ["12*7 = ?", "What is 12 times 7?", "What's 12 x 7?", "Combien font 12 fois 7 ?", "Calcule 12 × 7"] {
            assert!(reponse_sure(q).is_some_and(|r| r.ends_with("= 84")), "{q} → {:?}", reponse_sure(q));
        }
        for q in ["Calcule 15 000 divisé par 12", "What's 15,000 divided by 12?", "15000/12"] {
            assert!(reponse_sure(q).is_some_and(|r| r.ends_with("= 1\u{202f}250")), "{q} → {:?}", reponse_sure(q));
        }
        assert_eq!(reponse_sure("Enlève 15 % à 1 240 €").as_deref(), Some("15 % de 1\u{202f}240 € = 186 € → 1\u{202f}054 €"));
        assert_eq!(reponse_sure("How much is 20 percent of 350 euros?").as_deref(), Some("20% of €350 = €70"));
        assert_eq!(reponse_sure("Envoie 20 € à Paul pour 3 cafés"), None);
        assert_eq!(reponse_sure("Relance la facture F-12 de 300 €"), None);
        assert_eq!(reponse_sure("Combien font 12 et 7 ?"), None, "pas d'opération");
    }

    /// Défaut corrigé : « off » ou « add » lus au milieu d'un mot (« office », « address »).
    #[test]
    fn mots_entiers() {
        assert_eq!(pourcentage("What is 10% of the office budget of €2,000?"), Some("10% of €2,000 = €200".into()));
    }
}
