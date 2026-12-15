// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Résumeur de pages web de Pioupiou JEPA.
//!
//! Chaque phrase de la page est lue par l'encodeur JEPA (son sens, `z`), avec quelques
//! indices de forme (longueur, chiffres, montants, ponctuation, place dans la page). Un
//! classifieur logistique, appris sur les pages d'essai, donne à chaque phrase une note
//! « information utile » ; le résumé garde les meilleures, dans l'ordre de la page. Les
//! menus, bandeaux de cookies, pieds de page et phrases creuses restent dehors.

use crate::jeu::decouper;
use crate::modele::{Encodeur, Z};
use crate::pages::{Page, Sorte};

const INDICES: usize = 13;
const TAILLE: usize = Z + INDICES;

/// Le rang de chaque « vraie phrase » (5 mots ou plus, pas un intitulé « … : ») dans la page :
/// la présentation est presque toujours la première ou la deuxième.
fn rangs(phrases: &[String]) -> Vec<Option<usize>> {
    let mut n = 0;
    phrases
        .iter()
        .map(|p| {
            if p.split_whitespace().count() >= 5 && !p.trim_end().ends_with(':') {
                n += 1;
                Some(n - 1)
            } else {
                None
            }
        })
        .collect()
}

fn mots_utiles(t: &str) -> Vec<String> {
    t.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|m| m.chars().count() >= 3).map(String::from).collect()
}

/// Part des mots du titre de la page repris par la phrase : une présentation nomme son sujet.
fn recouvrement(phrase: &str, titre: &[String]) -> f32 {
    if titre.is_empty() {
        return 0.0;
    }
    let m = mots_utiles(phrase);
    titre.iter().filter(|t| m.contains(t)).count() as f32 / titre.len() as f32
}

fn traits(enc: &Encodeur, phrase: &str, place: f32, rang: Option<usize>, titre: &[String]) -> Vec<f32> {
    let mots = phrase.split_whitespace().count() as f32;
    let a = |b: bool| if b { 1.0 } else { 0.0 };
    let mut v = enc.encoder(phrase);
    v.extend([
        (mots / 20.0).min(1.5),
        a(phrase.chars().any(|c| c.is_ascii_digit())),
        a(phrase.contains(['€', '$', '£']) || phrase.contains(" h") || phrase.contains(" pm") || phrase.contains(" am")),
        a(phrase.trim_end().ends_with('.')),
        a(mots < 4.0),
        a(phrase.trim_end().ends_with([':', '!', '…'])),
        a(phrase.contains('©') || phrase.contains("cookie")),
        place,
        1.0 - place,
        a(rang == Some(0)),
        a(rang == Some(1)),
        recouvrement(phrase, titre),
        1.0,
    ]);
    v
}

