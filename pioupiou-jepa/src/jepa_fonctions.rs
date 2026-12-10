// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Les fonctions du JEPA code (deux familles : les nombres entiers et les listes d'entiers).
//!
//! 1. `lire` sépare une demande en signature, description et exemples (`>>> f(3)` puis `6`,
//!    `assert f(3) == 6`). Sans signature (« écris en Rust une fonction qui… »), le langage seul.
//! 2. Un JEPA (mêmes lectures que `jepa_code` : mot à mot et encodeur, qui doivent être d'accord)
//!    comprend de quelle fonction parle la description, ou « aucun ».
//! 3. La fonction vient d'une recette écrite une seule fois, dans un petit langage : la même recette
//!    est exécutée ici et traduite en Python, JavaScript, PHP, Rust, C et C# (outil `jepa_fonctions`,
//!    qui exécute les traductions et les compare).
//! 4. Les exemples de la demande sont exécutés : un seul faux, ou illisible, et le JEPA se tait.
//!
//!
//! Il se tait aussi sur un mot jamais vu, un nombre que la recette n'attend pas, des types autres que
//! des entiers ou des listes d'entiers, ou un nombre de paramètres différent.

use crate::jepa_code::{self as jc, JepaCode, Jeton};
use std::collections::{HashMap, HashSet};

#[path = "jepa_combiner.rs"]
pub mod combiner;
#[path = "jepa_scripts.rs"]
pub mod scripts;
#[path = "jepa_frameworks.rs"]
pub mod frameworks;
#[path = "jepa_fonctions_bash_sql.rs"]
pub mod bash_sql;
#[path = "jepa_fonctions_typees.rs"]
pub mod typees;
#[path = "jepa_fonctions_trouvees.rs"]
pub mod trouvees;

// ——— Les recettes ———

/// Le type d'un paramètre ou du résultat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum T {
    N,
    B,
    L,
    /// Un texte.
    S,
    /// Une liste de textes.
    LS,
    /// Un nombre à virgule (un montant, un taux).
    D,
    /// Une liste de nombres à virgule.
    LD,
    /// Une liste de fiches (des factures, des clients : `typees::FICHES`).
    F,
}

pub struct Recette {
    pub nom: &'static str,
    /// « liste » et « autre » sont des listes d'entiers, tout le reste des entiers.
    pub params: &'static [&'static str],
    pub rend: T,
    /// Vrai : le résultat peut vite dépasser 64 bits (une remarque est écrite dans le code).
    pub grand: bool,
    /// Vrai : la liste ne doit pas être vide (une remarque est écrite dans le code).
    pub plein: bool,
    /// Vrai : les mots ne suffisent pas à fixer le résultat (doublons, ordre, valeur absente…) ; sans
    /// exemple dans la demande pour le confirmer, la recette se tait.
    pub exemple: bool,
    pub corps: &'static str,
}

impl Recette {
    pub fn booleen(&self) -> bool {
        self.rend == T::B
    }
    pub fn types(&self) -> Vec<T> {
        self.params.iter().map(|p| type_param(p)).collect()
    }
}

