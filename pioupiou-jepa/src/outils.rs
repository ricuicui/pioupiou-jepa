// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Petits outils que Pioupiou fait lui-même, sans modèle de langage : compter les mots,
//! convertir des unités, relever les montants, les dates ou les références d'un texte.
//! Chaque outil renvoie `None` quand il ne trouve rien de sûr : la demande part alors à l'IA.

use crate::calcul::{ecrire_nombre, lire_nombre};
use crate::jeu::{MOIS_EN, MOIS_FR};

/// Un nombre à l'anglaise : « 1,250.75 ».
fn ecrire_nombre_en(v: f64) -> String {
    ecrire_nombre(v).replace(',', ".").replace('\u{202f}', ",").replace('−', "-")
}

fn nombre(v: f64, en: bool) -> String {
    if en { ecrire_nombre_en(v) } else { ecrire_nombre(v) }
}

// ——— Langue de la demande ———

/// La demande est-elle en anglais ? Mots-outils des deux langues, et les accents comptent
/// pour le français (« How many words is this? » → anglais, même sans « the »).
pub fn anglais(texte: &str) -> bool {
    const EN: &[&str] = &[
        "what", "whats", "how", "much", "many", "is", "are", "the", "of", "to", "into", "in", "and", "an", "this", "that", "take", "off", "add",
        "convert", "calculate", "compute", "times", "divided", "multiplied", "by", "minus", "percent", "words", "word", "text", "has", "please",
        "thanks", "give", "list", "extract", "from", "with", "for", "on", "at", "it", "me", "my", "your", "can", "do", "does", "which", "who",
        "when", "where", "day", "date", "today", "tomorrow", "until", "ago", "since", "week", "weeks", "days", "time", "s", "find", "tell", "all",
        "here", "there", "mentioned", "amounts", "dates", "sums", "money", "compare", "versions", "difference", "differences", "between",
    ];
    const FR: &[&str] = &[
        "combien", "font", "fait", "quel", "quelle", "quels", "quelles", "est", "sont", "le", "la", "les", "de", "du", "des", "un", "une", "et", "en",
        "au", "aux", "ce", "ces", "cette", "calcule", "calcul", "convertis", "conversion", "applique", "remise", "ajoute", "enlève", "retire", "fois",
        "divisé", "par", "moins", "sur", "pour", "dans", "mots", "mot", "texte", "merci", "stp", "svp", "moi", "quoi", "jours", "jour", "semaine",
        "aujourd", "hui", "demain", "il", "y", "on", "nous", "relève", "liste", "sommes", "montants", "échéances", "ça", "fais", "donne", "compare",
        "entre", "avec", "depuis", "avant", "tombe", "était", "c", "j", "l", "d", "qu",
    ];
    let bas = texte.to_lowercase();
    let mots: Vec<&str> = bas.split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).collect();
    let compte = |l: &[&str]| mots.iter().filter(|m| l.contains(m)).count();
    let accents = usize::from(bas.contains(['é', 'è', 'ê', 'à', 'ù', 'ç', 'ô', 'î', 'û']));
    compte(EN) > compte(FR) + accents
}

// ——— Compter les mots ———

/// « Ce texte compte 12 mots. »
pub fn compter_mots(texte: &str, en: bool) -> Option<String> {
    let n = texte.split_whitespace().filter(|m| m.chars().any(char::is_alphanumeric)).count();
    if n == 0 {
        return None;
    }
    Some(match (en, n) {
        (true, 1) => "This text has 1 word.".to_string(),
        (true, _) => format!("This text has {n} words."),
        (false, 1) => "Ce texte compte 1 mot.".to_string(),
        (false, _) => format!("Ce texte compte {n} mots."),
    })
}

// ——— Conversion d'unités ———

#[derive(Clone, Copy, PartialEq)]
enum Grandeur {
    Longueur,
    Masse,
    Volume,
    Temperature,
    Vitesse,
    Surface,
}

/// Une unité : ses abréviations (la première est celle qu'on écrit), ses noms en français et
/// en anglais (singulier, pluriel ; le premier couple est celui qu'on écrit par défaut), sa
/// grandeur et sa valeur dans l'unité de base (mètre, kilo, litre ; pour les températures,
/// 0 = Celsius, 1 = Fahrenheit, 2 = Kelvin).
struct Unite {
    abreviations: &'static [&'static str],
    fr: &'static [(&'static str, &'static str)],
    en: &'static [(&'static str, &'static str)],
    grandeur: Grandeur,
    valeur: f64,
}

const fn u(abreviations: &'static [&'static str], fr: &'static [(&'static str, &'static str)], en: &'static [(&'static str, &'static str)], grandeur: Grandeur, valeur: f64) -> Unite {
    Unite { abreviations, fr, en, grandeur, valeur }
}

