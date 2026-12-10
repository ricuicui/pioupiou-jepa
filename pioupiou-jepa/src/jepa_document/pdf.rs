// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Écrire un document en PDF, sans bibliothèque : une page A4 (ou plusieurs), les polices Helvetica
//! que tout lecteur PDF possède, les accents et l'euro (encodage WinAnsi). Un caractère que cet
//! encodage n'a pas : pas de PDF, plutôt qu'un nom mal écrit.
//!
//! Le fichier ne dit rien de la personne ni de l'ordinateur (ni auteur, ni date).

/// La mise en page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Allure {
    /// Titre centré, puis le texte (attestation, compte rendu, ordre du jour, procuration).
    Document,
    /// L'expéditeur à gauche, le destinataire et la date à droite, puis la lettre.
    Lettre,
    /// Le nom en grand, des rubriques soulignées.
    Cv,
}

const LARGEUR: f32 = 595.28;
const HAUTEUR: f32 = 841.89;
const MARGE: f32 = 64.0;

#[rustfmt::skip]
const FIN: [u16; 95] = [278,278,355,556,556,889,667,191,333,333,389,584,278,333,278,278,556,556,556,556,556,556,556,556,556,556,278,278,584,584,584,556,1015,667,667,722,722,667,611,778,722,278,500,667,556,833,722,778,667,778,722,667,611,722,667,944,667,667,611,278,278,278,469,556,333,556,556,500,556,556,278,556,556,222,222,500,222,833,556,556,556,556,333,500,278,556,500,722,500,500,500,334,260,334,584];
#[rustfmt::skip]
const GRAS: [u16; 95] = [278,333,474,556,556,889,722,238,333,333,389,584,278,333,278,278,556,556,556,556,556,556,556,556,556,556,333,333,584,584,584,611,975,722,722,722,722,667,611,778,722,278,556,722,611,833,722,778,667,778,722,667,611,722,667,944,667,667,611,333,278,333,584,556,333,556,611,556,611,556,333,611,611,278,278,556,278,889,611,611,611,611,389,556,333,611,556,778,556,556,500,389,280,389,584];

/// Le code WinAnsi d'un caractère, et le caractère simple qui a (à peu près) sa largeur.
fn code(c: char) -> Option<u8> {
    Some(match c {
        ' '..='~' => c as u8,
        '\u{a0}' | '\u{202f}' | '\u{2009}' => b' ',
        '\u{a1}'..='\u{ff}' if c != '\u{ad}' => c as u32 as u8,
        '€' => 0x80,
        '‚' => 0x82,
        '„' => 0x84,
        '…' => 0x85,
        'Š' => 0x8a,
        'Œ' => 0x8c,
        'Ž' => 0x8e,
        '‘' => 0x91,
        '’' => 0x92,
        '“' => 0x93,
        '”' => 0x94,
        '•' => 0x95,
        '–' | '‑' => 0x96,
        '—' => 0x97,
        '™' => 0x99,
        'š' => 0x9a,
        'œ' => 0x9c,
        'ž' => 0x9e,
        'Ÿ' => 0x9f,
        _ => return None,
    })
}

fn largeur_car(c: char, gras: bool) -> f32 {
    let t = if gras { &GRAS } else { &FIN };
    let simple = match c {
        'À'..='Å' => 'A',
        'Ç' => 'C',
        'È'..='Ë' => 'E',
        'Ì'..='Ï' | 'ì'..='ï' => 'I',
        'Ñ' => 'N',
        'Ò'..='Ö' => 'O',
        'Ù'..='Ü' => 'U',
        'Ý' | 'Ÿ' => 'Y',
        'à'..='å' => 'a',
        'ç' => 'c',
        'è'..='ë' => 'e',
        'ñ' => 'n',
        'ò'..='ö' => 'o',
        'ù'..='ü' => 'u',
        'ý' | 'ÿ' => 'y',
        '’' | '‘' | '‚' => ',',
        '“' | '”' | '„' => '"',
        '\u{a0}' | '\u{202f}' | '\u{2009}' => ' ',
        '…' | '—' | 'Œ' | 'Æ' | '™' => return 1000.0,
        'œ' | 'æ' => return 944.0,
        '•' => return 350.0,
        ' '..='~' => c,
        _ => return 611.0,
    };
    f32::from(t[simple as usize - 32])
}

fn largeur(s: &str, taille: f32, gras: bool) -> f32 {
    s.chars().map(|c| largeur_car(c, gras)).sum::<f32>() * taille / 1000.0
}