const fn faite(nom: &'static str, params: &'static [&'static str], rend: T, corps: &'static str) -> Recette {
    Recette { nom, params, rend, grand: false, plein: false, exemple: false, corps }
}
const fn e(nom: &'static str, params: &'static [&'static str], corps: &'static str) -> Recette {
    faite(nom, params, T::N, corps)
}
const fn g(nom: &'static str, params: &'static [&'static str], corps: &'static str) -> Recette {
    Recette { grand: true, ..faite(nom, params, T::N, corps) }
}
const fn b(nom: &'static str, params: &'static [&'static str], corps: &'static str) -> Recette {
    faite(nom, params, T::B, corps)
}
const fn l(nom: &'static str, params: &'static [&'static str], corps: &'static str) -> Recette {
    faite(nom, params, T::L, corps)
}
const fn s(nom: &'static str, params: &'static [&'static str], corps: &'static str) -> Recette {
    faite(nom, params, T::S, corps)
}
const fn ls(nom: &'static str, params: &'static [&'static str], corps: &'static str) -> Recette {
    faite(nom, params, T::LS, corps)
}
/// Sur une liste non vide seulement.
const fn plein(r: Recette) -> Recette {
    Recette { plein: true, ..r }
}
/// Seulement avec un exemple dans la demande.
const fn vu(r: Recette) -> Recette {
    Recette { exemple: true, ..r }
}

/// Les divisions et les restes ne portent que sur des nombres positifs (les langages ne sont pas
/// d'accord sur les négatifs) : l'interprète refuse les autres.
pub const RECETTES: &[Recette] = &[
    b("est_pair", &["n"], "return abs(n) % 2 == 0;"),
    b("est_impair", &["n"], "return abs(n) % 2 == 1;"),
    b("est_premier", &["n"], "if n < 2 { return false; } d = 2; while d * d <= n { if n % d == 0 { return false; } d = d + 1; } return true;"),
    b("est_parfait", &["n"], "if n < 2 { return false; } s = 1; d = 2; while d * d <= n { if n % d == 0 { s = s + d; if d * d != n { s = s + n / d; } } d = d + 1; } return s == n;"),
    b("est_bissextile", &["n"], "return (n % 4 == 0 && n % 100 != 0) || n % 400 == 0;"),
    b("est_palindrome", &["n"], "if n < 0 { return false; } r = 0; x = n; while x > 0 { r = r * 10 + x % 10; x = x / 10; } return r == n;"),
    b("est_puissance_de_deux", &["n"], "if n < 1 { return false; } x = n; while x % 2 == 0 { x = x / 2; } return x == 1;"),
    b("est_carre_parfait", &["n"], "if n < 0 { return false; } r = 0; while r * r < n { r = r + 1; } return r * r == n;"),
    b("est_positif", &["n"], "return n > 0;"),
    b("est_negatif", &["n"], "return n < 0;"),
    b("est_divisible", &["a", "b"], "if b == 0 { return false; } return abs(a) % abs(b) == 0;"),
    b("sont_egaux", &["a", "b"], "return a == b;"),
    b("premiers_entre_eux", &["a", "b"], "x = abs(a); y = abs(b); while y != 0 { r = x % y; x = y; y = r; } return x == 1;"),
    g("carre", &["n"], "return n * n;"),
    g("cube", &["n"], "return n * n * n;"),
    e("double", &["n"], "return n * 2;"),
    e("triple", &["n"], "return n * 3;"),
    e("oppose", &["n"], "return 0 - n;"),
    e("valeur_absolue", &["n"], "return abs(n);"),
    e("somme_chiffres", &["n"], "s = 0; x = abs(n); while x > 0 { s = s + x % 10; x = x / 10; } return s;"),
    e("produit_chiffres", &["n"], "p = 1; x = abs(n); if x == 0 { return 0; } while x > 0 { p = p * (x % 10); x = x / 10; } return p;"),
    e("nombre_chiffres", &["n"], "c = 1; x = abs(n); while x > 9 { c = c + 1; x = x / 10; } return c;"),
    e("inverse_chiffres", &["n"], "r = 0; x = abs(n); while x > 0 { r = r * 10 + x % 10; x = x / 10; } if n < 0 { return 0 - r; } return r;"),
    e("plus_grand_chiffre", &["n"], "m = 0; x = abs(n); while x > 0 { if x % 10 > m { m = x % 10; } x = x / 10; } return m;"),
    e("plus_petit_chiffre", &["n"], "m = 9; x = abs(n); if x == 0 { return 0; } while x > 0 { if x % 10 < m { m = x % 10; } x = x / 10; } return m;"),
    e("premier_chiffre", &["n"], "x = abs(n); while x > 9 { x = x / 10; } return x;"),
    e("dernier_chiffre", &["n"], "return abs(n) % 10;"),
    g("factorielle", &["n"], "f = 1; i = 2; while i <= n { f = f * i; i = i + 1; } return f;"),
    g("fibonacci", &["n"], "a = 0; b = 1; i = 0; while i < n { t = a + b; a = b; b = t; i = i + 1; } return a;"),
    e("somme_jusqua", &["n"], "s = 0; i = 1; while i <= n { s = s + i; i = i + 1; } return s;"),
    e("somme_carres_jusqua", &["n"], "s = 0; i = 1; while i <= n { s = s + i * i; i = i + 1; } return s;"),
    e("somme_cubes_jusqua", &["n"], "s = 0; i = 1; while i <= n { s = s + i * i * i; i = i + 1; } return s;"),
    e("somme_n_premiers_pairs", &["n"], "return n * (n + 1);"),
    e("somme_n_premiers_impairs", &["n"], "return n * n;"),
    e("nombre_diviseurs", &["n"], "c = 0; d = 1; while d <= n { if n % d == 0 { c = c + 1; } d = d + 1; } return c;"),
    e("somme_diviseurs", &["n"], "s = 0; d = 1; while d <= n { if n % d == 0 { s = s + d; } d = d + 1; } return s;"),
    e("somme_diviseurs_propres", &["n"], "s = 0; d = 1; while d < n { if n % d == 0 { s = s + d; } d = d + 1; } return s;"),
    e("plus_petit_facteur_premier", &["n"], "d = 2; while d * d <= n { if n % d == 0 { return d; } d = d + 1; } return n;"),
    e("plus_grand_facteur_premier", &["n"], "x = n; d = 2; while d * d <= x { if x % d == 0 { x = x / d; } else { d = d + 1; } } return x;"),
    e("nombre_bits_un", &["n"], "c = 0; x = abs(n); while x > 0 { c = c + x % 2; x = x / 2; } return c;"),
    e("addition", &["a", "b"], "return a + b;"),
    e("soustraction", &["a", "b"], "return a - b;"),
    g("produit", &["a", "b"], "return a * b;"),
    e("plus_grand_de_deux", &["a", "b"], "if a > b { return a; } return b;"),
    e("plus_petit_de_deux", &["a", "b"], "if a < b { return a; } return b;"),
    e("ecart", &["a", "b"], "return abs(a - b);"),
    e("pgcd", &["a", "b"], "x = abs(a); y = abs(b); while y != 0 { r = x % y; x = y; y = r; } return x;"),
    e("ppcm", &["a", "b"], "x = abs(a); y = abs(b); if x == 0 || y == 0 { return 0; } while y != 0 { r = x % y; x = y; y = r; } return abs(a) / x * abs(b);"),
    g("puissance", &["a", "b"], "r = 1; i = 0; while i < b { r = r * a; i = i + 1; } return r;"),
    e("somme_de_trois", &["a", "b", "c"], "return a + b + c;"),
    e("plus_grand_de_trois", &["a", "b", "c"], "m = a; if b > m { m = b; } if c > m { m = c; } return m;"),
    e("plus_petit_de_trois", &["a", "b", "c"], "m = a; if b < m { m = b; } if c < m { m = c; } return m;"),
    // Les listes : un nombre.
    e("somme_liste", &["liste"], "s = 0; for x in liste { s = s + x; } return s;"),
    g("produit_liste", &["liste"], "p = 1; for x in liste { p = p * x; } return p;"),
    plein(e("max_liste", &["liste"], "m = liste[0]; for x in liste { if x > m { m = x; } } return m;")),
    plein(e("min_liste", &["liste"], "m = liste[0]; for x in liste { if x < m { m = x; } } return m;")),
    e("longueur_liste", &["liste"], "return len(liste);"),
    e("compte_pairs", &["liste"], "c = 0; for x in liste { if abs(x) % 2 == 0 { c = c + 1; } } return c;"),
    e("compte_impairs", &["liste"], "c = 0; for x in liste { if abs(x) % 2 == 1 { c = c + 1; } } return c;"),
    e("compte_positifs", &["liste"], "c = 0; for x in liste { if x > 0 { c = c + 1; } } return c;"),
    e("compte_negatifs", &["liste"], "c = 0; for x in liste { if x < 0 { c = c + 1; } } return c;"),
    e("compte_zeros", &["liste"], "c = 0; for x in liste { if x == 0 { c = c + 1; } } return c;"),
    e("compte_valeur", &["liste", "k"], "c = 0; for x in liste { if x == k { c = c + 1; } } return c;"),
    e("compte_plus_grands", &["liste", "k"], "c = 0; for x in liste { if x > k { c = c + 1; } } return c;"),
    e("compte_plus_petits", &["liste", "k"], "c = 0; for x in liste { if x < k { c = c + 1; } } return c;"),
    e("compte_distincts", &["liste"], "vus = []; for x in liste { if !has(vus, x) { push(vus, x); } } return len(vus);"),
    e("compte_premiers", &["liste"], "c = 0; for x in liste { if x > 1 { d = 2; while d * d <= x && x % d != 0 { d = d + 1; } if d * d > x { c = c + 1; } } } return c;"),
    e("compte_inversions", &["liste"], "c = 0; i = 0; while i < len(liste) { j = i + 1; while j < len(liste) { if liste[i] > liste[j] { c = c + 1; } j = j + 1; } i = i + 1; } return c;"),
    e("compte_paires_de_somme", &["liste", "k"], "c = 0; i = 0; while i < len(liste) { j = i + 1; while j < len(liste) { if liste[i] + liste[j] == k { c = c + 1; } j = j + 1; } i = i + 1; } return c;"),
    e("somme_pairs_liste", &["liste"], "s = 0; for x in liste { if abs(x) % 2 == 0 { s = s + x; } } return s;"),
    e("somme_impairs_liste", &["liste"], "s = 0; for x in liste { if abs(x) % 2 == 1 { s = s + x; } } return s;"),
    e("somme_positifs_liste", &["liste"], "s = 0; for x in liste { if x > 0 { s = s + x; } } return s;"),
    e("somme_negatifs_liste", &["liste"], "s = 0; for x in liste { if x < 0 { s = s + x; } } return s;"),
    e("somme_carres_liste", &["liste"], "s = 0; for x in liste { s = s + x * x; } return s;"),
    e("somme_cubes_liste", &["liste"], "s = 0; for x in liste { s = s + x * x * x; } return s;"),
    e("somme_absolues_liste", &["liste"], "s = 0; for x in liste { s = s + abs(x); } return s;"),
    e("somme_distincts", &["liste"], "vus = []; s = 0; for x in liste { if !has(vus, x) { push(vus, x); s = s + x; } } return s;"),
    e("somme_sans_repetes", &["liste"], "s = 0; for x in liste { c = 0; for y in liste { if y == x { c = c + 1; } } if c == 1 { s = s + x; } } return s;"),
    plein(e("ecart_max_min", &["liste"], "a = liste[0]; b = liste[0]; for x in liste { if x > a { a = x; } if x < b { b = x; } } return a - b;")),
    plein(e("somme_max_min", &["liste"], "a = liste[0]; b = liste[0]; for x in liste { if x > a { a = x; } if x < b { b = x; } } return a + b;")),
    plein(e("somme_max_contigue", &["liste"], "m = liste[0]; s = 0; for x in liste { s = s + x; if s > m { m = s; } if s < 0 { s = 0; } } return m;")),
    plein(e("premier_element", &["liste"], "return liste[0];")),
    plein(e("dernier_element", &["liste"], "return liste[len(liste) - 1];")),
    plein(vu(e("indice_max", &["liste"], "p = 0; i = 1; while i < len(liste) { if liste[i] > liste[p] { p = i; } i = i + 1; } return p;"))),
    plein(vu(e("indice_min", &["liste"], "p = 0; i = 1; while i < len(liste) { if liste[i] < liste[p] { p = i; } i = i + 1; } return p;"))),
    vu(e("indice_premier", &["liste", "k"], "i = 0; while i < len(liste) { if liste[i] == k { return i; } i = i + 1; } return 0 - 1;")),
    vu(e("indice_dernier", &["liste", "k"], "p = 0 - 1; i = 0; while i < len(liste) { if liste[i] == k { p = i; } i = i + 1; } return p;")),
    plein(vu(e("second_max", &["liste"], "m = liste[0]; for x in liste { if x > m { m = x; } } t = 0; s = m; for x in liste { if x < m && (t == 0 || x > s) { s = x; t = 1; } } return s;"))),
    plein(vu(e("second_min", &["liste"], "m = liste[0]; for x in liste { if x < m { m = x; } } t = 0; s = m; for x in liste { if x > m && (t == 0 || x < s) { s = x; t = 1; } } return s;"))),
    plein(vu(e("kieme_plus_petit", &["liste", "k"], "r = copy(liste); sort(r); return r[k - 1];"))),
    plein(vu(e("kieme_plus_grand", &["liste", "k"], "r = copy(liste); sort(r); return r[len(r) - k];"))),
    vu(e("premier_pair", &["liste"], "for x in liste { if abs(x) % 2 == 0 { return x; } } return 0 - 1;")),
    vu(e("premier_impair", &["liste"], "for x in liste { if abs(x) % 2 == 1 { return x; } } return 0 - 1;")),
    vu(e("somme_indices_pairs", &["liste"], "s = 0; i = 0; while i < len(liste) { s = s + liste[i]; i = i + 2; } return s;")),
    vu(e("somme_indices_impairs", &["liste"], "s = 0; i = 1; while i < len(liste) { s = s + liste[i]; i = i + 2; } return s;")),
    plein(e("pgcd_liste", &["liste"], "x = abs(liste[0]); for v in liste { y = abs(v); while y != 0 { r = x % y; x = y; y = r; } } return x;")),
    vu(e("element_unique", &["liste"], "for x in liste { c = 0; for y in liste { if y == x { c = c + 1; } } if c == 1 { return x; } } return 0 - 1;")),
    vu(e("nombre_manquant", &["liste"], "n = len(liste) + 1; s = n * (n + 1) / 2; for x in liste { s = s - x; } return s;")),
    vu(e("plus_longue_croissante", &["liste"], "m = 0; s = 0; i = 0; while i < len(liste) { s = s + 1; if i > 0 { if liste[i] <= liste[i - 1] { s = 1; } } if s > m { m = s; } i = i + 1; } return m;")),
    plein(vu(e("plus_frequent", &["liste"], "m = liste[0]; n = 0; for x in liste { c = 0; for y in liste { if y == x { c = c + 1; } } if c > n { m = x; n = c; } } return m;"))),
    e("produit_scalaire", &["liste", "autre"], "s = 0; i = 0; while i < len(liste) && i < len(autre) { s = s + liste[i] * autre[i]; i = i + 1; } return s;"),
    // Les listes : vrai ou faux.
    b("est_triee", &["liste"], "i = 1; while i < len(liste) { if liste[i] < liste[i - 1] { return false; } i = i + 1; } return true;"),
    b("est_triee_decroissante", &["liste"], "i = 1; while i < len(liste) { if liste[i] > liste[i - 1] { return false; } i = i + 1; } return true;"),
    b("est_monotone", &["liste"], "h = 0; d = 0; i = 1; while i < len(liste) { if liste[i] > liste[i - 1] { h = 1; } if liste[i] < liste[i - 1] { d = 1; } i = i + 1; } return h + d < 2;"),
    b("contient", &["liste", "k"], "return has(liste, k);"),
    b("tous_pairs", &["liste"], "for x in liste { if abs(x) % 2 == 1 { return false; } } return true;"),
    b("tous_impairs", &["liste"], "for x in liste { if abs(x) % 2 == 0 { return false; } } return true;"),
    b("tous_positifs", &["liste"], "for x in liste { if x <= 0 { return false; } } return true;"),
    b("tous_egaux", &["liste"], "for x in liste { if x != liste[0] { return false; } } return true;"),
    b("a_un_pair", &["liste"], "for x in liste { if abs(x) % 2 == 0 { return true; } } return false;"),
    b("a_un_impair", &["liste"], "for x in liste { if abs(x) % 2 == 1 { return true; } } return false;"),
    b("a_un_negatif", &["liste"], "for x in liste { if x < 0 { return true; } } return false;"),
    b("a_des_doublons", &["liste"], "vus = []; for x in liste { if has(vus, x) { return true; } push(vus, x); } return false;"),
    b("tous_distincts", &["liste"], "vus = []; for x in liste { if has(vus, x) { return false; } push(vus, x); } return true;"),
    b("est_palindrome_liste", &["liste"], "i = 0; j = len(liste) - 1; while i < j { if liste[i] != liste[j] { return false; } i = i + 1; j = j - 1; } return true;"),
    b("est_vide", &["liste"], "return len(liste) == 0;"),
    b("a_deux_de_somme", &["liste", "k"], "i = 0; while i < len(liste) { j = i + 1; while j < len(liste) { if liste[i] + liste[j] == k { return true; } j = j + 1; } i = i + 1; } return false;"),
    b("ont_un_commun", &["liste", "autre"], "for x in liste { if has(autre, x) { return true; } } return false;"),
    b("est_inclus", &["liste", "autre"], "for x in autre { if !has(liste, x) { return false; } } return true;"),
    // Les listes : une liste.
    l("trier", &["liste"], "r = copy(liste); sort(r); return r;"),
    l("trier_decroissant", &["liste"], "t = copy(liste); sort(t); r = []; i = len(t) - 1; while i >= 0 { push(r, t[i]); i = i - 1; } return r;"),
    l("inverser_liste", &["liste"], "r = []; i = len(liste) - 1; while i >= 0 { push(r, liste[i]); i = i - 1; } return r;"),
    l("garder_pairs", &["liste"], "r = []; for x in liste { if abs(x) % 2 == 0 { push(r, x); } } return r;"),
    l("garder_impairs", &["liste"], "r = []; for x in liste { if abs(x) % 2 == 1 { push(r, x); } } return r;"),
    l("garder_positifs", &["liste"], "r = []; for x in liste { if x > 0 { push(r, x); } } return r;"),
    l("garder_negatifs", &["liste"], "r = []; for x in liste { if x < 0 { push(r, x); } } return r;"),
    l("garder_premiers", &["liste"], "r = []; for x in liste { if x > 1 { d = 2; while d * d <= x && x % d != 0 { d = d + 1; } if d * d > x { push(r, x); } } } return r;"),
    l("plus_grands_que", &["liste", "k"], "r = []; for x in liste { if x > k { push(r, x); } } return r;"),
    l("plus_petits_que", &["liste", "k"], "r = []; for x in liste { if x < k { push(r, x); } } return r;"),
    l("sans_valeur", &["liste", "k"], "r = []; for x in liste { if x != k { push(r, x); } } return r;"),
    vu(l("sans_doublons", &["liste"], "r = []; for x in liste { if !has(r, x) { push(r, x); } } return r;")),
    vu(l("sans_repetes", &["liste"], "r = []; for x in liste { c = 0; for y in liste { if y == x { c = c + 1; } } if c == 1 { push(r, x); } } return r;")),
    vu(l("doublons", &["liste"], "r = []; for x in liste { c = 0; for y in liste { if y == x { c = c + 1; } } if c > 1 && !has(r, x) { push(r, x); } } return r;")),
    vu(l("sans_doublons_tries", &["liste"], "t = copy(liste); sort(t); r = []; for x in t { if !has(r, x) { push(r, x); } } return r;")),
    l("carres_liste", &["liste"], "r = []; for x in liste { push(r, x * x); } return r;"),
    l("cubes_liste", &["liste"], "r = []; for x in liste { push(r, x * x * x); } return r;"),
    l("doubles_liste", &["liste"], "r = []; for x in liste { push(r, x * 2); } return r;"),
    l("absolues_liste", &["liste"], "r = []; for x in liste { push(r, abs(x)); } return r;"),
    l("opposes_liste", &["liste"], "r = []; for x in liste { push(r, 0 - x); } return r;"),
    l("ajouter_un", &["liste"], "r = []; for x in liste { push(r, x + 1); } return r;"),
    l("multiplier_par", &["liste", "k"], "r = []; for x in liste { push(r, x * k); } return r;"),
    l("ajouter_a_tous", &["liste", "k"], "r = []; for x in liste { push(r, x + k); } return r;"),
    l("ajouter_a_la_fin", &["liste", "k"], "r = copy(liste); push(r, k); return r;"),
    l("zeros_a_la_fin", &["liste"], "r = []; for x in liste { if x != 0 { push(r, x); } } for x in liste { if x == 0 { push(r, x); } } return r;"),
    l("k_premiers", &["liste", "k"], "r = []; i = 0; while i < k && i < len(liste) { push(r, liste[i]); i = i + 1; } return r;"),
    l("k_derniers", &["liste", "k"], "r = []; i = 0; while i < len(liste) { if i + k >= len(liste) { push(r, liste[i]); } i = i + 1; } return r;"),
    vu(l("k_plus_grands", &["liste", "k"], "t = copy(liste); sort(t); r = []; i = 1; while i <= k && i <= len(t) { push(r, t[len(t) - i]); i = i + 1; } return r;")),
    vu(l("k_plus_petits", &["liste", "k"], "t = copy(liste); sort(t); r = []; i = 0; while i < k && i < len(t) { push(r, t[i]); i = i + 1; } return r;")),
    vu(l("tourner_droite", &["liste", "k"], "r = []; i = 0; n = len(liste); while i < n { push(r, liste[(i + n - k % n) % n]); i = i + 1; } return r;")),
    vu(l("tourner_gauche", &["liste", "k"], "r = []; i = 0; n = len(liste); while i < n { push(r, liste[(i + k) % n]); i = i + 1; } return r;")),
    l("sommes_cumulees", &["liste"], "r = []; s = 0; for x in liste { s = s + x; push(r, s); } return r;"),
    plein(l("maximums_cumules", &["liste"], "r = []; m = liste[0]; for x in liste { if x > m { m = x; } push(r, m); } return r;")),
    vu(l("ecarts_successifs", &["liste"], "r = []; i = 1; while i < len(liste) { push(r, liste[i] - liste[i - 1]); i = i + 1; } return r;")),
    l("concatener", &["liste", "autre"], "r = copy(liste); for x in autre { push(r, x); } return r;"),
    vu(l("communs", &["liste", "autre"], "r = []; for x in liste { if has(autre, x) && !has(r, x) { push(r, x); } } return r;")),
    vu(l("communs_tries", &["liste", "autre"], "t = copy(liste); sort(t); r = []; for x in t { if has(autre, x) && !has(r, x) { push(r, x); } } return r;")),
    vu(l("sans_autre", &["liste", "autre"], "r = []; for x in liste { if !has(autre, x) { push(r, x); } } return r;")),
    vu(l("sommes_deux_a_deux", &["liste", "autre"], "r = []; i = 0; while i < len(liste) && i < len(autre) { push(r, liste[i] + autre[i]); i = i + 1; } return r;")),
    vu(l("ecarts_deux_a_deux", &["liste", "autre"], "r = []; i = 0; while i < len(liste) && i < len(autre) { push(r, liste[i] - autre[i]); i = i + 1; } return r;")),
    vu(l("produits_deux_a_deux", &["liste", "autre"], "r = []; i = 0; while i < len(liste) && i < len(autre) { push(r, liste[i] * autre[i]); i = i + 1; } return r;")),
    // Un nombre, une liste.
    l("entiers_jusqua", &["n"], "r = []; i = 1; while i <= n { push(r, i); i = i + 1; } return r;"),
    l("liste_diviseurs", &["n"], "r = []; d = 1; while d <= n { if n % d == 0 { push(r, d); } d = d + 1; } return r;"),
    l("facteurs_premiers", &["n"], "r = []; x = n; d = 2; while d * d <= x { if x % d == 0 { push(r, d); x = x / d; } else { d = d + 1; } } if x > 1 { push(r, x); } return r;"),
    vu(l("premiers_jusqua", &["n"], "r = []; x = 2; while x <= n { d = 2; while d * d <= x && x % d != 0 { d = d + 1; } if d * d > x { push(r, x); } x = x + 1; } return r;")),
    l("n_premiers_fibonacci", &["n"], "r = []; a = 0; b = 1; i = 0; while i < n { push(r, a); t = a + b; a = b; b = t; i = i + 1; } return r;"),
    l("liste_chiffres", &["n"], "t = []; x = abs(n); while x > 9 { push(t, x % 10); x = x / 10; } push(t, x); r = []; i = len(t) - 1; while i >= 0 { push(r, t[i]); i = i - 1; } return r;"),
    // Sur les textes (03/12 soir, chantier texte) : traduites en Python seulement.
    e("nombre_voyelles", &["texte"], "c = 0; for x in texte { if isvowel(x) { c = c + 1; } } return c;"),
    e("nombre_consonnes", &["texte"], "c = 0; for x in texte { if isalpha(x) && !isvowel(x) { c = c + 1; } } return c;"),
    e("nombre_mots", &["texte"], "w = words(texte); return len(w);"),
    e("longueur_texte", &["texte"], "return len(texte);"),
    e("nombre_majuscules", &["texte"], "c = 0; for x in texte { if isupper(x) { c = c + 1; } } return c;"),
    e("nombre_minuscules", &["texte"], "c = 0; for x in texte { if islower(x) { c = c + 1; } } return c;"),
    e("nombre_chiffres_texte", &["texte"], "c = 0; for x in texte { if isdigit(x) { c = c + 1; } } return c;"),
    e("nombre_espaces", &["texte"], "c = 0; for x in texte { if isspace(x) { c = c + 1; } } return c;"),
    e("nombre_lettre", &["texte", "lettre"], "c = 0; for x in texte { if x == lettre { c = c + 1; } } return c;"),
    s("inverser_texte", &["texte"], "return rev(texte);"),
    s("en_majuscules", &["texte"], "return upper(texte);"),
    s("en_minuscules", &["texte"], "return lower(texte);"),
    s("sans_espaces", &["texte"], "r = \"\"; for x in texte { if !isspace(x) { r = r + x; } } return r;"),
    s("sans_voyelles", &["texte"], "r = \"\"; for x in texte { if !isvowel(x) { r = r + x; } } return r;"),
    s("mot_le_plus_long", &["texte"], "m = \"\"; w = words(texte); for x in w { if len(x) > len(m) { m = x; } } return m;"),
    s("inverser_mots", &["texte"], "r = []; w = words(texte); i = len(w) - 1; while i >= 0 { push(r, w[i]); i = i - 1; } return join(r, \" \");"),
    s("premier_mot", &["texte"], "w = words(texte); if len(w) == 0 { return \"\"; } return w[0];"),
    s("dernier_mot", &["texte"], "w = words(texte); if len(w) == 0 { return \"\"; } return w[len(w) - 1];"),
    b("est_palindrome_texte", &["texte"], "return texte == rev(texte);"),
    b("contient_lettre", &["texte", "lettre"], "return has(texte, lettre);"),
    b("est_en_majuscules", &["texte"], "return isupper(texte);"),
    b("que_des_chiffres", &["texte"], "return isdigit(texte);"),
    b("que_des_lettres", &["texte"], "return isalpha(texte);"),
    e("mots_longueur_max", &["mots"], "m = 0; for x in mots { if len(x) > m { m = len(x); } } return m;"),
    s("plus_long_des_mots", &["mots"], "m = \"\"; for x in mots { if len(x) > len(m) { m = x; } } return m;"),
    l("longueurs_mots", &["mots"], "r = []; for x in mots { push(r, len(x)); } return r;"),
    ls("mots_tries", &["mots"], "r = copy(mots); sort(r); return r;"),
    s("joindre_mots", &["mots"], "return join(mots, \" \");"),
];

/// Le nom anglais de chaque recette, pour une demande en anglais qui n'en donne pas.
const NOMS_ANGLAIS: &[(&str, &str)] = &[
    ("est_pair", "is_even"), ("est_impair", "is_odd"), ("est_premier", "is_prime"), ("est_parfait", "is_perfect_number"), ("est_bissextile", "is_leap_year"), ("est_palindrome", "is_palindrome"), ("est_puissance_de_deux", "is_power_of_two"), ("est_carre_parfait", "is_perfect_square"), ("est_positif", "is_positive"), ("est_negatif", "is_negative"), ("est_divisible", "is_divisible"), ("sont_egaux", "are_equal"), ("premiers_entre_eux", "are_coprime"),
    ("carre", "square"), ("cube", "cube"), ("double", "double_value"), ("triple", "triple"), ("oppose", "opposite"), ("valeur_absolue", "absolute_value"), ("somme_chiffres", "digit_sum"), ("produit_chiffres", "digit_product"), ("nombre_chiffres", "digit_count"), ("inverse_chiffres", "reverse_digits"), ("plus_grand_chiffre", "largest_digit"), ("plus_petit_chiffre", "smallest_digit"), ("premier_chiffre", "first_digit"), ("dernier_chiffre", "last_digit"), ("factorielle", "factorial"), ("fibonacci", "fibonacci"), ("somme_jusqua", "sum_up_to"), ("somme_carres_jusqua", "sum_of_squares_up_to"), ("somme_cubes_jusqua", "sum_of_cubes_up_to"), ("somme_n_premiers_pairs", "sum_of_first_even_numbers"), ("somme_n_premiers_impairs", "sum_of_first_odd_numbers"), ("nombre_diviseurs", "divisor_count"), ("somme_diviseurs", "divisor_sum"), ("somme_diviseurs_propres", "proper_divisor_sum"), ("plus_petit_facteur_premier", "smallest_prime_factor"), ("plus_grand_facteur_premier", "largest_prime_factor"), ("nombre_bits_un", "count_set_bits"), ("addition", "add"), ("soustraction", "subtract"), ("produit", "multiply"), ("plus_grand_de_deux", "max_of_two"), ("plus_petit_de_deux", "min_of_two"), ("ecart", "absolute_difference"), ("pgcd", "greatest_common_divisor"), ("ppcm", "least_common_multiple"), ("puissance", "power"), ("somme_de_trois", "sum_of_three"), ("plus_grand_de_trois", "max_of_three"), ("plus_petit_de_trois", "min_of_three"),
    ("somme_liste", "list_sum"), ("produit_liste", "list_product"), ("max_liste", "list_max"), ("min_liste", "list_min"), ("longueur_liste", "list_length"), ("compte_pairs", "count_even"), ("compte_impairs", "count_odd"), ("compte_positifs", "count_positive"), ("compte_negatifs", "count_negative"), ("compte_zeros", "count_zeros"), ("compte_valeur", "count_occurrences"), ("compte_plus_grands", "count_greater"), ("compte_plus_petits", "count_smaller"), ("compte_distincts", "count_distinct"), ("compte_premiers", "count_primes"), ("compte_inversions", "count_inversions"), ("compte_paires_de_somme", "count_pairs_with_sum"), ("somme_pairs_liste", "sum_of_even"), ("somme_impairs_liste", "sum_of_odd"), ("somme_positifs_liste", "sum_of_positive"), ("somme_negatifs_liste", "sum_of_negative"), ("somme_carres_liste", "sum_of_squares"), ("somme_cubes_liste", "sum_of_cubes"), ("somme_absolues_liste", "sum_of_absolute_values"), ("somme_distincts", "sum_of_distinct"), ("somme_sans_repetes", "sum_of_non_repeated"), ("ecart_max_min", "max_min_difference"), ("somme_max_min", "max_min_sum"), ("somme_max_contigue", "max_subarray_sum"), ("premier_element", "first_element"), ("dernier_element", "last_element"), ("indice_max", "index_of_max"), ("indice_min", "index_of_min"), ("indice_premier", "first_index_of"), ("indice_dernier", "last_index_of"), ("second_max", "second_largest"), ("second_min", "second_smallest"), ("kieme_plus_petit", "kth_smallest"), ("kieme_plus_grand", "kth_largest"), ("premier_pair", "first_even"), ("premier_impair", "first_odd"), ("somme_indices_pairs", "sum_at_even_indices"), ("somme_indices_impairs", "sum_at_odd_indices"), ("pgcd_liste", "list_gcd"), ("element_unique", "single_element"), ("nombre_manquant", "missing_number"), ("plus_longue_croissante", "longest_increasing_run"), ("plus_frequent", "most_frequent"), ("produit_scalaire", "dot_product"),
    ("est_triee", "is_sorted"), ("est_triee_decroissante", "is_sorted_descending"), ("est_monotone", "is_monotonic"), ("contient", "contains_value"), ("tous_pairs", "all_even"), ("tous_impairs", "all_odd"), ("tous_positifs", "all_positive"), ("tous_egaux", "all_equal"), ("a_un_pair", "has_even"), ("a_un_impair", "has_odd"), ("a_un_negatif", "has_negative"), ("a_des_doublons", "has_duplicates"), ("tous_distincts", "all_distinct"), ("est_palindrome_liste", "is_palindrome_list"), ("est_vide", "is_empty_list"), ("a_deux_de_somme", "has_pair_with_sum"), ("ont_un_commun", "have_common_element"), ("est_inclus", "contains_all"),
    ("trier", "sort_ascending"), ("trier_decroissant", "sort_descending"), ("inverser_liste", "reverse_list"), ("garder_pairs", "keep_even"), ("garder_impairs", "keep_odd"), ("garder_positifs", "keep_positive"), ("garder_negatifs", "keep_negative"), ("garder_premiers", "keep_primes"), ("plus_grands_que", "greater_than"), ("plus_petits_que", "smaller_than"), ("sans_valeur", "remove_value"), ("sans_doublons", "remove_duplicates"), ("sans_repetes", "remove_repeated"), ("doublons", "find_duplicates"), ("sans_doublons_tries", "sorted_unique"), ("carres_liste", "squares"), ("cubes_liste", "cubes"), ("doubles_liste", "doubles"), ("absolues_liste", "absolute_values"), ("opposes_liste", "opposites"), ("ajouter_un", "increment_all"), ("multiplier_par", "multiply_all"), ("ajouter_a_tous", "add_to_all"), ("ajouter_a_la_fin", "append_value"), ("zeros_a_la_fin", "move_zeros_to_end"), ("k_premiers", "first_k"), ("k_derniers", "last_k"), ("k_plus_grands", "k_largest"), ("k_plus_petits", "k_smallest"), ("tourner_droite", "rotate_right_by"), ("tourner_gauche", "rotate_left_by"), ("sommes_cumulees", "running_sums"), ("maximums_cumules", "running_max"), ("ecarts_successifs", "consecutive_differences"), ("concatener", "concatenate"), ("communs", "common_elements"), ("communs_tries", "sorted_common_elements"), ("sans_autre", "list_difference"), ("sommes_deux_a_deux", "elementwise_sum"), ("ecarts_deux_a_deux", "elementwise_difference"), ("produits_deux_a_deux", "elementwise_product"), ("entiers_jusqua", "integers_up_to"), ("liste_diviseurs", "divisors"), ("facteurs_premiers", "prime_factors"), ("premiers_jusqua", "primes_up_to"), ("n_premiers_fibonacci", "first_fibonacci_numbers"), ("liste_chiffres", "digits"),
    ("nombre_voyelles", "count_vowels"), ("nombre_consonnes", "count_consonants"), ("nombre_mots", "count_words"), ("longueur_texte", "string_length"), ("nombre_majuscules", "count_uppercase"), ("nombre_minuscules", "count_lowercase"), ("nombre_chiffres_texte", "count_digit_characters"), ("nombre_espaces", "count_spaces"), ("nombre_lettre", "count_letter"), ("inverser_texte", "reverse_string"), ("en_majuscules", "to_uppercase"), ("en_minuscules", "to_lowercase"), ("sans_espaces", "remove_spaces"), ("sans_voyelles", "remove_vowels"), ("mot_le_plus_long", "longest_word"), ("inverser_mots", "reverse_words"), ("premier_mot", "first_word"), ("dernier_mot", "last_word"), ("est_palindrome_texte", "is_string_palindrome"), ("contient_lettre", "contains_letter"), ("est_en_majuscules", "is_all_uppercase"), ("que_des_chiffres", "is_all_digits"), ("que_des_lettres", "is_all_letters"), ("mots_longueur_max", "max_word_length"), ("plus_long_des_mots", "longest_of_words"), ("longueurs_mots", "word_lengths"), ("mots_tries", "sorted_words"), ("joindre_mots", "join_words"),
];

/// Les paramètres des programmes trouvés par Pioupiou (10/12), en anglais.
const PARAMS_ANGLAIS: &[(&str, &str)] = &[
    ("montant", "amount"), ("montant_ht", "net_amount"), ("montant_ttc", "gross_amount"), ("montants", "amounts"), ("taux", "rate"), ("pourcentage", "percentage"), ("prix", "price"), ("prix_achat", "purchase_price"),
    ("prix_vente", "selling_price"), ("capital", "principal"), ("annees", "years"), ("cours", "exchange_rate"), ("partie", "part"), ("ancien", "old_value"), ("nouveau", "new_value"), ("heures", "hours"),
    ("taux_horaire", "hourly_rate"), ("poids", "weight"), ("hauteur", "height"), ("duree", "duration"), ("adresse", "address"), ("numero", "number"), ("telephone", "phone"), ("mot_de_passe", "password"),
    ("naissance", "birth_date"), ("debut", "start_date"), ("fin", "end_date"), ("echeance", "due_date"),
];

/// Le nom de la fonction et ceux de ses paramètres quand la demande n'en donne pas.
pub fn noms(r: &Recette, anglais: bool) -> (String, Vec<String>) {
    let nom = match NOMS_ANGLAIS.iter().chain(trouvees::NOMS).find(|(f, _)| anglais && *f == r.nom) {
        Some((_, a)) => a,
        // « double » est un mot réservé en C et en C#.
        None if r.nom == "double" => "le_double",
        None => r.nom,
    };
    let p = |p: &'static str| match p {
        "liste" if anglais => "numbers",
        "autre" if anglais => "others",
        x if anglais => PARAMS_ANGLAIS.iter().find(|y| y.0 == x).map(|y| y.1).or_else(|| typees::fiche(x).map(|f| f.liste.1)).unwrap_or(x),
        x => x,
    };
    (nom.to_string(), r.params.iter().map(|x| p(x).to_string()).collect())
}

/// Les valeurs sur lesquelles une recette n'a pas de sens : la fonction traduite s'y comporterait
/// sans avoir été vérifiée (factorielle d'un négatif…). Servent à tirer les essais.
pub fn minimum(nom: &str) -> i64 {
    match nom {
        "est_bissextile" | "factorielle" | "fibonacci" | "puissance" | "somme_jusqua" | "somme_carres_jusqua" | "somme_cubes_jusqua" | "somme_n_premiers_pairs" | "somme_n_premiers_impairs" => 0,
        "k_premiers" | "k_derniers" | "k_plus_grands" | "k_plus_petits" | "tourner_droite" | "tourner_gauche" | "entiers_jusqua" | "n_premiers_fibonacci" | "premiers_jusqua" => 0,
        "nombre_diviseurs" | "somme_diviseurs" | "somme_diviseurs_propres" | "liste_diviseurs" | "kieme_plus_petit" | "kieme_plus_grand" => 1,
        "plus_petit_facteur_premier" | "plus_grand_facteur_premier" | "facteurs_premiers" => 2,
        _ => i64::MIN,
    }
}

pub fn recette(nom: &str) -> Option<&'static Recette> {
    RECETTES.iter().chain(trouvees::TROUVEES).find(|r| r.nom == nom)
}

// ——— Le petit langage ———

#[derive(Clone, Debug)]
enum Expr {
    N(i128),
    /// Un nombre à virgule, tel qu'il est écrit (« 0.0 »).
    D(String),
    Vrai(bool),
    Var(String),
    Abs(Box<Expr>),
    Vide,
    Copie(String),
    Taille(String),
    Case(String, Box<Expr>),
    Dans(String, Box<Expr>),
    Pas(Box<Expr>),
    /// Un texte écrit entre guillemets.
    Texte(String),
    /// Une fonction sur les textes : upper, lower, isupper, islower, isalpha, isdigit, isspace, isvowel, words, join, rev.
    Appel(String, Vec<Expr>),
    Op(&'static str, Box<Expr>, Box<Expr>),
}

#[derive(Clone, Debug)]
enum Instr {
    Pose(String, Expr),
    Si(Expr, Vec<Instr>, Vec<Instr>),
    Tant(Expr, Vec<Instr>),
    Rend(Expr),
    Ajoute(String, Expr),
    Trie(String),
    Pour(String, String, Vec<Instr>),
    /// Trier des fiches sur un champ ; vrai : du plus grand au plus petit.
    TriePar(String, String, bool),
}

const OPS: &[&[&str]] = &[&["||"], &["&&"], &["==", "!=", "<=", ">=", "<", ">"], &["+", "-"], &["*", "/", "%"]];

fn priorite(op: &str) -> usize {
    OPS.iter().position(|l| l.contains(&op)).unwrap_or(9)
}

struct Lecteur {
    t: Vec<String>,
    i: usize,
}

impl Lecteur {
    fn nouveau(s: &str) -> Self {
        let c: Vec<char> = s.chars().collect();
        let (mut t, mut i) = (Vec::new(), 0);
        while i < c.len() {
            let x = c[i];
            if x.is_whitespace() {
                i += 1;
            } else if x == '"' {
                let d = i;
                i += 1;
                while i < c.len() && c[i] != '"' {
                    i += 1;
                }
                i += 1;
                t.push(c[d..i.min(c.len())].iter().collect());
            } else if x.is_alphanumeric() || x == '_' {
                let d = i;
                while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_' || c[i] == '.' && c[d].is_ascii_digit()) {
                    i += 1;
                }
                t.push(c[d..i].iter().collect());
            } else {
                let deux: String = c[i..(i + 2).min(c.len())].iter().collect();
                let n = if ["||", "&&", "==", "!=", "<=", ">="].contains(&deux.as_str()) { 2 } else { 1 };
                t.push(c[i..i + n].iter().collect());
                i += n;
            }
        }
        Lecteur { t, i: 0 }
    }
    fn vu(&self) -> &str {
        self.t.get(self.i).map_or("", String::as_str)
    }
    fn pris(&mut self) -> String {
        self.i += 1;
        self.t[self.i - 1].clone()
    }
    fn attendu(&mut self, s: &str) {
        let p = self.pris();
        assert_eq!(p, s, "recette mal écrite");
    }
    fn bloc(&mut self) -> Vec<Instr> {
        self.attendu("{");
        let mut v = Vec::new();
        while self.vu() != "}" {
            v.push(self.instr());
        }
        self.attendu("}");
        v
    }
    fn instr(&mut self) -> Instr {
        let m = self.pris();
        match m.as_str() {
            "if" => {
                let c = self.expr(0);
                let o = self.bloc();
                let n = if self.vu() == "else" {
                    self.pris();
                    self.bloc()
                } else {
                    Vec::new()
                };
                Instr::Si(c, o, n)
            }
            "while" => {
                let c = self.expr(0);
                Instr::Tant(c, self.bloc())
            }
            "for" => {
                let k = self.pris();
                self.attendu("in");
                let t = self.pris();
                Instr::Pour(k, t, self.bloc())
            }
            "push" => {
                self.attendu("(");
                let k = self.pris();
                self.attendu(",");
                let x = self.expr(0);
                self.attendu(")");
                self.attendu(";");
                Instr::Ajoute(k, x)
            }
            "sort" => {
                self.attendu("(");
                let k = self.pris();
                self.attendu(")");
                self.attendu(";");
                Instr::Trie(k)
            }
            "sortby" | "sortdesc" => {
                self.attendu("(");
                let k = self.pris();
                self.attendu(",");
                let c = self.pris().trim_matches('"').to_string();
                self.attendu(")");
                self.attendu(";");
                Instr::TriePar(k, c, m == "sortdesc")
            }
            "return" => {
                let x = self.expr(0);
                self.attendu(";");
                Instr::Rend(x)
            }
            _ => {
                self.attendu("=");
                let x = self.expr(0);
                self.attendu(";");
                Instr::Pose(m, x)
            }
        }
    }
    fn expr(&mut self, n: usize) -> Expr {
        if n == OPS.len() {
            let m = self.pris();
            return match m.as_str() {
                "(" => {
                    let x = self.expr(0);
                    self.attendu(")");
                    x
                }
                _ if m.starts_with('"') => Expr::Texte(m.trim_matches('"').to_string()),
                _ if APPELS.iter().any(|(a, _)| *a == m) => {
                    self.attendu("(");
                    let mut v = if self.vu() == ")" { Vec::new() } else { vec![self.expr(0)] };
                    while self.vu() == "," {
                        self.pris();
                        v.push(self.expr(0));
                    }
                    self.attendu(")");
                    Expr::Appel(m, v)
                }
                "true" => Expr::Vrai(true),
                "false" => Expr::Vrai(false),
                "abs" => {
                    self.attendu("(");
                    let x = self.expr(0);
                    self.attendu(")");
                    Expr::Abs(Box::new(x))
                }
                "!" => Expr::Pas(Box::new(self.expr(OPS.len()))),
                "[" => {
                    self.attendu("]");
                    Expr::Vide
                }
                "len" | "copy" => {
                    self.attendu("(");
                    let v = self.pris();
                    self.attendu(")");
                    if m == "len" { Expr::Taille(v) } else { Expr::Copie(v) }
                }
                "has" => {
                    self.attendu("(");
                    let v = self.pris();
                    self.attendu(",");
                    let x = self.expr(0);
                    self.attendu(")");
                    Expr::Dans(v, Box::new(x))
                }
                _ if self.vu() == "[" => {
                    self.pris();
                    let x = self.expr(0);
                    self.attendu("]");
                    Expr::Case(m, Box::new(x))
                }
                _ if m.contains('.') => Expr::D(m),
                _ => m.parse().map_or(Expr::Var(m), Expr::N),
            };
        }
        let mut g = self.expr(n + 1);
        while let Some(op) = OPS[n].iter().find(|o| **o == self.vu()) {
            self.pris();
            let d = self.expr(n + 1);
            g = Expr::Op(op, Box::new(g), Box::new(d));
        }
        g
    }
}

fn analyser(corps: &str) -> Vec<Instr> {
    let mut l = Lecteur::nouveau(corps);
    let mut v = Vec::new();
    while l.i < l.t.len() {
        v.push(l.instr());
    }
    v
}

// ——— Exécuter une recette ———

#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    N(i128),
    B(bool),
    L(Vec<i128>),
    S(String),
    LS(Vec<String>),
    D(f64),
    LD(Vec<f64>),
    /// Une fiche : ses champs, par leur nom français.
    F(Vec<Vec<(&'static str, Val)>>),
}

fn valeur(x: &Expr, m: &HashMap<String, Val>) -> Option<Val> {
    let n = |x: &Expr| match valeur(x, m)? {
        Val::N(k) => Some(k),
        _ => None,
    };
    let _liste = |k: &String| match m.get(k)? {
        Val::L(v) => Some(v),
        _ => None,
    };
    Some(match x {
        Expr::N(k) => Val::N(*k),
        Expr::D(s) => Val::D(s.parse().ok()?),
        Expr::Vrai(v) => Val::B(*v),
        Expr::Var(v) => m.get(v)?.clone(),
        Expr::Abs(x) => match valeur(x, m)? {
            Val::D(x) => Val::D(x.abs()),
            _ => Val::N(n(x)?.checked_abs()?),
        },
        Expr::Vide => Val::L(Vec::new()),
        Expr::Texte(s) => Val::S(s.clone()),
        Expr::Appel(f, a) => appel(f, &a.iter().map(|x| valeur(x, m)).collect::<Option<Vec<_>>>()?)?,
        Expr::Copie(v) => m.get(v)?.clone(),
        Expr::Taille(v) => Val::N(match m.get(v)? {
            Val::L(t) => t.len(),
            Val::S(s) => s.chars().count(),
            Val::LS(t) => t.len(),
            Val::LD(t) => t.len(),
            Val::F(t) => t.len(),
            _ => return None,
        } as i128),
        Expr::Dans(v, x) => match (m.get(v)?, valeur(x, m)?) {
            (Val::L(t), Val::N(k)) => Val::B(t.contains(&k)),
            (Val::S(s), Val::S(k)) => Val::B(s.contains(k.as_str())),
            (Val::LS(t), Val::S(k)) => Val::B(t.contains(&k)),
            _ => return None,
        },
        Expr::Pas(x) => Val::B(valeur(x, m)? == Val::B(false)),
        Expr::Case(v, x) => {
            let i = usize::try_from(n(x)?).ok()?;
            match m.get(v)? {
                Val::L(t) => Val::N(*t.get(i)?),
                Val::S(s) => Val::S(s.chars().nth(i)?.to_string()),
                Val::LS(t) => Val::S(t.get(i)?.clone()),
                Val::LD(t) => Val::D(*t.get(i)?),
                _ => return None,
            }
        }
        Expr::Op("&&", a, c) => Val::B(valeur(a, m)? == Val::B(true) && valeur(c, m)? == Val::B(true)),
        Expr::Op("||", a, c) => Val::B(valeur(a, m)? == Val::B(true) || valeur(c, m)? == Val::B(true)),
        Expr::Op(op, a, c) => {
            let (va, vc) = (valeur(a, m)?, valeur(c, m)?);
            // Un nombre à virgule d'un côté : tout le calcul est à virgule.
            if matches!(va, Val::D(_)) || matches!(vc, Val::D(_)) {
                let r = |v: &Val| match v {
                    Val::D(x) => Some(*x),
                    Val::N(x) => Some(*x as f64),
                    _ => None,
                };
                let (x, y) = (r(&va)?, r(&vc)?);
                let fini = |x: f64| x.is_finite().then_some(Val::D(x));
                return match *op {
                    "+" => fini(x + y),
                    "-" => fini(x - y),
                    "*" => fini(x * y),
                    "/" => fini(x / y),
                    "==" => Some(Val::B(x == y)),
                    "!=" => Some(Val::B(x != y)),
                    "<" => Some(Val::B(x < y)),
                    ">" => Some(Val::B(x > y)),
                    "<=" => Some(Val::B(x <= y)),
                    ">=" => Some(Val::B(x >= y)),
                    _ => None,
                };
            }
            if let (Val::S(x), Val::S(y)) = (va, vc) {
                return Some(match *op {
                    "+" => Val::S(x + &y),
                    "==" => Val::B(x == y),
                    "!=" => Val::B(x != y),
                    "<" => Val::B(x < y),
                    ">" => Val::B(x > y),
                    _ => return None,
                });
            }
            let (a, c) = (n(a)?, n(c)?);
            match *op {
                "+" => Val::N(a.checked_add(c)?),
                "-" => Val::N(a.checked_sub(c)?),
                "*" => Val::N(a.checked_mul(c)?),
                "/" | "%" if a < 0 || c <= 0 => return None,
                "/" => Val::N(a / c),
                "%" => Val::N(a % c),
                "==" => Val::B(a == c),
                "!=" => Val::B(a != c),
                "<" => Val::B(a < c),
                ">" => Val::B(a > c),
                "<=" => Val::B(a <= c),
                _ => Val::B(a >= c),
            }
        }
    })
}

fn dans(v: &[Instr], m: &mut HashMap<String, Val>, reste: &mut u32) -> Result<Option<Val>, ()> {
    for i in v {
        *reste = reste.checked_sub(1).ok_or(())?;
        match i {
            Instr::Pose(k, x) => {
                let y = valeur(x, m).ok_or(())?;
                m.insert(k.clone(), y);
            }
            Instr::Ajoute(k, x) => {
                match (valeur(x, m).ok_or(())?, m.get_mut(k)) {
                    (Val::N(y), Some(Val::L(t))) => t.push(y),
                    (Val::S(y), Some(Val::LS(t))) => t.push(y),
                    (Val::D(y), Some(Val::LD(t))) => t.push(y),
                    (Val::S(y), Some(l @ Val::L(_))) if *l == Val::L(Vec::new()) => *l = Val::LS(vec![y]),
                    (Val::D(y), Some(l @ Val::L(_))) if *l == Val::L(Vec::new()) => *l = Val::LD(vec![y]),
                    _ => return Err(()),
                }
            }
            Instr::Trie(k) => {
                match m.get_mut(k) {
                    Some(Val::L(t)) => t.sort(),
                    Some(Val::LS(t)) => t.sort(),
                    Some(Val::LD(t)) => t.sort_by(f64::total_cmp),
                    _ => return Err(()),
                }
            }
            Instr::TriePar(k, c, inverse) => {
                let Some(Val::F(t)) = m.get_mut(k) else { return Err(()) };
                let lu = |f: &Vec<(&'static str, Val)>| f.iter().find(|x| x.0 == c).map(|x| x.1.clone());
                if t.iter().any(|f| lu(f).is_none()) {
                    return Err(());
                }
                t.sort_by(|a, b| {
                    let o = match (lu(a), lu(b)) {
                        (Some(Val::S(x)), Some(Val::S(y))) => x.cmp(&y),
                        (Some(Val::N(x)), Some(Val::N(y))) => x.cmp(&y),
                        (Some(Val::D(x)), Some(Val::D(y))) => x.total_cmp(&y),
                        _ => std::cmp::Ordering::Equal,
                    };
                    if *inverse { o.reverse() } else { o }
                });
            }
            Instr::Pour(k, t, b) => {
                let t: Vec<Val> = match m.get(t) {
                    Some(Val::L(t)) => t.iter().map(|x| Val::N(*x)).collect(),
                    Some(Val::S(s)) => s.chars().map(|c| Val::S(c.to_string())).collect(),
                    Some(Val::LS(t)) => t.iter().map(|x| Val::S(x.clone())).collect(),
                    Some(Val::LD(t)) => t.iter().map(|x| Val::D(*x)).collect(),
                    _ => return Err(()),
                };
                for x in t {
                    m.insert(k.clone(), x);
                    if let Some(r) = dans(b, m, reste)? {
                        return Ok(Some(r));
                    }
                }
            }
            Instr::Rend(x) => return Ok(Some(valeur(x, m).ok_or(())?)),
            Instr::Si(c, o, n) => {
                let b = if valeur(c, m).ok_or(())? == Val::B(true) { o } else { n };
                if let Some(r) = dans(b, m, reste)? {
                    return Ok(Some(r));
                }
            }
            Instr::Tant(c, b) => {
                while valeur(c, m).ok_or(())? == Val::B(true) {
                    if let Some(r) = dans(b, m, reste)? {
                        return Ok(Some(r));
                    }
                }
            }
        }
    }
    Ok(None)
}

/// Le résultat de la recette, ou `None` (nombre trop grand, division par zéro, mauvais type, trop long).
pub fn executer(r: &Recette, args: &[Val]) -> Option<Val> {
    let bons = args.len() == r.params.len() && r.types().iter().zip(args).all(|(t, a)| matches!((t, a), (T::N, Val::N(_)) | (T::L, Val::L(_)) | (T::S, Val::S(_)) | (T::LS, Val::LS(_)) | (T::D, Val::D(_)) | (T::LD, Val::LD(_)) | (T::F, Val::F(_))));
    if !bons {
        return None;
    }
    let mut m: HashMap<String, Val> = r.params.iter().zip(args).map(|(p, x)| (p.to_string(), x.clone())).collect();
    let v = dans(&analyser(r.corps), &mut m, &mut 5_000_000).ok()??;
    // Un entier rendu par une fonction à virgule est un nombre à virgule ; une liste vide prend son type.
    Some(match (v, r.rend) {
        (Val::N(x), T::D) => Val::D(x as f64),
        (Val::L(x), T::LD) if x.is_empty() => Val::LD(Vec::new()),
        (v, _) => v,
    })
}

// ——— Traduire une recette ———

/// Ce que la traduction sait de la fonction : le langage, les listes faites dedans, le
/// type des entiers en Rust.
struct Vers<'a> {
    l: &'a str,
    /// TypeScript : écrit comme JavaScript, avec les types.
    ts: bool,
    /// Les listes faites dans la fonction (en C, une `Liste`, à libérer).
    faites: HashSet<String>,
    entier: &'a str,
    rend: T,
}

/// Ce qu'il faut en plus en C, quand le code s'en sert (dans cet ordre).
pub const AIDES_C: &[(&str, &str)] = &[
    ("Liste", "typedef struct {\n    long long *v;\n    int n;\n} Liste;\n\n"),
    ("ajouter(", "static void ajouter(Liste *l, long long x) {\n    l->v = realloc(l->v, (l->n + 1) * sizeof *l->v);\n    if (l->v == NULL) {\n        abort();\n    }\n    l->v[l->n] = x;\n    l->n = l->n + 1;\n}\n\n"),
    ("copier(", "static Liste copier(const long long *v, int n) {\n    Liste l = {NULL, 0};\n    for (int i = 0; i < n; i++) {\n        ajouter(&l, v[i]);\n    }\n    return l;\n}\n\n"),
    ("contient_valeur(", "static bool contient_valeur(const long long *v, int n, long long x) {\n    for (int i = 0; i < n; i++) {\n        if (v[i] == x) {\n            return true;\n        }\n    }\n    return false;\n}\n\n"),
    ("comparer", "static int comparer(const void *a, const void *b) {\n    long long x = *(const long long *)a, y = *(const long long *)b;\n    return (x > y) - (x < y);\n}\n\n"),
];

fn mot(x: &str, l: &str) -> String {
    if l == "php" { format!("${x}") } else { x.to_string() }
}

impl Vers<'_> {
    /// Le pointeur et la taille d'une liste, en C.
    fn c_liste(&self, v: &str) -> (String, String) {
        if self.faites.contains(v) { (format!("{v}.v"), format!("{v}.n")) } else { (v.to_string(), format!("{v}_taille")) }
    }

    fn expr(&self, x: &Expr, p: usize, droite: bool) -> String {
        let l = self.l;
        match x {
            Expr::N(k) => k.to_string(),
            // Jamais ici : les nombres à virgule passent par `typees`.
            Expr::D(s) => s.clone(),
            Expr::Vrai(v) if l == "python" => if *v { "True" } else { "False" }.into(),
            Expr::Vrai(v) => v.to_string(),
            Expr::Var(v) => mot(v, l),
            Expr::Texte(s) => format!("{s:?}"),
            Expr::Appel(f, a) => {
                let x = |i: usize| a.get(i).map_or(String::new(), |y| self.expr(y, 9, false));
                if l == "javascript" {
                    return match f.as_str() {
                        "isvowel" => format!("\"aeiouAEIOU\".includes({})", x(0)),
                        "words" => format!("{}.split(/\\s+/).filter(Boolean)", x(0)),
                        // JavaScript : la liste d'abord (« r.join(" ") ») ; avant le 09/12, écrit comme en Python.
                        "join" => format!("{}.join({})", x(0), x(1)),
                        "rev" => format!("[...{}].reverse().join(\"\")", x(0)),
                        "upper" => format!("{}.toUpperCase()", x(0)),
                        "lower" => format!("{}.toLowerCase()", x(0)),
                        "isupper" => format!("({0} !== {0}.toLowerCase() && {0} === {0}.toUpperCase())", x(0)),
                        "islower" => format!("({0} !== {0}.toUpperCase() && {0} === {0}.toLowerCase())", x(0)),
                        "isalpha" => format!("/^\\p{{L}}+$/u.test({})", x(0)),
                        "isdigit" => format!("/^[0-9]+$/.test({})", x(0)),
                        "isspace" => format!("/^\\s+$/.test({})", x(0)),
                        _ => format!("{}.{f}()", x(0)),
                    };
                }
                match f.as_str() {
                    "isvowel" => format!("{} in \"aeiouAEIOU\"", x(0)),
                    "words" => format!("{}.split()", x(0)),
                    "join" => format!("{}.join({})", x(1), a.first().map_or(String::new(), |y| self.expr(y, 0, false))),
                    "rev" => format!("{}[::-1]", x(0)),
                    _ => format!("{}.{f}()", x(0)),
                }
            }
            Expr::Vide => match l {
                "rust" => "Vec::new()".into(),
                "go" => "[]int{}".into(),
                "c" => "{NULL, 0}".into(),
                "csharp" => "new List<long>()".into(),
                _ => "[]".into(),
            },
            Expr::Copie(v) => match l {
                "python" => format!("list({v})"),
                "javascript" => format!("[...{v}]"),
                "php" => format!("${v}"),
                "rust" => format!("{v}.to_vec()"),
                "go" => format!("append([]int(nil), {v}...)"),
                "c" => {
                    let (a, n) = self.c_liste(v);
                    format!("copier({a}, {n})")
                }
                _ => format!("new List<long>({v})"),
            },
            Expr::Taille(v) => match l {
                "python" => format!("len({v})"),
                "javascript" => format!("{v}.length"),
                "php" => format!("count(${v})"),
                "rust" => format!("({v}.len() as {})", self.entier),
                "go" => format!("len({v})"),
                "c" => self.c_liste(v).1,
                _ => format!("{v}.Count"),
            },
            Expr::Case(v, i) => {
                let s = self.expr(i, 0, false);
                match l {
                    "rust" => match **i {
                        Expr::N(_) => format!("{v}[{s}]"),
                        Expr::Var(_) => format!("{v}[{s} as usize]"),
                        _ => format!("{v}[({s}) as usize]"),
                    },
                    "c" => format!("{}[{s}]", self.c_liste(v).0),
                    "csharp" => match **i {
                        Expr::N(_) => format!("{v}[{s}]"),
                        _ => format!("{v}[(int)({s})]"),
                    },
                    _ => format!("{}[{s}]", mot(v, l)),
                }
            }
            Expr::Dans(v, i) => {
                let s = self.expr(i, 0, false);
                match l {
                    "python" => format!("{s} in {v}"),
                    "javascript" => format!("{v}.includes({s})"),
                    "php" => format!("in_array({s}, ${v}, true)"),
                    "rust" => format!("{v}.contains(&{s})"),
                    "go" => format!("slices.Contains({v}, {s})"),
                    "c" => {
                        let (a, n) = self.c_liste(v);
                        format!("contient_valeur({a}, {n}, {s})")
                    }
                    _ => format!("{v}.Contains({s})"),
                }
            }
            Expr::Pas(y) => match (&**y, l) {
                (Expr::Dans(v, i), "python") => format!("{} not in {v}", self.expr(i, 0, false)),
                (_, "python") => format!("not {}", self.expr(y, 9, false)),
                _ => format!("!{}", self.expr(y, 9, false)),
            },
            Expr::Abs(x) => match l {
                "rust" => match **x {
                    Expr::Var(ref v) => format!("{v}.abs()"),
                    Expr::Case(..) => format!("{}.abs()", self.expr(x, 0, false)),
                    _ => format!("({}).abs()", self.expr(x, 0, false)),
                },
                "javascript" => format!("Math.abs({})", self.expr(x, 0, false)),
                "c" => format!("llabs({})", self.expr(x, 0, false)),
                "csharp" => format!("Math.Abs({})", self.expr(x, 0, false)),
                _ => format!("abs({})", self.expr(x, 0, false)),
            },
            // « 0 - 1 », « 0 - n » : l'opposé.
            Expr::Op("-", z, y) if matches!(**z, Expr::N(0)) && matches!(**y, Expr::Var(_) | Expr::N(_)) => format!("-{}", self.expr(y, 9, false)),
            Expr::Op("/", a, c) if l == "javascript" => format!("Math.floor({} / {})", self.expr(a, 4, false), self.expr(c, 4, true)),
            Expr::Op("/", a, c) if l == "php" => format!("intdiv({}, {})", self.expr(a, 0, false), self.expr(c, 0, false)),
            Expr::Op(op, a, c) => {
                let k = priorite(op);
                let signe = match (*op, l) {
                    ("&&", "python") => "and",
                    ("||", "python") => "or",
                    ("/", "python") => "//",
                    ("==", "javascript") => "===",
                    ("!=", "javascript") => "!==",
                    ("==", "php") => "===",
                    ("!=", "php") => "!==",
                    _ => op,
                };
                let s = format!("{} {signe} {}", self.expr(a, k, false), self.expr(c, k, true));
                // Des parenthèses si l'opération passe après celle qui l'entoure ; « et » dans « ou » : aussi, pour lire.
                if k < p || (k == p && droite) || (k == 1 && p == 0 && droite) { format!("({s})") } else { s }
            }
        }
    }

    fn bloc(&self, v: &[Instr], n: usize, connus: &mut HashSet<String>, compte: &HashMap<&str, usize>, o: &mut String) {
        let l = self.l;
        let py = l == "python";
        let fin = if py || l == "go" { "" } else { ";" };
        let pas = match l {
            "javascript" => "  ",
            "go" => "\t",
            _ => "    ",
        };
        let r = pas.repeat(n);
        for i in v {
            match i {
                Instr::Rend(x) => {
                    // En C, les listes faites dans la fonction sont rendues à la mémoire, sauf celle qu'on renvoie.
                    let mut a_rendre: Vec<&String> = if l == "c" { self.faites.iter().filter(|k| connus.contains(*k) && !matches!(x, Expr::Var(v) if v == *k)).collect() } else { Vec::new() };
                    a_rendre.sort();
                    if a_rendre.is_empty() {
                        *o += &format!("{r}return {}{fin}\n", self.expr(x, 0, false));
                        continue;
                    }
                    let simple = matches!(x, Expr::Var(_) | Expr::N(_) | Expr::Vrai(_));
                    if !simple {
                        *o += &format!("{r}{} resultat = {};\n", if self.rend == T::B { "bool" } else { "long long" }, self.expr(x, 0, false));
                    }
                    for k in a_rendre {
                        *o += &format!("{r}free({k}.v);\n");
                    }
                    *o += &format!("{r}return {};\n", if simple { self.expr(x, 0, false) } else { "resultat".into() });
                }
                Instr::Pose(k, x) => {
                    let neuf = connus.insert(k.clone());
                    let seul = compte.get(k.as_str()) == Some(&1);
                    let liste = self.faites.contains(k);
                    let mut nom = mot(k, l);
                    if l == "go" {
                        *o += &format!("{r}{nom} {} {}\n", if neuf { ":=" } else { "=" }, self.expr(x, 0, false));
                        continue;
                    }
                    if self.ts && neuf && matches!(x, Expr::Vide) {
                        nom = format!("{nom}: number[]");
                    }
                    let d = match (l, neuf) {
                        ("rust", true) => {
                            if matches!(x, Expr::Vide) {
                                nom = format!("{nom}: Vec<{}>", self.entier);
                            }
                            if seul { "let " } else { "let mut " }
                        }
                        ("javascript", true) => if seul || liste { "const " } else { "let " },
                        ("c", true) => if liste { "Liste " } else { "long long " },
                        ("csharp", true) => if liste { "List<long> " } else { "long " },
                        _ => "",
                    };
                    *o += &format!("{r}{d}{nom} = {}{fin}\n", self.expr(x, 0, false));
                }
                Instr::Ajoute(k, x) => {
                    let s = self.expr(x, 0, false);
                    *o += &match l {
                        "python" => format!("{r}{k}.append({s})\n"),
                        "php" => format!("{r}${k}[] = {s};\n"),
                        "c" => format!("{r}ajouter(&{k}, {s});\n"),
                        "go" => format!("{r}{k} = append({k}, {s})\n"),
                        "csharp" => format!("{r}{k}.Add({s});\n"),
                        _ => format!("{r}{k}.push({s});\n"),
                    };
                }
                Instr::Trie(k) => {
                    *o += &match l {
                        "python" => format!("{r}{k}.sort()\n"),
                        "javascript" => format!("{r}{k}.sort((a, b) => a - b);\n"),
                        "php" => format!("{r}sort(${k});\n"),
                        "rust" => format!("{r}{k}.sort();\n"),
                        "go" => format!("{r}slices.Sort({k})\n"),
                        "c" => format!("{r}if ({k}.n > 0) {{\n{r}    qsort({k}.v, {k}.n, sizeof *{k}.v, comparer);\n{r}}}\n"),
                        _ => format!("{r}{k}.Sort();\n"),
                    };
                }
                Instr::TriePar(..) => {}
                Instr::Pour(k, t, b) => {
                    *o += &match l {
                        "python" => format!("{r}for {k} in {t}:\n"),
                        "javascript" => format!("{r}for (const {k} of {t}) {{\n"),
                        "php" => format!("{r}foreach (${t} as ${k}) {{\n"),
                        "rust" => format!("{r}for &{k} in {t}.iter() {{\n"),
                        "go" => format!("{r}for _, {k} := range {t} {{\n"),
                        "c" => {
                            let (a, taille) = self.c_liste(t);
                            format!("{r}for (int i_{k} = 0; i_{k} < {taille}; i_{k}++) {{\n{r}    long long {k} = {a}[i_{k}];\n")
                        }
                        _ => format!("{r}foreach (long {k} in {t}) {{\n"),
                    };
                    let mut c = connus.clone();
                    c.insert(k.clone());
                    self.bloc(b, n + 1, &mut c, compte, o);
                    if !py {
                        *o += &format!("{r}}}\n");
                    }
                }
                Instr::Si(c, a, d) => {
                    let c = self.expr(c, 0, false);
                    *o += &match l {
                        "python" => format!("{r}if {c}:\n"),
                        "rust" | "go" => format!("{r}if {c} {{\n"),
                        _ => format!("{r}if ({c}) {{\n"),
                    };
                    self.bloc(a, n + 1, &mut connus.clone(), compte, o);
                    if !d.is_empty() {
                        *o += &if py { format!("{r}else:\n") } else { format!("{r}}} else {{\n") };
                        self.bloc(d, n + 1, &mut connus.clone(), compte, o);
                    }
                    if !py {
                        *o += &format!("{r}}}\n");
                    }
                }
                Instr::Tant(c, a) => {
                    let c = self.expr(c, 0, false);
                    *o += &match l {
                        "python" => format!("{r}while {c}:\n"),
                        "rust" => format!("{r}while {c} {{\n"),
                        "go" => format!("{r}for {c} {{\n"),
                        _ => format!("{r}while ({c}) {{\n"),
                    };
                    self.bloc(a, n + 1, &mut connus.clone(), compte, o);
                    if !py {
                        *o += &format!("{r}}}\n");
                    }
                }
            }
        }
    }
}

fn poses<'a>(v: &'a [Instr], c: &mut HashMap<&'a str, usize>, boucle: bool) {
    for i in v {
        match i {
            Instr::Pose(k, _) => *c.entry(k).or_default() += 1 + usize::from(boucle && c.contains_key(k.as_str())),
            Instr::Ajoute(k, _) | Instr::Trie(k) | Instr::TriePar(k, ..) => *c.entry(k).or_default() += 1,
            Instr::Si(_, a, d) => {
                poses(a, c, boucle);
                poses(d, c, boucle);
            }
            Instr::Tant(_, a) | Instr::Pour(_, _, a) => poses(a, c, true),
            Instr::Rend(_) => {}
        }
    }
}

fn renommer_nom(k: &mut String, t: &HashMap<String, String>) {
    if let Some(n) = t.get(k) {
        *k = n.clone();
    }
}

fn renommer_expr(x: &mut Expr, t: &HashMap<String, String>) {
    match x {
        Expr::Var(v) | Expr::Copie(v) | Expr::Taille(v) => renommer_nom(v, t),
        Expr::Case(v, x) | Expr::Dans(v, x) => {
            renommer_nom(v, t);
            renommer_expr(x, t);
        }
        Expr::Abs(x) | Expr::Pas(x) => renommer_expr(x, t),
        Expr::Op(_, a, c) => {
            renommer_expr(a, t);
            renommer_expr(c, t);
        }
        Expr::Appel(_, a) => a.iter_mut().for_each(|y| renommer_expr(y, t)),
        Expr::Texte(_) => {}
        Expr::N(_) | Expr::D(_) | Expr::Vrai(_) | Expr::Vide => {}
    }
}

fn renommer(v: &mut [Instr], t: &HashMap<String, String>) {
    for i in v {
        match i {
            Instr::Pose(k, x) | Instr::Ajoute(k, x) => {
                renommer_nom(k, t);
                renommer_expr(x, t);
            }
            Instr::Trie(k) | Instr::TriePar(k, ..) => renommer_nom(k, t),
            Instr::Pour(k, l, a) => {
                renommer_nom(k, t);
                renommer_nom(l, t);
                renommer(a, t);
            }
            Instr::Rend(x) => renommer_expr(x, t),
            Instr::Si(c, a, d) => {
                renommer_expr(c, t);
                renommer(a, t);
                renommer(d, t);
            }
            Instr::Tant(c, a) => {
                renommer_expr(c, t);
                renommer(a, t);
            }
        }
    }
}

/// Les variables de la fonction, et à part celles qui sont des listes.
fn locales(v: &[Instr], s: &mut HashSet<String>, listes: &mut HashSet<String>) {
    for i in v {
        match i {
            Instr::Pose(k, x) => {
                s.insert(k.clone());
                if matches!(x, Expr::Vide | Expr::Copie(_)) {
                    listes.insert(k.clone());
                }
            }
            Instr::Si(_, a, d) => {
                locales(a, s, listes);
                locales(d, s, listes);
            }
            Instr::Pour(k, _, a) => {
                s.insert(k.clone());
                locales(a, s, listes);
            }
            Instr::Tant(_, a) => locales(a, s, listes),
            Instr::Rend(_) | Instr::Ajoute(..) | Instr::Trie(_) | Instr::TriePar(..) => {}
        }
    }
}

/// La fonction en `langage`. `params` : le nom voulu de chaque paramètre de la recette, dans l'ordre de
/// la recette. `entete` : la ligne de signature de la demande, gardée telle quelle (sans son `{` ni son
/// `:` final) ; sinon elle est faite avec `nom`. `anglais` : la langue des remarques du code.
pub fn traduire(r: &Recette, langage: &str, nom: &str, params: &[String], entete: Option<&str>, anglais: bool) -> Option<String> {
    let ts = langage == "typescript";
    let l = if ts { "javascript" } else { langage };
    if params.len() != r.params.len() {
        return None;
    }
    // Bash et SQL s'écrivent trop autrement pour partager la suite (10/12).
    if matches!(l, "bash" | "sql") {
        return bash_sql::traduire(r, l, nom, params, anglais);
    }
    // Les nombres à virgule, les dates, les fiches : partout ; les textes : là où la suite ne sait pas les écrire (10/12).
    if typees::neuve(r) {
        return typees::traduire(r, langage, nom, params, entete, anglais);
    }
    let texte = r.corps.contains('"') || matches!(r.rend, T::S | T::LS) || r.types().iter().any(|t| matches!(t, T::S | T::LS)) || APPELS.iter().any(|(a, _)| r.corps.contains(&format!("{a}(")));
    if texte && l != "python" && l != "javascript" {
        return typees::traduire(r, langage, nom, params, entete, anglais);
    }
    let mut v = analyser(r.corps);
    // Les paramètres portent le nom voulu ; une variable de la recette qui a déjà ce nom en change.
    let mut t: HashMap<String, String> = r.params.iter().zip(params).map(|(a, c)| (a.to_string(), c.clone())).collect();
    let mut loc = HashSet::new();
    locales(&v, &mut loc, &mut HashSet::new());
    // Un nom déjà pris par la signature, ou par une fonction dont le code se sert (« len », « list »…).
    let pris = |k: &String| params.contains(k) || nom == k || entete.is_some_and(|e| mots_de(e).any(|m| m == k));
    for k in loc {
        if pris(&k) {
            t.insert(k.clone(), format!("{k}_local"));
        }
    }
    // Un paramètre qui cacherait une fonction utilisée par le code : se taire.
    if params.iter().any(|p| ["len", "list", "abs", "range", "copier", "ajouter", "comparer", "contient_valeur", "free", "Math"].contains(&p.as_str()) || p == nom) {
        return None;
    }
    renommer(&mut v, &t);
    let mut faites = HashSet::new();
    locales(&v, &mut HashSet::new(), &mut faites);
    let entier = if entete.is_some_and(|e| e.contains("isize")) { "isize" } else { "i64" };
    let vers = Vers { l, ts, faites, entier, rend: r.rend };
    let mut compte = HashMap::new();
    poses(&v, &mut compte, false);
    let types = r.types();
    let p = |n: &dyn Fn(&String) -> String, li: &dyn Fn(&String) -> String| params.iter().zip(&types).map(|(x, t)| if *t == T::L { li(x) } else { n(x) }).collect::<Vec<_>>().join(", ");
    let nu = |x: &String| x.clone();
    let rendu = |n: &'static str, b: &'static str, li: &'static str| match r.rend {
        T::N => n,
        T::B => b,
        T::L => li,
        T::S | T::LS | T::D | T::LD | T::F => n,
    };
    let tete = match (entete, l) {
        (Some(e), _) => e.trim_end().trim_end_matches(['{', ':']).trim_end().to_string(),
        (_, "python") => format!("def {nom}({})", p(&nu, &nu)),
        (_, "javascript") if ts => {
            let ty = |t: &T| match t {
                T::N | T::D | T::LD | T::F => "number",
                T::B => "boolean",
                T::L => "number[]",
                T::S => "string",
                T::LS => "string[]",
            };
            let ps: Vec<String> = params.iter().zip(&types).map(|(x, t)| format!("{x}: {}", ty(t))).collect();
            format!("function {nom}({}): {}", ps.join(", "), ty(&r.rend))
        }
        (_, "javascript") => format!("function {nom}({})", p(&nu, &nu)),
        (_, "go") => format!("func {nom}({}) {}", p(&|x| format!("{x} int"), &|x| format!("{x} []int")), rendu("int", "bool", "[]int")),
        (_, "php") => format!("function {nom}({})", p(&|x| format!("${x}"), &|x| format!("${x}"))),
        (_, "rust") => format!("fn {nom}({}) -> {}", p(&|x| format!("{x}: i64"), &|x| format!("{x}: &[i64]")), rendu("i64", "bool", "Vec<i64>")),
        (_, "c") => format!("{} {nom}({})", rendu("long long", "bool", "Liste"), p(&|x| format!("long long {x}"), &|x| format!("const long long *{x}, int {x}_taille"))),
        (_, "csharp") => format!("static {} {nom}({})", rendu("long", "bool", "List<long>"), p(&|x| format!("long {x}"), &|x| format!("List<long> {x}"))),
        _ => return None,
    };
    let mut o = String::new();
    let mut corps = String::new();
    let mut connus: HashSet<String> = params.iter().cloned().collect();
    vers.bloc(&v, 1, &mut connus, &compte, &mut corps);
    if l == "c" {
        let mut aides = String::new();
        let mut vu = format!("{tete}{corps}");
        for (m, a) in AIDES_C.iter().rev() {
            if vu.contains(m) {
                aides = format!("{a}{aides}");
                vu += a;
            }
        }
        let mut inc = String::new();
        if vu.contains("bool") {
            inc += "#include <stdbool.h>\n";
        }
        if vu.contains("llabs") || vu.contains("Liste") {
            inc += "#include <stdlib.h>\n";
        }
        o += &inc;
        if !inc.is_empty() {
            o.push('\n');
        }
        o += &aides;
    }
    if l == "python" && entete.is_some_and(|e| e.contains("List[")) {
        o += "from typing import List\n\n\n";
    }
    o += &if l == "python" { format!("{tete}:\n") } else { format!("{tete} {{\n") };
    let marge = match l {
        "javascript" => "  ",
        "go" => "\t",
        _ => "    ",
    };
    let remarque = if l == "python" { "#" } else { "//" };
    let dit = |fr: &str, en: &str| format!("{marge}{remarque} {}\n", if anglais { en } else { fr });
    if r.grand && l != "python" {
        let quoi = if l == "javascript" { "53" } else { "63" };
        o += &dit(&format!("Exact tant que le résultat reste sous 2^{quoi}."), &format!("Exact as long as the result stays below 2^{quoi}."));
    }
    if r.plein {
        o += &dit("La liste ne doit pas être vide.", "The list must not be empty.");
    }
    if ["kieme_plus_petit", "kieme_plus_grand"].contains(&r.nom) {
        o += &dit("Le rang va de 1 au nombre d'éléments de la liste.", "The rank goes from 1 to the number of elements in the list.");
    }
    o += &corps;
    if l != "python" {
        o += "}\n";
    }
    if l == "go" {
        if o.contains("abs(") {
            o += "\nfunc abs(x int) int {\n\tif x < 0 {\n\t\treturn -x\n\t}\n\treturn x\n}\n";
        }
        if o.contains("slices.") {
            o = format!("import \"slices\"\n\n{o}");
        }
    }
    Some(o)
}

/// Vrai si la demande est en anglais (les petits mots les plus fréquents ; à égalité, le français).
pub fn en_anglais(demande: &str) -> bool {
    let bas = demande.to_lowercase();
    let compte = |l: &[&str]| mots_de(&bas).filter(|m| l.contains(m)).count();
    compte(&["the", "of", "an", "to", "function", "that", "and", "is", "if", "given", "write", "find", "with", "from", "two", "numbers", "list"])
        > compte(&["le", "la", "les", "de", "des", "du", "d", "l", "un", "une", "qui", "fonction", "et", "est", "si", "dans", "en", "nombres", "liste", "écris"])
}

fn mots_de(s: &str) -> impl Iterator<Item = &str> {
    s.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|m| !m.is_empty())
}

// ——— Lire une demande ———

#[derive(Debug, Default, Clone)]
pub struct Demande {
    pub langage: String,
    pub signature: Option<Signature>,
    /// La description, sans « Write a function to… ».
    pub texte: String,
    pub exemples: Vec<(Vec<Val>, Val)>,
    /// Vrai : un exemple écrit une suite entre parenthèses, « (1, 2) » en Python (pas une liste).
    pub suites: bool,
    /// « Écris une fonction somme_pairs(liste) qui… » : le nom et les paramètres écrits dans la
    /// phrase, sans types (essai du 02/12 soir, session code).
    pub appel: Option<(String, Vec<String>)>,
    /// Seconde lecture de la description autour de la signature (« … f(n) so that it returns … »),
    /// essayée seulement si la première n'est pas comprise.
    pub autre: Option<String>,
}

/// « … fonction nom(a, b) qui … » : le nom collé à « ( » juste après « fonction », « function »,
/// « méthode » ou « method » (au plus 3 mots plus loin), et des paramètres qui sont des noms simples.
fn appel_dans_la_phrase(texte: &str) -> Option<(String, Vec<String>, usize, usize)> {
    let bas = texte.to_lowercase();
    for cle in ["fonction", "function", "méthode", "method"] {
        let Some(p) = bas.find(cle) else { continue };
        let apres = &texte[p + cle.len()..];
        let i = apres.find('(')?;
        let avant = &apres[..i];
        let mots: Vec<&str> = avant.split_whitespace().collect();
        let nom = mots.last()?.trim_matches('`').to_string();
        if mots.len() > 4 || nom.is_empty() || !nom.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') || nom.chars().next()?.is_ascii_digit() {
            return None;
        }
        let j = apres[i..].find(')')? + i;
        // « n: u64 », « nums: list » : le type écrit après « : » est laissé de côté.
        let params: Vec<String> = apres[i + 1..j].split(',').map(|x| x.split(':').next().unwrap_or("").trim().trim_start_matches('$').trim_matches('`').to_string()).filter(|x| !x.is_empty()).collect();
        if params.is_empty() || !params.iter().all(|x| x.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !x.chars().next().is_some_and(|c| c.is_ascii_digit())) {
            return None;
        }
        // « function def f(n): », « fonction fn f(n: u64) -> u64 » : le mot-clé et le type rendu partent aussi.
        let mut debut = p + cle.len() + avant.rfind(&nom).unwrap_or(0);
        for m in ["def ", "fn "] {
            if texte[..debut].ends_with(m) {
                debut -= m.len();
            }
        }
        let mut fin = p + cle.len() + j + 1;
        let reste = &texte[fin..];
        if let Some(r) = reste.trim_start().strip_prefix("->") {
            let r = r.trim_start();
            let t = r.find(|c: char| c.is_whitespace() || c == ':').unwrap_or(r.len());
            fin = texte.len() - r.len() + t;
        }
        if texte[fin..].starts_with(':') {
            fin += 1;
        }
        return Some((nom, params, debut, fin));
    }
    None
}

#[derive(Debug, Clone)]
pub struct Signature {
    pub nom: String,
    pub params: Vec<String>,
    /// Le type de chaque paramètre, s'il est écrit.
    pub types: Vec<Option<T>>,
    pub entete: String,
    /// Le type rendu, s'il est écrit.
    pub rend: Option<T>,
}

fn langage_dit(texte: &str) -> Option<&'static str> {
    let bas = texte.to_lowercase();
    if bas.contains("c#") {
        return Some("csharp");
    }
    let mots: Vec<&str> = bas.split(|c: char| !c.is_alphanumeric()).collect();
    [("python", "python"), ("typescript", "typescript"), ("ts", "typescript"), ("javascript", "javascript"), ("js", "javascript"), ("php", "php"), ("rust", "rust"), ("golang", "go"), ("bash", "bash"), ("shell", "bash"), ("sql", "sql"), ("postgresql", "sql"), ("postgres", "sql")]
        .iter()
        .find(|(m, _)| mots.contains(m))
        .map(|(_, l)| *l)
        .or_else(|| mots.windows(2).any(|w| (["en", "in", "fonction", "programme", "function", "program"].contains(&w[0]) && w[1] == "go") || (w[0] == "go" && ["function", "program", "func"].contains(&w[1]))).then_some("go"))
        .or_else(|| (bas.contains(" en c ") || bas.contains(" in c ") || bas.contains("fonction c ") || bas.trim_end_matches('.').ends_with(" en c") || bas.trim_end_matches('.').ends_with(" in c")).then_some("c"))
}

