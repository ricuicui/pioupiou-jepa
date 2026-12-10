// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Problèmes de calcul rédigés (« Janet a 16 œufs, elle en mange 3… combien en reste-t-il ? ») :
//! les nombres lus (chiffres, lettres, pourcentages) et la classe des mots qui les entourent ;
//! sert à reconnaître un problème et aux traits du JEPA maths. L'ancien solveur est retiré (09/12).

#[derive(Clone, Debug)]
pub struct Nombre {
    pub valeur: f64,
    /// Ce que disent les mots autour (« chaque », « prix », « reste »…).
    pub indice: &'static str,
}

pub(crate) fn mot_nombre(m: &str) -> Option<f64> {
    const MOTS: &[(&str, f64)] = &[
        ("zéro", 0.0), ("deux", 2.0), ("trois", 3.0), ("quatre", 4.0), ("cinq", 5.0), ("six", 6.0), ("sept", 7.0), ("huit", 8.0), ("neuf", 9.0), ("dix", 10.0),
        ("onze", 11.0), ("douze", 12.0), ("treize", 13.0), ("quatorze", 14.0), ("quinze", 15.0), ("seize", 16.0), ("vingt", 20.0), ("trente", 30.0),
        ("quarante", 40.0), ("cinquante", 50.0), ("soixante", 60.0), ("cent", 100.0), ("mille", 1000.0), ("two", 2.0), ("three", 3.0), ("four", 4.0),
        ("five", 5.0), ("seven", 7.0), ("eight", 8.0), ("nine", 9.0), ("ten", 10.0), ("eleven", 11.0), ("twelve", 12.0), ("thirteen", 13.0),
        ("fourteen", 14.0), ("fifteen", 15.0), ("sixteen", 16.0), ("seventeen", 17.0), ("eighteen", 18.0), ("nineteen", 19.0), ("twenty", 20.0),
        ("thirty", 30.0), ("forty", 40.0), ("fifty", 50.0), ("sixty", 60.0), ("seventy", 70.0), ("eighty", 80.0), ("ninety", 90.0), ("hundred", 100.0),
        ("thousand", 1000.0), ("dix-sept", 17.0), ("dix-huit", 18.0), ("dix-neuf", 19.0), ("douzaine", 12.0), ("dozen", 12.0),
    ];
    if let Some(&(_, v)) = MOTS.iter().find(|(w, _)| *w == m) {
        return Some(v);
    }
    // « vingt-cinq », « twenty-five ».
    let (a, b) = m.split_once('-')?;
    Some(mot_nombre(a)? + mot_nombre(b)?)
}

/// La classe d'indice d'un mot.
pub(crate) fn indice_du_mot(m: &str) -> Option<&'static str> {
    const CLASSES: &[(&str, &[&str])] = &[
        ("par", &["chaque", "chacun", "chacune", "par", "each", "per", "every", "apiece", "l'œuf", "le", "la"]),
        ("prix", &["$", "€", "coûte", "coute", "coûtent", "prix", "cost", "costs", "price", "paid", "payé", "paie", "dollars", "euros", "vend", "sells", "sold", "earns", "gagne"]),
        ("temps", &["heure", "heures", "hour", "hours", "minute", "minutes", "jour", "jours", "day", "days", "semaine", "semaines", "week", "weeks", "mois", "month", "months", "an", "ans", "année", "années", "year", "years"]),
        ("reste", &["reste", "restant", "restants", "left", "remaining", "remain", "remains"]),
        ("plus", &["plus", "more", "additional", "supplémentaires", "again", "encore", "autres", "other", "another"]),
        ("moins", &["moins", "less", "fewer", "perd", "lost", "loses", "donne", "gave", "gives", "mange", "eats", "ate", "spent", "dépense", "uses", "utilise", "vendu"]),
        ("fois", &["fois", "times", "double", "twice", "triple"]),
    ];
    CLASSES.iter().find(|(_, mots)| mots.contains(&m)).map(|(c, _)| *c)
}