fn sigmoide(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

pub struct Resumeur {
    w: Vec<f32>,
}

impl Resumeur {
    /// Apprend sur des pages d'essai : une phrase « clé » vaut 1, le reste 0.
    pub fn apprendre(enc: &Encodeur, pages: &[Page], epoques: usize) -> Self {
        // Les traits de chaque phrase (l'encodage JEPA coûte le plus) : sur tous les cœurs,
        // dans l'ordre des pages.
        let par_page = crate::parallele::en_parallele(pages, |p| {
            let n = p.lignes.len().max(2) as f32 - 1.0;
            let phrases: Vec<String> = p.lignes.iter().map(|l| l.texte.clone()).collect();
            let r = rangs(&phrases);
            let titre = mots_utiles(&p.titre);
            p.lignes
                .iter()
                .enumerate()
                .map(|(i, l)| {
                    let utile = matches!(l.sorte, Sorte::Cle | Sorte::Presentation);
                    (traits(enc, &l.texte, i as f32 / n, r[i], &titre), if utile { 1.0 } else { 0.0 })
                })
                .collect::<Vec<_>>()
        });
        let exemples: Vec<(Vec<f32>, f32)> = par_page.into_iter().flatten().collect();
        Self::descente(&exemples, epoques)
    }

    /// Apprend sur de vrais articles : (phrases, phrase à garder ou non) — par exemple les
    /// phrases les plus proches du résumé de référence (`oracle`).
    pub fn apprendre_articles(enc: &Encodeur, articles: &[(Vec<String>, Vec<bool>)], epoques: usize) -> Self {
        let par_article = crate::parallele::en_parallele(articles, |(phrases, gardees)| {
            let n = phrases.len().max(2) as f32 - 1.0;
            let r = rangs(phrases);
            phrases.iter().enumerate().map(|(i, p)| (traits(enc, p, i as f32 / n, r[i], &[]), if gardees[i] { 1.0 } else { 0.0 })).collect::<Vec<_>>()
        });
        let exemples: Vec<(Vec<f32>, f32)> = par_article.into_iter().flatten().collect();
        Self::descente(&exemples, epoques)
    }

    fn descente(exemples: &[(Vec<f32>, f32)], epoques: usize) -> Self {
        let mut w = vec![0.0f32; TAILLE];
        let mut graine: u64 = 17;
        let mut ordre: Vec<usize> = (0..exemples.len()).collect();
        for e in 0..epoques {
            for i in (1..ordre.len()).rev() {
                graine ^= graine << 13;
                graine ^= graine >> 7;
                graine ^= graine << 17;
                ordre.swap(i, (graine % (i as u64 + 1)) as usize);
            }
            let lr = 0.1 / (1.0 + e as f32);
            for &k in &ordre {
                let (x, y) = &exemples[k];
                let p = sigmoide(w.iter().zip(x).map(|(a, b)| a * b).sum());
                let g = p - y;
                for (wi, xi) in w.iter_mut().zip(x) {
                    *wi -= lr * (g * xi + 1e-4 * *wi);
                }
            }
        }
        Resumeur { w }
    }

    /// Nombre de valeurs apprises.
    pub fn parametres(&self) -> usize {
        self.w.len()
    }

    /// Les poids appris, en octets (en clair : le coffre les chiffre). Format `PRES1`.
    pub fn vers_octets(&self) -> Vec<u8> {
        let mut o = b"PRES1".to_vec();
        crate::extracteur::ecrire_u32(&mut o, self.w.len());
        for w in &self.w {
            o.extend_from_slice(&w.to_le_bytes());
        }
        o
    }

    /// Relit des poids écrits par `vers_octets` (en clair).
    pub fn depuis_octets(o: &[u8]) -> Result<Self, String> {
        let mut l = crate::extracteur::Lecteur { o, pos: 0 };
        if l.prendre(5)? != b"PRES1" || l.u32()? != TAILLE || o.len() != 9 + 4 * TAILLE {
            return Err("fichier de résumeur inconnu ou d'une autre taille".into());
        }
        Ok(Resumeur { w: l.prendre(4 * TAILLE)?.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect() })
    }

    /// La note « information utile » de chaque phrase (0 à 1). `titre` : le titre de la page.
    pub fn noter(&self, enc: &Encodeur, phrases: &[String], titre: &str) -> Vec<f32> {
        let n = phrases.len().max(2) as f32 - 1.0;
        let r = rangs(phrases);
        let t = mots_utiles(titre);
        phrases.iter().enumerate().map(|(i, p)| sigmoide(self.w.iter().zip(traits(enc, p, i as f32 / n, r[i], &t)).map(|(a, b)| a * b).sum())).collect()
    }

    /// Le résumé : une phrase de présentation (la mieux notée des deux premières vraies
    /// phrases, si elle n'est pas creuse), puis les informations les plus utiles (note ≥ 0,5),
    /// `k` phrases au plus, dans l'ordre de la page.
    pub fn resumer(&self, enc: &Encodeur, phrases: &[String], titre: &str, k: usize) -> Vec<String> {
        let notes = self.noter(enc, phrases, titre);
        let r = rangs(phrases);
        let t = mots_utiles(titre);
        // Une phrase creuse (« La qualité avant tout ») ne s'appuie sur rien de concret.
        // Un intitulé sans verbe (« Résidence Les Hortensias, assemblée générale du 3 avril. ») n'est pas
        // une information, même s'il ouvre le texte.
        let ancree = |i: usize| (ancrage(&phrases[i], &t) || notes[i] >= NOTE_SURE) && a_un_verbe(&phrases[i]);
        let mut gardees: Vec<usize> = Vec::new();
        let presentation = (0..phrases.len())
            .filter(|&i| matches!(r[i], Some(0) | Some(1)) && notes[i] >= SEUIL_PRESENTATION && ancree(i) && !bruit_de_page(&phrases[i]))
            // À notes presque égales, la première l'emporte : elle présente le texte (15/12, « La réunion de lundi a
            // fixé le budget 2027 à 120 000 euros » perdait d'un millième contre la phrase suivante).
            .min_by(|&a, &b| (notes[b] - notes[a] > ECART_PRESENTATION).cmp(&(notes[a] - notes[b] > ECART_PRESENTATION)).then(a.cmp(&b)));
        if let Some(i) = presentation {
            gardees.push(i);
        }
        let mut ordre: Vec<usize> = (0..phrases.len()).filter(|&i| notes[i] >= 0.5 && ancree(i) && !bruit_de_page(&phrases[i])).collect();
        ordre.sort_by(|&a, &b| notes[b].total_cmp(&notes[a]));
        for i in ordre {
            // Pas deux fois la même phrase (une page répète souvent son en-tête).
            if gardees.len() < k && !gardees.iter().any(|&j| phrases[j] == phrases[i]) {
                gardees.push(i);
            }
        }
        gardees.sort();
        gardees.into_iter().map(|i| phrases[i].clone()).collect()
    }
}

/// La phrase a-t-elle un verbe conjugué (forme courante du français ou de l'anglais) ?
/// Prudent : dans le doute, oui (seuls les intitulés nets sont écartés).
pub fn a_un_verbe(phrase: &str) -> bool {
    const FORMES: &[&str] = &[
        "est", "sont", "a", "ont", "as", "ai", "avons", "avez", "sera", "seront", "serait", "était", "étaient", "etait", "fut", "va", "vont", "vais",
        "peut", "peuvent", "doit", "doivent", "fait", "font", "faut", "suis", "es", "sommes", "êtes", "y", "il", "elle", "ils", "elles", "on", "je", "nous", "vous",
        "is", "are", "was", "were", "will", "would", "has", "have", "had", "can", "could", "must", "should", "may", "do", "does", "did", "i", "we", "you", "they", "he", "she", "it",
    ];
    let mots: Vec<String> = phrase.to_lowercase().split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|m| !m.is_empty()).map(String::from).collect();
    mots.iter().any(|m| {
        FORMES.contains(&m.as_str())
            || m.starts_with("l'") || m.starts_with("s'") || m.starts_with("n'") || m.starts_with("j'") || m.starts_with("c'") || m.starts_with("qu'")
            || (m.chars().count() > 4 && ["ent", "ons", "ez", "ait", "aient", "era", "eront", "ira", "iront", "ra", "ront", "ed"].iter().any(|f| m.ends_with(f)))
    }) || mots.iter().filter(|m| m.chars().any(char::is_alphabetic)).count() > 8
}

/// Un article (au moins 6 phrases, en moyenne 12 mots ou plus) : pas une page web avec ses
/// menus, mais un texte suivi, dont l'essentiel est au début.
pub fn est_article(phrases: &[String]) -> bool {
    let mots: usize = phrases.iter().map(|p| p.split_whitespace().count()).sum();
    phrases.len() >= 6 && mots >= 12 * phrases.len()
}

