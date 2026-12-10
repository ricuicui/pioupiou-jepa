// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Des algorithmes assemblés par le JEPA code : une source, un filtre, une transformation, un résultat
//! (« la somme des carrés des nombres pairs d'une liste »). Chaque assemblage devient une recette du
//! petit langage de `jepa_fonctions`, exécutée et traduite comme les autres.
//!
//! Appris et branché le 01/12 (plan : outils/jepa-code/PLAN.md, étape 2).

use super::{Recette, T};
use crate::jepa_code::{self as jc, JepaCode, Jeton};

// « entre », « premier », « dernier », « ecart » : tour 1 de l'auto-amélioration du 09/12.
// Tour 2 (09/12) : les textes, ses lettres (« lettres ») ou ses mots (« mots »), leurs filtres et transformations, et « retirer ».
// Tour 4 (09/12) : « motif », un texte qui correspond à un motif (« an a followed by three 'b' ») ; trois paires de sorties.
// Tour 5 (09/12) : les n premiers nombres pairs ou impairs (« pairs_n », « impairs_n ») ; les voisins d'une liste.
pub const SOURCES: &[&str] = &["liste", "jusqua", "chiffres", "diviseurs", "entre", "lettres", "mots", "motif", "pairs_n", "impairs_n", "voisins"];
pub const FILTRES: &[&str] = &[
    "aucun", "pairs", "impairs", "premiers", "positifs", "negatifs", "plus_grands", "plus_petits", "multiples", "voyelles", "consonnes", "majuscules",
    "minuscules", "chiffres_texte", "alphanum", "longs", "courts", "de_longueur", "m_a", "m_ab", "m_abb", "m_abbb", "m_a_fin_b", "m_z", "m_z_milieu",
    "m_debut_voyelle", "m_fin_alphanum",
];
pub const TRANSFOS: &[&str] = &[
    "aucune", "carre", "cube", "double", "triple", "absolue", "oppose", "en_majuscules", "en_minuscules", "longueur", "puissance4", "puissance5", "somme_v", "produit_v", "ecart_v",
];
/// Ce que l'on fait de deux voisins (tour 5).
const TRANSFOS_VOISINS: &[&str] = &["somme_v", "produit_v", "ecart_v"];
pub const RESULTATS: &[&str] = &["somme", "produit", "compte", "max", "min", "liste", "tous", "au_moins_un", "aucun", "premier", "dernier", "ecart", "retirer", "trouve", "valide", "accepte"];
/// Les motifs (tour 4) et leurs paires de sorties (oui, non), celles de MBPP *train*.
pub const FILTRES_MOTIFS: &[&str] = &["m_a", "m_ab", "m_abb", "m_abbb", "m_a_fin_b", "m_z", "m_z_milieu", "m_debut_voyelle", "m_fin_alphanum"];
pub const RESULTATS_MOTIFS: &[&str] = &["trouve", "valide", "accepte"];
/// Les filtres et transformations des textes (tour 2).
const FILTRES_LETTRES: &[&str] = &["voyelles", "consonnes", "majuscules", "minuscules", "chiffres_texte", "alphanum"];
const FILTRES_MOTS: &[&str] = &["majuscules", "minuscules", "longs", "courts", "de_longueur"];
const TRANSFOS_TEXTE: &[&str] = &["en_majuscules", "en_minuscules", "longueur"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Combinaison {
    pub source: &'static str,
    pub filtre: &'static str,
    pub transfo: &'static str,
    pub resultat: &'static str,
}

impl Combinaison {
    /// Le filtre compare à une valeur (k).
    pub fn avec_k(&self) -> bool {
        matches!(self.filtre, "plus_grands" | "plus_petits" | "multiples" | "longs" | "courts" | "de_longueur")
    }

    /// Une source de texte : on parcourt ses lettres ou ses mots.
    pub fn texte(&self) -> bool {
        matches!(self.source, "lettres" | "mots")
    }

    /// Ce que rend la recette pour un élément gardé : un texte (une lettre, un mot) ou un nombre.
    fn element_texte(&self) -> bool {
        self.texte() && self.transfo != "longueur"
    }

    /// Les assemblages de textes qui ont un sens, et un seul (tour 2).
    fn valable_texte(&self) -> bool {
        let filtres = if self.source == "lettres" { FILTRES_LETTRES } else { FILTRES_MOTS };
        if !(self.filtre == "aucun" || filtres.contains(&self.filtre)) || !(self.transfo == "aucune" || TRANSFOS_TEXTE.contains(&self.transfo)) {
            return false;
        }
        // Mettre en majuscules ce qui l'est déjà, ou des chiffres : rien ne change, ce serait un doublon.
        if matches!((self.filtre, self.transfo), ("majuscules", "en_majuscules") | ("minuscules", "en_minuscules") | ("chiffres_texte", "en_majuscules" | "en_minuscules")) {
            return false;
        }
        // La longueur d'une lettre vaut 1 : pas demandé.
        if self.source == "lettres" && self.transfo == "longueur" {
            return false;
        }
        let longueur = self.transfo == "longueur";
        match self.resultat {
            "compte" | "tous" | "au_moins_un" | "aucun" | "retirer" => self.filtre != "aucun" && self.transfo == "aucune",
            // Garder (et peut-être changer la casse) : il faut un filtre ou une transformation.
            "liste" => self.filtre != "aucun" || self.transfo != "aucune",
            "premier" | "dernier" => self.filtre != "aucun" && self.transfo == "aucune",
            // Des longueurs de mots : leur somme, la plus grande, la plus petite (0 sans mot).
            "somme" | "max" | "min" => longueur,
            _ => false,
        }
    }

    /// Vrai ou faux : le filtre est la question posée.
    fn question(&self) -> bool {
        matches!(self.resultat, "tous" | "au_moins_un" | "aucun")
    }

    /// Les assemblages qui ont un sens, et un seul.
    pub fn valable(&self) -> bool {
        if self.source == "motif" {
            return FILTRES_MOTIFS.contains(&self.filtre) && self.transfo == "aucune" && RESULTATS_MOTIFS.contains(&self.resultat);
        }
        if FILTRES_MOTIFS.contains(&self.filtre) || RESULTATS_MOTIFS.contains(&self.resultat) {
            return false;
        }
        // Tour 5 : deux voisins d'une liste, leur somme, leur produit ou leur écart ; la liste de ces valeurs ou leur somme.
        if self.source == "voisins" {
            return self.filtre == "aucun" && TRANSFOS_VOISINS.contains(&self.transfo) && matches!(self.resultat, "liste" | "somme");
        }
        if TRANSFOS_VOISINS.contains(&self.transfo) {
            return false;
        }
        // Les n premiers pairs ou impairs : sans filtre ; leur somme, leur produit, leur liste.
        if matches!(self.source, "pairs_n" | "impairs_n") {
            return self.filtre == "aucun" && matches!(self.resultat, "somme" | "produit" | "liste") && !matches!(self.transfo, "absolue" | "oppose" | "en_majuscules" | "en_minuscules" | "longueur") && !(self.resultat == "produit" && matches!(self.transfo, "puissance4" | "puissance5"));
        }
        // Puissances 4 et 5 : pas de produit (il dépasserait 64 bits).
        if matches!(self.transfo, "puissance4" | "puissance5") && (self.texte() || self.resultat == "produit") {
            return false;
        }
        if self.texte() {
            return self.valable_texte();
        }
        // Les filtres, transformations et résultats des textes ne vont qu'avec eux.
        if FILTRES_LETTRES.contains(&self.filtre) || FILTRES_MOTS.contains(&self.filtre) || TRANSFOS_TEXTE.contains(&self.transfo) || self.resultat == "retirer" {
            return false;
        }
        let liste = self.source == "liste";
        // De 1 à n, des chiffres, des diviseurs : jamais de négatif.
        if !liste && (matches!(self.filtre, "positifs" | "negatifs") || matches!(self.transfo, "absolue" | "oppose")) {
            return false;
        }
        // La valeur absolue d'un nombre positif, son opposé… : pas demandé ainsi.
        if self.question() {
            return self.filtre != "aucun" && self.transfo == "aucune" && !matches!(self.source, "jusqua" | "entre");
        }
        // Le premier, le dernier qui passe le filtre (-1 s'il n'y en a pas) : dans une liste, avec un filtre.
        if matches!(self.resultat, "premier" | "dernier") {
            return liste && self.filtre != "aucun";
        }
        // L'écart entre le plus grand et le plus petit d'une liste.
        if self.resultat == "ecart" {
            return liste && self.filtre == "aucun" && self.transfo == "aucune";
        }
        match self.resultat {
            // « Le nombre d'éléments » : une recette de `RECETTES`, sans filtre.
            "compte" => self.transfo == "aucune" && self.filtre != "aucun",
            // Le plus grand de rien n'existe pas : sans filtre seulement (la liste ne doit pas être vide).
            "max" | "min" => self.filtre == "aucun" && !matches!(self.source, "jusqua" | "entre"),
            // Les chiffres sortent de droite à gauche : pas de liste.
            // Recopier la liste telle quelle : pas un algorithme (et la lecture large y tombait trop souvent, 09/12).
            "liste" => self.source != "chiffres" && !(self.source == "liste" && self.filtre == "aucun" && self.transfo == "aucune"),
            _ => true,
        }
    }

    pub fn toutes() -> Vec<Combinaison> {
        let mut v = Vec::new();
        for &source in SOURCES {
            for &filtre in FILTRES {
                for &transfo in TRANSFOS {
                    for &resultat in RESULTATS {
                        let c = Combinaison { source, filtre, transfo, resultat };
                        if c.valable() {
                            v.push(c);
                        }
                    }
                }
            }
        }
        v
    }

    /// La plus petite valeur de n ou de k pour laquelle la fonction a été vérifiée.
    pub fn k_minimum(&self) -> i128 {
        if self.filtre == "multiples" { 1 } else { -60 }
    }

    /// La condition du filtre sur `x`, précédée de ce qu'elle calcule.
    fn condition(&self, k: &str) -> (&'static str, String) {
        match self.filtre {
            "pairs" => ("", "abs(x) % 2 == 0".into()),
            "impairs" => ("", "abs(x) % 2 == 1".into()),
            "premiers" => ("d = 2; while d * d <= x && x % d != 0 { d = d + 1; } ", "x > 1 && d * d > x".into()),
            "positifs" => ("", "x > 0".into()),
            "negatifs" => ("", "x < 0".into()),
            "plus_grands" => ("", format!("x > {k}")),
            "plus_petits" => ("", format!("x < {k}")),
            "multiples" => ("", format!("abs(x) % {k} == 0")),
            "voyelles" => ("", "isvowel(x)".into()),
            "consonnes" => ("", "isalpha(x) && !isvowel(x)".into()),
            "majuscules" => ("", "isupper(x)".into()),
            "minuscules" => ("", "islower(x)".into()),
            "chiffres_texte" => ("", "isdigit(x)".into()),
            "alphanum" => ("", "isalpha(x) || isdigit(x)".into()),
            "longs" => ("", format!("len(x) > {k}")),
            "courts" => ("", format!("len(x) < {k}")),
            "de_longueur" => ("", format!("len(x) == {k}")),
            _ => ("", String::new()),
        }
    }

    fn valeur(&self) -> &'static str {
        match self.transfo {
            "carre" => "x * x",
            "cube" => "x * x * x",
            "double" => "x * 2",
            "triple" => "x * 3",
            "absolue" => "abs(x)",
            "oppose" => "0 - x",
            "en_majuscules" => "upper(x)",
            "en_minuscules" => "lower(x)",
            "longueur" => "len(x)",
            "puissance4" => "x * x * x * x",
            "puissance5" => "x * x * x * x * x",
            "somme_v" => "x + y",
            "produit_v" => "x * y",
            "ecart_v" => "y - x",
            _ => "x",
        }
    }

    /// La recette. `constante` : la valeur de k écrite dans la demande (« plus grands que 10 »).
    /// La mémoire de la recette reste prise (une centaine d'octets par demande comprise).
    pub fn recette(&self, constante: Option<u64>, anglais: bool) -> &'static Recette {
        if self.source == "motif" {
            return self.recette_motif(anglais);
        }
        let k = constante.map_or("k".to_string(), |x| x.to_string());
        let (avant, cond) = self.condition(&k);
        let v = self.valeur();
        // Ce qu'on fait d'un élément retenu.
        let fait = match self.resultat {
            "somme" => format!("s = s + {v};"),
            "produit" => format!("p = p * {};", if v.contains(' ') { format!("({v})") } else { v.to_string() }),
            "compte" => "c = c + 1;".into(),
            "max" => format!("t = {v}; if u == 0 || t > m {{ m = t; u = 1; }}"),
            "min" => format!("t = {v}; if u == 0 || t < m {{ m = t; u = 1; }}"),
            "liste" => format!("push(r, {v});"),
            "au_moins_un" => "return true;".into(),
            "premier" => format!("return {v};"),
            "dernier" => format!("w = {v};"),
            "ecart" => format!("t = {v}; if u == 0 || t > a {{ a = t; }} if u == 0 || t < b {{ b = t; }} u = 1;"),
            _ => "return false;".into(),
        };
        let pas = match self.resultat {
            // « Tous » : l'élément qui ne passe pas le filtre donne la réponse.
            "tous" => format!("{avant}if !({cond}) {{ {fait} }}"),
            // « Retirer » : on garde ce qui ne passe pas le filtre.
            "retirer" => format!("{avant}if !({cond}) {{ push(r, x); }}"),
            _ if cond.is_empty() => fait,
            _ => format!("{avant}if {cond} {{ {fait} }}"),
        };
        let boucle = match self.source {
            "liste" => format!("for x in liste {{ {pas} }}"),
            "jusqua" => format!("x = 1; while x <= n {{ {pas} x = x + 1; }}"),
            "pairs_n" => format!("i = 1; while i <= n {{ x = 2 * i; {pas} i = i + 1; }}"),
            "impairs_n" => format!("i = 1; while i <= n {{ x = 2 * i - 1; {pas} i = i + 1; }}"),
            "voisins" => format!("i = 0; while i + 1 < len(liste) {{ x = liste[i]; y = liste[i + 1]; {pas} i = i + 1; }}"),
            "entre" => format!("x = a; while x <= b {{ {pas} x = x + 1; }}"),
            "lettres" => format!("for x in texte {{ {pas} }}"),
            "mots" => format!("mm = words(texte); for x in mm {{ {pas} }}"),
            "chiffres" => format!("y = abs(n); z = 1; while z == 1 {{ x = y % 10; y = y / 10; {pas} if y == 0 {{ z = 0; }} }}"),
            _ => format!("x = 1; while x <= n {{ if n % x == 0 {{ {pas} }} x = x + 1; }}"),
        };
        // Un texte rendu : les lettres collées, les mots séparés d'une espace ; rien trouvé : « "" ».
        let joint = if self.source == "mots" { "return join(r, \" \");" } else { "return join(r, \"\");" };
        let (debut, fin) = match self.resultat {
            "liste" | "retirer" if self.element_texte() => ("r = [];", joint),
            "premier" if self.element_texte() => ("", "return \"\";"),
            "dernier" if self.element_texte() => ("w = \"\";", "return w;"),
            "somme" => ("s = 0;", "return s;"),
            "produit" => ("p = 1;", "return p;"),
            "compte" => ("c = 0;", "return c;"),
            "max" | "min" => ("m = 0; u = 0;", "return m;"),
            "liste" => ("r = [];", "return r;"),
            "au_moins_un" => ("", "return false;"),
            "premier" => ("", "return 0 - 1;"),
            "dernier" => ("w = 0 - 1;", "return w;"),
            "ecart" => ("a = 0; b = 0; u = 0;", "return a - b;"),
            _ => ("", "return true;"),
        };
        let mut params: Vec<&'static str> = match self.source {
            "liste" | "voisins" => vec!["liste"],
            "entre" => vec!["a", "b"],
            "lettres" | "mots" => vec!["texte"],
            _ => vec!["n"],
        };
        if self.avec_k() && constante.is_none() {
            params.push("k");
        }
        Box::leak(Box::new(Recette {
            nom: Box::leak(self.nom(constante, anglais).into_boxed_str()),
            params: Box::leak(params.into_boxed_slice()),
            rend: match self.resultat {
                "liste" | "retirer" | "premier" | "dernier" if self.element_texte() => T::S,
                "liste" => T::L,
                _ if self.question() => T::B,
                _ => T::N,
            },
            grand: !self.texte() && (self.resultat == "produit" || matches!(self.transfo, "carre" | "cube" | "puissance4" | "puissance5" | "produit_v")),
            plein: matches!(self.resultat, "max" | "min" | "ecart") && self.source == "liste",
            exemple: false,
            corps: Box::leak(format!("{debut} {boucle} {fin}").into_boxed_str()),
        }))
    }

    /// Le nombre de paramètres de la recette sans constante (sans la construire : elle reste en mémoire).
    pub fn nb_params(&self) -> usize {
        usize::from(self.source == "entre") + 1 + usize::from(self.source != "motif" && self.avec_k())
    }

    /// Les sorties (oui, non) d'un motif.
    pub fn sorties_motif(&self) -> (&'static str, &'static str) {
        match self.resultat {
            "valide" => ("Valid", "Invalid"),
            "accepte" => ("Accept", "Discard"),
            _ => ("Found a match!", "Not matched!"),
        }
    }

    /// Un motif (tour 4) : la condition sur le texte, puis l'une des deux sorties.
    fn recette_motif(&self, anglais: bool) -> &'static Recette {
        let (oui, non) = self.sorties_motif();
        let (oui, non) = (format!("return \"{oui}\";"), format!("return \"{non}\";"));
        // Un caractère de mot (\w) à la case i.
        let mot = |i: &str| format!("(isalpha(texte[{i}]) || isdigit(texte[{i}]) || texte[{i}] == \"_\")");
        let corps = match self.filtre {
            "m_a" => format!("if has(texte, \"a\") {{ {oui} }} {non}"),
            "m_ab" => format!("if has(texte, \"ab\") {{ {oui} }} {non}"),
            "m_abb" => format!("if has(texte, \"abb\") {{ {oui} }} {non}"),
            "m_abbb" => format!("if has(texte, \"abbb\") {{ {oui} }} {non}"),
            "m_z" => format!("if has(texte, \"z\") {{ {oui} }} {non}"),
            // « a.*?b$ » : un a, puis n'importe quoi, et un b à la fin.
            "m_a_fin_b" => format!("t = len(texte); if t < 2 {{ {non} }} if texte[t - 1] != \"b\" {{ {non} }} i = 0; while i < t - 1 {{ if texte[i] == \"a\" {{ {oui} }} i = i + 1; }} {non}"),
            // « \Bz\B » : un z entre deux caractères de mot.
            "m_z_milieu" => format!("t = len(texte); i = 1; while i < t - 1 {{ if texte[i] == \"z\" && {} && {} {{ {oui} }} i = i + 1; }} {non}", mot("i - 1"), mot("i + 1")),
            "m_debut_voyelle" => format!("if len(texte) == 0 {{ {non} }} if isvowel(texte[0]) {{ {oui} }} {non}"),
            _ => format!("t = len(texte); if t == 0 {{ {non} }} if isalpha(texte[t - 1]) || isdigit(texte[t - 1]) {{ {oui} }} {non}"),
        };
        Box::leak(Box::new(Recette {
            nom: Box::leak(self.nom(None, anglais).into_boxed_str()),
            params: &["texte"],
            rend: T::S,
            grand: false,
            plein: false,
            exemple: false,
            corps: Box::leak(corps.into_boxed_str()),
        }))
    }

    /// Le nom de la fonction quand la demande n'en donne pas.
    fn nom(&self, constante: Option<u64>, anglais: bool) -> String {
        let t = |fr: &'static str, en: &'static str| if anglais { en } else { fr };
        if self.source == "motif" {
            let m = match self.filtre {
                "m_a" => "a",
                "m_ab" => "ab",
                "m_abb" => "abb",
                "m_abbb" => "abbb",
                "m_a_fin_b" => t("debut_a_fin_b", "starta_endb"),
                "m_z" => t("mot_z", "wordz"),
                "m_z_milieu" => t("mot_z_milieu", "wordz_middle"),
                "m_debut_voyelle" => t("debut_voyelle", "start_vowel"),
                _ => t("fin_alphanum", "end_alnum"),
            };
            let r = match self.resultat {
                "valide" => t("_valide", "_valid"),
                "accepte" => t("_accepte", "_accept"),
                _ => "",
            };
            return format!("{}_{m}{r}", t("motif", "text_match"));
        }
        let resultat = match self.resultat {
            "somme" => t("somme", "sum"),
            "produit" => t("produit", "product"),
            "compte" => t("nombre", "count"),
            "max" => t("plus_grand", "largest"),
            "min" => t("plus_petit", "smallest"),
            "liste" => t("liste", "list"),
            "tous" => t("tous", "all"),
            "au_moins_un" => t("au_moins_un", "any"),
            "premier" => t("premier", "first"),
            "dernier" => t("dernier", "last"),
            "ecart" => t("ecart", "range"),
            "retirer" => t("sans", "remove"),
            _ => t("aucun", "none"),
        };
        let transfo = match self.transfo {
            "carre" => t("carres", "squares"),
            "cube" => t("cubes", "cubes"),
            "double" => t("doubles", "doubles"),
            "triple" => t("triples", "triples"),
            "absolue" => t("valeurs_absolues", "absolute_values"),
            "oppose" => t("opposes", "opposites"),
            "en_majuscules" => t("en_majuscules", "to_uppercase"),
            "en_minuscules" => t("en_minuscules", "to_lowercase"),
            "longueur" => t("longueurs", "lengths"),
            "puissance4" => t("puissances4", "fourth_powers"),
            "puissance5" => t("puissances5", "fifth_powers"),
            "somme_v" => t("sommes", "sums"),
            "produit_v" => t("produits", "products"),
            "ecart_v" => t("ecarts", "differences"),
            _ => "",
        };
        let filtre = match self.filtre {
            "pairs" => t("pairs", "even"),
            "impairs" => t("impairs", "odd"),
            "premiers" => t("premiers", "prime"),
            "positifs" => t("positifs", "positive"),
            "negatifs" => t("negatifs", "negative"),
            "plus_grands" => t("plus_grands", "greater"),
            "plus_petits" => t("plus_petits", "smaller"),
            "multiples" => t("multiples", "multiples"),
            "voyelles" => t("voyelles", "vowels"),
            "consonnes" => t("consonnes", "consonants"),
            "majuscules" => t("majuscules", "uppercase"),
            "minuscules" => t("minuscules", "lowercase"),
            "chiffres_texte" => t("chiffres", "digits"),
            "alphanum" => t("alphanumeriques", "alphanumeric"),
            "longs" => t("plus_longs_que", "longer_than"),
            "courts" => t("plus_courts_que", "shorter_than"),
            "de_longueur" => t("de_longueur", "of_length"),
            _ => "",
        };
        let k = if self.avec_k() { constante.map_or(String::new(), |x| x.to_string()) } else { String::new() };
        let source = match self.source {
            "liste" => t("liste", "numbers"),
            "jusqua" => t("jusqua", "up_to"),
            "chiffres" => t("chiffres", "digits"),
            "entre" => t("entre", "in_range"),
            "lettres" => t("lettres", "chars"),
            "mots" => t("mots", "words"),
            "pairs_n" => t("premiers_pairs", "first_even_numbers"),
            "impairs_n" => t("premiers_impairs", "first_odd_numbers"),
            "voisins" => t("voisins", "adjacent"),
            _ => t("diviseurs", "divisors"),
        };
        [resultat, transfo, filtre, &k, source].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join("_")
    }
}