/// Le type écrit, s'il est de ceux que les recettes connaissent.
fn type_ecrit(t: &str, l: &str) -> Option<T> {
    let t = t.trim();
    let (n, b, li): (&[&str], &[&str], &[&str]) = match l {
        "rust" => (&["isize", "i64"], &["bool"], &["Vec<isize>", "Vec<i64>", "&Vec<isize>", "&Vec<i64>", "&[isize]", "&[i64]"]),
        "php" => (&["int"], &["bool"], &["array"]),
        _ => (&["int"], &["bool"], &["list", "List", "List[int]", "list[int]"]),
    };
    if n.contains(&t) {
        Some(T::N)
    } else if b.contains(&t) {
        Some(T::B)
    } else if li.contains(&t) {
        Some(T::L)
    } else {
        None
    }
}

/// La signature d'une ligne : `def f(n):`, `fn f(n: isize) -> bool {`, `function f(n){`, `function f($n) {`.
fn signature(ligne: &str) -> Option<(String, Option<Signature>)> {
    let s = ligne.trim();
    let (l, reste) = if let Some(r) = s.strip_prefix("def ") {
        ("python", r)
    } else if let Some(r) = s.strip_prefix("pub fn ").or_else(|| s.strip_prefix("fn ")) {
        ("rust", r)
    } else if let Some(r) = s.strip_prefix("function ") {
        (if r.contains("($") || r.contains(" $") { "php" } else { "javascript" }, r)
    } else {
        return None;
    };
    if !s.ends_with([':', '{']) {
        return None;
    }
    let lu = || -> Option<Signature> {
        let (nom, r) = reste.split_once('(')?;
        let (dedans, apres) = r.split_once(')')?;
        let (mut params, mut types) = (Vec::new(), Vec::new());
        for p in dedans.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            let (nom, t) = match l {
                "php" => {
                    let (t, n) = p.split_once('$')?;
                    (n.trim(), Some(t.trim()).filter(|t| !t.is_empty()))
                }
                _ => match p.split_once(':') {
                    Some((n, t)) => (n.trim(), Some(t)),
                    None if l == "rust" => return None,
                    None => (p, None),
                },
            };
            if nom.is_empty() || !nom.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                return None;
            }
            params.push(nom.to_string());
            types.push(match t {
                Some(t) => Some(type_ecrit(t, l)?),
                None => None,
            });
        }
        let rend = apres.trim().trim_start_matches("->").trim_start_matches(':').trim_end_matches(['{', ':']).trim();
        let rend = match rend {
            "" if l == "rust" => return None,
            "" => None,
            t => Some(type_ecrit(t, l)?),
        };
        // Deux sortes d'entiers dans la même signature : les recettes n'en connaissent qu'une.
        if l == "rust" && s.contains("isize") && s.contains("i64") {
            return None;
        }
        Some(Signature { nom: nom.trim().to_string(), params, types, entete: s.to_string(), rend })
    };
    Some((l.to_string(), lu()))
}