/// Les `k` phrases qui, ensemble, ressemblent le plus au résumé de référence (mots et paires
/// de mots en commun, choisies une à une) : ce qu'un résumé par extraits aurait dû garder.
pub fn oracle(phrases: &[String], resume: &str, k: usize) -> Vec<bool> {
    let mots = |s: &str| s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).map(String::from).collect::<Vec<_>>();
    let reference = mots(resume);
    let grammes = |m: &[String]| -> std::collections::HashSet<String> { m.iter().cloned().chain(m.windows(2).map(|w| format!("{} {}", w[0], w[1]))).collect() };
    let gref = grammes(&reference);
    let note = |choisies: &[usize]| -> f64 {
        let m: Vec<String> = choisies.iter().flat_map(|&i| mots(&phrases[i])).collect();
        let g = grammes(&m);
        let commun = g.intersection(&gref).count() as f64;
        if commun == 0.0 { 0.0 } else { 2.0 * commun / (g.len() + gref.len()) as f64 }
    };
    let mut choisies: Vec<usize> = Vec::new();
    let mut actuelle = 0.0;
    for _ in 0..k {
        let meilleure = (0..phrases.len()).filter(|i| !choisies.contains(i)).map(|i| {
            let mut c = choisies.clone();
            c.push(i);
            (i, note(&c))
        }).max_by(|a, b| a.1.total_cmp(&b.1));
        match meilleure {
            Some((i, n)) if n > actuelle => {
                choisies.push(i);
                actuelle = n;
            }
            _ => break,
        }
    }
    (0..phrases.len()).map(|i| choisies.contains(&i)).collect()
}

/// Les poids appris sur de vrais articles (`apprendre_resume`), s'ils existent.
pub fn resumeur_articles() -> Option<&'static Resumeur> {
    static R: std::sync::OnceLock<Option<Resumeur>> = std::sync::OnceLock::new();
    R.get_or_init(|| {
        let chemin = std::env::var_os("PIOUPIOU_RESUMEUR_ARTICLES").map(std::path::PathBuf::from).unwrap_or_else(|| std::path::PathBuf::from(crate::dossier_poids().join("poids-preentraines/resumeur-articles.bin")));
        std::fs::read(chemin).ok().and_then(|o| Resumeur::depuis_octets(&o).ok())
    })
    .as_ref()
}

impl Resumeur {
    /// Le résumé d'un article : les `k` phrases les mieux notées, la note étant aidée par la
    /// position (les premières phrases d'un article disent l'essentiel), dans l'ordre du texte.
    /// Avec les poids appris sur de vrais articles, ce sont eux qui notent (la position est un
    /// de leurs traits).
    pub fn resumer_article(&self, enc: &Encodeur, phrases: &[String], k: usize) -> Vec<String> {
        let (notes, tete) = match resumeur_articles() {
            Some(r) => (r.noter(enc, phrases, ""), 0.0),
            None => (self.noter(enc, phrases, ""), poids_tete()),
        };
        // Les fragments de moins de 6 mots (« LONDON, England (CNN) -- », signature) ne sont
        // pas des phrases du résumé ; la position compte parmi les vraies phrases.
        let vraies: Vec<usize> = (0..phrases.len()).filter(|&i| phrases[i].split_whitespace().count() >= 6).collect();
        let mut ordre: Vec<(usize, f32)> = vraies.iter().enumerate().map(|(rang, &i)| (i, notes[i] + tete / (1.0 + rang as f32))).collect();
        ordre.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut gardees: Vec<usize> = Vec::new();
        for (i, _) in ordre {
            if gardees.len() < k && !gardees.iter().any(|&j| phrases[j] == phrases[i]) {
                gardees.push(i);
            }
        }
        gardees.sort();
        gardees.into_iter().map(|i| phrases[i].clone()).collect()
    }
}

/// Le poids de la position (réglé sur CNN/DailyMail et Service-public : 0,5).
fn poids_tete() -> f32 {
    0.5
}

/// Une « phrase » de page qui n'en est pas une : des titres collés (« socialiseStorage », une
/// minuscule suivie d'une majuscule dans un même mot), une question publicitaire (« Is it really
/// ten years old? »), un fragment de moins de 5 mots.
pub fn bruit_de_page(p: &str) -> bool {
    let colle = p.split_whitespace().any(|m| {
        let c: Vec<char> = m.chars().collect();
        c.windows(2).any(|w| w[0].is_lowercase() && w[1].is_uppercase()) && !m.contains(['.', '/', '@']) && !m.starts_with("iP") && !m.starts_with("e")
    });
    colle || p.trim_end().ends_with('?') || p.split_whitespace().count() < 5
}

/// Au-dessus, une phrase est gardée même sans ancrage concret.
const NOTE_SURE: f32 = 0.9;

/// Un appui concret : un chiffre, un montant, un nom propre (majuscule hors début de phrase)
/// ou un mot du titre de la page.
fn ancrage(phrase: &str, titre: &[String]) -> bool {
    phrase.chars().any(|c| c.is_ascii_digit() || "€$£".contains(c))
        || phrase.split_whitespace().skip(1).any(|m| m.chars().next().is_some_and(char::is_uppercase))
        || recouvrement(phrase, titre) > 0.0
}

/// Note minimale d'une phrase de présentation (sans chiffres, elle est moins bien notée
/// qu'une information ; une phrase creuse reste en dessous).
const SEUIL_PRESENTATION: f32 = 0.15;

/// La deuxième phrase ne passe devant la première comme présentation que si elle est nettement mieux notée.
const ECART_PRESENTATION: f32 = 0.05;