/// Les suites de trois mots d'une demande (nombres remplacés par #), pour la garde des tournures.
pub fn suites(j: &[Jeton]) -> Vec<String> {
    let mut v: Vec<String> = vec!["<d>".into()];
    v.extend(j.iter().map(|x| match x {
        Jeton::Nombre(_) => "#".to_string(),
        Jeton::Mot(m) => m.to_lowercase(),
        Jeton::Texte(_) => "«»".into(),
        Jeton::Signe(c) => c.to_string(),
    }));
    v.push("<f>".into());
    v.windows(3).map(|w| w.join(" ")).collect()
}

#[derive(Clone, Copy, Debug)]
pub struct Seuils {
    pub case: f32,
    /// Chaque suite de trois mots doit avoir été apprise dans une vraie demande.
    pub suites: bool,
}

pub const SEUILS: Seuils = Seuils { case: 0.9, suites: true };

/// La demande nomme ce que l'on parcourt (de 1 à n se dit de trop de façons : pas contrôlé ici).
fn source_nommee(source: &str, j: &[Jeton]) -> bool {
    let noms: &[&str] = match source {
        "chiffres" => &["chiffre", "chiffres", "digit", "digits"],
        "diviseurs" => &["diviseur", "diviseurs", "divisor", "divisors", "factor", "factors"],
        "liste" => &["liste", "tableau", "list", "array"],
        _ => return true,
    };
    j.iter().any(|x| matches!(x, Jeton::Mot(m) if noms.contains(&m.to_lowercase().as_str())))
}