const UNITES: &[Unite] = &[
    u(&["km"], &[("kilomètre", "kilomètres")], &[("kilometre", "kilometres"), ("kilometer", "kilometers")], Grandeur::Longueur, 1000.0),
    u(&["m"], &[("mètre", "mètres")], &[("metre", "metres"), ("meter", "meters")], Grandeur::Longueur, 1.0),
    u(&["cm"], &[("centimètre", "centimètres")], &[("centimetre", "centimetres"), ("centimeter", "centimeters")], Grandeur::Longueur, 0.01),
    u(&["mm"], &[("millimètre", "millimètres")], &[("millimetre", "millimetres"), ("millimeter", "millimeters")], Grandeur::Longueur, 0.001),
    u(&[], &[("mile", "miles")], &[("mile", "miles")], Grandeur::Longueur, 1609.344),
    u(&["ft"], &[("pied", "pieds")], &[("foot", "feet")], Grandeur::Longueur, 0.3048),
    u(&[], &[("pouce", "pouces")], &[("inch", "inches")], Grandeur::Longueur, 0.0254),
    u(&["yd"], &[("yard", "yards")], &[("yard", "yards")], Grandeur::Longueur, 0.9144),
    u(&["t"], &[("tonne", "tonnes")], &[("tonne", "tonnes")], Grandeur::Masse, 1000.0),
    u(&["kg"], &[("kilo", "kilos"), ("kilogramme", "kilogrammes")], &[("kilo", "kilos"), ("kilogram", "kilograms")], Grandeur::Masse, 1.0),
    u(&["g"], &[("gramme", "grammes")], &[("gram", "grams"), ("gramme", "grammes")], Grandeur::Masse, 0.001),
    u(&["lb", "lbs"], &[("livre", "livres")], &[("pound", "pounds")], Grandeur::Masse, 0.453_592_37),
    u(&["oz"], &[("once", "onces")], &[("ounce", "ounces")], Grandeur::Masse, 0.028_349_523_125),
    u(&["l"], &[("litre", "litres")], &[("litre", "litres"), ("liter", "liters")], Grandeur::Volume, 1.0),
    u(&["cl"], &[("centilitre", "centilitres")], &[("centilitre", "centilitres"), ("centiliter", "centiliters")], Grandeur::Volume, 0.01),
    u(&["ml"], &[("millilitre", "millilitres")], &[("millilitre", "millilitres"), ("milliliter", "milliliters")], Grandeur::Volume, 0.001),
    u(&[], &[("gallon", "gallons")], &[("gallon", "gallons")], Grandeur::Volume, 3.785_411_784),
    u(&[], &[("pinte", "pintes")], &[("pint", "pints")], Grandeur::Volume, 0.473_176_473),
    u(&["°c", "c"], &[("celsius", "celsius")], &[("celsius", "celsius")], Grandeur::Temperature, 0.0),
    u(&["°f", "f"], &[("fahrenheit", "fahrenheit")], &[("fahrenheit", "fahrenheit")], Grandeur::Temperature, 1.0),
    u(&["k"], &[("kelvin", "kelvins")], &[("kelvin", "kelvins")], Grandeur::Temperature, 2.0),
    // Vitesses (en mètres par seconde) et surfaces (en mètres carrés).
    u(&["km/h", "kmh"], &[("kilomètre-heure", "kilomètres-heure")], &[("kilometre per hour", "kilometres per hour")], Grandeur::Vitesse, 1.0 / 3.6),
    u(&["mph"], &[("mile par heure", "miles par heure")], &[("mile per hour", "miles per hour")], Grandeur::Vitesse, 0.447_04),
    u(&["m/s"], &[("mètre par seconde", "mètres par seconde")], &[("metre per second", "metres per second")], Grandeur::Vitesse, 1.0),
    u(&["nd"], &[("nœud", "nœuds"), ("noeud", "noeuds")], &[("knot", "knots")], Grandeur::Vitesse, 0.514_444),
    u(&["m²", "m2"], &[("mètre carré", "mètres carrés")], &[("square metre", "square metres")], Grandeur::Surface, 1.0),
    u(&["km²", "km2"], &[("kilomètre carré", "kilomètres carrés")], &[("square kilometre", "square kilometres")], Grandeur::Surface, 1e6),
    u(&["cm²", "cm2"], &[("centimètre carré", "centimètres carrés")], &[("square centimetre", "square centimetres")], Grandeur::Surface, 1e-4),
    u(&["ha"], &[("hectare", "hectares")], &[("hectare", "hectares")], Grandeur::Surface, 1e4),
    u(&[], &[("acre", "acres")], &[("acre", "acres")], Grandeur::Surface, 4_046.856_422_4),
    u(&["ft²", "ft2", "sqft"], &[("pied carré", "pieds carrés")], &[("square foot", "square feet")], Grandeur::Surface, 0.092_903_04),
];

/// L'unité qui commence `texte` (« km en miles » → km), sans « degrés » ni « de » :
/// (unité, mot tel qu'écrit, en minuscules).
fn unite(texte: &str) -> Option<(&'static Unite, String)> {
    let mots: Vec<String> = texte
        .split_whitespace()
        .map(|m| m.trim_matches(|c: char| !c.is_alphanumeric() && c != '°').to_lowercase())
        .filter(|m| !m.is_empty() && !matches!(m.as_str(), "degré" | "degrés" | "degre" | "degres" | "degree" | "degrees" | "de" | "d" | "of"))
        .collect();
    let premier = mots.first()?;
    let nomme = |x: &Unite| x.abreviations.contains(&premier.as_str()) || x.fr.iter().chain(x.en).any(|(s, p)| s == premier || p == premier);
    let unite = UNITES.iter().find(|x| nomme(x))?;
    // « livres sterling » est une monnaie, pas une masse.
    if unite.grandeur == Grandeur::Masse && mots.get(1).is_some_and(|m| m == "sterling") {
        return None;
    }
    Some((unite, premier.clone()))
}

/// Le nom de l'unité à écrire après `v`, dans la langue de la réponse : l'abréviation si la
/// demande l'a employée, sinon le nom accordé (« 0,62 mile », « 1.5 miles », « 2 feet »).
fn nom_unite(unite: &Unite, tape: &str, v: f64, texte_v: &str, en: bool) -> String {
    if unite.grandeur == Grandeur::Temperature {
        return ["°C", "°F", "K"][unite.valeur as usize].to_string();
    }
    if unite.abreviations.contains(&tape) {
        return unite.abreviations[0].to_string();
    }
    let noms = if en { unite.en } else { unite.fr };
    // La variante de la demande si elle est de la bonne langue (« meters », « kilogrammes »).
    let (sing, plur) = noms.iter().find(|(s, p)| *s == tape || *p == tape).unwrap_or(&noms[0]);
    // Français : pluriel à partir de 2 ; anglais : singulier pour 1 tout juste.
    let pluriel = if en { texte_v != "1" && texte_v != "-1" } else { v.abs() >= 2.0 };
    if pluriel { plur.to_string() } else { sing.to_string() }
}

/// Un nombre de mesure : deux décimales, mais trois chiffres significatifs pour les petites
/// valeurs (« 1 mm = 0,000001 km », pas « 0 km »).
fn nombre_mesure(v: f64, en: bool) -> String {
    if v == 0.0 || v.abs() >= 0.01 {
        return nombre(v, en);
    }
    let decimales = ((-v.abs().log10()).ceil() as usize + 2).min(15);
    let mut s = format!("{:.*}", decimales, v.abs());
    while s.ends_with('0') {
        s.pop();
    }
    let s = if en { s } else { s.replace('.', ",") };
    if v < 0.0 { format!("{}{s}", if en { "-" } else { "−" }) } else { s }
}

fn en_celsius(v: f64, echelle: f64) -> f64 {
    match echelle as u8 {
        0 => v,
        1 => (v - 32.0) * 5.0 / 9.0,
        _ => v - 273.15,
    }
}

fn depuis_celsius(c: f64, echelle: f64) -> f64 {
    match echelle as u8 {
        0 => c,
        1 => c * 9.0 / 5.0 + 32.0,
        _ => c + 273.15,
    }
}