/// Mesures sur des pages : (part des phrases du résumé qui sont des informations utiles,
/// part des informations utiles retrouvées parmi les `k` premières, pages parfaites,
/// pages dont le résumé garde la phrase de présentation).
pub fn mesurer(r: &Resumeur, enc: &Encodeur, pages: &[Page], k: usize) -> (f64, f64, f64, f64) {
    let (mut justes, mut choisies, mut trouvees, mut attendues, mut parfaites, mut presentations) = (0, 0, 0, 0, 0, 0);
    for p in pages {
        let phrases: Vec<String> = p.lignes.iter().map(|l| l.texte.clone()).collect();
        let resume = r.resumer(enc, &phrases, &p.titre, k);
        let cles = p.cles();
        let bonnes = resume.iter().filter(|s| cles.contains(&s.as_str())).count();
        justes += bonnes;
        choisies += resume.len();
        trouvees += bonnes;
        attendues += cles.len().min(k);
        if bonnes == resume.len() && bonnes == cles.len().min(k) {
            parfaites += 1;
        }
        if p.presentation().is_some_and(|pr| resume.iter().any(|s| s == pr)) {
            presentations += 1;
        }
    }
    let n = pages.len().max(1) as f64;
    (justes as f64 / choisies.max(1) as f64, trouvees as f64 / attendues.max(1) as f64, parfaites as f64 / n, presentations as f64 / n)
}

// ——— Une vraie page ———

/// Position de `aiguille` (ASCII) dans `texte` à partir de `depuis`, sans tenir compte des
/// majuscules. Les noms de balise sont en ASCII : on compare les octets, sans changer la
/// longueur du texte (« İ » passe de 2 à 3 octets en minuscule et décalerait tout).
fn chercher(texte: &[u8], aiguille: &[u8], depuis: usize) -> Option<usize> {
    if depuis > texte.len() || aiguille.len() > texte.len() - depuis {
        return None;
    }
    (depuis..=texte.len() - aiguille.len()).find(|&i| texte[i..i + aiguille.len()].eq_ignore_ascii_case(aiguille))
}

/// Le titre d'une page HTML (`<title>`), sans le nom du site après « | » ou « · ».
pub fn titre_html(html: &str) -> String {
    let o = html.as_bytes();
    let Some(d) = chercher(o, b"<title", 0) else { return String::new() };
    let Some(g) = chercher(o, b">", d) else { return String::new() };
    let Some(f) = chercher(o, b"</title>", g) else { return String::new() };
    let titre = html[g + 1..f].trim();
    let avant = titre.split(['|', '·']).next().unwrap_or("").trim();
    if avant.is_empty() { titre } else { avant }.to_string()
}

/// Balises retirées avec tout leur contenu : le code et, dans le contenu gardé, les menus,
/// encadrés, formulaires, pieds et boutons.
const CACHEES: [&str; 11] = ["script", "style", "noscript", "svg", "head", "template", "nav", "aside", "form", "footer", "button"];

/// La balise `nom` commence-t-elle en `d` (« <main> », « <main … », jamais « <mainx ») ?
fn balise_en(o: &[u8], d: usize, nom: &[u8]) -> bool {
    let n = nom.len();
    o.get(d) == Some(&b'<') && o.get(d + 1..d + 1 + n).is_some_and(|x| x.eq_ignore_ascii_case(nom)) && o.get(d + 1 + n).is_some_and(|&c| c == b'>' || c == b'/' || c.is_ascii_whitespace())
}

/// L'élément `nom` ouvert en `d` : (début, fin) du morceau de page, balises comprises, en
/// suivant les éléments de même nom imbriqués. Sans fermeture : jusqu'au bout de la page.
fn element(o: &[u8], nom: &[u8], d: usize) -> (usize, usize) {
    let fermante = [b"</".as_slice(), nom].concat();
    let (mut profondeur, mut i) = (0usize, d);
    while let Some(j) = chercher(o, b"<", i) {
        if balise_en(o, j, nom) {
            profondeur += 1;
        } else if o.get(j..j + fermante.len()).is_some_and(|x| x.eq_ignore_ascii_case(&fermante)) && o.get(j + fermante.len()).is_some_and(|&c| c == b'>' || c.is_ascii_whitespace()) {
            profondeur -= 1;
            if profondeur == 0 {
                let f = chercher(o, b">", j).map_or(o.len(), |f| f + 1);
                return (d, f);
            }
        }
        i = j + 1;
    }
    (d, o.len())
}

/// Tous les éléments `nom` de premier niveau (pas ceux contenus dans un autre).
fn elements(o: &[u8], nom: &[u8]) -> Vec<(usize, usize)> {
    let mut r = Vec::new();
    let mut i = 0;
    while let Some(d) = chercher(o, b"<", i) {
        if balise_en(o, d, nom) {
            let e = element(o, nom, d);
            i = e.1.max(d + 1);
            r.push(e);
        } else {
            i = d + 1;
        }
    }
    r
}

/// L'élément qui porte `role="main"` (une page sans `<main>` le met souvent sur un `<div>`).
fn role_main(o: &[u8]) -> Option<(usize, usize)> {
    let a = [b"role=\"main\"".as_slice(), b"role='main'"].into_iter().filter_map(|m| chercher(o, m, 0)).min()?;
    let d = o[..a].iter().rposition(|&c| c == b'<')?;
    let nom: Vec<u8> = o[d + 1..a].iter().take_while(|c| c.is_ascii_alphanumeric()).copied().collect();
    (!nom.is_empty()).then(|| element(o, &nom, d))
}