/// Filtrer l'élément ou ce qu'il devient garde-t-il toujours les mêmes ? (« divisible par 3 » : x ou son carré, pareil.)
fn filtre_indifferent(c: &Combinaison, k: Option<u64>) -> bool {
    c.filtre == "multiples"
        && match (c.transfo, k) {
            ("absolue" | "oppose", _) => true,
            ("double", Some(k)) => k % 2 != 0,
            ("triple", Some(k)) => k % 3 != 0,
            // k sans facteur carré : il divise x² ou x³ seulement s'il divise x.
            ("carre" | "cube", Some(k)) => (2..).take_while(|d: &u64| d * d <= k).all(|d| k % (d * d) != 0),
            _ => false,
        }
}

/// Le filtre est écrit loin de son nom et peut porter sur deux choses : « les carrés des nombres d'une liste
/// plus grands que 10 » (les nombres ou les carrés ?), « the digits of a number greater than 10 ».
fn deux_sens(c: &Combinaison, k: Option<u64>, j: &[Jeton], anglais: bool) -> bool {
    if !c.avec_k() || c.question() {
        return false;
    }
    const NOMS: &[&str] = &["numbers", "elements", "integers", "digits", "divisors", "factors", "nombres", "éléments", "entiers", "chiffres", "diviseurs"];
    const FILTRE: &[&str] = &[
        "that", "which", "who", "greater", "larger", "bigger", "less", "smaller", "divisible", "multiples", "plus", "supérieurs", "supérieur", "supérieures",
        "inférieurs", "inférieur", "inférieures", "qui", "dépassant", "divisibles",
    ];
    let m: Vec<String> = j.iter().filter_map(|x| if let Jeton::Mot(m) = x { Some(m.to_lowercase()) } else { None }).collect();
    let ici = |i: usize| m.get(i).map_or("", String::as_str);
    let transforme = c.transfo != "aucune" && !filtre_indifferent(c, k);
    let Some(n) = m.iter().position(|x| NOMS.contains(&x.as_str())) else {
        // « les carrés des multiples de 3 d'une liste » : le filtre est le nom.
        return transforme && !m.iter().any(|x| x == "multiples");
    };
    let Some(q) = (n + 1..m.len()).find(|&i| FILTRE.contains(&ici(i))) else { return false };
    if q == n + 1 {
        return false;
    }
    // « les valeurs absolues des nombres … plus grands » : l'accord dit que ce sont les nombres.
    let accord = !anglais && c.transfo == "absolue" && (matches!(ici(q), "supérieurs" | "inférieurs") || matches!(ici(q + 1), "grands" | "petits"));
    let nombre = anglais && matches!(c.source, "chiffres" | "diviseurs") && ici(q + 1) != "are";
    (transforme && !accord) || nombre
}

