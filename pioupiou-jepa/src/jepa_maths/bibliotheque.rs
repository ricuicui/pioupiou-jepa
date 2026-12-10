// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! La bibliothèque de calcul du JEPA maths (09/12, Tony : « regarde les mauvaises réponses, et les librairies ») :
//! des outils exacts que le JEPA maths appelle quand l'énoncé leur donne tout ce qu'il faut, comme la calculatrice
//! pour une opération nue. Le comité garde la main sur les problèmes en phrases.
//! 1. Équation du premier degré à une inconnue écrite en toutes lettres (« 3x + 7 = 2x + 19 », « 5(x - 3) = 2x + 9 »).

/// Une expression lue : la valeur pour une valeur donnée de l'inconnue.
struct Lecteur<'a> { c: &'a [char], i: usize, inconnue: char, x: f64 }

impl Lecteur<'_> {
    fn blanc(&mut self) { while self.i < self.c.len() && self.c[self.i] == ' ' { self.i += 1; } }
    fn voit(&mut self, x: char) -> bool { self.blanc(); if self.c.get(self.i) == Some(&x) { self.i += 1; true } else { false } }
    /// somme : terme ((+|−) terme)*
    fn somme(&mut self) -> Option<f64> {
        let mut v = self.terme()?;
        loop {
            if self.voit('+') { v += self.terme()?; } else if self.voit('-') || self.voit('−') { v -= self.terme()?; } else { return Some(v); }
        }
    }
    /// terme : facteur ((×|*|/|÷)? facteur)* — la multiplication peut être sous-entendue (« 3x », « 5(x - 3) »).
    fn terme(&mut self) -> Option<f64> {
        let mut v = self.facteur()?;
        loop {
            self.blanc();
            match self.c.get(self.i) {
                Some('*' | '×' | '·') => { self.i += 1; v *= self.facteur()?; }
                Some('/' | '÷') => { self.i += 1; let d = self.facteur()?; if d == 0.0 { return None; } v /= d; }
                Some(&y) if y == '(' || y == self.inconnue || y.is_ascii_digit() => { v *= self.facteur()?; }
                _ => return Some(v),
            }
        }
    }
    /// facteur : (−) base (^ entier)?
    fn facteur(&mut self) -> Option<f64> {
        if self.voit('-') || self.voit('−') { return Some(-self.facteur()?); }
        let b = self.base()?;
        if self.voit('^') { let e = self.base()?; if e.abs() > 4.0 { return None; } return Some(b.powf(e)); }
        Some(b)
    }
    fn base(&mut self) -> Option<f64> {
        self.blanc();
        let d = self.i;
        match self.c.get(self.i)? {
            '(' => { self.i += 1; let v = self.somme()?; if !self.voit(')') { return None; } Some(v) }
            y if *y == self.inconnue => { self.i += 1; Some(self.x) }
            y if y.is_ascii_digit() => {
                while self.i < self.c.len() && (self.c[self.i].is_ascii_digit() || (matches!(self.c[self.i], '.' | ',') && self.c.get(self.i + 1).is_some_and(|z| z.is_ascii_digit()))) { self.i += 1; }
                self.c[d..self.i].iter().map(|z| if *z == ',' { '.' } else { *z }).collect::<String>().parse().ok()
            }
            _ => None,
        }
    }
}

/// La valeur de « gauche − droite » pour une valeur de l'inconnue, si les deux côtés se lisent en entier.
fn ecart(gauche: &[char], droite: &[char], inconnue: char, x: f64) -> Option<f64> {
    let lire = |c: &[char]| { let mut l = Lecteur { c, i: 0, inconnue, x }; let v = l.somme()?; l.blanc(); (l.i == c.len()).then_some(v) };
    Some(lire(gauche)? - lire(droite)?)
}