/// Le contenu de la page à lire : `<main>` (ou l'élément `role="main"`), sinon les
/// `<article>`, sinon seulement les paragraphes `<p>`. Menus, bandeaux et pieds restent dehors.
fn contenu(html: &str) -> String {
    let o = html.as_bytes();
    let morceaux = |v: Vec<(usize, usize)>| v.iter().map(|&(d, f)| &html[d..f]).collect::<Vec<_>>().join("\n");
    let main = elements(o, b"main");
    if !main.is_empty() {
        return morceaux(main);
    }
    if let Some(e) = role_main(o) {
        return morceaux(vec![e]);
    }
    let articles = elements(o, b"article");
    if !articles.is_empty() {
        return morceaux(articles);
    }
    // Les paragraphes seuls : jusqu'à « </p> », ou au paragraphe suivant s'il n'est pas fermé.
    let mut v = Vec::new();
    let mut i = 0;
    while let Some(d) = chercher(o, b"<p", i) {
        if !balise_en(o, d, b"p") {
            i = d + 1;
            continue;
        }
        let fin_p = chercher(o, b"</p", d).map(|f| chercher(o, b">", f).map_or(o.len(), |g| g + 1));
        let suivant = (d + 2..o.len()).find(|&j| o[j] == b'<' && balise_en(o, j, b"p"));
        let f = match (fin_p, suivant) {
            (Some(a), Some(b)) => a.min(b),
            (Some(a), None) => a,
            (None, Some(b)) => b,
            (None, None) => o.len(),
        };
        v.push((d, f));
        i = f.max(d + 1);
    }
    morceaux(v)
}

/// Un renvoi de note, pas du contenu : « [12] », « [a] », « [note 3] », « [réf. nécessaire] »,
/// « [modifier | modifier le code] ».
fn renvoi(dedans: &str) -> bool {
    let t = dedans.trim().to_lowercase();
    !t.is_empty()
        && (t.chars().all(|c| c.is_ascii_digit())
            || t.chars().count() <= 2 && t.chars().all(char::is_alphabetic)
            || ["note", "réf", "ref", "citation", "modifier", "edit", "source"].iter().any(|m| t.starts_with(m)))
}

fn sans_renvois(texte: &str) -> String {
    let mut r = String::with_capacity(texte.len());
    let mut reste = texte;
    while let Some(d) = reste.find('[') {
        r.push_str(&reste[..d]);
        match reste[d + 1..].find([']', '\n']).filter(|&f| reste.as_bytes()[d + 1 + f] == b']' && f <= 40) {
            Some(f) if renvoi(&reste[d + 1..d + 1 + f]) => reste = &reste[d + 2 + f..],
            _ => {
                r.push('[');
                reste = &reste[d + 1..];
            }
        }
    }
    r.push_str(reste);
    r
}

/// Le texte lisible d'une page HTML : seulement son contenu (voir `contenu`), sans code,
/// menus ni renvois de notes, un bloc par ligne.
pub fn html_en_texte(html: &str) -> String {
    let region = contenu(html);
    let html = region.as_str();
    // Un seul passage : chaque bloc caché est sauté jusqu'à sa balise fermante.
    let o = html.as_bytes();
    let mut s = String::with_capacity(html.len());
    let mut i = 0;
    while let Some(d) = chercher(o, b"<", i) {
        // La balise exacte : « <head> » ou « <head … », jamais « <header ».
        let Some(b) = CACHEES.iter().find(|b| balise_en(o, d, b.as_bytes())) else {
            s.push_str(&html[i..=d]);
            i = d + 1;
            continue;
        };
        let (_, f) = element(o, b.as_bytes(), d);
        s.push_str(&html[i..d]);
        s.push(' ');
        i = f;
    }
    s.push_str(&html[i.min(html.len())..]);
    let mut texte = String::new();
    let mut dans_balise = false;
    let mut nom = String::new();
    for c in s.chars() {
        match (dans_balise, c) {
            (false, '<') => {
                dans_balise = true;
                nom.clear();
            }
            (true, '>') => {
                dans_balise = false;
                let n = nom.trim_start_matches('/').split(|c: char| !c.is_alphanumeric()).next().unwrap_or("").to_lowercase();
                if ["p", "div", "li", "br", "h1", "h2", "h3", "h4", "h5", "h6", "tr", "section", "article", "header", "footer", "nav", "title", "td", "dt", "dd", "main", "figcaption", "blockquote"].contains(&n.as_str()) {
                    texte.push('\n');
                }
            }
            (true, c) => nom.push(c),
            (false, c) => texte.push(c),
        }
    }
    for (e, r) in [("&nbsp;", " "), ("&amp;", "&"), ("&quot;", "\""), ("&#39;", "'"), ("&apos;", "'"), ("&lt;", "<"), ("&gt;", ">"), ("&eacute;", "é"), ("&egrave;", "è"), ("&agrave;", "à"), ("&ccedil;", "ç"), ("&euro;", "€"), ("&rsquo;", "’"), ("&laquo;", "«"), ("&raquo;", "»"), ("&#8217;", "’"), ("&#91;", "["), ("&#93;", "]")] {
        texte = texte.replace(e, r);
    }
    sans_renvois(&entites_numeriques(&texte))
}

/// Les entités numériques « &#039; », « &#x27; » remplacées par leur caractère.
fn entites_numeriques(texte: &str) -> String {
    let mut r = String::with_capacity(texte.len());
    let mut reste = texte;
    while let Some(d) = reste.find("&#") {
        r.push_str(&reste[..d]);
        let apres = &reste[d + 2..];
        let (base, chiffres) = if apres.starts_with(['x', 'X']) { (16, &apres[1..]) } else { (10, apres) };
        let n = chiffres.find(';').filter(|&f| f > 0 && f <= 7);
        match n.and_then(|f| u32::from_str_radix(&chiffres[..f], base).ok().and_then(char::from_u32).map(|c| (c, f))) {
            Some((c, f)) => {
                r.push(c);
                reste = &chiffres[f + 1..];
            }
            None => {
                r.push_str("&#");
                reste = apres;
            }
        }
    }
    r.push_str(reste);
    r
}