/// L'assemblage lu dans une description (sans « Écris une fonction qui… ») et la valeur de k si elle
/// y est écrite en chiffres. Les deux lectures du JEPA doivent dire pareil sur chaque case.
pub fn comprendre(j: &JepaCode, texte: &str, s: Seuils) -> Option<(Combinaison, Option<u64>)> {
    let jt = jc::jetons(texte);
    if jt.iter().any(|x| matches!(x, Jeton::Texte(_)) || matches!(x, Jeton::Mot(m) if !j.vocabulaire.contains(&m.to_lowercase()))) {
        return None;
    }
    let e = j.encodeur.as_ref()?;
    let z = e.lire(&jc::lire_pour_encodeur(&jt)).z;
    let tr = jc::traits_demande(&jt);
    let meilleur = |p: &[f32]| p.iter().copied().enumerate().max_by(|a, c| a.1.total_cmp(&c.1));
    let lire = |k: usize| -> Option<String> {
        let (i, x) = meilleur(&j.tetes[k].probas(&tr))?;
        let (ie, xe) = meilleur(&e.probas(k, &z))?;
        let c = j.tetes[k].classes.get(i)?;
        (e.tetes[k].0.get(ie) == Some(c) && x.min(xe) >= s.case).then(|| c.clone())
    };
    if lire(0)? != "combiner" {
        return None;
    }
    let dans = |l: &'static [&'static str], k: usize| -> Option<&'static str> {
        let c = lire(k)?;
        l.iter().find(|x| **x == c).copied()
    };
    let c = Combinaison { source: dans(SOURCES, 1)?, filtre: dans(FILTRES, 2)?, transfo: dans(TRANSFOS, 3)?, resultat: dans(RESULTATS, 4)? };
    if !c.valable() {
        return None;
    }
    // La source doit être nommée : « les multiples de 14 d'un nombre » ne dit ni ses chiffres ni ses diviseurs.
    if !source_nommee(c.source, &jt) {
        return None;
    }
    // Chaque mot doit avoir été appris avec chacune des quatre classes lues.
    for x in &jt {
        if let Jeton::Mot(m) = x {
            let m = m.to_lowercase();
            for (k, v) in [c.source, c.filtre, c.transfo, c.resultat].iter().enumerate() {
                if !j.vocabulaire.contains(&format!("\u{2}{}={v}\t{m}", k + 1)) {
                    return None;
                }
            }
        }
    }
    if s.suites && suites(&jt).iter().any(|x| !j.vocabulaire.contains(&format!("\u{3}{x}"))) {
        return None;
    }
    // Les nombres écrits : le 1 de « de 1 à n », puis seulement la valeur de k.
    let mut n: Vec<u64> = jt.iter().filter_map(|x| if let Jeton::Nombre(n) = x { Some(*n) } else { None }).collect();
    if c.source == "jusqua" && let Some(p) = n.iter().position(|x| *x == 1) {
        // « les multiples de 1 de 1 à n » : lequel est la borne ? Se taire.
        if n.iter().filter(|x| **x == 1).count() > 1 {
            return None;
        }
        n.remove(p);
    }
    // À deux sens : se taire.
    if deux_sens(&c, n.first().copied(), &jt, super::en_anglais(texte)) {
        return None;
    }
    match (c.avec_k(), n.as_slice()) {
        (_, []) => Some((c, None)),
        (true, [k]) if c.filtre != "multiples" || *k >= 1 => {
            // Un nombre et une lettre k à la fois : deux valeurs, on ne sait pas laquelle est la bonne.
            let lettre = jt.iter().any(|x| matches!(x, Jeton::Mot(m) if m == "k"));
            // Au-delà, l'entier de C ne suffirait plus partout.
            (!lettre && *k <= 1_000_000_000).then_some((c, Some(*k)))
        }
        _ => None,
    }
}

