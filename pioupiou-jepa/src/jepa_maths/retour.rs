// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! La vérification à l'envers (30/11, accord de Tony ; n'est branchée nulle part) : on cache un nombre de
//! l'énoncé, on donne la réponse trouvée, et un JEPA maths appris pour cela doit retrouver le nombre caché.
//! Ici : l'énoncé retourné (texte), et le calcul retourné pour l'apprendre.

use super::lecture::{etapes, lire, propre, valeur, zero_devant, Val};
use super::predicteur::{appliquer, CONSTANTES, OPS};

/// Le mot qui tient la place du nombre caché.
pub(super) const CACHE_MOT: &str = "xinconnu";

/// L'énoncé (anglais) où le nombre `i` est caché et la réponse `a` donnée ; `None` si ce nombre est en lettres.
pub fn enonce_inverse(q: &str, i: usize, a: f64) -> Option<String> {
    let q = zero_devant(q);
    let mut vus = 0;
    let mut fait = false;
    let mots: Vec<String> = q.split_whitespace().map(|brut| {
        let m = propre(brut);
        if valeur(&m).is_none() { return brut.to_string(); }
        vus += 1;
        if vus - 1 != i || !m.starts_with(|c: char| c.is_ascii_digit()) { return brut.to_string(); }
        fait = true;
        // Le début et la fin du mot restent (« $13, » → « $xinconnu, »).
        let debut = brut.find(|c: char| c.is_alphanumeric()).unwrap_or(0);
        let fin = brut.rfind(|c: char| c.is_alphanumeric()).map_or(brut.len(), |k| k + brut[k..].chars().next().map_or(1, char::len_utf8));
        format!("{}{CACHE_MOT}{}", &brut[..debut], &brut[fin..])
    }).collect();
    fait.then(|| format!("The result is {a}. {}", mots.join(" ")))
}