/// « 15 km en miles » → « 15 km = 9,32 miles ». Les monnaies n'y sont pas (le cours change).
pub fn convertir(texte: &str, en: bool) -> Option<String> {
    let c: Vec<char> = texte.chars().collect();
    let debut = c.iter().position(char::is_ascii_digit)?;
    let negatif = debut > 0 && matches!(c[debut - 1], '-' | '−');
    let mut i = debut;
    let mut valeur = lire_nombre(&c, &mut i);
    if negatif {
        valeur = -valeur;
    }
    let reste: String = c[i..].iter().collect();
    let (u1, tape1) = unite(&reste)?;
    let bas = reste.to_lowercase();
    let cible = [" en ", " to ", " in ", " into "].iter().filter_map(|m| bas.find(m).map(|p| p + m.len())).min()?;
    let (u2, tape2) = unite(bas.get(cible..)?)?;
    if u1.grandeur != u2.grandeur || std::ptr::eq(u1, u2) {
        return None;
    }
    // Une mesure en deux parties (« 6 pieds 2 pouces », « 1 kg 500 g ») : la seconde compte.
    let mut seconde: Option<(f64, &'static Unite, String)> = None;
    {
        let apres_unite: String = reste.trim_start().splitn(2, char::is_whitespace).nth(1).unwrap_or("").to_string();
        let a: Vec<char> = apres_unite.trim_start().chars().collect();
        let avant_cible = bas.get(..cible).unwrap_or("").len() > reste.len() - apres_unite.trim_start().len();
        if a.first().is_some_and(char::is_ascii_digit) && avant_cible && u1.grandeur != Grandeur::Temperature {
            let mut k = 0;
            let n2 = lire_nombre(&a, &mut k);
            let suite: String = a[k..].iter().collect();
            if let Some((u3, tape3)) = unite(&suite).filter(|(u, _)| u.grandeur == u1.grandeur && !std::ptr::eq(*u, u1) && !std::ptr::eq(*u, u2)) {
                seconde = Some((n2, u3, tape3));
            }
        }
    }
    let base = valeur * u1.valeur + seconde.as_ref().map_or(0.0, |(n, u, _)| n * u.valeur);
    // Une température se lit au dixième de degré (« 21,1 °C », pas « 21,11 ») ; au centième
    // avec des kelvins (0 K = −273,15 °C).
    let kelvin = u1.valeur == 2.0 || u2.valeur == 2.0;
    let resultat = if u1.grandeur == Grandeur::Temperature {
        let r = depuis_celsius(en_celsius(valeur, u1.valeur), u2.valeur);
        if kelvin { (r * 100.0).round() / 100.0 } else { (r * 10.0).round() / 10.0 }
    } else {
        base / u2.valeur
    };
    let (t1, t2) = (nombre_mesure(valeur, en), nombre_mesure(resultat, en));
    let gallon = if [u1, u2].iter().any(|x| x.en[0].0 == "gallon" || x.en[0].0 == "pint") { if en { " (US)" } else { " (mesure US)" } } else { "" };
    // En pieds, le détail en pieds et pouces se lit mieux (« 5 pieds 11 pouces »).
    let detail = if u2.en[0].0 == "foot" && u1.en[0].0 != "inch" && resultat > 0.0 && resultat < 10.0 {
        let pouces_total = (resultat * 12.0).round() as i64;
        let (pieds, pouces) = (pouces_total / 12, pouces_total % 12);
        if pouces == 0 {
            String::new()
        } else if en {
            format!(" ({pieds} ft {pouces} in)")
        } else {
            format!(" ({pieds} {} {pouces} {})", if pieds >= 2 { "pieds" } else { "pied" }, if pouces >= 2 { "pouces" } else { "pouce" })
        }
    } else {
        String::new()
    };
    let source = match &seconde {
        Some((n, u, tape)) => {
            let t = nombre_mesure(*n, en);
            format!("{t1} {} {t} {}", nom_unite(u1, &tape1, valeur, &t1, en), nom_unite(u, tape, *n, &t, en))
        }
        None => format!("{t1} {}", nom_unite(u1, &tape1, valeur, &t1, en)),
    };
    Some(format!("{source} = {t2} {}{gallon}{detail}", nom_unite(u2, &tape2, resultat, &t2, en)))
}

/// Une demande qui n'est qu'une conversion d'unités (« 5 lbs en kg », « Convert 5 pounds to
/// kg ») : la réponse, dans la langue de la demande, sans dépendre de l'aiguilleur. Tout
/// autre mot qu'un nom d'unité ou une tournure de conversion → `None`.
pub fn conversion_sure(texte: &str) -> Option<String> {
    const MOTS: &[&str] = &[
        "convertis", "convertir", "conversion", "converti", "fais", "la", "le", "les", "en", "de", "des", "d", "combien", "font", "fait", "ça", "ca",
        "quel", "quelle", "est", "il", "y", "a", "dans", "un", "une", "merci", "stp", "svp", "s", "degré", "degrés", "degre", "degres",
        "convert", "conversion", "how", "much", "many", "is", "are", "in", "to", "into", "what", "whats", "please", "thanks", "the", "of", "degree",
        "degrees", "h", "carré", "carrés", "square", "par", "per", "heure", "hour", "seconde", "second",
    ];
    let bas = texte.to_lowercase();
    let unite_connue = |m: &str| UNITES.iter().any(|u| u.abreviations.contains(&m) || u.fr.iter().chain(u.en).any(|(s, p)| *s == m || *p == m));
    let ok = bas.split(|c: char| !c.is_alphanumeric() && c != '°').filter(|m| m.chars().any(char::is_alphabetic)).all(|m| MOTS.contains(&m) || unite_connue(m.trim_start_matches('°')) || unite_connue(m));
    if !ok {
        return None;
    }
    convertir(texte, anglais(texte))
}

// ——— Relever montants, dates, références ———

fn liste(elements: Vec<String>) -> Option<String> {
    let mut vus = Vec::new();
    for e in elements {
        if !vus.contains(&e) {
            vus.push(e);
        }
    }
    (!vus.is_empty()).then(|| vus.iter().map(|e| format!("• {e}")).collect::<Vec<_>>().join("\n"))
}

/// Les montants : un nombre avec €, $, £ (avant ou après), « euros », « dollars », ou un code
/// de devise (« 300 USD », « EUR 45 ») ; « HT » / « TTC » qui suivent sont gardés.
pub fn montants(texte: &str) -> Option<String> {
    let c: Vec<char> = texte.chars().collect();
    let mut trouves = Vec::new();
    let mut i = 0;
    // Le mot qui commence en `j` (lettres seulement), en minuscules.
    let mot = |j: usize| c[j.min(c.len())..].iter().take_while(|x| x.is_alphabetic()).collect::<String>();
    let sauter_espaces = |mut j: usize| {
        while j < c.len() && matches!(c[j], ' ' | '\u{a0}' | '\u{202f}') {
            j += 1;
        }
        j
    };
    while i < c.len() {
        // « -45 € » est un montant négatif ; « F-640 » une référence.
        let moins = i > 0 && matches!(c[i - 1], '-' | '−') && (i == 1 || c[i - 2].is_whitespace() || c[i - 2] == '(');
        if !c[i].is_ascii_digit() || (i > 0 && (c[i - 1].is_alphanumeric() || (matches!(c[i - 1], '-' | '−') && !moins))) {
            i += 1;
            continue;
        }
        let debut = i;
        lire_nombre(&c, &mut i);
        let fin = i;
        let mut j = sauter_espaces(fin);
        let mut texte_nombre: String = c[debut..fin].iter().collect::<String>().trim().to_string();
        if moins {
            texte_nombre = format!("-{texte_nombre}");
        }
        // « 300k€ », « 1.5 M€ » : milliers, millions.
        if let Some(m) = c.get(j).filter(|x| matches!(x, 'k' | 'K' | 'M')) {
            if c.get(j + 1).is_some_and(|x| matches!(x, '€' | '$' | '£')) {
                texte_nombre = format!("{texte_nombre} {m}");
                j += 1;
            }
        }
        let suivant = mot(j);
        // « HT » ou « TTC » juste après la devise.
        let taxe = |k: usize| {
            let t = mot(sauter_espaces(k));
            if matches!(t.as_str(), "HT" | "TTC") { format!(" {t}") } else { String::new() }
        };
        let avant: String = c[..debut].iter().rev().skip_while(|x| **x == ' ').take_while(|x| x.is_alphabetic() || matches!(x, '€' | '$' | '£')).collect::<Vec<_>>().into_iter().rev().collect();
        if let Some(s) = c.get(j).filter(|s| matches!(s, '€' | '$' | '£')) {
            let colle = texte_nombre.ends_with(['k', 'K', 'M']);
            trouves.push(format!("{texte_nombre}{}{s}{}", if colle { "" } else { " " }, taxe(j + 1)));
        } else if ["euros", "euro", "dollars", "dollar"].contains(&suivant.to_lowercase().as_str()) || ["EUR", "USD", "GBP", "CHF", "CAD"].contains(&suivant.as_str()) {
            trouves.push(format!("{texte_nombre} {suivant}{}", taxe(j + suivant.chars().count())));
        } else if let Some(s) = avant.chars().last().filter(|s| matches!(s, '€' | '$' | '£')) {
            // « US$ 1,200 », « CA$ 300 » : le pays reste (un dollar canadien n'est pas américain).
            let pays: String = avant.chars().filter(|x| x.is_ascii_uppercase()).collect();
            let pays = if pays.chars().count() <= 3 && pays.chars().count() == avant.chars().count() - 1 { pays } else { String::new() };
            trouves.push(format!("{pays}{s}{texte_nombre}"));
        } else if ["EUR", "USD", "GBP", "CHF", "CAD"].contains(&avant.as_str()) {
            trouves.push(format!("{avant} {texte_nombre}"));
        }
    }
    liste(trouves)
}

/// Les dates : « 12 décembre », « 1er octobre 2026 », « 3 January », « December 12 »,
/// « 12/03/2026 », « 2026-03-12 », et les jours de la semaine (« mardi matin », « next Friday »).
pub fn dates(texte: &str) -> Option<String> {
    let mots: Vec<&str> = texte.split_whitespace().collect();
    let propre = |m: &str| m.trim_matches(|c: char| !c.is_alphanumeric() && c != '/' && c != '-').to_string();
    // Les mois, en entier ou abrégés (« déc. », « Dec », « Sept. ») ; « sept » sans point
    // est un nombre en français.
    let mois_abreges = |m: &str| {
        let m = m.to_lowercase();
        MOIS_FR.iter().chain(MOIS_EN.iter()).any(|x| x.to_lowercase() == m)
            || ["janv", "févr", "fevr", "avr", "juil", "déc", "jan", "feb", "mar", "apr", "jun", "jul", "aug", "sep", "oct", "nov", "dec"].contains(&m.as_str())
    };
    let pointes: std::collections::HashSet<String> = mots.iter().filter(|m| m.ends_with('.')).map(|m| m.trim_end_matches(['.', ',']).to_lowercase()).collect();
    let mois = |m: &str| mois_abreges(m) || (m.eq_ignore_ascii_case("sept") && pointes.contains(&m.to_lowercase()));
    let jour = |m: &str| {
        let m = m.trim_end_matches("er").trim_end_matches("st").trim_end_matches("nd").trim_end_matches("rd").trim_end_matches("th");
        m.parse::<u32>().is_ok_and(|d| (1..=31).contains(&d))
    };
    let annee = |m: &str| m.len() == 4 && m.parse::<u32>().is_ok_and(|a| (1900..=2100).contains(&a));
    // Le numéro du mois d'un nom (entier ou abrégé), pour vérifier que la date existe.
    let num_mois = |m: &str| -> Option<u32> {
        let m = m.to_lowercase();
        MOIS_FR.iter().position(|x| x.to_lowercase() == m).or_else(|| MOIS_EN.iter().position(|x| x.to_lowercase() == m)).map(|k| k as u32 + 1).or_else(|| {
            [
                ("janv", 1), ("jan", 1), ("févr", 2), ("fevr", 2), ("feb", 2), ("mar", 3), ("avr", 4), ("apr", 4), ("jun", 6), ("juil", 7), ("jul", 7),
                ("aug", 8), ("sep", 9), ("sept", 9), ("oct", 10), ("nov", 11), ("déc", 12), ("dec", 12),
            ]
            .iter()
            .find(|(a, _)| *a == m)
            .map(|(_, n)| *n)
        })
    };
    let num_jour = |m: &str| m.trim_end_matches("er").trim_end_matches("st").trim_end_matches("nd").trim_end_matches("rd").trim_end_matches("th").parse::<u32>().ok();
    // Le 30 février n'existe pas (le 29 février sans année : oui).
    let existe = |j: u32, m: u32, a: Option<u32>| {
        let bissextile = a.is_none_or(|a| a % 4 == 0 && (a % 100 != 0 || a % 400 == 0));
        let max = match m {
            2 => if bissextile { 29 } else { 28 },
            4 | 6 | 9 | 11 => 30,
            1..=12 => 31,
            _ => 0,
        };
        (1..=max).contains(&j)
    };
    let inexistante = if anglais(texte) { " (no such date)" } else { " (date inexistante)" };
    let marquer = |t: String, ok: bool| if ok { t } else { format!("{t}{inexistante}") };
    // Les jours de la semaine : « lundi », « mardi matin », « next Friday ».
    let semaine: std::collections::HashMap<usize, String> = crate::calendrier::jours_cites(&mots).into_iter().collect();
    let mut trouves = Vec::new();
    let mut i = 0;
    while i < mots.len() {
        let m = propre(mots[i]);
        let suivant = mots.get(i + 1).map(|x| propre(x)).unwrap_or_default();
        let apres = mots.get(i + 2).map(|x| propre(x)).unwrap_or_default();
        if let Some(j) = semaine.get(&i) {
            // « lundi 3 mars » : le jour et la date ensemble.
            if jour(&suivant) && mois(&apres) {
                let a = mots.get(i + 3).map(|x| propre(x)).filter(|x| annee(x));
                trouves.push(match &a {
                    Some(a) => format!("{m} {suivant} {apres} {a}"),
                    None => format!("{m} {suivant} {apres}"),
                });
                i += if a.is_some() { 4 } else { 3 };
            } else {
                trouves.push(j.clone());
                i += 1;
            }
            continue;
        }
        // « le 5 de chaque mois », « the 5th of each month ».
        let apres2 = mots.get(i + 3).map(|x| propre(x).to_lowercase()).unwrap_or_default();
        let apres3 = mots.get(i + 4).map(|x| propre(x).to_lowercase()).unwrap_or_default();
        // « du 3 au 5 mars », « from 3 to 5 March » : la période entière.
        if matches!(m.to_lowercase().as_str(), "du" | "from") && jour(&suivant) && matches!(apres.to_lowercase().as_str(), "au" | "to") && jour(&apres2) && mois(&apres3) {
            let a = mots.get(i + 5).map(|x| propre(x)).filter(|x| annee(x));
            let (mo, an) = (num_mois(&apres3).unwrap_or(0), a.as_deref().and_then(|x| x.parse().ok()));
            let ok = existe(num_jour(&suivant).unwrap_or(0), mo, an) && existe(num_jour(&apres2).unwrap_or(0), mo, an);
            let texte_mois = propre(mots[i + 4]);
            let t = match &a {
                Some(a) => format!("{} {suivant} {apres} {apres2} {texte_mois} {a}", m.to_lowercase()),
                None => format!("{} {suivant} {apres} {apres2} {texte_mois}", m.to_lowercase()),
            };
            trouves.push(marquer(t, ok));
            i += if a.is_some() { 6 } else { 5 };
            continue;
        }
        if matches!(m.to_lowercase().as_str(), "le" | "the")
            && jour(&suivant)
            && matches!(apres.to_lowercase().as_str(), "de" | "of")
            && matches!(apres2.as_str(), "chaque" | "each" | "every")
            && matches!(apres3.as_str(), "mois" | "month")
        {
            trouves.push(format!("{} {suivant} {apres} {apres2} {apres3}", m.to_lowercase()));
            i += 5;
            continue;
        }
        if jour(&m) && mois(&suivant) {
            let avec_annee = annee(&apres);
            let ok = existe(num_jour(&m).unwrap_or(0), num_mois(&suivant).unwrap_or(0), if avec_annee { apres.parse().ok() } else { None });
            trouves.push(marquer(if avec_annee { format!("{m} {suivant} {apres}") } else { format!("{m} {suivant}") }, ok));
            i += if avec_annee { 3 } else { 2 };
            continue;
        }
        if mois(&m) && jour(&suivant) && !mois(&apres) {
            let avec_annee = annee(&apres);
            let ok = existe(num_jour(&suivant).unwrap_or(0), num_mois(&m).unwrap_or(0), if avec_annee { apres.parse().ok() } else { None });
            trouves.push(marquer(if avec_annee { format!("{m} {suivant}, {apres}") } else { format!("{m} {suivant}") }, ok));
            i += if avec_annee { 3 } else { 2 };
            continue;
        }
        let morceaux: Vec<&str> = m.split(['/', '-']).collect();
        if morceaux.len() == 3 && morceaux.iter().all(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit())) {
            let n: Vec<u32> = morceaux.iter().map(|x| x.parse().unwrap_or(0)).collect();
            if annee(morceaux[2]) && jour(morceaux[0]) {
                // 31/12/2026 (jour/mois) ou 12/25/2026 (mois/jour, à l'américaine).
                let ok = existe(n[0], n[1], Some(n[2])) || existe(n[1], n[0], Some(n[2]));
                trouves.push(marquer(m.clone(), ok));
            } else if annee(morceaux[0]) && jour(morceaux[2]) {
                trouves.push(marquer(m.clone(), existe(n[2], n[1], Some(n[0]))));
            }
        }
        i += 1;
    }
    liste(trouves)
}