/// La fonction demandée (assemblée), ou `None` : mêmes contrôles que les recettes écrites à la main.
pub fn ecrire_avec(j: &JepaCode, demande: &str, s: Seuils) -> Option<(String, String)> {
    let d = super::lire(demande)?;
    let (c, k) = comprendre(j, &d.texte, s)?;
    super::rendre(c.recette(k, super::en_anglais(demande)), demande, &d, super::SEUILS)
}

fn charge() -> Option<&'static JepaCode> {
    static C: std::sync::OnceLock<Option<JepaCode>> = std::sync::OnceLock::new();
    C.get_or_init(|| JepaCode::depuis_octets(&crate::poids_livre("jepa-code-combiner.bin")?)).as_ref()
}

/// L'algorithme assemblé demandé, avec les poids livrés : (langage, code), ou `None`.
pub fn repondre(demande: &str) -> Option<(String, String)> {
    ecrire_avec(charge()?, demande, SEUILS)
}

/// Chaque pièce de l'assemblage est-elle nommée dans la description ? (« even » pour « pairs »…) Écarte les
/// assemblages qui passent les trois tests par hasard (« perfect square » → « un chiffre premier »).
pub fn nomme(c: &Combinaison, texte: &str) -> bool {
    let t = format!(" {} ", texte.to_lowercase().replace(['.', ',', '(', ')', '\'', '"'], " ").split_whitespace().collect::<Vec<_>>().join(" "));
    let un = |l: &[&str]| l.iter().any(|m| t.contains(m));
    if c.source == "motif" {
        // Tour 4 : le motif doit être décrit (les nombres de b écrits en lettres ou en chiffres).
        let suivi = un(&["followed by", "suivi d", "suivie d"]);
        let b_nombre = |l: &[&str]| suivi && un(l);
        let motif = match c.filtre {
            "m_a" => b_nombre(&["zero or more", "zero or one", "zéro ou plus", "zéro ou un", "zéro ou plusieurs"]),
            "m_ab" => b_nombre(&["one or more", "un ou plusieurs", "au moins un b"]),
            "m_abb" => b_nombre(&["two to three", "two or three", "2 to 3", "two b", "deux à trois", "deux ou trois", "deux b"]),
            "m_abbb" => b_nombre(&["three b", "3 b", "trois b"]),
            "m_a_fin_b" => un(&["ending in b", "ends with b", "ending with b", "end in b", "se termin", "finit par b", "finissant par b"]),
            "m_z" => un(&[" z "]) && !un(&["not at the start", "pas au début", "middle", "milieu"]),
            "m_z_milieu" => un(&[" z "]) && un(&["not at the start", "pas au début", "middle", "milieu", "ni au début"]),
            "m_debut_voyelle" => un(&["start", "begin", "commence", "début"]) && un(&["vowel", "voyelle"]),
            _ => un(&["end", "finit", "termin", "fin "]) && un(&["alphanumeric", "alphanum"]),
        };
        return motif;
    }
    let source = match c.source {
        "liste" => un(&["liste", "tableau", "list", "array", "tuple", "items", "elements", "numbers", "sequence"]),
        "jusqua" => un(&["de 1 à n", "jusqu à n", " n ", "first n", "1 to n", "series", "natural numbers", "upto", "up to"]),
        "entre" => un(&["entre", "intervalle", "range", "between", " l and r", "interval"]),
        "chiffres" => un(&["chiffre", "digit"]),
        "diviseurs" => un(&["diviseur", "divisor", "factor"]),
        "lettres" => un(&["chaîne", "caractère", "lettre", "texte", "string", "character", "letter", "text", "word"]),
        "pairs_n" => un(&["even natural", "first n even", "n even", "premiers nombres pairs", "premiers pairs", "nombres pairs"]),
        "impairs_n" => un(&["odd natural", "first n odd", "n odd", "premiers nombres impairs", "premiers impairs", "nombres impairs"]),
        "voisins" => un(&["consecutive", "adjacent", "neighbo", "voisin", "consécuti", "successi", "côte à côte"]),
        _ => un(&["mot", "phrase", "word", "sentence", "string"]),
    };
    let filtre = match c.filtre {
        "aucun" => true,
        "pairs" => un(&["pair", "even"]),
        "impairs" => un(&["impair", "odd"]),
        "premiers" => un(&["premier", "prime"]),
        "positifs" => un(&["positi", "positive"]),
        "negatifs" => un(&["négati", "negative"]),
        "plus_grands" => un(&["plus grand", "supérieur", "dépass", "greater", "larger", "bigger", "more than", "above", "exceed"]),
        "plus_petits" => un(&["plus petit", "inférieur", "less", "smaller", "lower than", "below", "fewer"]),
        "multiples" => un(&["multiple", "divisible", "multiple"]),
        "voyelles" => un(&["voyelle", "vowel"]),
        "consonnes" => un(&["consonne", "consonant"]),
        "majuscules" => un(&["majuscule", "upper", "capital"]),
        "minuscules" => un(&["minuscule", "lower", "small letter"]),
        "chiffres_texte" => un(&["chiffre", "digit", "numeric", "number"]),
        "alphanum" => un(&["alphanum", "lettres et chiffres", "alphanumeric", "letters and numbers", "letters and digits"]),
        _ => un(&["longueur", "lettres", "length", "long", "short", "characters"]),
    };
    let transfo = match c.transfo {
        "aucune" => true,
        "carre" => un(&["carré", "square", "²"]),
        "cube" => un(&["cube", "³"]),
        "double" => un(&["double", "twice"]),
        "triple" => un(&["triple", "three times"]),
        "absolue" => un(&["absolue", "absolute"]),
        "oppose" => un(&["opposé", "opposite", "negat"]),
        "en_majuscules" => un(&["majuscule", "upper", "capital"]),
        "en_minuscules" => un(&["minuscule", "lower"]),
        "puissance4" => un(&["fourth power", "4th power", "power 4", "puissance 4", "quatrième puissance", "⁴"]),
        "puissance5" => un(&["fifth power", "5th power", "power 5", "puissance 5", "cinquième puissance", "⁵"]),
        "somme_v" => un(&["add", "sum", "somme", "additionn", "ajout"]),
        "produit_v" => un(&["multipl", "product", "produit"]),
        "ecart_v" => un(&["difference", "différence", "écart", "subtract", "soustr"]),
        _ => un(&["longueur", "length", "long"]),
    };
    let resultat = match c.resultat {
        "somme" => un(&["somme", "additionn", "sum", "total", "add"]),
        "produit" => un(&["produit", "multipli", "product", "multiply"]),
        "compte" => un(&["nombre de", "combien", "compte", "count", "number of", "how many"]),
        "max" => un(&["plus grand", "plus long", "max", "largest", "greatest", "biggest", "longest", "highest"]),
        "min" => un(&["plus petit", "plus court", "min", "smallest", "least", "shortest", "lowest"]),
        "liste" => un(&["liste", "garde", "extrai", "renvoie", "donne", "list", "keep", "extract", "return", "filter", "except", "only", "find", "get", "convert"]),
        "tous" => un(&["tous", "toutes", "que des", "all", "every", "only"]),
        "au_moins_un" => un(&["au moins", "contient", "any", "at least", "contain", "exist", "check"]),
        "aucun" => un(&["aucun", "no ", "none", "not contain", "without"]),
        "premier" => un(&["premier", "première", "first"]),
        "dernier" => un(&["dernier", "dernière", "last"]),
        "ecart" => un(&["écart", "différence", "difference", "range"]),
        _ => un(&["supprim", "retir", "enlève", "efface", "sans ", "remove", "delete", "strip", "without"]),
    };
    source && filtre && transfo && resultat
}