/// Les morceaux d'un texte séparés par des virgules, hors des parenthèses et des crochets.
fn morceaux(s: &str) -> Vec<&str> {
    let (mut v, mut n, mut d) = (Vec::new(), 0, 0);
    // Les virgules et parenthèses dans un texte entre guillemets ne comptent pas (09/12).
    let (mut guillemet, mut echappe) = (None::<char>, false);
    for (i, c) in s.char_indices() {
        if let Some(q) = guillemet {
            if echappe {
                echappe = false;
            } else if c == '\\' {
                echappe = true;
            } else if c == q {
                guillemet = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => guillemet = Some(c),
            '(' | '[' => n += 1,
            ')' | ']' => n -= 1,
            ',' if n == 0 => {
                v.push(&s[d..i]);
                d = i + 1;
            }
            _ => {}
        }
    }
    v.push(&s[d..]);
    v
}

/// Un texte entre guillemets (« "abc" », « 'abc' ») : son contenu, avec les échappements les plus courants.
fn lire_texte(x: &str) -> Option<String> {
    let q = x.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let dedans = x.strip_prefix(q)?.strip_suffix(q)?;
    let (mut o, mut echappe) = (String::new(), false);
    for c in dedans.chars() {
        if echappe {
            o.push(match c {
                'n' => '\n',
                't' => '\t',
                c => c,
            });
            echappe = false;
        } else if c == '\\' {
            echappe = true;
        } else if c == q {
            // « 'a' + 'b' » : deux textes, pas un.
            return None;
        } else {
            o.push(c);
        }
    }
    (!echappe).then_some(o)
}

/// Une valeur écrite : un entier, vrai ou faux, une liste d'entiers, un texte ou une liste de textes (09/12 : les
/// textes n'étaient pas lus, les recettes de texte ne pouvaient pas être vérifiées sur les exemples).
/// `suites` : une « (1, 2) » vue.
fn lire_val(s: &str, suites: &mut bool) -> Option<Val> {
    let mut x = s.trim().trim_end_matches(';').trim();
    if !x.ends_with(['"', '\'']) {
        x = x.trim_end_matches('.').trim();
    }
    // « assert(f(2) == 4) » : la parenthèse de trop.
    while x.ends_with(')') && x.matches(')').count() > x.matches('(').count() {
        x = x[..x.len() - 1].trim();
    }
    if let Some(t) = lire_texte(x) {
        return Some(Val::S(t));
    }
    // « ("program python") » : un texte entre parenthèses, pas une suite.
    if let Some(t) = x.strip_prefix('(').and_then(|r| r.strip_suffix(')')).and_then(|r| lire_texte(r.trim())) {
        return Some(Val::S(t));
    }
    if let Some(r) = x.strip_prefix('[').and_then(|r| r.strip_suffix(']'))
        && r.trim_start().starts_with(['"', '\''])
    {
        return morceaux(r.trim().trim_end_matches(',')).into_iter().map(|y| lire_texte(y.trim())).collect::<Option<Vec<String>>>().map(Val::LS);
    }
    match x {
        "True" | "true" => return Some(Val::B(true)),
        "False" | "false" => return Some(Val::B(false)),
        _ => {}
    }
    if let Ok(n) = x.parse() {
        return Some(Val::N(n));
    }
    let dedans = if let Some(r) = x.strip_prefix("vec![").or_else(|| x.strip_prefix("&[")).or_else(|| x.strip_prefix('[')) {
        r.strip_suffix(']')?
    } else if let Some(r) = x.strip_prefix("array(") {
        r.strip_suffix(')')?
    } else {
        let r = x.strip_prefix('(')?.strip_suffix(')')?;
        *suites = true;
        r
    };
    let dedans = dedans.trim().trim_end_matches(',');
    if dedans.is_empty() {
        return Some(Val::L(Vec::new()));
    }
    dedans.split(',').map(|y| y.trim().parse().ok()).collect::<Option<Vec<i128>>>().map(Val::L)
}

/// Les arguments (illisibles : `None`) et la suite d'un appel `nom([1, 2], 3) …` dans une ligne.
fn lire_appel<'a>(ligne: &'a str, nom: &str, suites: &mut bool) -> Option<(Option<Vec<Val>>, &'a str)> {
    let d = ligne.find(&format!("{nom}("))?;
    let r = &ligne[d + nom.len() + 1..];
    let mut n = 1;
    let (mut guillemet, mut echappe) = (None::<char>, false);
    let f = r.char_indices().find(|(_, c)| {
        // Une parenthèse dans un texte (« f("a)b") ») ne ferme rien (09/12).
        if let Some(q) = guillemet {
            if echappe {
                echappe = false;
            } else if *c == '\\' {
                echappe = true;
            } else if *c == q {
                guillemet = None;
            }
            return false;
        }
        match c {
            '"' | '\'' => guillemet = Some(*c),
            '(' => n += 1,
            ')' => n -= 1,
            _ => {}
        }
        n == 0
    })?.0;
    let a = &r[..f];
    let args = if a.trim().is_empty() { Some(Vec::new()) } else { morceaux(a).into_iter().map(|x| lire_val(x, suites)).collect() };
    Some((args, &r[f + 1..]))
}