/// Les mots d'un texte, en minuscules ; les chiffres collés à des lettres sont séparés
/// (« 8clients »), « 80 000 » et « 1,5 » restent un seul nombre.
pub(crate) fn mots(texte: &str) -> Vec<String> {
    let t = texte.replace(['\u{a0}', '\u{202f}'], " ").replace('’', "'").to_lowercase();
    let c: Vec<char> = t.chars().collect();
    let mut v: Vec<String> = Vec::new();
    let mut m = String::new();
    let mut i = 0;
    while i < c.len() {
        let x = c[i];
        let chiffre = x.is_ascii_digit();
        let dernier_chiffre = m.chars().last().is_some_and(|p| p.is_ascii_digit());
        if chiffre && !m.is_empty() && !dernier_chiffre && !m.ends_with(['.', ',']) {
            v.push(std::mem::take(&mut m));
        }
        if x.is_alphanumeric() || x == '-' && !m.is_empty() {
            if !chiffre && dernier_chiffre {
                v.push(std::mem::take(&mut m));
            }
            m.push(x);
        } else if matches!(x, ',' | '.') && dernier_chiffre && c.get(i + 1).is_some_and(|n| n.is_ascii_digit()) {
            // « 80,000 » : séparateur des milliers ; « 1,5 » : virgule décimale.
            let groupe = c[i + 1..].iter().take_while(|n| n.is_ascii_digit()).count();
            m.push(if x == ',' && groupe != 3 { '.' } else { x });
        } else if x == ' ' && dernier_chiffre && c.get(i + 1..i + 4).is_some_and(|g| g.iter().all(|n| n.is_ascii_digit())) && c.get(i + 4).is_none_or(|n| !n.is_ascii_digit()) && m.len() <= 3 {
            // « 80 000 » : un groupe de trois chiffres après une espace.
        } else if x == '\'' && !m.is_empty() {
            m.push('\'');
        } else {
            if !m.is_empty() {
                v.push(std::mem::take(&mut m));
            }
            if matches!(x, '$' | '€' | '%' | '?' | '.' | '!') {
                v.push(x.to_string());
            }
        }
        i += 1;
    }
    if !m.is_empty() {
        v.push(m);
    }
    v
}

/// Les nombres du problème, avec l'indice des mots voisins, et les constantes que ses mots
/// appellent (« % » → 100, « moitié » → 2, « semaine » → 7, « heure » et « minutes » → 60…).
pub fn nombres(texte: &str) -> Vec<Nombre> {
    let m = mots(texte);
    let mut r = Vec::new();
    for (i, w) in m.iter().enumerate() {
        let v = if w.chars().next().is_some_and(|c| c.is_ascii_digit()) { w.replace(',', "").parse::<f64>().ok() } else { mot_nombre(w) };
        let Some(v) = v else { continue };
        let voisins = m[i.saturating_sub(3)..(i + 4).min(m.len())].iter();
        let pourcent = m.get(i + 1).is_some_and(|n| n == "%" || n == "pour" && m.get(i + 2).is_some_and(|x| x == "cent") || n == "percent");
        let indice = if pourcent { "pourcent" } else { voisins.clone().filter_map(|x| indice_du_mot(x)).next().unwrap_or("rien") };
        r.push(Nombre { valeur: v, indice });
    }
    let a = |mots_: &[&str]| m.iter().any(|w| mots_.contains(&w.as_str()));
    let mut constantes: Vec<(f64, &'static str)> = Vec::new();
    if r.iter().any(|n| n.indice == "pourcent") {
        constantes.push((100.0, "c100"));
    }
    if a(&["moitié", "half", "double", "twice", "demi", "demie"]) {
        constantes.push((2.0, "c2"));
    }
    if a(&["tiers", "third", "thirds", "triple"]) {
        constantes.push((3.0, "c3"));
    }
    if a(&["quart", "quarts", "quarter", "quarters"]) {
        constantes.push((4.0, "c4"));
    }
    if a(&["semaine", "semaines", "week", "weeks"]) && a(&["jour", "jours", "day", "days"]) {
        constantes.push((7.0, "c7"));
    }
    if (a(&["heure", "heures", "hour", "hours"]) && a(&["minute", "minutes"])) || (a(&["minute", "minutes"]) && a(&["seconde", "secondes", "second", "seconds"])) {
        constantes.push((60.0, "c60"));
    }
    if a(&["an", "ans", "année", "years", "year"]) && a(&["mois", "month", "months"]) {
        constantes.push((12.0, "c12"));
    }
    for (v, c) in constantes {
        if !r.iter().any(|n| n.valeur == v) {
            r.push(Nombre { valeur: v, indice: c });
        }
    }
    r
}


/// Un problème rédigé ? (une question, au moins deux nombres, une vingtaine de mots)
pub fn est_probleme(texte: &str) -> bool {
    texte.contains('?') && texte.split_whitespace().count() >= 18 && nombres(texte).iter().filter(|n| !n.indice.starts_with('c')).count() >= 2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_les_nombres() {
        let v: Vec<f64> = nombres("Il achète une maison 80 000 $ et paie 1,5 $ par citron, trois fois, 8clients, 150 %.").iter().map(|n| n.valeur).collect();
        assert_eq!(v, [80000.0, 1.5, 3.0, 8.0, 150.0, 100.0]);
        let n = nombres("Chaque matin, elle en mange trois.");
        assert_eq!(n[0].valeur, 3.0);
    }

}