/// Coupe un texte en lignes (un mot trop long est coupé où il faut).
fn lignes(s: &str, taille: f32, gras: bool, max: f32) -> Vec<String> {
    let mut v = Vec::new();
    let mut l = String::new();
    // L'espace insécable ne se coupe pas.
    for mot in s.split(' ').filter(|m| !m.is_empty()) {
        let essai = if l.is_empty() { mot.to_string() } else { format!("{l} {mot}") };
        if largeur(&essai, taille, gras) <= max {
            l = essai;
            continue;
        }
        if !l.is_empty() {
            v.push(std::mem::take(&mut l));
        }
        for c in mot.chars() {
            if largeur(&l, taille, gras) + largeur_car(c, gras) * taille / 1000.0 > max {
                v.push(std::mem::take(&mut l));
            }
            l.push(c);
        }
    }
    if !l.is_empty() || v.is_empty() {
        v.push(l);
    }
    v
}

struct Page {
    pages: Vec<Vec<u8>>,
    y: f32,
}

impl Page {
    fn nouvelle() -> Self {
        Page { pages: vec![Vec::new()], y: HAUTEUR - MARGE }
    }
    fn place(&mut self, h: f32) {
        if self.y - h < MARGE {
            self.pages.push(Vec::new());
            self.y = HAUTEUR - MARGE;
        }
    }
    /// Une ligne de texte en (x, y courant).
    fn texte(&mut self, x: f32, s: &str, taille: f32, gras: bool, gris: f32) -> Option<()> {
        let mut o = Vec::new();
        for c in s.chars() {
            let b = code(c)?;
            if matches!(b, b'(' | b')' | b'\\') {
                o.push(b'\\');
            }
            o.push(b);
        }
        let y = self.y;
        let p = self.pages.last_mut()?;
        p.extend(format!("BT {gris:.2} g /F{} {taille:.1} Tf {x:.2} {y:.2} Td (", if gras { 2 } else { 1 }).bytes());
        p.extend(o);
        p.extend(b") Tj ET\n");
        Some(())
    }
    fn trait_(&mut self, x1: f32, x2: f32) {
        let y = self.y;
        if let Some(p) = self.pages.last_mut() {
            p.extend(format!("0.75 w 0.60 G {x1:.2} {y:.2} m {x2:.2} {y:.2} l S\n").bytes());
        }
    }
    /// Un paragraphe ; `retrait` : la place de la puce.
    fn bloc(&mut self, x: f32, s: &str, taille: f32, gras: bool, max: f32) -> Option<()> {
        for l in lignes(s, taille, gras, max) {
            self.place(taille * 1.45);
            self.y -= taille * 1.45;
            self.texte(x, &l, taille, gras, 0.0)?;
        }
        Some(())
    }
}

/// « Libellé : valeur » : le libellé, court et sans point.
fn libelle(l: &str) -> Option<(&str, &str)> {
    let i = l.find(" : ").map(|i| (i, i + 2)).or_else(|| l.find(": ").map(|i| (i, i + 1)))?;
    let (a, b) = (&l[..i.0], l[i.1..].trim());
    (a.chars().count() <= 24 && !a.contains(['.', ',', '[']) && !b.is_empty() && a.split(' ').count() <= 4).then_some((&l[..i.1], b))
}