/// Les références : « F-212 », « D-2026-31 », « BL-3307 », « n° 7781 ».
pub fn references(texte: &str) -> Option<String> {
    let mots: Vec<&str> = texte.split_whitespace().collect();
    let mut trouves = Vec::new();
    for (i, brut) in mots.iter().enumerate() {
        let m = brut.trim_matches(|c: char| !c.is_alphanumeric());
        let (lettres, reste) = m.split_at(m.find('-').unwrap_or(0));
        let reference = (1..=3).contains(&lettres.len())
            && lettres.chars().all(|c| c.is_ascii_uppercase())
            && reste.len() > 1
            && reste[1..].split('-').all(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit()));
        // « FA2026-001 », « ABC123 » : 1 à 4 majuscules puis au moins 3 chiffres.
        let code = {
            let l = m.chars().take_while(|c| c.is_ascii_uppercase()).count();
            let reste = &m[l..];
            let (chiffres, suite) = reste.split_once('-').unwrap_or((reste, ""));
            (1..=4).contains(&l) && chiffres.len() >= 3 && chiffres.chars().all(|c| c.is_ascii_digit()) && suite.chars().all(|c| c.is_ascii_digit())
        };
        let colle = brut.trim_end_matches([',', '.', ';', ')']);
        if reference || code {
            trouves.push(m.to_string());
        } else if let Some(n) = colle.strip_prefix('#').or_else(|| colle.strip_prefix("n°")).or_else(|| colle.strip_prefix("N°")).filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())) {
            // « #4521 », « n°88 » collés.
            trouves.push(format!("n° {n}"));
        } else if matches!(*brut, "n°" | "N°" | "no." | "No." | "#")
            && let Some(n) = mots.get(i + 1).map(|x| x.trim_matches(|c: char| !c.is_alphanumeric()))
            && n.chars().all(|c| c.is_ascii_digit())
            && !n.is_empty()
        {
            trouves.push(format!("n° {n}"));
        }
    }
    liste(trouves)
}