/// L'équation du premier degré écrite dans l'énoncé, et sa solution : (équation telle qu'écrite, inconnue, valeur).
/// Une seule lettre inconnue, isolée (« x », pas un mot), présente des deux côtés ou d'un seul ; le résultat est vérifié.
pub fn equation(texte: &str) -> Option<(String, char, f64)> {
    let c: Vec<char> = texte.chars().collect();
    let egal = c.iter().position(|x| *x == '=')?;
    if c[egal + 1..].contains(&'=') { return None; }
    // Les deux côtés : on s'étend tant que les caractères sont ceux d'une expression.
    let permis = |x: char| x.is_ascii_digit() || " +-−*×·/÷^().,".contains(x) || x.is_ascii_lowercase();
    let mut debut = egal;
    while debut > 0 && permis(c[debut - 1]) { debut -= 1; }
    // Un bout de mot coupé (« f » de « If ») n'est pas une inconnue : on repart après l'espace suivant.
    if debut > 0 && c[debut - 1].is_alphabetic() { while debut < egal && c[debut] != ' ' { debut += 1; } }
    let mut fin = egal + 1;
    while fin < c.len() && permis(c[fin]) { fin += 1; }
    let gauche: String = c[debut..egal].iter().collect();
    let droite: String = c[egal + 1..fin].iter().collect();
    // Les lettres seules du côté gauche (après le dernier mot) et du côté droit : une seule inconnue.
    let nettoyer = |s: &str, depuis_la_fin: bool| -> String {
        let mots: Vec<&str> = s.split(' ').collect();
        let est_mot = |m: &str| m.chars().filter(|x| x.is_ascii_lowercase()).count() > 1 || m.ends_with(['.', ',']) && m.chars().any(|x| x.is_ascii_lowercase());
        if depuis_la_fin {
            let k = mots.iter().rposition(|m| est_mot(m)).map_or(0, |k| k + 1);
            mots[k..].join(" ")
        } else {
            let k = mots.iter().position(|m| est_mot(m)).unwrap_or(mots.len());
            mots[..k].join(" ")
        }
    };
    let gauche = nettoyer(&gauche, true).trim().trim_start_matches([':', ',']).trim().to_string();
    let droite = nettoyer(&droite, false).trim().trim_end_matches(['.', ',', '?', ';']).trim().to_string();
    let lettres: Vec<char> = gauche.chars().chain(droite.chars()).filter(|x| x.is_ascii_lowercase()).collect();
    let inconnue = *lettres.first()?;
    if lettres.iter().any(|x| *x != inconnue) || gauche.is_empty() || droite.is_empty() { return None; }
    // « x = 5 » donne une valeur, ce n'est pas une équation à résoudre (« si x = 5, combien vaut 2x + 1 ? »).
    if [&gauche, &droite].iter().any(|s| s.chars().filter(|c| *c != ' ').eq(std::iter::once(inconnue))) { return None; }
    let (g, d): (Vec<char>, Vec<char>) = (gauche.chars().collect(), droite.chars().collect());
    let (f0, f1, f2) = (ecart(&g, &d, inconnue, 0.0)?, ecart(&g, &d, inconnue, 1.0)?, ecart(&g, &d, inconnue, 2.0)?);
    let pente = f1 - f0;
    // Du premier degré seulement : trois points alignés, une pente non nulle.
    if pente.abs() < 1e-12 || ((f2 - f1) - pente).abs() > 1e-9 * pente.abs().max(1.0) { return None; }
    let x = -f0 / pente;
    (ecart(&g, &d, inconnue, x)?.abs() < 1e-7 && x.is_finite()).then(|| (format!("{gauche} = {droite}"), inconnue, x))
}

#[cfg(test)]
mod tests {
    use super::equation;
    #[test]
    fn equations_du_premier_degre() {
        let v = |t: &str| equation(t).map(|e| (e.1, (e.2 * 1e6).round() / 1e6));
        assert_eq!(v("Solve for x: 4x - 5 = x + 13"), Some(('x', 6.0)));
        assert_eq!(v("Résous l'équation 7(y + 2) = 3y + 30."), Some(('y', 4.0)));
        assert_eq!(v("Trouve x tel que x/4 + 3 = 8"), Some(('x', 20.0)));
        assert_eq!(v("If 2x = 9, what is x?"), Some(('x', 4.5)));
        assert_eq!(v("Solve x^2 = 16"), None);
        assert_eq!(v("Tom has 3 apples and 5 pears. How many fruits?"), None);
        assert_eq!(v("a + b = 10"), None);
        assert_eq!(v("If x = 5, what is 2x + 1?"), None);
    }
}