/// Le PDF d'un texte déjà écrit, une ligne par ligne. `None` : un caractère n'existe pas dans la police.
pub fn ecrire(titre: &str, texte: &str, allure: Allure, anglais: bool) -> Option<Vec<u8>> {
    let utile = LARGEUR - 2.0 * MARGE;
    let mut p = Page::nouvelle();
    let toutes: Vec<&str> = texte.lines().map(str::trim_end).collect();
    let corps = 11.0;
    let mut reste = 0;
    match allure {
        Allure::Document => {
            let t = toutes.first()?;
            p.y -= 12.0;
            for l in lignes(t, 17.0, true, utile) {
                p.y -= 22.0;
                let x = (LARGEUR - largeur(&l, 17.0, true)) / 2.0;
                p.texte(x, &l, 17.0, true, 0.0)?;
            }
            p.y -= 12.0;
            p.trait_(LARGEUR / 2.0 - 60.0, LARGEUR / 2.0 + 60.0);
            p.y -= 10.0;
            reste = 1;
        }
        Allure::Lettre => {
            // Trois lignes : expéditeur, destinataire, lieu et date.
            if toutes.len() >= 3 && toutes[..3].iter().all(|l| !l.is_empty()) {
                p.bloc(MARGE, toutes[0], corps, false, utile / 2.0 - 10.0)?;
                p.y -= 14.0;
                let x = LARGEUR / 2.0 + 10.0;
                p.bloc(x, toutes[1], corps, false, utile / 2.0 - 10.0)?;
                p.y -= 14.0;
                p.bloc(x, toutes[2], corps, false, utile / 2.0 - 10.0)?;
                p.y -= 12.0;
                reste = 3;
            }
        }
        Allure::Cv => {
            let t = toutes.first()?;
            p.y -= 10.0;
            p.bloc(MARGE, t, 24.0, true, utile)?;
            reste = 1;
        }
    }
    let mut derniere_vide = true;
    for (i, l) in toutes.iter().enumerate().skip(reste) {
        if l.is_empty() {
            p.y -= corps * 0.8;
            derniere_vide = true;
            continue;
        }
        let suite = toutes.get(i + 1).is_some_and(|s| s.starts_with("- ") || s.split_once(". ").is_some_and(|(n, _)| n.parse::<u32>().is_ok()));
        let numero = l.split_once(". ").filter(|(n, _)| n.parse::<u32>().is_ok() && n.len() <= 2);
        if allure == Allure::Cv && i == 1 {
            // Le métier.
            p.bloc(MARGE, l, 13.0, false, utile)?;
        } else if let Some(x) = l.strip_prefix("- ") {
            p.place(corps * 1.45);
            let (n, y) = (p.pages.len(), p.y - corps * 1.45);
            p.bloc(MARGE + 16.0, x, corps, false, utile - 16.0)?;
            let (m, fin) = (p.pages.len(), p.y);
            // La puce devant la première ligne.
            if n == m {
                p.y = y;
                p.texte(MARGE + 3.0, "•", corps, false, 0.0)?;
                p.y = fin;
            }
        } else if let Some((n, x)) = numero {
            p.place(corps * 1.45);
            let (pn, y) = (p.pages.len(), p.y - corps * 1.45);
            p.bloc(MARGE + 22.0, x, corps, false, utile - 22.0)?;
            let fin = p.y;
            if pn == p.pages.len() {
                p.y = y;
                p.texte(MARGE, &format!("{n}."), corps, true, 0.0)?;
                p.y = fin;
            }
        } else if suite && derniere_vide && !l.contains(" : ") {
            // Le titre d'une rubrique, jamais seul en bas de page.
            p.place(60.0);
            p.y -= 4.0;
            p.bloc(MARGE, l, 12.5, true, utile)?;
            if allure == Allure::Cv {
                p.y -= 4.0;
                p.trait_(MARGE, LARGEUR - MARGE);
                p.y -= 2.0;
            }
        } else if let Some((a, b)) = libelle(l) {
            let la = largeur(a, corps, true) + 5.0;
            let v = lignes(b, corps, false, utile - la);
            for (k, x) in v.iter().enumerate() {
                p.place(corps * 1.45);
                p.y -= corps * 1.45;
                if k == 0 {
                    p.texte(MARGE, a, corps, true, 0.0)?;
                }
                p.texte(MARGE + la, x, corps, false, 0.0)?;
            }
        } else {
            p.bloc(MARGE, l, corps, false, utile)?;
        }
        derniere_vide = false;
    }
    Some(fichier(titre, &p.pages, anglais))
}

/// Une chaîne PDF en UTF-16 (les métadonnées).
fn chaine(s: &str) -> String {
    let mut h = String::from("<FEFF");
    for u in s.encode_utf16() {
        h.push_str(&format!("{u:04X}"));
    }
    h + ">"
}

fn fichier(titre: &str, pages: &[Vec<u8>], anglais: bool) -> Vec<u8> {
    let n = pages.len();
    let mut objets: Vec<Vec<u8>> = vec![
        format!("<< /Type /Catalog /Pages 2 0 R /Lang ({}) /ViewerPreferences << /DisplayDocTitle true >> >>", if anglais { "en" } else { "fr" }).into_bytes(),
        format!("<< /Type /Pages /Count {n} /Kids [{}] >>", (0..n).map(|i| format!("{} 0 R", 6 + 2 * i)).collect::<Vec<_>>().join(" ")).into_bytes(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>".to_vec(),
        format!("<< /Title {} /Producer (Pioupiou) >>", chaine(titre)).into_bytes(),
    ];
    for (i, p) in pages.iter().enumerate() {
        objets.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {LARGEUR} {HAUTEUR}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {} 0 R >>", 7 + 2 * i).into_bytes());
        let mut c = format!("<< /Length {} >>\nstream\n", p.len()).into_bytes();
        c.extend(p);
        c.extend(b"\nendstream");
        objets.push(c);
    }
    let mut o = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut places = Vec::new();
    for (i, x) in objets.iter().enumerate() {
        places.push(o.len());
        o.extend(format!("{} 0 obj\n", i + 1).bytes());
        o.extend(x);
        o.extend(b"\nendobj\n");
    }
    let table = o.len();
    o.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objets.len() + 1).bytes());
    for p in places {
        o.extend(format!("{p:010} 00000 n \n").bytes());
    }
    o.extend(format!("trailer\n<< /Size {} /Root 1 0 R /Info 5 0 R >>\nstartxref\n{table}\n%%EOF\n", objets.len() + 1).bytes());
    o
}