/// Les références des textes officiels, recopiées telles quelles : « article 73 »,
/// « No 1234/71 », « n° 148/2004 », « 2004/329/CE », « JO L 104 ».
pub fn references_officielles(texte: &str) -> Vec<String> {
    let mots: Vec<&str> = texte.split_whitespace().collect();
    let net = |m: &str| m.trim_matches(|c: char| matches!(c, ',' | '.' | ';' | ':' | ')' | '(' | '«' | '»' | '"' | '\'')).to_string();
    let commence_chiffre = |m: &str| m.chars().next().is_some_and(|c| c.is_ascii_digit());
    let mut r = Vec::new();
    for (i, brut) in mots.iter().enumerate() {
        let m = net(brut);
        let bas = m.to_lowercase();
        let suivant = mots.get(i + 1).map(|x| net(x)).unwrap_or_default();
        // « article 73 », « l'article 5 » (le nombre seul, sans « paragraphe »).
        let mot_article = bas.rsplit('\'').next().unwrap_or(&bas).to_string();
        if (mot_article == "article" || mot_article == "articles") && commence_chiffre(&suivant) && suivant.chars().all(|c| c.is_ascii_alphanumeric()) {
            let debut = &m[m.len() - mot_article.len()..];
            r.push(format!("{} {suivant}", if mot_article == "articles" { &debut[..debut.len() - 1] } else { debut }));
        }
        // « No 1234/71 », « n° 148/2004 », « n° 2-SD ».
        if matches!(bas.as_str(), "n°" | "no" | "nº" | "n.°") && commence_chiffre(&suivant) && suivant.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '-')) {
            r.push(format!("{m} {suivant}"));
        }
        // « 2004/329/CE ».
        let parties: Vec<&str> = m.split('/').collect();
        if parties.len() == 3 && parties[0].chars().all(|c| c.is_ascii_digit()) && parties[1].chars().all(|c| c.is_ascii_digit()) && !parties[0].is_empty() && !parties[1].is_empty() && matches!(parties[2], "CE" | "CEE" | "UE" | "EU" | "Euratom" | "PESC" | "JAI") {
            r.push(m.clone());
        }
        // « JO L 104 ».
        if m == "JO" && matches!(suivant.as_str(), "L" | "C") && let Some(n) = mots.get(i + 2).map(|x| net(x)).filter(|n| commence_chiffre(n)) {
            r.push(format!("JO {suivant} {n}"));
        }
    }
    let mut vus = Vec::new();
    r.retain(|x| if vus.contains(x) { false } else { vus.push(x.clone()); true });
    r
}