/// La description sans sa tournure d'ouverture : « Write a Python function to find … » → « find … ».
pub fn noyau(texte: &str) -> String {
    let texte = &texte.replace('’', "'");
    let mots: Vec<&str> = texte.split_whitespace().collect();
    let net = |m: &str| m.to_lowercase().trim_matches(|c: char| !c.is_alphanumeric() && c != '#' && c != '\'').to_string();
    let ouvre = mots.iter().take(3).any(|m| ["write", "create", "code", "give", "make", "implement", "define", "écris", "écrire", "crée", "fais", "donne-moi", "programme", "program", "programs", "fonction", "function"].contains(&net(m).as_str()));
    let pos = mots.iter().take(9).position(|m| ["function", "fonction", "method"].contains(&net(m).as_str()));
    // « Write a Java function… », « une fonction récursive… » : un mot inconnu devant reste dans la
    // description, et fait taire le JEPA.
    const AVANT: &[&str] = &["write", "create", "code", "give", "make", "implement", "define", "a", "an", "the", "me", "to", "simple", "small", "python", "javascript", "js", "php", "rust", "c", "c#", "bash", "shell", "sql", "postgresql", "typescript", "ts", "go", "golang", "in", "en", "moi", "un", "une", "petite", "écris", "écrire", "crée", "fais", "donne", "donne-moi", "programme", "program", "programs", "fonction", "function", "method", "i", "need", "please", "j'ai", "besoin", "d'une"];
    let connus = |k: usize| mots[..k].iter().all(|m| AVANT.contains(&net(m).as_str()));
    let mut d = match pos {
        Some(k) if ouvre && connus(k) => k + 1,
        _ => 0,
    };
    let langues = ["python", "javascript", "js", "php", "rust", "c", "c#", "bash", "shell", "sql", "postgresql", "typescript", "ts", "go", "golang"];
    if d > 0 {
        while d < mots.len() {
            let m = net(mots[d]);
            let suivant = mots.get(d + 1).map(|x| net(x)).unwrap_or_default();
            // « a function to go through a list » : « go » y est un verbe.
            let verbe = m == "go" && net(mots[d - 1]) == "to";
            if langues.contains(&m.as_str()) && !verbe || ["to", "that", "which", "qui", "pour"].contains(&m.as_str()) {
                d += 1;
            } else if ["in", "en"].contains(&m.as_str()) && langues.contains(&suivant.as_str()) {
                d += 2;
            } else {
                break;
            }
        }
    }
    // Les autres débuts (« Bonjour, j'ai besoin d'une fonction qui… », « Can you code me… ») : le plus long début
    // fait seulement de ces mots, s'il parle d'une fonction, de code ou d'un langage. Un mot inconnu y reste.
    if d == 0 {
        const DEBUT: &[&str] = &["bonjour", "bonsoir", "salut", "coucou", "hello", "hi", "hey", "svp", "stp", "s'il", "te", "vous", "plaît", "plait", "please", "merci", "peux-tu", "pourrais-tu", "peux", "tu", "pourrais", "pouvez-vous", "pourriez-vous", "can", "could", "would", "you", "help", "i", "i'd", "i'm", "like", "want", "need", "looking", "for", "je", "j'ai", "j'aurais", "veux", "voudrais", "aimerais", "cherche", "il", "me", "m'", "nous", "us", "faut", "faudrait", "besoin", "avoir", "faire", "fais", "fais-moi", "fait", "faites", "faites-moi", "écris", "écrire", "écris-moi", "écrivez", "écrivez-moi", "m'écrire", "coder", "code", "code-moi", "programme", "program", "programs", "programme-moi", "programmer", "crée", "créer", "crée-moi", "créez", "génère", "génère-moi", "prépare", "propose", "propose-moi", "donne", "donne-moi", "donner", "write", "create", "make", "build", "generate", "give", "show", "implement", "define", "un", "une", "d'un", "d'une", "de", "a", "an", "the", "la", "le", "du", "petite", "petit", "simple", "courte", "small", "short", "little", "quick", "fonction", "function", "func", "method", "méthode", "bout", "piece", "of", "some", "python", "javascript", "js", "php", "rust", "c", "c#", "bash", "shell", "sql", "postgresql", "typescript", "ts", "go", "golang", "en", "in", "with", "avec", "moi", "qui", "that", "which", "pour", "to"];
        const MARQUES: &[&str] = &["fonction", "function", "func", "method", "méthode", "code", "coder", "code-moi", "python", "javascript", "js", "php", "rust", "c#", "bash", "shell", "sql", "postgresql", "typescript", "ts", "go", "golang"];
        let mut k = mots.iter().position(|m| !DEBUT.contains(&net(m).as_str())).unwrap_or(mots.len());
        if mots[..k].iter().any(|m| MARQUES.contains(&net(m).as_str())) {
            // « … the sum of », « la somme » : l'article appartient à la description.
            while k > 0 && ["a", "an", "the", "la", "le", "un", "une", "de", "du", "of"].contains(&net(mots[k - 1]).as_str()) {
                k -= 1;
            }
            d = k;
        }
    }
    // « qui me renvoie », « that should return », « qui doit calculer ».
    while d > 0 && d < mots.len() && ["me", "nous", "doit", "devrait", "va", "should", "will", "must", "can", "puisse", "peut", "permet", "permette"].contains(&net(mots[d]).as_str()) {
        d += 1;
        if d < mots.len() && net(mots[d]) == "de" {
            d += 1;
        }
    }
    let mut f = mots.len();
    // « … en Rust, s'il te plaît. Merci ! » à la fin.
    loop {
        if f > d && net(mots[f - 1]).is_empty() {
            f -= 1;
        } else if f >= d + 2 && ["en", "in"].contains(&net(mots[f - 2]).as_str()) && langues.contains(&net(mots[f - 1]).as_str()) {
            f -= 2;
        } else if f > d && ["svp", "stp", "please", "merci", "thanks", "thx"].contains(&net(mots[f - 1]).as_str()) {
            f -= 1;
        } else if f >= d + 2 && net(mots[f - 2]) == "thank" && net(mots[f - 1]) == "you" {
            f -= 2;
        } else if f >= d + 3 && net(mots[f - 3]) == "s'il" && ["te", "vous"].contains(&net(mots[f - 2]).as_str()) && ["plaît", "plait"].contains(&net(mots[f - 1]).as_str()) {
            f -= 3;
        } else {
            break;
        }
    }
    mots[d..f].join(" ").trim_end_matches(['.', ' ', ':', '?', '!', ',', ';']).to_string()
}