/// Les phrases d'un texte de page : une ligne par bloc, découpée en phrases. Une ligne
/// sans ponctuation finale suivie d'une ligne en minuscule est la même phrase, coupée
/// par un retour à la ligne (e-mail « Merci pour votre\ncommande »).
pub fn phrases_du_texte(texte: &str) -> Vec<String> {
    // Un seul bloc en cours, rempli mot à mot (espaces ramenées à une seule), découpé dès
    // qu'une ligne en commence un autre.
    let mut phrases = Vec::new();
    let mut bloc = String::new();
    for l in texte.lines() {
        let mut mots = l.split_whitespace().peekable();
        let Some(premier) = mots.peek() else { continue };
        let suite = premier.chars().next().is_some_and(char::is_lowercase);
        if !bloc.is_empty() && !(suite && !bloc.ends_with(['.', '?', '!', ':', ',', ';', '…'])) {
            phrases.extend(decouper(&bloc));
            bloc.clear();
        }
        for m in mots {
            if !bloc.is_empty() {
                bloc.push(' ');
            }
            bloc.push_str(m);
        }
    }
    if !bloc.is_empty() {
        phrases.extend(decouper(&bloc));
    }
    phrases
}

// ——— Raccourcir une phrase gardée ———

/// Des mots-liens qui n'apportent rien en tête de phrase.
const LIENS: &[&str] = &[
    "en effet, ", "par ailleurs, ", "de plus, ", "en outre, ", "cependant, ", "toutefois, ", "néanmoins, ", "d'ailleurs, ", "ainsi, ",
    "enfin, ", "en revanche, ", "pour rappel, ", "à noter : ", "however, ", "moreover, ", "in addition, ", "furthermore, ", "indeed, ",
    "also, ", "meanwhile, ", "finally, ", "as a reminder, ", "note that ",
];

/// Des tournures longues et leur équivalent court, au même sens.
const PLUS_COURT: &[(&str, &str)] = &[
    (" afin de ", " pour "), (" afin qu'", " pour qu'"), (" en raison de ", " à cause de "), (" en raison d'", " à cause d'"),
    (" à partir de ", " dès "), (" parce que ", " car "), (" parce qu'", " car "), (" étant donné que ", " car "), (" se trouve ", " est "), (" se trouvent ", " sont "),
    (" un certain nombre de ", " plusieurs "), (" la totalité de ", " tout "), (" dans le but de ", " pour "), (" au cours de ", " pendant "),
    (" à l'heure actuelle", " aujourd'hui"), (" de manière ", " de façon "), (" in order to ", " to "), (" due to ", " because of "),
    (" as well as ", " and "), (" a number of ", " several "), (" in the course of ", " during "), (" at the moment", " now"), (" prior to ", " before "), (" in spite of ", " despite "),
];

/// Articles qu'un style de notes (« Piscine fermée du 1er juin au 31 août ») peut retirer sans changer le sens,
/// chacun dans sa langue (« a » est un verbe en français).
const ARTICLES_FR: &[&str] = &["le", "la", "les", "un", "une"];
const ARTICLES_EN: &[&str] = &["the", "a", "an"];
/// Après ces mots, l'article reste (« de la piscine », « à la mairie », « of the town »).
const PREPOSITIONS: &[&str] = &["de", "à", "of"];

fn normale(t: &str) -> Vec<String> {
    t.chars().flat_map(char::to_lowercase).map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect::<String>().split_whitespace().map(String::from).collect()
}

/// La phrase reprend-elle `n` mots de suite du texte source ?
pub fn recopie(phrase: &str, source: &str, n: usize) -> bool {
    let s = normale(source);
    let p = normale(phrase);
    if s.len() < n || p.len() < n {
        return false;
    }
    let suites: std::collections::HashSet<&[String]> = s.windows(n).collect();
    p.windows(n).any(|w| suites.contains(w))
}