// ——— Comparer deux textes ———

/// Les deux textes cités entre guillemets (« … », "…" ou “…”) ; `None` s'il n'y en a pas deux.
pub fn deux_citations(demande: &str) -> Option<(String, String)> {
    let mut cites = Vec::new();
    for (ouvre, ferme) in [('«', '»'), ('"', '"'), ('“', '”')] {
        let mut reste = demande;
        while let Some(d) = reste.find(ouvre) {
            let apres = &reste[d + ouvre.len_utf8()..];
            let Some(f) = apres.find(ferme) else { break };
            cites.push(apres[..f].trim().to_string());
            reste = &apres[f + ferme.len_utf8()..];
        }
        if !cites.is_empty() {
            break;
        }
    }
    (cites.len() == 2 && cites.iter().all(|c| !c.is_empty())).then(|| (cites[0].clone(), cites[1].clone()))
}

/// Les différences mot à mot entre deux versions d'un texte : ce qui a changé, été ajouté
/// ou retiré. `None` si les textes ont moins de la moitié de leurs mots en commun.
pub fn comparer(a: &str, b: &str, en: bool) -> Option<String> {
    let x: Vec<&str> = a.split_whitespace().collect();
    let y: Vec<&str> = b.split_whitespace().collect();
    if x.is_empty() || y.is_empty() || x.len() * y.len() > 250_000 {
        return None;
    }
    if x == y {
        return Some(if en { "The two texts are identical." } else { "Les deux textes sont identiques." }.to_string());
    }
    // Plus longue sous-suite commune (mots comparés sans la casse ni la ponctuation autour).
    let cle = |m: &str| m.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    let (n, m) = (x.len(), y.len());
    let mut t = vec![vec![0u16; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            t[i][j] = if cle(x[i]) == cle(y[j]) { t[i + 1][j + 1] + 1 } else { t[i + 1][j].max(t[i][j + 1]) };
        }
    }
    // Deux textes qui n'ont presque rien en commun : comparer le sens, c'est pour l'IA.
    if (t[0][0] as usize) * 2 < n.max(m) {
        return None;
    }
    let (mut i, mut j) = (0, 0);
    let mut morceaux: Vec<(Vec<&str>, Vec<&str>)> = Vec::new();
    let mut courant: (Vec<&str>, Vec<&str>) = (Vec::new(), Vec::new());
    fn fermer<'a>(c: &mut (Vec<&'a str>, Vec<&'a str>), morceaux: &mut Vec<(Vec<&'a str>, Vec<&'a str>)>) {
        if !c.0.is_empty() || !c.1.is_empty() {
            morceaux.push(std::mem::take(c));
        }
    }
    while i < n || j < m {
        if i < n && j < m && cle(x[i]) == cle(y[j]) {
            // Même mot, mais écrit autrement (« lundi » / « Lundi, ») : une différence aussi.
            if x[i] != y[j] {
                courant.0.push(x[i]);
                courant.1.push(y[j]);
            } else {
                fermer(&mut courant, &mut morceaux);
            }
            i += 1;
            j += 1;
        } else if j < m && (i == n || t[i][j + 1] >= t[i + 1][j]) {
            courant.1.push(y[j]);
            j += 1;
        } else {
            courant.0.push(x[i]);
            i += 1;
        }
    }
    fermer(&mut courant, &mut morceaux);
    let q = |v: &[&str]| if en { format!("\"{}\"", v.join(" ")) } else { format!("« {} »", v.join(" ")) };
    let lignes: Vec<String> = morceaux
        .iter()
        .map(|(avant, apres)| match (avant.is_empty(), apres.is_empty(), en) {
            (true, _, false) => format!("• ajouté : {}", q(apres)),
            (true, _, true) => format!("• added: {}", q(apres)),
            (_, true, false) => format!("• retiré : {}", q(avant)),
            (_, true, true) => format!("• removed: {}", q(avant)),
            _ => format!("• {} → {}", q(avant), q(apres)),
        })
        .collect();
    let titre = match (en, lignes.len()) {
        (true, 1) => "1 difference:".to_string(),
        (true, k) => format!("{k} differences:"),
        (false, 1) => "1 différence :".to_string(),
        (false, k) => format!("{k} différences :"),
    };
    Some(format!("{titre}\n{}", lignes.join("\n")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mots() {
        assert_eq!(compter_mots("Le colis est arrivé abîmé, merci !", false).as_deref(), Some("Ce texte compte 6 mots."));
        assert_eq!(compter_mots("Hello", true).as_deref(), Some("This text has 1 word."));
        assert_eq!(compter_mots(" — ", false), None);
    }

    #[test]
    fn conversions() {
        assert_eq!(convertir("15 km en miles", false).as_deref(), Some("15 km = 9,32 miles"));
        assert_eq!(convertir("3.5 litres to gallons", true).as_deref(), Some("3.5 litres = 0.92 gallons (US)"));
        assert_eq!(convertir("180 cm en pieds", false).as_deref(), Some("180 cm = 5,91 pieds (5 pieds 11 pouces)"));
        assert_eq!(convertir("2 tonnes en kilos", false).as_deref(), Some("2 tonnes = 2\u{202f}000 kilos"));
        assert_eq!(convertir("70 °F en degrés Celsius", false).as_deref(), Some("70 °F = 21,1 °C"));
        assert_eq!(convertir("1 500 € en livres sterling", false), None, "une monnaie");
        assert_eq!(convertir("15 km en kilos", false), None, "pas la même grandeur");
    }

    #[test]
    fn relever() {
        let t = "Relance n° 2 pour la facture F-640 de 1 980 €, échue le 1er octobre. Le devis D-2026-31 de 2 400 € expire le 30 novembre.";
        assert_eq!(montants(t).as_deref(), Some("• 1 980 €\n• 2 400 €"));
        assert_eq!(dates(t).as_deref(), Some("• 1er octobre\n• 30 novembre"));
        assert_eq!(references(t).as_deref(), Some("• n° 2\n• F-640\n• D-2026-31"));
        assert_eq!(montants("Invoice F-212 for €860 is due by 12 December.").as_deref(), Some("• €860"));
        assert_eq!(dates("Order due December 12, 2026 or 2026-12-20.").as_deref(), Some("• December 12, 2026\n• 2026-12-20"));
        assert_eq!(montants("12 chaises livrées le 3 janvier"), None);
        assert_eq!(dates("La réunion de lundi est décalée à mardi matin, même salle.").as_deref(), Some("• lundi\n• mardi matin"));
        assert_eq!(dates("Rendez-vous jeudi 12 mars 2026 puis next Monday morning.").as_deref(), Some("• jeudi 12 mars 2026\n• next Monday morning"));
    }

    /// Défaut corrigé : les noms d'unités s'accordent et suivent la langue de la réponse
    /// (« 1 km = 0,62 miles » → « 0,62 mile » ; « 2 metres » → « 6.56 feet »).
    #[test]
    fn unites_accordees() {
        assert_eq!(convertir("Convertis 1 km en miles", false).as_deref(), Some("1 km = 0,62 mile"));
        assert_eq!(convertir("Convertis 1 kilomètre en mètres", false).as_deref(), Some("1 kilomètre = 1\u{202f}000 mètres"));
        assert_eq!(convertir("Convert 1 inch to cm", true).as_deref(), Some("1 inch = 2.54 cm"));
        assert_eq!(convertir("How many feet is 2 metres? 2 metres to feet", true).as_deref(), Some("2 metres = 6.56 feet (6 ft 7 in)"));
        assert_eq!(convertir("Convert 1 foot to meters", true).as_deref(), Some("1 foot = 0.3 meters"));
        assert_eq!(convertir("Convertis 3 feet en mètres", false).as_deref(), Some("3 pieds = 0,91 mètre"));
        assert_eq!(convertir("Convert 5 pounds to kg", true).as_deref(), Some("5 pounds = 2.27 kg"));
        assert_eq!(convertir("Convertis 100 °C en Fahrenheit", false).as_deref(), Some("100 °C = 212 °F"));
    }

    /// Défaut corrigé : une petite valeur arrondie à zéro (« 1 mm = 0 km »).
    #[test]
    fn petites_valeurs() {
        assert_eq!(convertir("Convertis 1 mm en km", false).as_deref(), Some("1 mm = 0,000001 km"));
        assert_eq!(convertir("Convert 5 ml to gallons", true).as_deref(), Some("5 ml = 0.00132 gallons (US)"));
    }

    /// Ajout : codes de devise et HT/TTC dans les montants ; mois abrégés et échéances
    /// mensuelles dans les dates.
    #[test]
    fn relever_plus() {
        assert_eq!(montants("Extract the amounts: $1,200 and 300 USD and £45.50").as_deref(), Some("• $1,200\n• 300 USD\n• £45.50"));
        assert_eq!(montants("Total : 1 200 € HT soit 1 440 € TTC, acompte EUR 300.").as_deref(), Some("• 1 200 € HT\n• 1 440 € TTC\n• EUR 300"));
        assert_eq!(montants("Nous partons en Europe 12 jours"), None);
        assert_eq!(dates("List the dates: meeting on Dec 5 and January 3rd, 2027.").as_deref(), Some("• Dec 5\n• January 3rd, 2027"));
        assert_eq!(dates("Livraison le 5 déc. puis le 7 sept. 2027").as_deref(), Some("• 5 déc\n• 7 sept 2027"));
        assert_eq!(dates("Il reste sept jours"), None);
        assert_eq!(dates("Le loyer de 1 150 € est prélevé le 5 de chaque mois, contrat L-42.").as_deref(), Some("• le 5 de chaque mois"));
        assert_eq!(dates("Rent is collected on the 5th of each month.").as_deref(), Some("• the 5th of each month"));
    }

    /// Cohérence : toutes les tournures d'une conversion ont une réponse, sans dépendre de
    /// l'aiguilleur ; une monnaie ou une autre demande n'en a pas.
    #[test]
    fn conversions_sures() {
        for q in ["Convert 5 pounds to kg", "5 lbs en kg", "Convertis 5 livres en kilos"] {
            assert!(conversion_sure(q).is_some_and(|r| r.contains("2,27") || r.contains("2.27")), "{q} → {:?}", conversion_sure(q));
        }
        assert_eq!(conversion_sure("Convertis 100 °C en Fahrenheit").as_deref(), Some("100 °C = 212 °F"));
        assert_eq!(conversion_sure("How many feet in 2 metres?"), None, "« in 2 metres » : la valeur vient après, pas une conversion lue");
        assert_eq!(conversion_sure("Convertis 100 € en dollars"), None);
        assert_eq!(conversion_sure("Envoie 5 kg de farine à Paul en livres"), None);
    }

    /// Ajout : la langue de la demande, pour les outils qui répondent dans la langue de la question.
    #[test]
    fn langue_de_la_demande() {
        assert!(anglais("How many words is this? Hello world"));
        assert!(anglais("Take 20% off €565 thanks"));
        assert!(!anglais("Combien font 12 fois 7 ?"));
        assert!(!anglais("Quelle date dans 10 jours ?"));
        assert!(!anglais("Ça fait combien de mots ? Hello world"));
    }

    /// Cohérence : la même demande en français et en anglais donne la même valeur, et les
    /// listes relevées sont complètes sur le texte entier.
    #[test]
    fn coherence_fr_en() {
        let chiffres = |t: &str| t.chars().filter(char::is_ascii_digit).collect::<String>();
        let paires = [("Convertis 15 km en miles", "Convert 15 km to miles"), ("Convertis 70 °F en degrés Celsius", "Convert 70°F to Celsius"), ("Convertis 2 tonnes en kilos", "Convert 2 tonnes to kilos")];
        for (fr, en) in paires {
            let (a, b) = (convertir(fr, false).unwrap(), convertir(en, true).unwrap());
            assert_eq!(chiffres(&a), chiffres(&b), "{a} ≠ {b}");
        }
        // Aller-retour : 15 km → 9,32 miles → 15 km.
        assert!(convertir("Convertis 9,32 miles en km", false).unwrap().ends_with("= 15 km"));
        assert_eq!(compter_mots("Le colis est arrivé abîmé.", false).map(|t| chiffres(&t)), compter_mots("Le colis est arrivé abîmé.", true).map(|t| chiffres(&t)));
        assert_eq!(dates("livraison le 3 janvier, paiement le 12 février.").as_deref(), Some("• 3 janvier\n• 12 février"));
        assert_eq!(dates("delivery on 3 January, payment on 12 February.").as_deref(), Some("• 3 January\n• 12 February"));
        assert_eq!(montants("facture de 1 240 € et acompte de 300 €.").as_deref(), Some("• 1 240 €\n• 300 €"));
        assert_eq!(references("facture F-212 et devis D-2026-31.").as_deref(), Some("• F-212\n• D-2026-31"));
    }

    /// Ajouts : vitesses et surfaces, températures au dixième. (Pas de total des montants
    /// relevés : « facture de 1 240 € et acompte de 300 € » ne s'additionnent pas.)
    #[test]
    fn vitesses_surfaces() {
        assert_eq!(montants("facture de 1 240 € et acompte de 300 €.").as_deref(), Some("• 1 240 €\n• 300 €"));
        assert_eq!(convertir("Convertis 100 km/h en mph", false).as_deref(), Some("100 km/h = 62,14 mph"));
        assert_eq!(conversion_sure("Convert 30 knots to km/h").as_deref(), Some("30 knots = 55.56 km/h"));
        assert_eq!(convertir("Convertis 2 hectares en m²", false).as_deref(), Some("2 hectares = 20\u{202f}000 m²"));
        assert_eq!(convertir("Convert 1 acre to m2", true).as_deref(), Some("1 acre = 4,046.86 m²"));
        assert_eq!(convertir("Convertis 98,6 °F en °C", false).as_deref(), Some("98,6 °F = 37 °C"));
    }

    /// Défauts corrigés (chasse aux erreurs) : « 6 pieds 2 pouces » sans les pouces ; montants
    /// négatifs, « k€ » / « M€ » et « CA$ » perdus ; dates impossibles relevées comme vraies ;
    /// « du 3 au 5 mars » réduit au 5 ; références « #4521 », « n°88 », « FA2026-001 » manquées.
    #[test]
    fn chasse_outils() {
        assert_eq!(convertir("Convertis 6 pieds 2 pouces en cm", false).as_deref(), Some("6 pieds 2 pouces = 187,96 cm"));
        assert_eq!(convertir("Convert 1 kg 500 g to pounds", true).as_deref(), Some("1 kg 500 g = 3.31 pounds"));
        assert_eq!(convertir("Convertis 0 K en °C", false).as_deref(), Some("0 K = −273,15 °C"));
        assert_eq!(montants("Total -45 € (avoir), réf. F-640 de 300 €").as_deref(), Some("• -45 €\n• 300 €"));
        assert_eq!(montants("Budget : 1.5M€ et 300 k€").as_deref(), Some("• 1.5 M€\n• 300 k€"));
        assert_eq!(montants("US$ 1,200 and CA$ 300").as_deref(), Some("• US$1,200\n• CA$300"));
        assert_eq!(dates("Échéances : 31/12/2026, 12/25/2026, 2026-02-30").as_deref(), Some("• 31/12/2026\n• 12/25/2026\n• 2026-02-30 (date inexistante)"));
        assert_eq!(dates("The invoice is due on 30 February 2026.").as_deref(), Some("• 30 February 2026 (no such date)"));
        assert_eq!(dates("Congés du 3 au 5 mars 2027, puis le 29 février.").as_deref(), Some("• du 3 au 5 mars 2027\n• 29 février"));
        assert_eq!(references("Commande #4521 et ticket n°88, facture FA2026-001, réf. ABC123").as_deref(), Some("• n° 4521\n• n° 88\n• FA2026-001\n• ABC123"));
        assert_eq!(references("Il a 30 ans, COVID-19, H2O, A4, MP3"), None, "pas des références");
    }

    #[test]
    fn comparaisons() {
        let (a, b) = deux_citations("Compare « La réunion de lundi est décalée à mardi matin. » et « La réunion de lundi est décalée à jeudi matin, salle B. »").unwrap();
        assert_eq!(comparer(&a, &b, false).as_deref(), Some("1 différence :\n• « mardi matin. » → « jeudi matin, salle B. »"));
        assert_eq!(comparer("Le colis est arrivé.", "Le colis est bien arrivé.", false).as_deref(), Some("1 différence :\n• ajouté : « bien »"));
        assert_eq!(comparer("same text", "same text", true).as_deref(), Some("The two texts are identical."));
        assert_eq!(deux_citations("Compare \"a b\" and \"c d\"").map(|(a, b)| format!("{a}|{b}")).as_deref(), Some("a b|c d"));
        assert_eq!(deux_citations("Compare « un seul »"), None);
        assert_eq!(comparer("Le colis est arrivé abîmé.", "Les nouveaux tarifs s'appliqueront le mois prochain.", false), None, "rien en commun : l'IA");
    }
}