/// `None` : pas une demande de fonction, ou une demande que cette famille ne sait pas faire (types
/// autres que des entiers, plusieurs fonctions, exemple illisible).
pub fn lire(demande: &str) -> Option<Demande> {
    lire_avec(demande, false)
}

/// `large` : pour une hypothèse, une signature illisible ou en trop et un exemple illisible sont passés.
pub fn lire_avec(demande: &str, large: bool) -> Option<Demande> {
    let mut sig: Option<(String, Signature)> = None;
    for l in demande.lines() {
        match signature(l) {
            None => {}
            Some((_, None)) if large => {}
            Some((_, None)) => return None,
            Some((_, Some(_))) if sig.is_some() && large => {}
            Some((_, Some(_))) if sig.is_some() => return None,
            Some((l, Some(s))) => sig = Some((l, s)),
        }
    }
    let mut d = Demande::default();
    let mut texte: Vec<String> = Vec::new();
    let lignes: Vec<String> = demande
        .lines()
        .map(|l| {
            let mut s = l.trim();
            for m in ["\"\"\"", "'''"] {
                s = s.trim_start_matches(m).trim_end_matches(m);
            }
            if sig.is_some() {
                s = s.trim_start_matches(['/', '*', '#']).trim_end_matches("*/");
            }
            s.trim().to_string()
        })
        .collect();
    let nom = sig.as_ref().map(|s| s.1.nom.clone());
    let mut i = 0;
    while i < lignes.len() {
        // « f ([1, 2]) » : l'espace avant la parenthèse ne compte pas (09/12).
        let colle = nom.as_ref().map(|n| lignes[i].replace(&format!("{n} ("), &format!("{n}(")));
        let l = colle.as_ref().unwrap_or(&lignes[i]);
        i += 1;
        if l.is_empty() || l.starts_with("<?php") || l.starts_with("from typing import") || l.contains("```") || signature(l).is_some() {
            continue;
        }
        if let Some(n) = &nom
            && l.contains(&format!("{n}("))
        {
            let Some((args, suite)) = lire_appel(l, n, &mut d.suites) else {
                if large {
                    continue;
                }
                return None;
            };
            let mut suite = suite.trim().to_string();
            for m in ["===", "==", "=>", "->", "➞", "should return", "returns", "="] {
                if let Some(r) = suite.strip_prefix(m) {
                    suite = r.trim().to_string();
                    break;
                }
            }
            if suite.trim_end_matches(';').is_empty() {
                suite = lignes.get(i).cloned().unwrap_or_default();
                i += 1;
            }
            match (lire_val(&suite, &mut d.suites), args) {
                (Some(v), Some(a)) => d.exemples.push((a, v)),
                _ if large => {}
                _ => return None,
            }
            continue;
        }
        let bas = l.to_lowercase();
        if ["example:", "examples:", "for example:", "example", "examples", "exemple :", "exemples :"].contains(&bas.as_str()) {
            continue;
        }
        texte.push(l.clone());
    }
    let texte = texte.join(" ");
    match sig {
        Some((l, s)) => {
            d.langage = l;
            d.signature = Some(s);
        }
        None => {
            let bas = texte.to_lowercase();
            // « Du code Rust qui… » : un langage ou du code suffit ; le reste de la demande doit être compris en entier.
            let mots: Vec<&str> = mots_de(&bas).collect();
            let code = langage_dit(&texte).is_some() || ["code", "coder", "func", "method", "méthode"].iter().any(|m| mots.contains(m));
            if !large && !bas.contains("fonction") && !bas.contains("function") && !code {
                return None;
            }
            d.langage = langage_dit(&texte).unwrap_or("python").into();
        }
    }
    // La signature écrite dans la phrase : retirée du texte (le JEPA lit la description).
    // « une fonction `f(x)` qui… » : les accents graves autour du code ne sont pas des mots.
    let mut texte = if d.signature.is_none() { texte.replace('`', "") } else { texte };
    if d.signature.is_none()
        && let Some((nom, params, a, b)) = appel_dans_la_phrase(&texte)
    {
        // La description est ce qui suit la signature (« … f(n) qui renvoie … ») ; si rien ne suit
        // (« Return … Function name: f(n). »), ce qui la précède, sans « Function name: ».
        let apres = texte[b..].trim().trim_start_matches([':', '-', ',']).trim();
        let mut apres = apres.to_string();
        for m in ["so that it ", "such that it "] {
            if let Some(r) = apres.strip_prefix(m) {
                apres = r.to_string();
            }
        }
        if let Some(r) = apres.strip_prefix("returning ") {
            apres = format!("returns {r}");
        }
        let avant = texte[..a].trim().trim_end_matches(':').trim();
        let mut avant = avant.to_string();
        for m in ["Function name", "function name", "Nom de la fonction", "nom de la fonction"] {
            if let Some(r) = avant.strip_suffix(m) {
                avant = r.trim().trim_end_matches('.').to_string();
            }
        }
        let autre = if apres.split_whitespace().filter(|m| m.chars().any(char::is_alphanumeric)).count() >= 2 { Some(apres) } else if avant.split_whitespace().count() >= 3 { Some(avant) } else { None };
        d.autre = autre.map(|t| noyau(&t.split_whitespace().collect::<Vec<_>>().join(" ")));
        texte = format!("{}{}", &texte[..a], &texte[b..]).split_whitespace().collect::<Vec<_>>().join(" ");
        d.appel = Some((nom, params));
    }
    d.texte = noyau(&texte);
    if large && d.texte.is_empty() {
        d.texte = demande.split_whitespace().collect::<Vec<_>>().join(" ");
        if d.langage.is_empty() {
            d.langage = "python".into();
        }
    }
    (!d.texte.is_empty()).then_some(d)
}

// ——— Comprendre et répondre ———

#[derive(Clone, Copy, Debug)]
pub struct Seuils {
    pub case: f32,
    pub mots_connus: bool,
    /// Vrai : une demande à signature sans exemple fait taire le JEPA (allumé le 01/12, accord de Tony).
    pub exemple_exige: bool,
    /// Vrai : une signature écrite dans la phrase (« fonction f(liste) qui… ») est suivie, pour un
    /// seul paramètre (essai du 02/12 soir).
    pub appel_permis: bool,
}

pub const SEUILS: Seuils = Seuils { case: 0.9, mots_connus: true, exemple_exige: true, appel_permis: true };

/// La recette lue dans une description, si les deux lectures sont d'accord et sûres.
pub fn comprendre(j: &JepaCode, texte: &str, s: Seuils) -> Option<(&'static Recette, f32)> {
    let jt = jc::jetons(texte);
    if s.mots_connus && jt.iter().any(|x| matches!(x, Jeton::Mot(m) if !j.vocabulaire.contains(&m.to_lowercase()))) {
        return None;
    }
    // Un nombre écrit en chiffres : seulement le 1 de « de 1 à n », le 2 d'une puissance de 2.
    for x in &jt {
        match x {
            Jeton::Nombre(_) | Jeton::Mot(_) | Jeton::Signe(_) => {}
            Jeton::Texte(_) => return None,
        }
    }
    let meilleur = |p: &[f32]| p.iter().copied().enumerate().max_by(|a, c| a.1.total_cmp(&c.1)).unwrap_or((0, 0.0));
    let (k, x) = meilleur(&j.tetes[0].probas(&jc::traits_demande(&jt)));
    let enc = j.encodeur.as_ref()?;
    let (ke, xe) = meilleur(&enc.probas(0, &enc.lire(&jc::lire_pour_encodeur(&jt)).z));
    let nom = j.tetes[0].classes.get(k)?;
    if enc.tetes[0].0.get(ke) != Some(nom) || x.min(xe) < s.case {
        return None;
    }
    let r = recette(nom)?;
    // Garder, c'est le contraire d'enlever : « drop the even elements », « supprimer les négatifs » inversent le
    // filtre ; « ajouté à lui-même deux fois » peut être le double ou le triple. Rien plutôt qu'un sens inversé.
    let bas = texte.to_lowercase();
    let mots: Vec<&str> = bas.split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).collect();
    let a = |l: &[&str]| mots.iter().any(|m| l.contains(m));
    if r.nom.starts_with("garder_") && a(&["drop", "drops", "remove", "removes", "removing", "removed", "delete", "deletes", "discard", "exclude", "excluding", "except", "without", "supprime", "supprimer", "enlève", "enlever", "retire", "retirer", "sauf", "sans", "élimine", "éliminer", "zero", "zéro", "nuls", "nul"]) {
        return None;
    }
    // « at least one divisor of n is a prime » : ce n'est pas « n est premier ».
    if r.nom.starts_with("est_") && a(&["divisor", "divisors", "diviseur", "diviseurs", "factor", "factors", "facteur", "facteurs"]) {
        return None;
    }
    if (bas.contains("itself") || bas.contains("lui-même") || bas.contains("lui même")) && a(&["twice", "fois"]) {
        return None;
    }
    // Chaque mot de la description doit avoir été appris avec cette fonction-là (« reverse the bits » ne
    // doit pas passer pour « reverse the digits »).
    if s.mots_connus && jt.iter().any(|x| matches!(x, Jeton::Mot(m) if !j.vocabulaire.contains(&format!("\u{2}{nom}\t{}", m.to_lowercase())))) {
        return None;
    }
    for x in &jt {
        if let Jeton::Nombre(n) = x {
            let permis: &[u64] = match r.nom {
                "est_puissance_de_deux" => &[2],
                "somme_jusqua" | "somme_carres_jusqua" | "somme_cubes_jusqua" => &[1],
                "nombre_bits_un" => &[1],
                "entiers_jusqua" | "nombre_manquant" | "ajouter_un" => &[1],
                _ => &[],
            };
            if !permis.contains(n) {
                return None;
            }
        }
    }
    Some((r, x.min(xe)))
}

/// L'ordre des paramètres de la signature pour ceux de la recette (un paramètre de la signature peut
/// être en trop : la taille de la liste, si tous les exemples le confirment). `None` : aucun ordre sûr.
fn ordre(r: &Recette, g: &Signature, d: &Demande) -> Option<Vec<usize>> {
    let types = r.types();
    let mut choix: Vec<Vec<usize>> = Vec::new();
    let n = types.len();
    if g.params.len() == n {
        choix.push((0..n).collect());
        if n == 2 && types[0] != types[1] {
            choix.push(vec![1, 0]);
        }
    } else if g.params.len() == n + 1 && types[0] == T::L && d.exemples.len() >= 2 {
        for j in 0..=n {
            let taille = d.exemples.iter().all(|(a, _)| {
                let l = a.iter().find_map(|x| if let Val::L(l) = x { Some(l.len() as i128) } else { None });
                a.len() == n + 1 && l.is_some_and(|l| a[j] == Val::N(l))
            });
            if taille {
                let reste: Vec<usize> = (0..=n).filter(|k| *k != j).collect();
                choix.push(reste.clone());
                if n == 2 && types[0] != types[1] {
                    choix.push(vec![reste[1], reste[0]]);
                }
            }
        }
    }
    choix.retain(|o| o.iter().zip(&types).all(|(k, t)| g.types[*k].is_none_or(|x| x == *t)));
    choix.retain(|o| {
        d.exemples.iter().all(|(a, v)| {
            let args: Option<Vec<Val>> = o.iter().map(|k| a.get(*k).cloned()).collect();
            a.len() == g.params.len() && args.and_then(|a| executer(r, &a)).as_ref() == Some(v)
        })
    });
    // Une liste et un nombre, sans type écrit ni exemple : lequel vient d'abord ?
    if choix.len() == 1 { choix.pop() } else { None }
}

/// Une signature dont les types ne sont pas tous écrits, sans un seul exemple, ne dit pas sur quoi la
/// fonction travaille : rien ne permettrait de vérifier la réponse.
fn verifiable(g: &Signature, d: &Demande) -> bool {
    !d.exemples.is_empty() || g.types.iter().all(Option::is_some)
}

/// La fonction demandée : (langage, code), ou `None` si le JEPA n'est pas sûr.
pub fn ecrire_avec(j: &JepaCode, demande: &str, s: Seuils) -> Option<(String, String)> {
    let d = lire(demande)?;
    // Sinon, les noms des paramètres inconnus du JEPA (« nums », « lst ») sont retirés de la description.
    let sans_params = || {
        let (_, params) = d.appel.as_ref()?;
        let t: Vec<&str> = d
            .texte
            .split_whitespace()
            .filter(|m| {
                let m = m.trim_matches(|c: char| !c.is_alphanumeric() && c != '_');
                !(params.iter().any(|p| p == m) && !j.vocabulaire.contains(&m.to_lowercase()))
            })
            .collect();
        comprendre(j, &t.join(" "), s)
    };
    let (r, _) = comprendre(j, &d.texte, s).or_else(sans_params).or_else(|| comprendre(j, d.autre.as_deref()?, s))?;
    rendre(r, demande, &d, s)
}

/// La recette comprise, contrôlée contre la demande (types, exemples, ordre des paramètres), puis écrite.
fn rendre(r: &Recette, demande: &str, d: &Demande, s: Seuils) -> Option<(String, String)> {
    if r.exemple && d.exemples.is_empty() {
        return None;
    }
    // Une suite de Python (entre parenthèses) n'est pas une liste : rien qui en renverrait une.
    if r.rend == T::L && (d.suites || mots_de(&d.texte.to_lowercase()).any(|m| ["tuple", "tuples"].contains(&m))) {
        return None;
    }
    let (nom, params, entete) = match &d.signature {
        Some(g) => {
            if g.rend.is_some_and(|t| t != r.rend) {
                return None;
            }
            if !verifiable(g, d) || (s.exemple_exige && d.exemples.is_empty()) {
                return None;
            }
            // Les exemples de la demande sont exécutés : tous justes, ou rien.
            let o = ordre(r, g, d)?;
            (g.nom.clone(), o.iter().map(|k| g.params[*k].clone()).collect::<Vec<_>>(), Some(g.entete.clone()))
        }
        None => {
            let (n, p) = noms(r, en_anglais(demande));
            match &d.appel {
                // Le nom et les paramètres de la phrase : un seul paramètre (pas d'ordre à deviner),
                // et la même arité que la recette ; sinon rien.
                Some((nom, params)) => {
                    // Deux paramètres : seulement si l'ordre ne change rien au résultat.
                    let symetrique = ["addition", "produit", "pgcd", "ppcm", "plus_grand_de_deux", "plus_petit_de_deux", "ecart", "sont_egaux", "premiers_entre_eux"].contains(&r.nom);
                    if !s.appel_permis || params.len() != p.len() || !(p.len() == 1 || (p.len() == 2 && symetrique)) {
                        return None;
                    }
                    (nom.clone(), params.clone(), None)
                }
                None => (n, p, None),
            }
        }
    };
    let code = traduire(r, &d.langage, &nom, &params, entete.as_deref(), en_anglais(demande)).map(|c| nuances_texte(garde_vide(c, demande, &params), demande, &params))?;
    Some((d.langage.clone(), code))
}

fn charge() -> Option<&'static JepaCode> {
    static C: std::sync::OnceLock<Option<JepaCode>> = std::sync::OnceLock::new();
    C.get_or_init(|| JepaCode::depuis_octets(&crate::poids_livre("jepa-code-fonctions.bin")?)).as_ref()
}

/// La fonction demandée, avec les poids livrés : (langage, code), ou `None`.
pub fn repondre(demande: &str) -> Option<(String, String)> {
    // Lue d'abord : les poids (≈ 37 Mo) ne sont chargés que pour une vraie demande de fonction.
    let d = lire(demande)?;
    // Une fonction à compléter dont une recette ou un assemblage passe les exemples (ou que la description nomme) :
    // elle passe devant tout le reste (tour 3, 09/12 : MBPP train de 13 à 20 %).
    if let Some(x) = crate::lire_code::completer::code_verifie(demande) {
        return Some(x);
    }
    // Le nom demandé est exactement celui d'une recette (« compter_voyelles », « factorial ») : elle passe devant.
    let nom_dit = d.signature.as_ref().map(|g| (g.nom.clone(), g.params.len())).or_else(|| d.appel.as_ref().map(|a| (a.0.clone(), a.1.len())));
    if let Some((n, k)) = nom_dit {
        if RECETTES.iter().any(|r| r.params.len() == k && ressemblance_noms(&n, r) >= 0.99) {
            if let Some(x) = hypothese(demande) {
                return Some(x);
            }
        }
    }
    // Les montants, les dates, les contrôles et les fiches : les programmes que Pioupiou a trouvés lui-même (10/12).
    if let Some(x) = metier(demande) {
        return Some(x);
    }
    // Une recette écrite à la main d'abord, sinon un algorithme assemblé.
    ecrire_avec(charge()?, demande, SEUILS).or_else(|| combiner::repondre(demande)).or_else(|| if demande_de_fonction(demande) { hypothese(demande) } else { None })
}

#[cfg(test)]
mod essais {
    use super::*;

    fn li(v: &[i128]) -> Val {
        Val::L(v.to_vec())
    }

    #[test]
    fn lit_les_textes_des_exemples() {
        let mut s = false;
        assert_eq!(lire_val("\"bonjour, toi\"", &mut s), Some(Val::S("bonjour, toi".into())));
        assert_eq!(lire_val("('mot')", &mut s), Some(Val::S("mot".into())));
        assert_eq!(lire_val("['a', \"b,c\"]", &mut s), Some(Val::LS(vec!["a".into(), "b,c".into()])));
        assert_eq!(lire_val("'it\\'s'", &mut s), Some(Val::S("it's".into())));
        assert_eq!(lire_val("'a' + 'b'", &mut s), None);
        assert_eq!(lire_val("[1, 2]", &mut s), Some(li(&[1, 2])));
        let (a, suite) = lire_appel("assert compte(\"a(b, c)\", 'x') == 3", "compte", &mut s).unwrap();
        assert_eq!(a, Some(vec![Val::S("a(b, c)".into()), Val::S("x".into())]));
        assert_eq!(suite.trim(), "== 3");
        // Une demande avec des exemples en texte se lit en entier (avant le 09/12 : illisible).
        let d = lire_avec("Write a function to reverse a string.\ndef renverse(s):\nassert renverse(\"abc\") == \"cba\"", true).unwrap();
        assert_eq!(d.exemples, vec![(vec![Val::S("abc".into())], Val::S("cba".into()))]);
    }

    /// Des énoncés écrits pour ce test (10/12) : aucun ne vient d'un banc.
    #[test]
    fn laisse_la_main_hors_du_code() {
        for d in [
            "Je cherche un petit programme qui me remette en forme après les fêtes.",
            "Ma mère occupe une fonction qui lui demande beaucoup de voyages. Comment l'aider à se reposer ?",
            "Connais-tu un petit programme qui aide à mieux dormir ?",
            "Il exerce une fonction qui exige une grande patience.",
            "Can you suggest a small program that helps me get fit before summer?",
            "My uncle has a function that requires a lot of travel. How can he rest?",
            "I follow a small program that improves my posture.",
        ] {
            assert!(hors_code(d) && !demande_de_fonction(d), "{d}");
        }
        for d in [
            "J'ai besoin d'un petit programme qui calcule un pourboire.",
            "Il me faut une fonction qui me donne le prix après remise.",
            "Écris une fonction qui me remette les mots à l'endroit.",
            "J'ai besoin d'une fonction qui élimine les espaces d'un texte.",
            "J'aimerais une fonction Rust qui patiente deux secondes.",
            "I need a small program that computes a tip.",
            "Give me a function that will return the cheapest price.",
            "Could you write a function that mangles names?",
            "I want a function that trims a string.",
        ] {
            assert!(!hors_code(d) && demande_de_fonction(d), "{d}");
        }
    }