/// Tour 3 (09/12) : la description d'une fonction à compléter (une docstring écrite par des gens), lue plus
/// largement que `comprendre` : les mots inconnus sont sautés et les suites de mots ne sont pas exigées. En
/// échange, les deux lectures du JEPA doivent s'accorder et chaque pièce doit être nommée (`nomme`).
pub fn comprendre_large(j: &JepaCode, texte: &str) -> Option<(Combinaison, Option<u64>)> {
    let jt: Vec<Jeton> = jc::jetons(texte).into_iter().filter(|x| match x {
        Jeton::Mot(m) => j.vocabulaire.contains(&m.to_lowercase()),
        Jeton::Texte(_) => false,
        _ => true,
    }).collect();
    let e = j.encodeur.as_ref()?;
    let z = e.lire(&jc::lire_pour_encodeur(&jt)).z;
    let tr = jc::traits_demande(&jt);
    let meilleur = |p: &[f32]| p.iter().copied().enumerate().max_by(|a, c| a.1.total_cmp(&c.1));
    let lire = |k: usize| -> Option<String> {
        let (i, x) = meilleur(&j.tetes[k].probas(&tr))?;
        let (ie, xe) = meilleur(&e.probas(k, &z))?;
        let c = j.tetes[k].classes.get(i)?;
        (e.tetes[k].0.get(ie) == Some(c) && x.min(xe) >= 0.6).then(|| c.clone())
    };
    if lire(0)? != "combiner" {
        return None;
    }
    let dans = |l: &'static [&'static str], k: usize| -> Option<&'static str> {
        let c = lire(k)?;
        l.iter().find(|x| **x == c).copied()
    };
    let c = Combinaison { source: dans(SOURCES, 1)?, filtre: dans(FILTRES, 2)?, transfo: dans(TRANSFOS, 3)?, resultat: dans(RESULTATS, 4)? };
    if !c.valable() || !nomme(&c, texte) {
        return None;
    }
    // La valeur de k : seulement si un seul nombre est écrit (sinon elle vient des paramètres).
    let n: Vec<u64> = jt.iter().filter_map(|x| if let Jeton::Nombre(n) = x { Some(*n) } else { None }).collect();
    Some((c, match n.as_slice() {
        [k] if c.avec_k() && *k <= 1_000_000_000 => Some(*k),
        _ => None,
    }))
}