/// Le calcul qui retrouve le nombre `i` depuis la réponse (même écriture que les formes B) et la valeur
/// trouvée ; `None` si le nombre sert plusieurs fois, ou si le calcul ne se retourne pas.
pub fn programme_inverse(q: &str, prog: &str, i: usize) -> Option<(String, f64)> {
    let nq = lire(q).0;
    let et = etapes(prog, &nq)?;
    let cible = nq.get(i)?.0;
    let usages = |v: &Val| matches!(v, Val::N(j) if *j == i);
    if et.iter().map(|(_, a, b)| usages(a) as usize + usages(b) as usize).sum::<usize>() != 1 { return None; }
    // Les étapes qui dépendent du nombre caché, en chaîne jusqu'à la réponse.
    let depend = |v: &Val, dep: &[bool]| match v { Val::N(j) => *j == i, Val::R(j) => dep[*j], Val::C(_) => false };
    let mut dep = vec![false; et.len()];
    for (k, (_, a, b)) in et.iter().enumerate() { let d = (depend(a, &dep), depend(b, &dep)); if d.0 && d.1 { return None; } dep[k] = d.0 || d.1; }
    if !*dep.last()? { return None; }
    let chaine: Vec<usize> = (0..et.len()).filter(|&k| dep[k]).collect();
    for &k in &chaine[..chaine.len() - 1] {
        let n = et.iter().flat_map(|(_, a, b)| [a, b]).filter(|v| matches!(v, Val::R(j) if *j == k)).count();
        if n != 1 { return None; }
    }
    // La réponse attendue, pour calculer le retour.
    let mut res: Vec<f64> = Vec::new();
    let num = |v: &Val, r: &[f64]| match v { Val::N(j) => nq[*j].0, Val::C(j) => CONSTANTES[*j], Val::R(j) => r[*j] };
    for (o, a, b) in &et { res.push(appliquer(*o, num(a, &res), num(b, &res))?); }
    let reponse = *res.last()?;
    // Les lettres des nombres gardés : la réponse d'abord, puis les nombres de l'énoncé utiles.
    let mut lettres: Vec<(Option<usize>, char)> = vec![(None, 'a')];
    let mut lignes: Vec<String> = Vec::new();
    let mut avant: Vec<Option<(String, f64)>> = vec![None; et.len()]; // étape → (nom, valeur)
    let mut prend = |v: &Val, lettres: &mut Vec<(Option<usize>, char)>, avant: &[Option<(String, f64)>]| -> Option<(String, f64)> {
        match v {
            Val::C(j) => Some((format!("{}", CONSTANTES[*j]), CONSTANTES[*j])),
            Val::R(j) => avant[*j].clone(),
            Val::N(j) => {
                let l = match lettres.iter().find(|x| x.0 == Some(*j)) { Some(x) => x.1, None => { let c = char::from(b'a' + lettres.len() as u8); if lettres.len() > 25 { return None; } lettres.push((Some(*j), c)); c } };
                Some((l.to_string(), nq[*j].0))
            }
        }
    };
    let mut nr = 0;
    let mut valide = |lignes: &mut Vec<String>, o: usize, x: (String, f64), y: (String, f64)| -> Option<(String, f64)> {
        nr += 1;
        let v = appliquer(o, x.1, y.1)?;
        lignes.push(format!("r{nr} = {} {} {}", x.0, OPS[o], y.0));
        Some((format!("r{nr}"), v))
    };
    for (k, (o, a, b)) in et.iter().enumerate() {
        if dep[k] { continue; }
        // Une étape qui ne sert pas à la chaîne n'est gardée que si elle est utilisée.
        let utile = et.iter().enumerate().any(|(_, (_, x, y))| [x, y].iter().any(|v| matches!(v, Val::R(j) if *j == k)));
        if !utile { continue; }
        let (x, y) = (prend(a, &mut lettres, &avant)?, prend(b, &mut lettres, &avant)?);
        avant[k] = Some(valide(&mut lignes, *o, x, y)?);
    }
    let mut cours = ("a".to_string(), reponse);
    for &k in chaine.iter().rev() {
        let (o, a, b) = &et[k];
        let gauche = depend(a, &dep);
        let autre = prend(if gauche { b } else { a }, &mut lettres, &avant)?;
        // r = x op autre (gauche) ou r = autre op x : le contraire donne x.
        cours = match (o, gauche) {
            (0, _) => valide(&mut lignes, 1, cours, autre)?,
            (1, true) => valide(&mut lignes, 0, cours, autre)?,
            (1, false) => valide(&mut lignes, 1, autre, cours)?,
            (2, _) => valide(&mut lignes, 3, cours, autre)?,
            (3, true) => valide(&mut lignes, 2, cours, autre)?,
            (_, _) => valide(&mut lignes, 3, autre, cours)?,
        };
    }
    if (cours.1 - cible).abs() > 1e-6 * cible.abs().max(1.0) || lignes.len() >= super::predicteur::PAS_MAX { return None; }
    let entete: Vec<String> = lettres.iter().map(|(j, c)| format!("{c} = {}", match j { None => reponse, Some(j) => nq[*j].0 })).collect();
    Some((format!("{}\n{}\nreponse = {}", entete.join("\n"), lignes.join("\n"), cours.0), cible))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_probleme_se_retourne() {
        let q = "Natalia sold clips to 48 of her friends in April, and then she sold 2 times as many clips in May. How many clips did Natalia sell altogether?";
        let prog = "a = 48\nb = 2\nr1 = a * b\nr2 = r1 + 6\nreponse = r2";
        let i = enonce_inverse(q, 0, 102.0).unwrap();
        assert!(i.starts_with("The result is 102.") && i.contains("to xinconnu of"));
        let (p, v) = programme_inverse(q, prog, 0).unwrap();
        assert_eq!(v, 48.0);
        assert!(p.contains("r1 = a - 6") && p.contains("r2 = r1 / b"), "{p}");
        // Un nombre qui sert deux fois ne se retourne pas.
        assert!(programme_inverse(q, "a = 48\nr1 = a + a\nreponse = r1", 0).is_none());
        // « $13, » garde son signe.
        assert!(enonce_inverse("It costs $13, then 2 more.", 0, 5.0).unwrap().contains("$xinconnu,"));
    }
}