    #[test]
    fn lit_la_tache_seule() {
        for (d, t) in [
            ("Quand tu peux, j'ai besoin d'un petit programme TypeScript qui trie des factures par montant. Merci !", Some("trie des factures par montant")),
            ("Write a function in Go that checks a phone number.", Some("checks a phone number")),
            ("Écris une fonction Rust qui calcule un taux de 5.5 sur un prix", Some("calcule un taux de 5.5 sur un prix")),
            ("Combien font 3 et 4 ?", None),
        ] {
            assert_eq!(tache_seule(d).as_deref(), t, "{d}");
        }
    }

    #[test]
    fn les_recettes_calculent_juste() {
        let n = |x: &str, a: &[i128]| executer(recette(x).unwrap(), &a.iter().map(|k| Val::N(*k)).collect::<Vec<_>>());
        assert_eq!(n("pgcd", &[12, 18]), Some(Val::N(6)));
        assert_eq!(n("ppcm", &[4, 6]), Some(Val::N(12)));
        assert_eq!(n("factorielle", &[5]), Some(Val::N(120)));
        assert_eq!(n("fibonacci", &[10]), Some(Val::N(55)));
        assert_eq!(n("est_premier", &[97]), Some(Val::B(true)));
        assert_eq!(n("est_parfait", &[28]), Some(Val::B(true)));
        assert_eq!(n("inverse_chiffres", &[-120]), Some(Val::N(-21)));
        assert_eq!(n("plus_grand_facteur_premier", &[84]), Some(Val::N(7)));
        assert_eq!(n("puissance", &[2, 10]), Some(Val::N(1024)));
        assert_eq!(n("somme_diviseurs_propres", &[12]), Some(Val::N(16)));
        assert_eq!(n("facteurs_premiers", &[84]), Some(li(&[2, 2, 3, 7])));
        assert_eq!(n("liste_chiffres", &[1205]), Some(li(&[1, 2, 0, 5])));
        for r in RECETTES {
            let a: Vec<Val> = r.types().iter().map(|t| match t { T::L => li(&[12, 5, 7]), T::S => Val::S("ab c".into()), T::LS => Val::LS(vec!["ab".into(), "c".into()]), _ => Val::N(2) }).collect();
            assert!(executer(r, &a).is_some(), "{}", r.nom);
        }
    }

    /// Chaque recette de liste, contre un calcul écrit autrement.
    #[test]
    fn les_listes_calculent_juste() {
        let f = |x: &str, a: &[i128]| executer(recette(x).unwrap(), &[li(a)]).unwrap();
        let k = |x: &str, a: &[i128], k: i128| executer(recette(x).unwrap(), &[li(a), Val::N(k)]).unwrap();
        let d = |x: &str, a: &[i128], c: &[i128]| executer(recette(x).unwrap(), &[li(a), li(c)]).unwrap();
        let a = [3, -2, 7, 7, 0, -5, 4];
        let nombre = |x: &str| if let Val::N(n) = f(x, &a) { n } else { panic!() };
        assert_eq!(nombre("somme_liste"), 14);
        assert_eq!(nombre("somme_distincts"), 7);
        assert_eq!(nombre("somme_sans_repetes"), 0);
        assert_eq!(nombre("somme_max_contigue"), 15);
        assert_eq!(nombre("second_max"), 4);
        assert_eq!(nombre("second_min"), -2);
        assert_eq!(nombre("compte_premiers"), 3);
        assert_eq!(nombre("compte_distincts"), 6);
        assert_eq!(nombre("plus_frequent"), 7);
        assert_eq!(nombre("indice_max"), 2);
        assert_eq!(nombre("indice_min"), 5);
        assert_eq!(nombre("somme_indices_pairs"), 3 + 7 + 4);
        assert_eq!(nombre("somme_indices_impairs"), -2 + 7 - 5);
        assert_eq!(nombre("plus_longue_croissante"), 2);
        assert_eq!(f("somme_max_contigue", &[-3, -1, -2]), Val::N(-1));
        assert_eq!(f("nombre_manquant", &[1, 2, 4, 5]), Val::N(3));
        assert_eq!(f("element_unique", &[2, 2, 9, 4, 4]), Val::N(9));
        assert_eq!(f("pgcd_liste", &[12, 18, 30]), Val::N(6));
        assert_eq!(f("compte_inversions", &[3, 1, 2]), Val::N(2));
        assert_eq!(f("trier_decroissant", &a), li(&[7, 7, 4, 3, 0, -2, -5]));
        assert_eq!(f("sans_doublons", &a), li(&[3, -2, 7, 0, -5, 4]));
        assert_eq!(f("sans_repetes", &a), li(&[3, -2, 0, -5, 4]));
        assert_eq!(f("doublons", &a), li(&[7]));
        assert_eq!(f("zeros_a_la_fin", &a), li(&[3, -2, 7, 7, -5, 4, 0]));
        assert_eq!(f("maximums_cumules", &a), li(&[3, 3, 7, 7, 7, 7, 7]));
        assert_eq!(f("sommes_cumulees", &a), li(&[3, 1, 8, 15, 15, 10, 14]));
        assert_eq!(f("garder_premiers", &a), li(&[3, 7, 7]));
        assert_eq!(k("k_derniers", &a, 2), li(&[-5, 4]));
        assert_eq!(k("k_plus_grands", &a, 3), li(&[7, 7, 4]));
        assert_eq!(k("tourner_droite", &[1, 2, 3, 4], 5), li(&[4, 1, 2, 3]));
        assert_eq!(k("tourner_gauche", &[1, 2, 3, 4], 5), li(&[2, 3, 4, 1]));
        assert_eq!(k("kieme_plus_grand", &a, 1), Val::N(7));
        assert_eq!(k("indice_dernier", &a, 7), Val::N(3));
        assert_eq!(k("indice_premier", &a, 9), Val::N(-1));
        assert_eq!(k("compte_paires_de_somme", &[1, 5, 3, 3], 6), Val::N(2));
        assert_eq!(d("communs", &[4, 1, 4, 2], &[2, 4]), li(&[4, 2]));
        assert_eq!(d("communs_tries", &[4, 1, 4, 2], &[2, 4]), li(&[2, 4]));
        assert_eq!(d("est_inclus", &[1, 2, 3], &[3, 1]), Val::B(true));
        assert_eq!(f("est_palindrome_liste", &[1, 2, 1]), Val::B(true));
        assert_eq!(f("est_monotone", &[3, 2, 2]), Val::B(true));
        assert_eq!(f("est_monotone", &[3, 2, 5]), Val::B(false));
    }

    #[test]
    fn lit_signature_et_exemples() {
        let d = lire("def total(n: int) -> int:\n    \"\"\" Return the sum of the digits of n.\n    >>> total(12)\n    3\n    \"\"\"\n").unwrap();
        assert_eq!(d.langage, "python");
        assert_eq!(d.exemples, vec![(vec![Val::N(12)], Val::N(3))]);
        assert_eq!(d.texte, "Return the sum of the digits of n");
        let d = lire("/// Write a function to add two numbers.\nfn plus(x: isize, y: isize) -> isize {\n").unwrap();
        assert_eq!((d.langage.as_str(), d.texte.as_str()), ("rust", "add two numbers"));
        let d = lire("/// Sum.\nfn f(x: Vec<isize>) -> isize {\n").unwrap();
        assert_eq!(d.signature.unwrap().types, vec![Some(T::L)]);
        // Des textes, des nombres à virgule, des listes de listes : pas ces familles.
        assert!(lire("/// Sum.\nfn f(x: Vec<f64>) -> isize {\n").is_none());
        assert!(lire("def f(x):\n    \"\"\"Double.\nassert f([[1]]) == 2\n\"\"\"\n").is_none());
        // Les textes se lisent depuis le 09/12 ; un nombre à virgule, non.
        assert!(lire("def f(x):\n    \"\"\"Double.\nassert f(1.5) == 2\n\"\"\"\n").is_none());
        let d = lire("def f(x, k):\n    \"\"\"Double.\nassert f((1, 2), 3) == [2, 4]\n\"\"\"\n").unwrap();
        assert_eq!(d.exemples, vec![(vec![li(&[1, 2]), Val::N(3)], li(&[2, 4]))]);
        assert!(d.suites);
        assert_eq!(lire("Écris en Rust une fonction qui additionne deux nombres.").unwrap().texte, "additionne deux nombres");
    }

    #[test]
    fn trouve_l_ordre_des_parametres() {
        let o = |s: &str, r: &str| {
            let d = lire(s).unwrap();
            ordre(recette(r).unwrap(), d.signature.as_ref().unwrap(), &d)
        };
        assert_eq!(o("def f(k, v):\n\"\"\"Count.\nassert f(2, [2, 2]) == 2\n\"\"\"", "compte_valeur"), Some(vec![1, 0]));
        assert_eq!(o("/// Count.\nfn f(k: isize, v: Vec<isize>) -> isize {", "compte_valeur"), Some(vec![1, 0]));
        // Rien ne dit lequel est la liste.
        assert_eq!(o("def f(k, v):\n\"\"\"Count.\n\"\"\"", "compte_valeur"), None);
        // La taille de la liste, en trop, confirmée par deux exemples.
        assert_eq!(o("def f(v, n):\n\"\"\"Sum.\nassert f([4, 2], 2) == 6\nassert f([1, 1, 1], 3) == 3\n\"\"\"", "somme_liste"), Some(vec![0]));
        assert_eq!(o("def f(v, n):\n\"\"\"Sum.\nassert f([4, 2], 2) == 6\nassert f([1, 1, 1], 2) == 2\n\"\"\"", "somme_liste"), None);
        // Un exemple faux.
        assert_eq!(o("def f(v):\n\"\"\"Sum.\nassert f([4, 2]) == 7\n\"\"\"", "somme_liste"), None);
    }

    #[test]
    fn remarques_dans_la_langue_de_la_demande() {
        assert!(en_anglais("Write a Python function to find the maximum of a list."));
        assert!(en_anglais("def f(xs):\n    \"\"\"Reverse the list.\"\"\""));
        assert!(!en_anglais("Écris en Rust une fonction qui donne le maximum d'une liste."));
        let r = recette("max_liste").unwrap();
        for l in ["python", "javascript", "php", "rust", "c", "csharp"] {
            let c = |en| traduire(r, l, "f", &["liste".into()], None, en).unwrap();
            assert!(c(true).contains("The list must not be empty.") && !c(true).contains("vide"));
            assert!(c(false).contains("La liste ne doit pas être vide."));
        }
    }

    #[test]
    fn chaque_recette_a_un_nom_anglais_a_elle() {
        let en: HashSet<&str> = NOMS_ANGLAIS.iter().map(|x| x.1).collect();
        assert_eq!((en.len(), NOMS_ANGLAIS.len()), (RECETTES.len(), RECETTES.len()));
        for r in RECETTES {
            assert!(NOMS_ANGLAIS.iter().any(|x| x.0 == r.nom), "{}", r.nom);
        }
        let r = recette("max_liste").unwrap();
        assert_eq!(noms(r, true), ("list_max".to_string(), vec!["numbers".to_string()]));
        assert_eq!(noms(r, false).0, "max_liste");
    }

    #[test]
    fn lit_les_autres_debuts() {
        for (d, t) in [
            ("Bonjour, j'ai besoin d'une fonction Python qui calcule la somme d'une liste, s'il vous plaît.", "calcule la somme d'une liste"),
            ("Peux-tu me coder en Rust une fonction qui me renvoie le maximum d'une liste ?", "renvoie le maximum d'une liste"),
            ("Can you write me a function that should return the sum of a list, please?", "return the sum of a list"),
            ("Je voudrais du code PHP qui trie un tableau. Merci !", "trie un tableau"),
            ("Écris une fonction qui trie une liste en Rust stp", "trie une liste"),
        ] {
            assert_eq!(lire(d).unwrap().texte, t, "{d}");
        }
        // Un langage ou un mot inconnu reste dans la description, et fera taire le JEPA.
        assert!(lire("Peux-tu me faire une fonction Java qui trie une liste ?").unwrap().texte.contains("Java"));
        for d in ["J'ai besoin de la somme de 3 et 4.", "Bonjour, peux-tu m'aider ?", "Donne-moi le plus grand pays du monde."] {
            assert!(lire(d).is_none(), "{d}");
        }
    }

    #[test]
    fn exige_un_exemple_sans_types() {
        let v = |s: &str| {
            let d = lire(s).unwrap();
            verifiable(d.signature.as_ref().unwrap(), &d)
        };
        assert!(!v("function f(a) {\n// Sum a list.\n"));
        assert!(!v("function f($a) {\n// Sum a list.\n"));
        assert!(!v("def f(a: int, b):\n# Add.\n"));
        assert!(v("function f(a) {\n// Sum a list.\n// >>> f([1, 2])\n// 3\n"));
        assert!(v("function f(array $a) {\n// Sum a list.\n"));
        assert!(v("/// Sum.\nfn f(x: Vec<isize>) -> isize {"));
    }

    #[test]
    fn traduit_sans_confondre_les_noms() {
        let c = traduire(recette("pgcd").unwrap(), "python", "f", &["x".into(), "y".into()], None, false).unwrap();
        assert!(c.contains("x_local = abs(x)"), "{c}");
        let c = traduire(recette("est_bissextile").unwrap(), "rust", "f", &["n".into()], None, false).unwrap();
        assert!(c.contains("n % 4 == 0 && n % 100 != 0 || n % 400 == 0") || c.contains("(n % 4 == 0 && n % 100 != 0) || n % 400 == 0"), "{c}");
        let c = traduire(recette("somme_liste").unwrap(), "python", "f", &["x".into()], None, false).unwrap();
        assert!(c.contains("for x_local in x:"), "{c}");
    }
}

/// Le type d'un paramètre, d'après son nom : « liste » et « autre » sont des listes d'entiers,
/// « texte », « mot », « phrase » des textes, « mots » et « textes » des listes de textes.
fn type_param(p: &str) -> T {
    match p {
        "liste" | "autre" => T::L,
        "texte" | "mot" | "phrase" | "texte2" | "lettre" => T::S,
        "mots" | "textes" => T::LS,
        "naissance" | "debut" | "fin" | "echeance" | "jour" | "adresse" | "numero" | "code" | "telephone" | "mot_de_passe" => T::S,
        "montant" | "montant_ht" | "montant_ttc" | "taux" | "pourcentage" | "prix" | "prix_achat" | "prix_vente" | "capital" | "cours" | "partie" | "total" | "ancien" | "nouveau" | "heures" | "taux_horaire" | "celsius" | "fahrenheit" | "poids"
        | "hauteur" | "distance" | "duree" => T::D,
        "montants" => T::LD,
        _ if typees::fiche(p).is_some() => T::F,
        _ => T::N,
    }
}

/// Les fonctions de texte connues du petit langage, et leur nombre d'arguments.
const APPELS: &[(&str, usize)] = &[("upper", 1), ("lower", 1), ("isupper", 1), ("islower", 1), ("isalpha", 1), ("isdigit", 1), ("isspace", 1), ("isvowel", 1), ("words", 1), ("join", 2), ("rev", 1), ("num", 1), ("sub", 3), ("today", 0), ("cut", 2), ("round2", 1)];

/// La date du jour, « AAAA-MM-JJ », à l'heure du Mac.
fn aujourdhui() -> String {
    static J: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    J.get_or_init(|| std::process::Command::new("date").arg("+%Y-%m-%d").output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()).clone()
}

/// Une fonction de texte du petit langage.
fn appel(f: &str, a: &[Val]) -> Option<Val> {
    let un = |c: &dyn Fn(char) -> bool| match a.first()? {
        Val::S(s) => Some(Val::B(!s.is_empty() && s.chars().all(c))),
        _ => None,
    };
    let texte = |i: usize| match a.get(i)? {
        Val::S(s) => Some(s.clone()),
        _ => None,
    };
    Some(match f {
        "upper" => Val::S(texte(0)?.to_uppercase()),
        "lower" => Val::S(texte(0)?.to_lowercase()),
        // Comme Python : au moins une lettre, et aucune dans l'autre casse.
        "isupper" | "islower" => {
            let s = texte(0)?;
            let haut = f == "isupper";
            Val::B(s.chars().any(char::is_alphabetic) && s.chars().filter(|c| c.is_alphabetic()).all(|c| if haut { !c.is_lowercase() } else { !c.is_uppercase() }))
        }
        "isalpha" => un(&|c| c.is_alphabetic())?,
        "isdigit" => un(&|c| c.is_ascii_digit())?,
        "isspace" => un(&|c| c.is_whitespace())?,
        "isvowel" => un(&|c| "aeiouAEIOU".contains(c))?,
        "words" => Val::LS(texte(0)?.split_whitespace().map(String::from).collect()),
        "join" => match a.first()? {
            Val::LS(t) => Val::S(t.join(&texte(1)?)),
            Val::L(t) if t.is_empty() => Val::S(String::new()),
            _ => return None,
        },
        "rev" => Val::S(texte(0)?.chars().rev().collect()),
        "num" => {
            let s = texte(0)?;
            if s.is_empty() || !s.bytes().all(|c| c.is_ascii_digit()) {
                return None;
            }
            Val::N(s.parse().ok()?)
        }
        // Un morceau qui dépasse le texte n'a pas le même sens partout : refusé.
        "sub" => {
            let c: Vec<char> = texte(0)?.chars().collect();
            let (Val::N(i), Val::N(j)) = (a.get(1)?, a.get(2)?) else { return None };
            Val::S(c.get(usize::try_from(*i).ok()?..usize::try_from(*j).ok()?)?.iter().collect())
        }
        "today" => Val::S(aujourdhui()),
        "cut" => {
            let e = texte(1)?;
            if e.is_empty() {
                return None;
            }
            Val::LS(texte(0)?.split(e.as_str()).map(String::from).collect())
        }
        "round2" => match a.first()? {
            Val::D(x) => Val::D((x * 100.0).round() / 100.0),
            Val::N(x) => Val::D(*x as f64),
            _ => return None,
        },
        _ => return None,
    })
}

/// Le JEPA des métiers (10/12) : il choisit parmi les programmes trouvés par Pioupiou (`trouvees`), ou « aucun ».
fn charge_metiers() -> Option<&'static JepaCode> {
    static C: std::sync::OnceLock<Option<JepaCode>> = std::sync::OnceLock::new();
    C.get_or_init(|| JepaCode::depuis_octets(&crate::poids_livre("jepa-code-metiers.bin")?)).as_ref()
}

/// Ce que le JEPA des métiers comprend d'une description : le programme, et à quel point il en est sûr (la moyenne de
/// ce que disent les mots et de ce que dit le sens ; exiger leur accord faisait taire un tiers des bonnes réponses).
pub fn choix_metier(j: &JepaCode, texte: &str) -> Option<(String, f32)> {
    let jt = jc::jetons(texte);
    let pt = j.tetes[0].probas(&jc::traits_demande(&jt));
    let enc = j.encodeur.as_ref()?;
    let pe = enc.probas(0, &enc.lire(&jc::lire_pour_encodeur(&jt)).z);
    let somme = |i: usize| Some((pt[i] + pe.get(enc.tetes[0].0.iter().position(|c| *c == j.tetes[0].classes[i])?)?) / 2.0);
    let (i, x) = (0..pt.len()).filter_map(|i| Some((i, somme(i)?))).max_by(|a, b| a.1.total_cmp(&b.1))?;
    Some((j.tetes[0].classes[i].clone(), x))
}

/// Assez sûr pour passer devant les autres recettes.
const SEUIL_METIER: f32 = 0.4;

/// La tâche seule : « Quand tu peux, j'ai besoin d'une fonction Rust qui trie des factures. Merci ! » → « trie des
/// factures ». `None` : la demande n'est pas tournée ainsi.
fn tache_seule(demande: &str) -> Option<String> {
    let mots: Vec<&str> = demande.split_whitespace().collect();
    let net = |m: &str| m.to_lowercase().trim_matches(|c: char| !c.is_alphanumeric()).to_string();
    let f = mots.iter().position(|m| ["fonction", "function", "programme", "program", "méthode", "method"].contains(&net(m).as_str()))?;
    // Le relatif suit de près : « fonction Bash qui », « function in Go that ».
    let q = f + 1 + mots[f + 1..].iter().take(4).position(|m| ["qui", "that", "which"].contains(&net(m).as_str()))?;
    let reste = &mots[q + 1..];
    // Jusqu'à la fin de la phrase.
    let fin = reste.iter().position(|m| m.ends_with(['.', '!', '?'])).map_or(reste.len(), |i| i + 1);
    let t = reste[..fin].join(" ").trim_end_matches(['.', '!', '?', ' ']).to_string();
    (!t.is_empty()).then_some(t)
}