/// Les poids livrés du combiner.
pub fn charge_livre() -> Option<&'static JepaCode> {
    charge()
}

/// Les assemblages que le JEPA propose lui-même pour une description, du plus probable au moins probable
/// (auto-amélioration, 09/12) : chaque pièce est notée par ses deux lectures (classeur et encodeur), la note d'un
/// assemblage est le produit des notes de ses pièces. Seuls ceux qui ont `params` paramètres ; au plus `combien`.
pub fn propositions(j: &JepaCode, texte: &str, params: usize, combien: usize) -> Vec<(Combinaison, f32)> {
    let jt: Vec<Jeton> = jc::jetons(texte)
        .into_iter()
        .filter(|x| match x {
            Jeton::Mot(m) => j.vocabulaire.contains(&m.to_lowercase()),
            Jeton::Texte(_) => false,
            _ => true,
        })
        .collect();
    let tr = jc::traits_demande(&jt);
    let z = j.encodeur.as_ref().map(|e| e.lire(&jc::lire_pour_encodeur(&jt)).z);
    // Pour chaque tête (1 à 4 : source, filtre, transformation, résultat) : la note de chaque classe.
    let notes: Vec<std::collections::HashMap<String, f32>> = (1..5)
        .map(|k| {
            let mut m: std::collections::HashMap<String, f32> = Default::default();
            if let Some(t) = j.tetes.get(k) {
                for (c, p) in t.classes.iter().zip(t.probas(&tr)) {
                    *m.entry(c.clone()).or_default() += p / 2.0;
                }
            }
            if let (Some(e), Some(z)) = (&j.encodeur, &z) {
                for (c, p) in e.tetes[k].0.iter().zip(e.probas(k, z)) {
                    *m.entry(c.clone()).or_default() += p / 2.0;
                }
            }
            m
        })
        .collect();
    let note = |k: usize, c: &str| notes[k].get(c).copied().unwrap_or(0.0);
    let mut v: Vec<(Combinaison, f32)> = Combinaison::toutes()
        .into_iter()
        .filter(|c| c.nb_params() == params)
        .map(|c| (c, note(0, c.source) * note(1, c.filtre) * note(2, c.transfo) * note(3, c.resultat)))
        .filter(|(_, p)| *p > 0.0)
        .collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v.truncate(combien);
    v
}

/// `comprendre_large` avec les poids livrés.
pub fn lire_description(texte: &str) -> Option<(Combinaison, Option<u64>)> {
    comprendre_large(charge()?, texte)
}

#[cfg(test)]
mod essais {
    use super::super::{executer, Val};
    use super::*;

    fn c(source: &'static str, filtre: &'static str, transfo: &'static str, resultat: &'static str) -> Combinaison {
        Combinaison { source, filtre, transfo, resultat }
    }