/// Retire les parenthèses et les crochets (des précisions, pas l'essentiel).
fn sans_parentheses(p: &str) -> String {
    let mut s = String::new();
    let mut prof = 0usize;
    for c in p.chars() {
        match c {
            '(' | '[' => prof += 1,
            ')' | ']' if prof > 0 => prof -= 1,
            _ if prof == 0 => s.push(c),
            _ => {}
        }
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ").replace(" ,", ",").replace(" .", ".")
}

/// Mots qui ouvrent un aparté entre deux virgules : une relative ou un participe qui précise (03/12).
const OUVRE_APARTE: &[&str] = &["qui", "dont", "lequel", "laquelle", "lesquels", "lesquelles", "which", "who", "whose", "whom"];

/// Un aparté : entre deux virgules, ouvert par une relative ou un participe passé (« construit », « built »),
/// de 2 à 12 mots, sans négation (elle changerait le sens).
fn est_aparte(seg: &str) -> bool {
    let mots: Vec<String> = seg.split_whitespace().map(|m| m.to_lowercase()).collect();
    if mots.len() < 2 || mots.len() > 12 || mots.iter().any(|m| ["ne", "n'", "pas", "jamais", "not", "never", "no", "sans", "without"].contains(&m.as_str()) || m.starts_with("n'")) {
        return false;
    }
    let premier = mots[0].trim_matches(|c: char| !c.is_alphabetic());
    OUVRE_APARTE.contains(&premier)
        || (premier.chars().count() >= 5 && ["é", "ée", "és", "ées", "it", "ite", "ed"].iter().any(|f| premier.ends_with(f)) && mots.len() >= 3)
}

/// La phrase sans ses apartés entre deux virgules ([`est_aparte`]).
fn sans_apartes(p: &str) -> String {
    let morceaux: Vec<&str> = p.split(", ").collect();
    if morceaux.len() < 3 {
        return p.to_string();
    }
    // Un aparté retiré : ce qui l'entoure se rejoint sans virgule (« Le bassin présente… »).
    let mut s = morceaux[0].to_string();
    let mut apres_aparte = false;
    for (i, m) in morceaux.iter().enumerate().skip(1) {
        if i + 1 < morceaux.len() && est_aparte(m) {
            apres_aparte = true;
            continue;
        }
        s.push_str(if apres_aparte { " " } else { ", " });
        s.push_str(m);
        apres_aparte = false;
    }
    s
}

/// Une phrase gardée, raccourcie sans en changer le sens : sans parenthèses ni mot-lien de tête, avec des tournures
/// plus courtes ; si elle reprend encore `n` mots de suite du texte, en style de notes (sans articles). Les chiffres,
/// les noms et les négations restent tous.
pub fn raccourcir(phrase: &str, source: &str, n: usize) -> String {
    let mut p = sans_parentheses(phrase);
    loop {
        let bas = p.to_lowercase();
        let Some(l) = LIENS.iter().find(|l| bas.starts_with(*l)) else { break };
        let reste = p[l.len()..].to_string();
        let mut c = reste.chars();
        p = c.next().map(|x| x.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
    }
    let mut avec = format!(" {p} ");
    for (long, court) in PLUS_COURT {
        while let Some(i) = avec.to_lowercase().find(long) {
            // Les tournures sont en minuscules ASCII au début : la position vaut dans le texte d'origine.
            if !avec.is_char_boundary(i) || !avec.is_char_boundary(i + long.len()) {
                break;
            }
            avec.replace_range(i..i + long.len(), court);
        }
    }
    p = avec.trim().to_string();
    if !recopie(&p, source, n) {
        return p;
    }
    // Les apartés entre deux virgules (« , construit en 1974, », « , qui date de 1982, ») : une précision, pas l'essentiel.
    p = sans_apartes(&p);
    if !recopie(&p, source, n) {
        return p;
    }
    // Style de notes : les articles tombent, sauf après une préposition ; le reste ne bouge pas.
    let articles = if crate::outils::anglais(source) { ARTICLES_EN } else { ARTICLES_FR };
    let tous: Vec<&str> = p.split_whitespace().collect();
    let mots: Vec<String> = tous
        .iter()
        .enumerate()
        .filter(|(i, m)| {
            let apres_prep = *i > 0 && PREPOSITIONS.contains(&tous[i - 1].to_lowercase().trim_end_matches(',').to_string().as_str());
            !articles.contains(&m.to_lowercase().as_str()) || apres_prep
        })
        .map(|(_, m)| m.to_string())
        .collect();
    let mut s = mots.join(" ");
    let mut c = s.chars();
    s = c.next().map(|x| x.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
    if recopie(&s, source, n) {
        s = casser_recopies(&s, source, n);
    }
    s
}

/// Petits mots de liaison qu'on peut retirer d'une phrase de notes sans en changer le sens (jamais une négation, un
/// chiffre ni un nom).
const LIAISONS: &[&str] = &[
    "de", "des", "du", "la", "le", "les", "et", "en", "à", "au", "aux", "pour", "par", "sur", "dans", "avec", "est", "sont", "a", "ont", "qui", "que", "son", "sa", "ses", "leur", "leurs",
    "ce", "cette", "ces", "très", "plus", "aussi", "déjà", "of", "to", "for", "in", "on", "at", "with", "and", "is", "are", "was", "were", "has", "have", "be", "been", "by", "from", "that",
    "which", "its", "their", "this", "these", "also", "very", "will", "would", "just",
];

/// Tant que la phrase reprend `n` mots de suite du texte : un mot de liaison (ou l'article élidé « l' », « d' ») retiré au
/// milieu de cette suite. Le résumé garde ses faits, avec ses mots (08/12, épreuve résumé : 94 résumés sur 100 recopiaient
/// encore 12 mots, ce qui divise leur note par deux).
pub fn casser_recopies(phrase: &str, source: &str, n: usize) -> String {
    let s = normale(source);
    if s.len() < n {
        return phrase.to_string();
    }
    let suites: std::collections::HashSet<&[String]> = s.windows(n).collect();
    let mut jetons: Vec<String> = phrase.split_whitespace().map(String::from).collect();
    for _ in 0..40 {
        // Chaque mot normalisé, avec le jeton d'où il vient.
        let mut plat: Vec<(String, usize)> = Vec::new();
        for (i, j) in jetons.iter().enumerate() {
            for m in normale(j) {
                plat.push((m, i));
            }
        }
        let mots: Vec<String> = plat.iter().map(|x| x.0.clone()).collect();
        let Some(debut) = (0..(mots.len() + 1).saturating_sub(n)).find(|&k| suites.contains(&mots[k..k + n])) else { break };
        // Le jeton à toucher : le plus près du milieu de la suite recopiée.
        let milieu = debut + n / 2;
        let mut candidats: Vec<usize> = (debut..debut + n).map(|k| plat[k].1).collect();
        candidats.dedup();
        candidats.sort_by_key(|&i| (plat.iter().position(|x| x.1 == i).unwrap_or(0) as isize - milieu as isize).abs());
        let bas = |j: &str| j.to_lowercase().trim_matches(|c: char| !c.is_alphanumeric() && c != '\'').to_string();
        let mut touche = false;
        for i in candidats {
            let b = bas(&jetons[i]);
            if LIAISONS.contains(&b.as_str()) && i > 0 {
                // La ponctuation collée au mot retiré reste (« de, » → « , » rattaché au mot d'avant).
                let fin: String = jetons[i].chars().rev().take_while(|c| !c.is_alphanumeric()).collect::<Vec<_>>().into_iter().rev().collect();
                jetons.remove(i);
                if !fin.is_empty() && i > 0 {
                    jetons[i - 1].push_str(&fin);
                }
                touche = true;
                break;
            }
            for e in ["l'", "d'", "l’", "d’", "L'", "D'"] {
                if jetons[i].starts_with(e) && jetons[i].chars().count() > e.chars().count() + 2 {
                    jetons[i] = jetons[i][e.len()..].to_string();
                    touche = true;
                    break;
                }
            }
            if touche {
                break;
            }
        }
        if !touche {
            break;
        }
    }
    jetons.join(" ")
}

#[cfg(test)]
mod tests_raccourcir {
    use super::*;
    #[test]
    fn plus_de_recopie_de_douze_mots() {
        let src = "Pendant la fermeture, les abonnés pourront nager gratuitement à la piscine de Montreuil-sur-Lac, à 12 kilomètres.";
        let r = raccourcir(src, src, 12);
        assert!(!recopie(&r, src, 12), "{r}");
        assert!(r.contains("Montreuil") && r.contains("12") && r.contains("gratuitement"), "{r}");
        let en = "During the closure, members will be able to swim for free at the pool in Montreuil, twelve kilometres away.";
        let r = raccourcir(en, en, 12);
        assert!(!recopie(&r, en, 12) && r.contains("Montreuil"), "{r}");
    }

    #[test]
    fn apartes_retires() {
        assert_eq!(sans_apartes("Le bassin, construit en 1974, présente des fuites importantes."), "Le bassin présente des fuites importantes.");
        assert_eq!(sans_apartes("The library, which opened in 1990, will close in May."), "The library will close in May.");
        // Une négation ou une énumération restent.
        assert_eq!(sans_apartes("Le musée, qui n'ouvre pas le lundi, reste fermé."), "Le musée, qui n'ouvre pas le lundi, reste fermé.");
        assert_eq!(sans_apartes("Il faut du sucre, du beurre, des œufs et de la farine."), "Il faut du sucre, du beurre, des œufs et de la farine.");
    }

    #[test]
    fn plus_court_sans_recopier() {
        let src = "La commune de Valmont va fermer la bibliothèque municipale pendant trois semaines afin de remplacer tout le système de chauffage, qui date de 1982. Les lecteurs pourront rendre leurs livres à la mairie.";
        let p = "La commune de Valmont va fermer la bibliothèque municipale pendant trois semaines afin de remplacer tout le système de chauffage, qui date de 1982.";
        let r = raccourcir(p, src, 12);
        assert!(!recopie(&r, src, 12), "{r}");
        for f in ["Valmont", "bibliothèque", "trois semaines", "chauffage", "1982"] {
            assert!(r.contains(f), "{f} : {r}");
        }
        assert_eq!(raccourcir("Toutefois, le musée (rénové en 2019) reste ouvert.", "x", 12), "Le musée reste ouvert.");
        let en = "The town council will close the public library for three weeks in order to replace the whole heating system.";
        let r = raccourcir(en, en, 12);
        assert!(!recopie(&r, en, 12) && r.contains("three weeks") && r.contains("heating"), "{r}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modele::Modele;
    use crate::pages::generer_pages;

    #[test]
    fn le_resumeur_garde_l_essentiel_sur_des_pages_jamais_vues() {
        let m = Modele::new(1);
        let r = Resumeur::apprendre(&m.cible, &generer_pages(300, false, 1), 4);
        let (precision, rappel, _, _) = mesurer(&r, &m.cible, &generer_pages(100, true, 2), 4);
        assert!(precision > 0.8 && rappel > 0.7, "précision {precision}, rappel {rappel}");
    }

    #[test]
    fn bruit_de_page_ecarte() {
        assert!(bruit_de_page("Cook, relax, socialiseStorage is the star of this kitchen."));
        assert!(bruit_de_page("Is it really ten years old?"));
        assert!(!bruit_de_page("IKEA sells furniture made from recycled materials in many countries."));
        assert!(!bruit_de_page("The new iPhone is sold on eBay and at apple.com today."));
    }

    #[test]
    fn html_lisible() {
        let html = "<html><head><title>x</title><style>p{}</style></head><body><header><nav>Accueil</nav></header><p>Ouvert de 9 h à 18 h.</p><script>var a=1;</script><p>Prix&nbsp;: 12&euro;</p></body></html>";
        let p = phrases_du_texte(&html_en_texte(html));
        // Ni <main> ni <article> : seulement les paragraphes (le menu « Accueil » reste dehors).
        assert_eq!(p, ["Ouvert de 9 h à 18 h.", "Prix : 12€"]);
    }

    #[test]
    fn seulement_le_contenu_de_la_page() {
        let lire = |h: &str| phrases_du_texte(&html_en_texte(h));
        // <main> : rien d'autre, ni ses menus internes, ni les renvois de notes.
        let h = "<body><header><nav>Accueil</nav></header><div>Bandeau du site</div><main><h1>Mésange</h1><nav>déplacer vers la barre latérale</nav><p>La mésange mesure 14 cm.[2][réf. nécessaire] Elle vit en Europe[13].</p><div><main>imbriqué</main></div><p>Fin du texte.</p></main><footer>Mentions légales</footer><p>Hors du main</p></body>";
        assert_eq!(lire(h), ["Mésange", "La mésange mesure 14 cm.", "Elle vit en Europe.", "imbriqué", "Fin du texte."]);
        // role="main" sur un div, avec des div imbriqués.
        assert_eq!(lire("<div>Menu</div><div id=c role=\"main\"><div><p>Dedans.</p></div><p>Encore dedans.</p></div><div>Pied</div>"), ["Dedans.", "Encore dedans."]);
        // Sinon les articles.
        assert_eq!(lire("<nav>Menu</nav><article><h2>Un</h2><p>Premier.</p></article><aside>Pub</aside><article><p>Second.</p></article>"), ["Un", "Premier.", "Second."]);
        // Sinon les paragraphes seuls, fermés ou non.
        assert_eq!(lire("<div>Menu</div><p>Un.<p>Deux.</p><span>Pied</span>"), ["Un.", "Deux."]);
        // Les crochets qui ne sont pas des renvois restent.
        assert_eq!(lire("<main><p>Le prix [hors taxes] est de 12 €.</p></main>"), ["Le prix [hors taxes] est de 12 €."]);
        assert_eq!(lire("<p>L&#039;encyclopédie &#x27;libre&#x27; &#; &#99999999;</p>"), ["L'encyclopédie 'libre' &#; &#99999999;"]);
    }
}