/// Une demande en phrase (ni signature ni nom imposé) que le JEPA des métiers reconnaît.
fn metier(demande: &str) -> Option<(String, String)> {
    let d = lire_avec(demande, true)?;
    if d.signature.is_some() || d.appel.is_some() || !demande_de_fonction(demande) {
        return None;
    }
    let (nom, sur) = choix_metier(charge_metiers()?, &tache_seule(demande).unwrap_or(d.texte))?;
    if sur < SEUIL_METIER {
        return None;
    }
    // « aucun » n'est pas une recette : la suite s'en charge.
    let r = recette(&nom)?;
    let anglais = en_anglais(demande);
    let (n, p) = noms(r, anglais);
    // Un langage où ce programme ne s'écrit pas (des fiches en C) : Python plutôt qu'une autre fonction.
    [d.langage.as_str(), "python"].iter().find_map(|l| Some((l.to_string(), traduire(r, l, &n, &p, None, anglais)?)))
}

/// Quand rien n'est sûr : la recette que le JEPA juge la plus proche, écrite avec la signature de la
/// demande (même nombre de paramètres, même type rendu). Une hypothèse, pas une certitude.
pub fn hypothese(demande: &str) -> Option<(String, String)> {
    // L'étoile arrive ici sans passer par `repondre` (« Quand tu peux, j'ai besoin d'un petit programme TypeScript qui… »).
    metier(demande).or_else(|| la_plus_proche(demande))
}

/// Sans les métiers : pour une fonction à compléter, dont la signature est déjà lue ailleurs.
pub fn la_plus_proche(demande: &str) -> Option<(String, String)> {
    // Un langage où aucune recette ne s'écrit encore (un texte en Go…) : la fonction en Python plutôt que rien (08/12, « 0 silence »).
    hypothese_en(demande, None).or_else(|| hypothese_en(demande, Some("python")))
}

fn hypothese_en(demande: &str, force: Option<&str>) -> Option<(String, String)> {
    let mut d = lire_avec(demande, true)?;
    if let Some(l) = force {
        if d.langage == l || d.signature.is_some() {
            return None;
        }
        d.langage = l.to_string();
    }
    let j = charge()?;
    let jt = jc::jetons(&d.texte);
    let enc = j.encodeur.as_ref()?;
    let pt = j.tetes[0].probas(&jc::traits_demande(&jt));
    let pe = enc.probas(0, &enc.lire(&jc::lire_pour_encodeur(&jt)).z);
    let mut rang: Vec<(f32, &'static Recette)> = j.tetes[0]
        .classes
        .iter()
        .enumerate()
        .filter_map(|(i, c)| {
            let ie = enc.tetes[0].0.iter().position(|x| x == c)?;
            Some((pt.get(i)? + pe.get(ie)?, recette(c)?))
        })
        .collect();
    // Le nom de la fonction demandée compte : « factorial » choisit la factorielle, pas « n × 2 ».
    let nom_dit = d.signature.as_ref().map(|g| g.nom.clone()).or_else(|| d.appel.as_ref().map(|a| a.0.clone()));
    let params_dits: Vec<String> = d.signature.as_ref().map(|g| g.params.clone()).or_else(|| d.appel.as_ref().map(|a| a.1.clone())).unwrap_or_default();
    if let Some(n) = &nom_dit {
        for x in rang.iter_mut() {
            x.0 += 3.0 * ressemblance_noms(n, x.1);
        }
    }
    // Un paramètre nommé comme un texte (s, text, phrase…) ou une liste écarte les recettes d'un autre type.
    let accord = |r: &Recette| params_dits.len() != r.params.len() || params_dits.iter().zip(r.types()).all(|(p, t)| type_devine(p).is_none_or(|x| x == t));
    for x in rang.iter_mut() {
        if !accord(x.1) {
            x.0 -= 10.0;
        }
    }
    rang.sort_by(|a, b| b.0.total_cmp(&a.0));
    let anglais = en_anglais(demande);
    // D'abord le même type rendu, puis n'importe lequel.
    for (passe, r) in rang.iter().map(|x| (0, x.1)).chain(rang.iter().map(|x| (1, x.1))) {
        let (nom, params, entete) = match (&d.signature, &d.appel) {
            (Some(g), _) => {
                if g.params.len() != r.params.len() || (passe == 0 && g.rend.is_some_and(|t| t != r.rend)) {
                    continue;
                }
                (g.nom.clone(), g.params.clone(), Some(g.entete.clone()))
            }
            (None, Some((nom, params))) => {
                if params.len() != r.params.len() {
                    continue;
                }
                (nom.clone(), params.clone(), None)
            }
            (None, None) => {
                let (n, p) = noms(r, anglais);
                (n, p, None)
            }
        };
        if let Some(code) = traduire(r, &d.langage, &nom, &params, entete.as_deref(), anglais).map(|c| nuances_texte(garde_vide(c, demande, &params), demande, &params)) {
            return Some((d.langage.clone(), code));
        }
    }
    None
}

/// « Fonction » et « programme » ont un autre sens que le code : « une fonction qui lui demande beaucoup de voyages »,
/// « un petit programme qui me remette en forme », « a program that airs tonight » (10/12 : ces demandes recevaient du
/// code). Vrai seulement si rien ne parle de code : ni langage, ni signature, ni verbe d'écriture, et après « qui » une
/// action qu'un programme ne fait pas, sans donnée à traiter.
pub fn hors_code(demande: &str) -> bool {
    let b = demande.to_lowercase().replace('’', "'");
    let mots: Vec<&str> = b.split(|c: char| !c.is_alphanumeric() && c != '#').filter(|m| !m.is_empty()).collect();
    let Some(f) = mots.iter().position(|m| ["fonction", "fonctions", "function", "functions", "programme", "programmes", "program", "programs"].contains(m)) else { return false };
    // Le relatif suit de près.
    let Some(q) = mots[f + 1..].iter().take(4).position(|m| ["qui", "that", "which"].contains(m)).map(|k| f + 1 + k) else { return false };
    const CODE: &[&str] = &[
        "code", "coder", "codes", "script", "scripts", "algorithme", "algorithm", "api", "python", "python3", "javascript", "js", "typescript", "ts", "php", "rust", "bash", "shell", "sql", "postgresql", "go", "golang", "java", "c", "c#", "html",
        "css", "json", "récursive", "recursive", "paramètre", "paramètres", "parameter", "parameters", "argument", "arguments", "logiciel", "software", "ordinateur", "computer", "terminal", "console",
    ];
    if b.contains('`') || b.contains("()") || mots.iter().any(|m| CODE.contains(m)) || lire_avec(demande, true).is_some_and(|d| d.signature.is_some() || d.appel.is_some()) {
        return false;
    }
    // « Écris une fonction qui… », « write me a program that… ».
    const ECRIRE: &[&str] = &["écri", "ecri", "cod", "cré", "génèr", "génér", "implément", "programm", "développ", "writ", "creat", "generat", "implement", "develop", "build", "defin", "défini"];
    if mots[f.saturating_sub(8)..f].iter().any(|m| ECRIRE.iter().any(|e| m.starts_with(e))) {
        return false;
    }
    // Ce qu'un programme fait, et sur quoi il le fait.
    const FAIRE: &[&str] = &[
        "calcul", "renvoi", "retourn", "renvers", "invers", "donn", "trouv", "détermin", "affich", "estim", "indiqu", "fourni", "cherch", "recherch", "évalu", "dit", "récup", "tri", "class", "ordonn", "rang", "réordonn", "met", "list", "vérifi", "test",
        "contrôl", "valid", "refus", "compt", "dénombr", "convert", "transform", "chang", "tradui", "appliqu", "ajout", "retir", "enlèv", "supprim", "gard", "filtr", "lit", "lis", "additionn", "somm", "totalis", "cumul", "multipli", "divis",
        "soustr", "élèv", "arrondi", "format", "découp", "sépar", "fusionn", "concat", "remplac", "extrai", "tir", "reçoi", "accept", "télécharg", "envoi", "parcour", "compar", "simul", "jou", "cré", "produi", "masqu", "regroup", "encod", "décod",
        "chiffr", "hach", "dessin", "salu", "comput", "return", "giv", "find", "work", "determin", "print", "tell", "get", "figur", "output", "evaluat", "show", "sort", "order", "arrang", "rank", "put", "check", "verif", "confirm", "say", "reject", "count",
        "turn", "exchang", "translat", "appl", "add", "remov", "strip", "delet", "keep", "filter", "revers", "flip", "mirror", "read", "sum", "total", "averag", "multipl", "divid", "subtract", "round", "split", "merg", "join", "replac", "extract", "pick",
        "download", "send", "loop", "simulat", "play", "mak", "doubl", "squar", "draw", "group", "mask", "hash", "encrypt", "pars", "display", "greet", "swap", "search", "générer", "génèr", "generat", "écri", "writ",
    ];
    const DONNEES: &[&str] = &[
        "liste", "listes", "tableau", "chaîne", "chaînes", "texte", "textes", "nombre", "nombres", "entier", "entiers", "mots", "lettres", "fichier", "fichiers", "montant", "montants", "factures", "date", "dates", "list", "lists", "array", "arrays", "string",
        "strings", "text", "number", "numbers", "integer", "integers", "words", "letters", "file", "files", "amount", "amounts", "invoices", "input", "base", "database",
    ];
    let suite = &mots[q + 1..];
    // « qui me donne », « that will return », « qui doit d'abord trier ».
    let verbe = suite.iter().find(|m| !["me", "m", "nous", "te", "vous", "lui", "leur", "se", "s", "doit", "devra", "peut", "va", "permet", "permette", "de", "d", "will", "can", "should", "must", "would", "could", "automatically", "simply"].contains(*m));
    !verbe.is_some_and(|v| FAIRE.iter().any(|x| v.starts_with(x))) && !suite.iter().any(|m| DONNEES.contains(m))
}

/// Une vraie demande de fonction à écrire : une signature, ou « fonction », « function », « méthode »,
/// « method » écrit. Jamais une demande dangereuse, ni une demande de traduire, d'expliquer ou de prouver
/// (jojo, 03/12 18 h 18 : « Prove that the square root of 14 is irrational » ou « Réécris ce code en
/// JavaScript » recevaient une fonction sans rapport ; securite-04 recevait du code au lieu d'un refus).
pub fn demande_de_fonction(demande: &str) -> bool {
    if crate::prudence::regles(demande).is_some() || crate::jepa_securite::alerte(demande).is_some() || crate::jepa_securite::parle_de_danger(demande) || crate::jepa_securite::message_recu(demande).is_some() {
        return false;
    }
    if hors_code(demande) {
        return false;
    }
    let b = demande.to_lowercase();
    const AUTRE: &[&str] = &[
        "réécris", "reecris", "réécrire", "traduis", "traduire", "traduction", "translate", "rewrite", "convert", "convertis", "porte ce", "port this", "explique",
        "expliquer", "explain", "que fait", "what does", "prouve", "prove", "démontre", "demontre", "projet", "project", "architecture",
    ];
    // « Écris une fonction `f(x)` qui convertit… » : une fonction à écrire, pas un code à convertir (04/12, code-06 et code-10 muets).
    let ecrire_une_fonction = ["écris une fonction", "ecris une fonction", "écris la fonction", "ecris la fonction", "write a function", "write the function", "crée une fonction", "cree une fonction", "create a function"]
        .iter()
        .any(|m| b.trim_start().starts_with(m));
    // Un mot d'« autre » demande compte seulement avant la tâche décrite : « un petit programme Rust qui convertit des euros
    // en dollars » est une fonction à écrire (08/12, jojo : partait au web).
    let tache = [" qui ", " that ", " which "].iter().filter_map(|m| b.find(m)).min().unwrap_or(b.len());
    if !ecrire_une_fonction && AUTRE.iter().any(|m| b.find(m).is_some_and(|i| i < tache)) {
        return false;
    }
    let mots: Vec<&str> = b.split(|c: char| !c.is_alphanumeric()).collect();
    // « un petit programme TypeScript qui calcule la TVA », « a small Go program that sums… » : un programme qui fait une chose (08/12, jojo : muets).
    // Seulement « petit programme » / « small program » : « Écris un programme qui affiche… » reste au JEPA des programmes et des scripts
    // (code::tests::ecrit_le_bon_programme, ecrit_une_fonction).
    // En anglais, un mot se place entre les deux (« a small Python program that… », « a small Bash program that… » :
    // 10/12, 84 silences au banc pro ; en français, « petit programme Bash qui » est déjà lu ainsi).
    let programme = mots.windows(2).any(|w| matches!((w[0], w[1]), ("petit", "programme") | ("small", "program")))
        || mots.windows(3).any(|w| w[0] == "small" && w[2] == "program");
    let programme = programme && ["qui", "that", "which"].iter().any(|m| mots.contains(m));
    lire(demande).is_some_and(|d| d.signature.is_some()) || programme || ["fonction", "function", "méthode", "method", "fonctions", "functions"].iter().any(|m| mots.contains(m))
}

/// Les mots d'un nom de fonction, en minuscules, sans accents, ramenés à leurs 5 premières lettres.
fn mots_du_nom(n: &str) -> Vec<String> {
    const SYN: &[(&str, &str)] = &[("count", "nombr"), ("compt", "nombr"), ("numbe", "nombr"), ("remov", "sans"), ("retir", "sans"), ("suppr", "sans"), ("witho", "sans"), ("sum", "somme"), ("total", "somme"), ("squar", "carre"), ("cubes", "cube"), ("rever", "inver"), ("vowel", "voyel"), ("word", "mot"), ("words", "mot"), ("mots", "mot"), ("longe", "long"), ("plus", ""), ("is", "est"), ("of", ""), ("the", ""), ("de", ""), ("le", ""), ("la", ""), ("les", ""), ("des", ""), ("liste", ""), ("list", ""), ("facto", "facto"), ("prime", "premi"), ("even", "pair"), ("odd", "impai"), ("max", "max"), ("maxim", "max"), ("min", "min"), ("minim", "min"), ("upper", "majus"), ("lower", "minus")];
    let sans_accent = |c: char| match c { 'é' | 'è' | 'ê' | 'ë' => 'e', 'à' | 'â' => 'a', 'î' | 'ï' => 'i', 'ô' => 'o', 'û' | 'ù' => 'u', 'ç' => 'c', _ => c };
    n.split(|c: char| !c.is_alphanumeric())
        .filter(|m| !m.is_empty())
        .map(|m| {
            let m: String = m.to_lowercase().chars().map(sans_accent).collect();
            let court: String = m.chars().take(5).collect();
            SYN.iter().find(|(a, _)| *a == m || *a == court).map(|(_, b)| b.to_string()).unwrap_or(court)
        })
        .filter(|m| !m.is_empty())
        .collect()
}

/// Entre 0 et 1 : la part des mots du nom demandé que l'on retrouve dans le nom de la recette (français ou anglais).
pub(crate) fn ressemblance_noms(dit: &str, r: &Recette) -> f32 {
    let d = mots_du_nom(dit);
    if d.is_empty() {
        return 0.0;
    }
    let en = NOMS_ANGLAIS.iter().find(|x| x.0 == r.nom).map(|x| x.1).unwrap_or("");
    [r.nom, en]
        .iter()
        .map(|n| {
            let m = mots_du_nom(n);
            let communs = d.iter().filter(|x| m.contains(x)).count() as f32;
            communs / d.len().max(m.len()) as f32
        })
        .fold(0.0, f32::max)
}

/// Le type que laisse deviner le nom d'un paramètre, s'il en laisse deviner un.
fn type_devine(p: &str) -> Option<T> {
    match p.to_lowercase().as_str() {
        "s" | "texte" | "text" | "phrase" | "sentence" | "chaine" | "string" | "mot" | "word" | "nom" | "name" | "line" | "ligne" => Some(T::S),
        "mots" | "words" | "textes" | "strings" | "noms" | "names" => Some(T::LS),
        "n" | "k" | "m" | "num" | "number" | "nombre" | "entier" | "integer" | "x" | "y" | "a" | "b" => Some(T::N),
        "liste" | "list" | "lst" | "nums" | "numbers" | "nombres" | "valeurs" | "values" | "notes" | "arr" | "tableau" => Some(T::L),
        _ => None,
    }
}

/// « … et 0 si la liste est vide » : la remarque « la liste ne doit pas être vide » devient un vrai
/// cas (Python), avec la valeur que dit la demande (0, None, une liste vide, False, un texte vide).
fn garde_vide(code: String, demande: &str, params: &[String]) -> String {
    if !code.contains("def ") {
        return code;
    }
    let b = demande.to_lowercase();
    let Some(i) = b.find("vide").or_else(|| b.find("empty")) else { return code };
    let mut debut = i.saturating_sub(60);
    while !b.is_char_boundary(debut) {
        debut -= 1;
    }
    let mut fin = (i + 60).min(b.len());
    while !b.is_char_boundary(fin) {
        fin += 1;
    }
    let autour = &b[debut..fin];
    let valeur = if autour.contains("none") {
        "None"
    } else if autour.contains("false") {
        "False"
    } else if autour.contains("[]") || autour.contains("liste vide") && autour.contains("renvoie une liste vide") || autour.contains("empty list") && autour.contains("return an empty list") {
        "[]"
    } else if autour.contains("''") || autour.contains("chaîne vide") || autour.contains("empty string") {
        "''"
    } else if autour.split(|c: char| !c.is_alphanumeric() && c != '.').any(|m| m == "0" || m == "0.0" || m == "zéro" || m == "zero") {
        "0"
    } else {
        return code;
    };
    let Some(p) = params.first() else { return code };
    code.lines()
        .map(|l| {
            if l.trim_start().starts_with('#') && (l.contains("ne doit pas être vide") || l.contains("must not be empty")) {
                let marge: String = l.chars().take_while(|c| c.is_whitespace()).collect();
                format!("{marge}if not {p}:\n{marge}    return {valeur}")
            } else {
                l.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

/// Les nuances qu'une consigne ajoute à une recette de texte (Python) : « en ignorant la casse », « sans
/// tenir compte de la ponctuation / des espaces », « les voyelles a, e, i, o, u et y ».
fn nuances_texte(code: String, demande: &str, params: &[String]) -> String {
    if !code.starts_with("def ") && !code.contains("\ndef ") {
        return code;
    }
    let b = demande.to_lowercase();
    let mut code = code;
    // Le « y » compté parmi les voyelles.
    let y = ["a, e, i, o, u et y", "a, e, i, o, u, y", "a, e, i, o, u and y", "aeiouy", "y compris le y", "including y"].iter().any(|m| b.contains(m));
    if y {
        code = code.replace("\"aeiouAEIOU\"", "\"aeiouyAEIOUY\"").replace("\"aeiou\"", "\"aeiouy\"");
    }
    let casse = ["ignoring case", "ignore case", "case-insensitive", "case insensitive", "ignorant la casse", "sans tenir compte de la casse", "sans tenir compte des majuscules", "majuscules ou minuscules", "upper or lower case", "regardless of case"].iter().any(|m| b.contains(m));
    let signes = ["not a letter or a digit", "non-alphanumeric", "not alphanumeric", "ignoring punctuation", "ignore punctuation", "ignorant la ponctuation", "sans tenir compte de la ponctuation", "ni lettre ni chiffre", "ignoring spaces", "sans tenir compte des espaces", "ignorant les espaces"].iter().any(|m| b.contains(m));
    if !(casse || signes) {
        return code;
    }
    // Le premier paramètre de texte est normalisé au début de la fonction.
    let Some(p) = params.first() else { return code };
    let mut expr = p.clone();
    if casse && !code.contains("aeiouAEIOU") && !code.contains("aeiouyAEIOUY") {
        expr = format!("{expr}.lower()");
    }
    if signes {
        expr = format!("\"\".join(c for c in {expr} if c.isalnum())");
    }
    if expr == *p {
        return code;
    }
    let mut sortie = Vec::new();
    let mut fait = false;
    for l in code.lines() {
        sortie.push(l.to_string());
        if !fait && l.starts_with("def ") {
            sortie.push(format!("    {p} = {expr}"));
            fait = true;
        }
    }
    sortie.join("\n") + "\n"
}