    #[test]
    fn assemble_juste() {
        let l = || Val::L(vec![3, -2, 8, 0, 7, 4]);
        let f = |x: Combinaison| executer(x.recette(None, false), &[l()]);
        assert_eq!(f(c("liste", "pairs", "carre", "somme")), Some(Val::N(4 + 64 + 16)));
        assert_eq!(f(c("liste", "premiers", "aucune", "compte")), Some(Val::N(2)));
        assert_eq!(f(c("liste", "positifs", "double", "liste")), Some(Val::L(vec![6, 16, 14, 8])));
        assert_eq!(f(c("liste", "aucun", "oppose", "max")), Some(Val::N(2)));
        assert_eq!(f(c("liste", "pairs", "aucune", "tous")), Some(Val::B(false)));
        assert_eq!(executer(c("chiffres", "impairs", "cube", "somme").recette(None, false), &[Val::N(123)]), Some(Val::N(28)));
        assert_eq!(executer(c("diviseurs", "pairs", "aucune", "somme").recette(None, false), &[Val::N(12)]), Some(Val::N(2 + 4 + 6 + 12)));
        assert_eq!(executer(c("jusqua", "multiples", "carre", "somme").recette(Some(3), false), &[Val::N(10)]), Some(Val::N(9 + 36 + 81)));
        assert_eq!(executer(c("liste", "plus_grands", "aucune", "compte").recette(None, true), &[l(), Val::N(3)]), Some(Val::N(3)));
        // Tour 1 de l'auto-amélioration (09/12).
        assert_eq!(f(c("liste", "impairs", "aucune", "premier")), Some(Val::N(3)));
        assert_eq!(f(c("liste", "negatifs", "aucune", "premier")), Some(Val::N(-2)));
        assert_eq!(f(c("liste", "pairs", "carre", "dernier")), Some(Val::N(16)));
        assert_eq!(executer(c("liste", "plus_grands", "aucune", "premier").recette(Some(100), false), &[l()]), Some(Val::N(-1)));
        assert_eq!(f(c("liste", "aucun", "aucune", "ecart")), Some(Val::N(10)));
        assert_eq!(executer(c("entre", "impairs", "aucune", "somme").recette(None, true), &[Val::N(2), Val::N(5)]), Some(Val::N(8)));
        assert_eq!(executer(c("entre", "multiples", "aucune", "compte").recette(None, true), &[Val::N(1), Val::N(10), Val::N(3)]), Some(Val::N(3)));
        // Tour 2 : les textes.
        let t = || Val::S("Le Chat a 3 yeux".into());
        let g = |x: Combinaison| executer(x.recette(None, true), &[t()]);
        assert_eq!(g(c("lettres", "voyelles", "aucune", "compte")), Some(Val::N(5)));
        assert_eq!(g(c("lettres", "voyelles", "aucune", "retirer")), Some(Val::S("L Cht  3 yx".into())));
        assert_eq!(g(c("lettres", "majuscules", "aucune", "liste")), Some(Val::S("LC".into())));
        assert_eq!(g(c("lettres", "chiffres_texte", "aucune", "premier")), Some(Val::S("3".into())));
        assert_eq!(g(c("mots", "aucun", "longueur", "max")), Some(Val::N(4)));
        assert_eq!(g(c("mots", "aucun", "en_majuscules", "liste")), Some(Val::S("LE CHAT A 3 YEUX".into())));
        assert_eq!(executer(c("mots", "longs", "aucune", "retirer").recette(Some(2), true), &[t()]), Some(Val::S("Le a 3".into())));
        assert!(!c("liste", "voyelles", "aucune", "compte").valable() && !c("lettres", "pairs", "aucune", "compte").valable());
    }

    #[test]
    fn se_tait_quand_le_filtre_a_deux_sens() {
        let d = |x: Combinaison, k: Option<u64>, t: &str, en: bool| deux_sens(&x, k, &jc::jetons(t), en);
        let carres = c("liste", "plus_grands", "carre", "somme");
        assert!(d(carres, Some(10), "calcule la somme des carrés des nombres d'une liste plus grands que 10", false));
        assert!(!d(carres, Some(10), "calcule la somme des carrés des nombres plus grands que 10 d'une liste", false));
        assert!(d(carres, Some(100_000), "find the sum of the squares of the numbers in a list greater than 100000", true));
        assert!(!d(carres, Some(10), "find the sum of the squares of the numbers greater than 10 in a list", true));
        let cubes = c("chiffres", "multiples", "cube", "somme");
        assert!(d(cubes, Some(27), "find the sum of the cubes of all the digits of a number that are divisible by 27", true));
        assert!(!d(cubes, Some(3), "find the sum of the cubes of all the digits of a number that are divisible by 3", true));
        let chiffres = c("chiffres", "plus_grands", "aucune", "somme");
        assert!(d(chiffres, Some(10), "find the sum of the digits of a number greater than 10", true));
        assert!(!d(chiffres, Some(5), "find the sum of the digits of a number that are greater than 5", true));
        assert!(!d(chiffres, Some(5), "calcule la somme des chiffres d'un nombre plus grands que 5", false));
        let absolues = c("liste", "plus_grands", "absolue", "somme");
        assert!(!d(absolues, Some(5), "calcule la somme des valeurs absolues des nombres d'une liste plus grands que 5", false));
        assert!(d(absolues, Some(5), "calcule la somme des valeurs absolues des nombres d'une liste qui dépassent 5", false));
        let multiples = c("liste", "multiples", "carre", "somme");
        assert!(!d(multiples, Some(4), "calcule la somme des carrés des multiples de 4 d'une liste", false));
        assert!(d(multiples, None, "find the sum of the squares of the numbers in a list that are divisible by k", true));
        assert!(!d(c("liste", "multiples", "oppose", "somme"), None, "find the sum of the opposites of the numbers in a list that are divisible by k", true));
    }

    #[test]
    fn nb_params_comme_la_recette() {
        for c in Combinaison::toutes() {
            assert_eq!(c.nb_params(), c.recette(None, true).params.len(), "{c:?}");
        }
    }

    #[test]
    fn noms_tous_differents() {
        for en in [false, true] {
            let v: Vec<&str> = Combinaison::toutes().iter().map(|x| x.recette(None, en).nom).collect();
            let s: std::collections::HashSet<&&str> = v.iter().collect();
            assert_eq!(s.len(), v.len());
        }
        assert_eq!(c("liste", "pairs", "carre", "somme").recette(None, true).nom, "sum_squares_even_numbers");
    }
}
