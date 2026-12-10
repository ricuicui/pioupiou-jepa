// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! La bibliothèque de modèles de textes de Pioupiou : des centaines de courriers et d'e-mails
//! (démission, réclamation, résiliation, devis…), en français et en anglais, écrits dans des
//! fichiers `modeles/*.txt`. Pour une demande, un petit classeur appris au démarrage sur les
//! demandes d'exemple (mots rares et débuts de mots) choisit le modèle ; Pioupiou remplit ce qu'il
//! lit dans la demande (nom,
//! montant, date, référence) et laisse le reste entre [crochets]. Ajouter un modèle ne
//! demande aucun réentraînement.
//!
//! Format d'un fichier :
//! ```text
//! === demission
//! titre: Lettre de démission | Resignation letter
//! fr: Rédige ma lettre de démission pour {destinataire}.
//! en: Write my resignation letter.
//! --- fr
//! Objet : Démission
//! {destinataire|Madame, Monsieur},
//! …
//! --- en
//! …
//! ```
//! La dernière demande de chaque langue est réservée au banc (jamais apprise). Champs remplis :
//! `{destinataire}`, `{montant}`, `{date}`, `{reference}` ; `{champ|texte}` donne le texte si
//! le champ manque, sinon il reste entre crochets. `[…]` est toujours à remplir.



/// Les fichiers de modèles, inclus dans l'appli.
pub static SOURCES: [crate::coffre::Texte; 13] = [
    crate::chiffre_texte!("modeles/travail.txt"),
    crate::chiffre_texte!("modeles/administratif.txt"),
    crate::chiffre_texte!("modeles/clients.txt"),
    crate::chiffre_texte!("modeles/personnel.txt"),
    crate::chiffre_texte!("modeles/sante.txt"),
    crate::chiffre_texte!("modeles/banque.txt"),
    crate::chiffre_texte!("modeles/ecole.txt"),
    crate::chiffre_texte!("modeles/logement.txt"),
    crate::chiffre_texte!("modeles/associations.txt"),
    // Adaptés des modèles de lettres de service-public.gouv.fr (licence ouverte).
    crate::chiffre_texte!("modeles/officiels_travail.txt"),
    crate::chiffre_texte!("modeles/officiels_logement.txt"),
    crate::chiffre_texte!("modeles/officiels_banque.txt"),
    crate::chiffre_texte!("modeles/officiels_justice_asso.txt"),
];

/// Les modèles de réponses à des e-mails reçus (même format ; une « demande » y est un e-mail
/// reçu, parfois précédé de la consigne : « Accepte : … »). Bibliothèque à part : une réponse
/// n'est jamais choisie pour écrire une lettre, ni l'inverse.
pub static REPONSES: [crate::coffre::Texte; 3] = [
    crate::chiffre_texte!("modeles/reponses_clients.txt"),
    crate::chiffre_texte!("modeles/reponses_rdv.txt"),
    crate::chiffre_texte!("modeles/reponses_factures.txt"),
];

/// Les modèles de prompts (consignes pour une IA) : « Écris un prompt pour une image de … ».
/// Un seul champ, `{sujet}`, recopié de la demande. Bibliothèque à part, comme les réponses.
pub static PROMPTS: [crate::coffre::Texte; 1] = [crate::chiffre_texte!("modeles/prompts.txt")];

/// Probabilité minimale du modèle choisi. Banc du 23/11 sur des demandes reformulées exprès :
/// 58 modèles → 44 justes / 4 faux à 0,6 ; 114 modèles → 31 justes / 3 faux à 0,7 (39 / 7 à 0,6).
/// Les paires de mots ont été essayées : moins de bons choix. Le titre du modèle est toujours affiché.
/// Le choix exige aussi l'accord de la demande d'exemple la plus proche (`plus_proche`).
pub const SEUIL: f32 = 0.7;
/// Écart minimal avec le deuxième modèle : sinon Pioupiou hésite et ne choisit pas.
pub const MARGE: f32 = 0.1;
/// Deux modèles sont voisins quand leurs centres se ressemblent à ce point (chèque sans provision
/// ↔ certificat de non-paiement, virement permanent ↔ son annulation…).
pub const VOISINS: f32 = 0.5;
/// Seuil quand le deuxième modèle est un voisin du premier. Validation croisée du 23/11
/// (146 modèles, 4 365 demandes) : 2 392 justes / 80 faux → 2 309 / 62.
pub const SEUIL_VOISINS: f32 = 0.85;

#[derive(Clone, Debug, Default)]
pub struct ModeleTexte {
    pub id: String,
    pub titre_fr: String,
    pub titre_en: String,
    /// (anglais ?, demande).
    pub demandes: Vec<(bool, String)>,
    pub corps_fr: String,
    pub corps_en: String,
}

impl ModeleTexte {
    /// Les demandes apprises (sans la dernière de chaque langue, gardée pour le banc).
    pub fn demandes_apprises(&self) -> Vec<&(bool, String)> {
        let derniere = |en: bool| self.demandes.iter().rposition(|d| d.0 == en);
        let (f, e) = (derniere(false), derniere(true));
        self.demandes.iter().enumerate().filter(|(i, _)| Some(*i) != f && Some(*i) != e).map(|(_, d)| d).collect()
    }

    /// Les demandes réservées au banc.
    pub fn demandes_de_test(&self) -> Vec<&(bool, String)> {
        [false, true].into_iter().filter_map(|en| self.demandes.iter().rfind(|d| d.0 == en)).collect()
    }
}

/// Lit un fichier de modèles.
pub fn lire(source: &str) -> Result<Vec<ModeleTexte>, String> {
    let mut modeles: Vec<ModeleTexte> = Vec::new();
    let mut corps: Option<bool> = None; // Some(anglais ?) pendant un corps
    for (n, ligne) in source.lines().enumerate() {
        let erreur = |m: &str| format!("ligne {} : {m}", n + 1);
        if let Some(id) = ligne.strip_prefix("=== ") {
            modeles.push(ModeleTexte { id: id.trim().to_string(), ..Default::default() });
            corps = None;
            continue;
        }
        let Some(m) = modeles.last_mut() else {
            if ligne.trim().is_empty() || ligne.starts_with('#') {
                continue;
            }
            return Err(erreur("texte avant le premier « === »"));
        };
        if let Some(l) = ligne.strip_prefix("--- ") {
            corps = Some(match l.trim() {
                "fr" => false,
                "en" => true,
                _ => return Err(erreur("« --- fr » ou « --- en » attendu")),
            });
            continue;
        }
        match corps {
            Some(en) => {
                let c = if en { &mut m.corps_en } else { &mut m.corps_fr };
                c.push_str(ligne);
                c.push('\n');
            }
            None => {
                if ligne.trim().is_empty() || ligne.starts_with('#') {
                    continue;
                }
                if let Some(t) = ligne.strip_prefix("titre:") {
                    let (fr, en) = t.split_once('|').unwrap_or((t, t));
                    m.titre_fr = fr.trim().to_string();
                    m.titre_en = en.trim().to_string();
                } else if let Some(d) = ligne.strip_prefix("fr:") {
                    m.demandes.push((false, d.trim().to_string()));
                } else if let Some(d) = ligne.strip_prefix("en:") {
                    m.demandes.push((true, d.trim().to_string()));
                } else {
                    return Err(erreur("« titre: », « fr: », « en: » ou « --- » attendu"));
                }
            }
        }
    }
    // Les lignes « # » en fin de corps sont les commentaires du modèle suivant (« # Source : … »
    // au-dessus de « === ») : elles ne font pas partie du texte.
    let sans_commentaires_finaux = |c: &str| {
        let mut lignes: Vec<&str> = c.trim_end().lines().collect();
        while lignes.last().is_some_and(|l| l.starts_with('#') || l.trim().is_empty()) {
            lignes.pop();
        }
        lignes.join("\n").trim().to_string()
    };
    for m in &mut modeles {
        m.corps_fr = sans_commentaires_finaux(&m.corps_fr);
        m.corps_en = sans_commentaires_finaux(&m.corps_en);
        if m.corps_fr.is_empty() || m.corps_en.is_empty() || m.demandes.iter().filter(|d| !d.0).count() < 2 || m.demandes.iter().filter(|d| d.0).count() < 2 {
            return Err(format!("modèle « {} » : il faut un corps fr et en, et au moins 2 demandes par langue", m.id));
        }
    }
    Ok(modeles)
}

/// Les informations lues dans la demande.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Champs {
    pub destinataire: Option<String>,
    pub montant: Option<String>,
    pub date: Option<String>,
    pub reference: Option<String>,
}

impl Champs {
    fn valeur(&self, nom: &str) -> Option<&str> {
        match nom {
            "destinataire" => self.destinataire.as_deref(),
            "montant" => self.montant.as_deref(),
            "date" => self.date.as_deref(),
            "reference" => self.reference.as_deref(),
            _ => None,
        }
    }

    /// La demande avec ses valeurs remplacées par `{destinataire}`, `{montant}`… (pour comparer
    /// le sens sans que le nom ou le montant comptent).
    pub fn masquer(&self, demande: &str) -> String {
        let mut t = demande.to_string();
        for nom in ["destinataire", "montant", "date", "reference"] {
            if let Some(v) = self.valeur(nom).filter(|v| !v.is_empty()) {
                t = t.replace(v, &format!("{{{nom}}}"));
            }
        }
        t
    }
}

fn a_remplir(nom: &str, en: bool) -> String {
    let (fr, anglais) = match nom {
        "destinataire" => ("destinataire", "recipient"),
        "montant" => ("montant", "amount"),
        "date" => ("date", "date"),
        "reference" => ("référence", "reference"),
        "sujet" => ("sujet", "subject"),
        autre => (autre, autre),
    };
    format!("[{}]", if en { anglais } else { fr })
}

/// Remplit un corps : `{champ}` ou `{champ|texte si absent}`.
pub fn remplir(corps: &str, champs: &Champs, en: bool) -> String {
    let mut r = String::new();
    let mut reste = corps;
    while let Some(d) = reste.find('{') {
        let Some(f) = reste[d..].find('}') else { break };
        r.push_str(&reste[..d]);
        let dedans = &reste[d + 1..d + f];
        let (nom, defaut) = dedans.split_once('|').map_or((dedans, None), |(n, t)| (n, Some(t)));
        match (champs.valeur(nom.trim()), defaut) {
            (Some(v), _) => r.push_str(v),
            // `{destinataire|}` sans nom : « Bonjour {destinataire|}, » → « Bonjour, ».
            (None, Some("")) => r.truncate(r.trim_end_matches(' ').len()),
            (None, Some(t)) => r.push_str(t),
            (None, None) => r.push_str(&a_remplir(nom.trim(), en)),
        }
        reste = &reste[d + f + 1..];
    }
    r.push_str(reste);
    r
}

/// Mots qui ne disent rien du type de texte : petits mots, verbes et noms de la demande
/// d'écrire (« écris une lettre »), politesse. Comparés sans accents.
const VIDES: &[&str] = &[
    "une", "des", "les", "pour", "avec", "mon", "mes", "ton", "tes", "son", "ses", "notre", "nos", "votre", "vos", "que", "qui", "est", "sur",
    "dans", "par", "plus", "cette", "ces", "aux", "elle", "nous", "vous", "moi", "toi", "lui", "leur", "leurs", "pas", "tres", "tout", "bien",
    "ecris", "ecrire", "redige", "rediger", "prepare", "preparer", "fais", "faire", "besoin", "aide", "peux", "pourrais", "veux", "voudrais",
    "lettre", "courrier", "mail", "email", "message", "petit", "court", "stp", "svp", "merci", "envoyer", "the", "for", "and", "with", "from",
    "your", "this", "that", "write", "draft", "prepare", "need", "help", "can", "could", "would", "please", "letter", "note", "short", "quick",
    "send", "about", "some", "few", "words", "mot", "mots", "quelques", "destinataire", "montant", "date", "reference", "mettre", "via", "sujet",
];

fn sans_accents(c: char) -> char {
    match c {
        'à' | 'â' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' => 'i',
        'ô' | 'ö' => 'o',
        'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        _ => c,
    }
}

/// Les termes d'une demande : ses mots utiles, leur début (« demissionner » et
/// « demission » partagent « demis ») et leurs morceaux de 4 lettres.
fn termes(texte: &str) -> Vec<String> {
    let propre: String = texte.to_lowercase().chars().map(sans_accents).collect();
    let mut t = Vec::new();
    for m in propre.split(|c: char| !c.is_alphanumeric()) {
        if m.chars().count() < 3 || VIDES.contains(&m) || m.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        t.push(m.to_string());
        if m.chars().count() >= 6 {
            t.push(format!("{}~", m.chars().take(5).collect::<String>()));
        }
        // Morceaux de 4 lettres (« <dem », « emis », « ion> ») : les mots de même famille et les
        // fautes de frappe se ressemblent encore. Validation croisée du 23/11 : 80,6 → 81,9 % en
        // tête, et moins de faux au seuil.
        let c: Vec<char> = format!("<{m}>").chars().collect();
        for w in c.windows(4) {
            t.push(format!("#{}", w.iter().collect::<String>()));
        }
    }
    t
}

/// Un vecteur creux, normé.
type Creux = Vec<(u64, f32)>;

fn cle(terme: &str) -> u64 {
    // FNV-1a : stable d'une exécution à l'autre.
    terme.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// Une demande d'exemple, préparée pour la comparaison.
struct Exemple {
    modele: usize,
    mots: Creux,
}

pub struct Bibliotheque {
    pub modeles: Vec<ModeleTexte>,
    exemples: Vec<Exemple>,
    /// Rareté de chaque terme dans les demandes apprises.
    idf: std::collections::HashMap<u64, f32>,
    /// Classeur appris au démarrage sur les demandes (régression logistique sur les termes),
    /// gardé compact : seules les cases touchées par un terme ont une ligne (une case sans
    /// ligne vaut zéro, elle ne change pas les probabilités). Case → début dans `valeurs`.
    lignes: std::collections::HashMap<u32, u32>,
    /// Les lignes non nulles, `nombre de modèles` valeurs chacune.
    valeurs: Vec<f32>,
    /// Le centre de chaque modèle (moyenne normée des vecteurs de ses demandes) : deux modèles
    /// dont les centres se ressemblent sont voisins, il faut plus de certitude pour choisir.
    centres: Vec<Creux>,
    /// Les modèles de réponses aux e-mails (`repondre_mail`), seulement dans la bibliothèque
    /// complète (`nouvelle`).
    pub reponses: Option<Box<Bibliotheque>>,
    /// Les modèles de prompts (`ecrire_prompt`), seulement dans la bibliothèque complète.
    pub prompts: Option<Box<Bibliotheque>>,
    /// Des e-mails : la formule de politesse finale et la signature ne comptent pas (« Thanks,
    /// Paul » n'est pas un remerciement).
    pub sans_signature: bool,
    /// Le sens appris (encodeur pré-entraîné + classeur sur le sens), si `ajouter_sens` a été appelé.
    sens: Option<SensAppris>,
    /// L'encodeur de sens branché (appris ou pas encore).
    encodeur: Option<std::sync::Arc<crate::preentrainement::EncodeurSens>>,
    /// Le classeur des mots est-il appris ?
    appris: bool,
}

/// À changer quand l'apprentissage change (les poids figés d'avant ne sont alors plus repris).
pub const VERSION_APPRENTISSAGE: u32 = 1;

/// Empreinte FNV-1a sur 64 bits (stable d'une exécution à l'autre).
struct Fnv(u64);

impl Fnv {
    fn octets(&mut self, o: &[u8]) {
        for &b in o {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    fn u64(&mut self, x: u64) {
        self.octets(&x.to_le_bytes());
    }
    fn texte(&mut self, t: &str) {
        self.u64(t.len() as u64);
        self.octets(t.as_bytes());
    }
}

/// Lecture des poids figés, sans jamais paniquer (fichier tronqué → `None`).
struct Lecteur<'a> {
    o: &'a [u8],
    i: usize,
}

impl Lecteur<'_> {
    fn octet(&mut self) -> Option<u8> {
        let b = *self.o.get(self.i)?;
        self.i += 1;
        Some(b)
    }
    fn u32(&mut self) -> Option<u32> {
        let x = u32::from_le_bytes(self.o.get(self.i..self.i + 4)?.try_into().ok()?);
        self.i += 4;
        Some(x)
    }
    fn f32s(&mut self) -> Option<Vec<f32>> {
        let n = self.u32()? as usize;
        let corps = self.o.get(self.i..self.i.checked_add(n.checked_mul(4)?)?)?;
        self.i += n * 4;
        Some(corps.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect())
    }
}

/// Les poids d'une bibliothèque lus dans un fichier, avant d'être posés.
struct Classeurs {
    appris: bool,
    lignes: std::collections::HashMap<u32, u32>,
    valeurs: Vec<f32>,
    sens: Option<SensAppris>,
    sous: Vec<Option<Classeurs>>,
}

/// Un classeur appris sur le sens des demandes (encodeur pré-entraîné gelé) : il reconnaît
/// les variantes et les traductions que les mots seuls ne voient pas.
struct SensAppris {
    encodeur: std::sync::Arc<crate::preentrainement::EncodeurSens>,
    moyenne: Vec<f32>,
    ecart: Vec<f32>,
    /// Modèles × sens, puis un biais par modèle.
    w: Vec<f32>,
    b: Vec<f32>,
}

impl SensAppris {
    fn normer(&self, z: &[f32]) -> Vec<f32> {
        let r = (z.len() as f32).sqrt();
        z.iter().zip(&self.moyenne).zip(&self.ecart).map(|((x, m), e)| (x - m) / e / r).collect()
    }

    fn probas(&self, texte: &str) -> Vec<f32> {
        let z = self.normer(&self.encodeur.encoder(texte));
        let dz = z.len();
        softmax(self.b.iter().enumerate().map(|(c, b)| b + self.w[c * dz..(c + 1) * dz].iter().zip(&z).map(|(w, x)| w * x).sum::<f32>()).collect())
    }

    /// Régression logistique sur les sens normés des demandes apprises.
    fn apprendre(encodeur: std::sync::Arc<crate::preentrainement::EncodeurSens>, docs: &[(usize, String)], c: usize) -> Self {
        let zs: Vec<Vec<f32>> = crate::parallele::en_parallele(docs, |(_, d)| encodeur.encoder(d));
        let dz = zs.first().map_or(0, Vec::len);
        let n = zs.len().max(1) as f32;
        let moyenne: Vec<f32> = (0..dz).map(|i| zs.iter().map(|z| z[i]).sum::<f32>() / n).collect();
        let ecart: Vec<f32> = (0..dz).map(|i| (zs.iter().map(|z| (z[i] - moyenne[i]).powi(2)).sum::<f32>() / n).sqrt().max(1e-4)).collect();
        let mut s = SensAppris { encodeur, moyenne, ecart, w: vec![0.0; c * dz], b: vec![0.0; c] };
        let zn: Vec<Vec<f32>> = zs.iter().map(|z| s.normer(z)).collect();
        let mut ordre: Vec<usize> = (0..zn.len()).collect();
        let mut graine = 2026u64;
        for passe in 0..PASSES_SENS {
            for i in (1..ordre.len()).rev() {
                graine ^= graine << 13;
                graine ^= graine >> 7;
                graine ^= graine << 17;
                ordre.swap(i, (graine % (i as u64 + 1)) as usize);
            }
            let pas = 0.5 / (1.0 + passe as f32 * 0.1);
            for &i in &ordre {
                let (z, y) = (&zn[i], docs[i].0);
                let p = softmax((0..c).map(|k| s.b[k] + s.w[k * dz..(k + 1) * dz].iter().zip(z).map(|(w, x)| w * x).sum::<f32>()).collect());
                for k in 0..c {
                    let g = p[k] - if k == y { 1.0 } else { 0.0 };
                    if g.abs() < 1e-5 {
                        continue;
                    }
                    s.b[k] -= pas * 0.1 * g;
                    for (w, x) in s.w[k * dz..(k + 1) * dz].iter_mut().zip(z) {
                        *w -= pas * g * x;
                    }
                }
            }
        }
        s
    }
}

/// Propositions quand Pioupiou hésite : chaque modèle proposé a au moins cette probabilité, et
/// les modèles proposés ensemble au moins `COUVERTURE`. Banc du 23/11 (avec le sens) : à 0,45, le
/// bon modèle est parmi les propositions 838 fois sur 864 (lettres, validation croisée), 415/433
/// (réponses aux mails), 56/72 (prompts), 23/30 (lettres reformulées) ; 2,1 modèles en moyenne.
pub const PROPOSITION_MIN: f32 = 0.1;
pub const COUVERTURE: f32 = 0.45;

/// Passes du classeur sur le sens (15 : mêmes résultats que 40, trois fois plus vite).
const PASSES_SENS: usize = 15;

/// Part du sens dans le mélange avec les mots. Banc du 23/11 (encodeur léger) : à 0,25, lettres
/// reformulées 125 → 133 en tête et 3 → 1 faux au seuil ; réponses aux e-mails (validation
/// croisée) 80,6 → 86,3 % en tête, 10 → 4 faux ; prompts 85,3 → 88,1 %, 15 → 7 faux. À 0,5 :
/// lettres reformulées 119 seulement (le sens seul confond des modèles voisins). Encodeur
/// « courriers » (appris aussi sur nos demandes) à 0,25 : 135 en tête, 0 faux ; à 0,4 : 140, mais
/// réponses aux mails 29/36 au lieu de 31 et un faux de plus → 0,25 gardé pour les deux encodeurs.
pub const POIDS_SENS: f32 = 0.25;

/// Cases du classeur (les termes y sont rangés par hachage).
const D: usize = 1 << 15;

/// Produit scalaire de deux vecteurs creux normés, triés par clé.
fn cosinus(a: &Creux, b: &Creux) -> f32 {
    let (mut i, mut j, mut s) = (0, 0, 0.0f32);
    while i < a.len() && j < b.len() {
        match a[i].0.cmp(&b[j].0) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => {
                s += a[i].1 * b[j].1;
                i += 1;
                j += 1;
            }
        }
    }
    s
}

fn softmax(z: Vec<f32>) -> Vec<f32> {
    let m = z.iter().copied().fold(f32::MIN, f32::max);
    let e: Vec<f32> = z.iter().map(|v| (v - m).exp()).collect();
    let s: f32 = e.iter().sum();
    e.into_iter().map(|v| v / s).collect()
}

impl Bibliotheque {
    /// Lit tous les fichiers de modèles et prépare leurs demandes apprises.
    pub fn nouvelle() -> Result<Self, String> {
        let mut b = Self::nouvelle_sans_apprendre()?;
        b.apprendre();
        Ok(b)
    }

    /// Les trois bibliothèques (lettres, réponses, prompts) lues et préparées, sans leurs
    /// classeurs : ensuite `reprendre_classeurs` (poids figés), sinon `apprendre`.
    pub fn nouvelle_sans_apprendre() -> Result<Self, String> {
        let lire_tout = |sources: &[crate::coffre::Texte]| -> Result<Vec<ModeleTexte>, String> {
            let mut m = Vec::new();
            for s in sources {
                m.extend(lire(s)?);
            }
            Ok(m)
        };
        let mut b = Self::depuis_avec_sans_apprendre(lire_tout(&SOURCES)?, false);
        b.reponses = Some(Box::new(Self::depuis_avec_sans_apprendre(lire_tout(&REPONSES)?, true)));
        b.prompts = Some(Box::new(Self::depuis_avec_sans_apprendre(lire_tout(&PROMPTS)?, false)));
        Ok(b)
    }

    /// Apprend ce qui ne l'est pas encore : le classeur des mots, et celui du sens si un encodeur
    /// est branché ; pour les trois bibliothèques, en même temps (résultats indépendants).
    pub fn apprendre(&mut self) {
        let (mut reponses, mut prompts) = (self.reponses.take(), self.prompts.take());
        let ici: &Self = self;
        let (mots, sens) = std::thread::scope(|s| {
            for sous in [&mut reponses, &mut prompts].into_iter().flatten() {
                s.spawn(move || sous.apprendre());
            }
            let sens = s.spawn(|| ici.apprendre_sens());
            let mots = (!ici.appris).then(|| ici.apprendre_mots());
            (mots, sens.join().expect("sens"))
        });
        if let Some((lignes, valeurs)) = mots {
            self.lignes = lignes;
            self.valeurs = valeurs;
            self.appris = true;
        }
        if sens.is_some() {
            self.sens = sens;
        }
        self.reponses = reponses;
        self.prompts = prompts;
    }

    /// Le classeur du sens, s'il y a un encodeur et qu'il n'est pas encore appris.
    fn apprendre_sens(&self) -> Option<SensAppris> {
        let encodeur = self.encodeur.clone().filter(|_| self.sens.is_none())?;
        let docs: Vec<(usize, String)> = self
            .modeles
            .iter()
            .enumerate()
            .flat_map(|(i, m)| m.demandes_apprises().into_iter().map(move |(_, d)| (i, d.clone())))
            .map(|(i, d)| (i, if self.sans_signature { retirer_signature(&d).to_string() } else { d }))
            .collect();
        Some(SensAppris::apprendre(encodeur, &docs, self.modeles.len()))
    }

    /// Un prompt pour une IA : (titre du modèle, prompt). Le sujet est recopié tel que la demande
    /// le dit (« … une image d'un chat astronaute » → « un chat astronaute ») ; les réglages
    /// (style, ton, longueur…) restent entre [crochets]. `None` si la demande ne parle pas de
    /// prompt, n'a pas de sujet, ou si Pioupiou n'est pas sûr du genre de prompt.
    pub fn ecrire_prompt(&self, demande: &str) -> Option<(String, String)> {
        let p = self.prompts.as_deref()?;
        let sujet = sujet_du_prompt(demande)?;
        let masquee = demande.replacen(&sujet, "{sujet}", 1);
        let i = p.choisir(&masquee)?;
        let en = mail_en_anglais(&masquee);
        let m = &p.modeles[i];
        let corps = if en { &m.corps_en } else { &m.corps_fr };
        let texte = remplir(&corps.replace("{sujet}", &sujet), &Champs::default(), en);
        // Rien ne se perd : chaque nombre de la demande est dans le prompt.
        if demande.split(|c: char| !c.is_ascii_digit()).any(|n| !n.is_empty() && !texte.contains(n)) {
            return None;
        }
        Some((if en { m.titre_en.clone() } else { m.titre_fr.clone() }, texte))
    }

    /// La bibliothèque des réponses aux e-mails seule.
    pub fn de_reponses() -> Result<Self, String> {
        let mut modeles = Vec::new();
        for s in &REPONSES {
            modeles.extend(lire(s)?);
        }
        Ok(Self::depuis_avec(modeles, true))
    }

    /// La réponse à un e-mail reçu : (titre du modèle, réponse remplie), dans la langue du mail.
    /// La demande peut commencer par une consigne (« Décline poliment : … », « Reply yes to
    /// this: … »). Remplie avec ce que dit le mail (nom de l'expéditeur, montant, date,
    /// référence, chacun seulement s'il n'y en a qu'un) ; le reste entre [crochets]. `None` si
    /// Pioupiou n'est pas sûr du type de réponse, ou si la consigne donne une valeur (un
    /// chiffre) que la réponse perdrait.
    pub fn repondre_mail(&self, demande: &str) -> Option<(String, String)> {
        let r = self.reponses.as_deref()?;
        let (consigne, mail) = separer_consigne(demande);
        if consigne.chars().any(|c| c.is_ascii_digit()) || mail.trim().is_empty() {
            return None;
        }
        let champs = champs_du_mail(mail);
        let i = r.choisir_reponse(&champs.masquer(demande))?;
        let en = mail_en_anglais(mail);
        let texte = r.ecrire(i, &champs, en);
        // Rien d'inventé : chaque nombre de la réponse vient du mail.
        if texte.split(|c: char| !c.is_ascii_digit()).any(|n| !n.is_empty() && !mail.contains(n)) {
            return None;
        }
        let m = &r.modeles[i];
        Some((if en { m.titre_en.clone() } else { m.titre_fr.clone() }, texte))
    }

    /// Quand `repondre_mail` hésite : les 2 ou 3 réponses possibles (`proposer`), du plus au
    /// moins probable, pour que l'utilisateur choisisse : (identifiant, titre dans la langue du
    /// mail). Seulement celles qui n'inventent aucun nombre. Vide si Pioupiou est sûr (il répond),
    /// s'il n'a aucune idée, ou si la consigne donne une valeur que la réponse perdrait.
    /// Banc du 24/11 (validation croisée, réponses aux mails) : quand la bibliothèque hésite,
    /// le bon modèle est parmi ses 3 premiers 98,2 % du temps (le prédicteur JEPA n'améliore pas l'ordre).
    pub fn propositions_reponse(&self, demande: &str) -> Vec<(String, String)> {
        let Some(r) = self.reponses.as_deref() else { return Vec::new() };
        let (consigne, mail) = separer_consigne(demande);
        if consigne.chars().any(|c| c.is_ascii_digit()) || mail.trim().is_empty() {
            return Vec::new();
        }
        let champs = champs_du_mail(mail);
        let en = mail_en_anglais(mail);
        let masquee = champs.masquer(demande);
        if r.choisir_reponse(&masquee).is_some() {
            return Vec::new();
        }
        let p: Vec<(String, String)> = r
            .candidats(&masquee)
            .into_iter()
            .filter(|&i| !invente_un_nombre(&r.ecrire(i, &champs, en), mail))
            .map(|i| (r.modeles[i].id.clone(), if en { r.modeles[i].titre_en.clone() } else { r.modeles[i].titre_fr.clone() }))
            .collect();
        if p.len() >= 2 { p } else { Vec::new() }
    }

    /// La réponse du modèle `id` (choisi par l'utilisateur parmi `propositions_reponse`),
    /// remplie avec ce que dit le mail : (titre, réponse). Mêmes contrôles que `repondre_mail`.
    pub fn reponse_choisie(&self, demande: &str, id: &str) -> Option<(String, String)> {
        let r = self.reponses.as_deref()?;
        let i = r.modeles.iter().position(|m| m.id == id)?;
        let (consigne, mail) = separer_consigne(demande);
        if consigne.chars().any(|c| c.is_ascii_digit()) || mail.trim().is_empty() {
            return None;
        }
        let champs = champs_du_mail(mail);
        let en = mail_en_anglais(mail);
        let texte = r.ecrire(i, &champs, en);
        if invente_un_nombre(&texte, mail) {
            return None;
        }
        let m = &r.modeles[i];
        Some((if en { m.titre_en.clone() } else { m.titre_fr.clone() }, texte))
    }

    pub fn depuis(modeles: Vec<ModeleTexte>) -> Self {
        Self::depuis_avec(modeles, false)
    }

    /// `sans_signature` : les demandes sont des e-mails, classés sans leur signature.
    pub fn depuis_avec(modeles: Vec<ModeleTexte>, sans_signature: bool) -> Self {
        let mut b = Self::depuis_avec_sans_apprendre(modeles, sans_signature);
        b.apprendre();
        b
    }

    /// Comme `depuis_avec`, sans apprendre le classeur (voir `apprendre`).
    pub fn depuis_avec_sans_apprendre(modeles: Vec<ModeleTexte>, sans_signature: bool) -> Self {
        let docs: Vec<(usize, &String)> = modeles.iter().enumerate().flat_map(|(i, m)| m.demandes_apprises().into_iter().map(move |(_, d)| (i, d))).collect();
        let mut df: std::collections::HashMap<u64, f32> = std::collections::HashMap::new();
        for (_, d) in &docs {
            let d = if sans_signature { retirer_signature(d) } else { d.as_str() };
            let mut vus: Vec<u64> = termes(d).iter().map(|t| cle(t)).collect();
            vus.sort_unstable();
            vus.dedup();
            for k in vus {
                *df.entry(k).or_default() += 1.0;
            }
        }
        let n = docs.len().max(1) as f32;
        let idf = df.into_iter().map(|(k, f)| (k, (1.0 + n / f).ln())).collect();
        let mut b = Bibliotheque { modeles: Vec::new(), exemples: Vec::new(), idf, lignes: Default::default(), valeurs: Vec::new(), centres: Vec::new(), reponses: None, prompts: None, sans_signature, sens: None, encodeur: None, appris: false };
        b.exemples = docs.iter().map(|(i, d)| Exemple { modele: *i, mots: b.vecteur(d) }).collect();
        let mut sommes: Vec<std::collections::BTreeMap<u64, f32>> = vec![Default::default(); modeles.len()];
        for e in &b.exemples {
            for &(k, v) in &e.mots {
                *sommes[e.modele].entry(k).or_default() += v;
            }
        }
        b.centres = sommes
            .into_iter()
            .map(|s| {
                let n = s.values().map(|x| x * x).sum::<f32>().sqrt().max(1e-9);
                s.into_iter().map(|(k, x)| (k, x / n)).collect()
            })
            .collect();
        b.modeles = modeles;
        b
    }

    /// Les probabilités de chaque modèle pour un vecteur de termes.
    fn probas(&self, x: &Creux) -> Vec<f32> {
        let c = self.modeles.len();
        let mut z = vec![0.0f32; c];
        for &(k, v) in x {
            let Some(&debut) = self.lignes.get(&((k as usize % D) as u32)) else { continue };
            let ligne = &self.valeurs[debut as usize..debut as usize + c];
            for (zj, w) in z.iter_mut().zip(ligne) {
                *zj += w * v;
            }
        }
        softmax(z)
    }

    /// Régression logistique sur les demandes apprises : quelques passes, ordre fixe mélangé.
    /// Apprise sur un tableau plein, puis gardée compacte (mêmes probabilités).
    fn apprendre_mots(&self) -> (std::collections::HashMap<u32, u32>, Vec<f32>) {
        let c = self.modeles.len();
        let mut poids = vec![0.0f32; D * c];
        let probas_pleines = |poids: &[f32], x: &Creux| {
            let mut z = vec![0.0f32; c];
            for &(k, v) in x {
                let f = (k as usize % D) * c;
                for (j, zj) in z.iter_mut().enumerate() {
                    *zj += poids[f + j] * v;
                }
            }
            softmax(z)
        };
        let mut ordre: Vec<usize> = (0..self.exemples.len()).collect();
        let mut graine = 2026u64;
        for passe in 0..40 {
            for i in (1..ordre.len()).rev() {
                graine ^= graine << 13;
                graine ^= graine >> 7;
                graine ^= graine << 17;
                ordre.swap(i, (graine % (i as u64 + 1)) as usize);
            }
            let pas = 1.0 / (1.0 + passe as f32 * 0.1);
            for &i in &ordre {
                let (x, y) = (&self.exemples[i].mots, self.exemples[i].modele);
                let p = probas_pleines(&poids, x);
                // Seuls les modèles dont l'erreur compte sont corrigés (les autres ont |g| < 1e-5).
                let corriges: Vec<(usize, f32)> = (0..c).map(|j| (j, p[j] - if j == y { 1.0 } else { 0.0 })).filter(|(_, g)| g.abs() >= 1e-5).collect();
                for &(k, v) in x {
                    let f = (k as usize % D) * c;
                    for &(j, g) in &corriges {
                        poids[f + j] -= pas * g * v;
                    }
                }
            }
        }
        // Seules les lignes non nulles sont gardées.
        let (mut lignes, mut valeurs) = (std::collections::HashMap::new(), Vec::new());
        for (case, ligne) in poids.chunks(c.max(1)).enumerate() {
            if ligne.iter().any(|w| *w != 0.0) {
                lignes.insert(case as u32, valeurs.len() as u32);
                valeurs.extend_from_slice(ligne);
            }
        }
        (lignes, valeurs)
    }

    /// Le vecteur TF-IDF normé d'un texte (un terme inconnu des exemples ne compte pas).
    fn vecteur(&self, texte: &str) -> Creux {
        let texte = if self.sans_signature { retirer_signature(texte) } else { texte };
        let mut v: std::collections::BTreeMap<u64, f32> = std::collections::BTreeMap::new();
        for t in termes(texte) {
            let k = cle(&t);
            if let Some(w) = self.idf.get(&k) {
                *v.entry(k).or_default() += w;
            }
        }
        let norme = v.values().map(|x| x * x).sum::<f32>().sqrt();
        if norme == 0.0 {
            return Vec::new();
        }
        v.into_iter().map(|(k, x)| (k, x / norme)).collect()
    }

    /// Les modèles du plus probable au moins probable : (indice, probabilité). La demande est
    /// déjà masquée.
    pub fn classer(&self, demande_masquee: &str) -> Vec<(usize, f32)> {
        let mut p = self.probas(&self.vecteur(demande_masquee));
        if let Some(s) = &self.sens {
            let texte = if self.sans_signature { retirer_signature(demande_masquee) } else { demande_masquee };
            let a = POIDS_SENS;
            for (x, y) in p.iter_mut().zip(s.probas(texte)) {
                *x = (1.0 - a) * *x + a * y;
            }
        }
        let mut r: Vec<(usize, f32)> = p.into_iter().enumerate().collect();
        r.sort_by(|a, b| b.1.total_cmp(&a.1));
        r
    }

    /// Ajoute le sens appris par l'encodeur pré-entraîné (`poids-preentraines/…/encodeur.bin`,
    /// lu par `EncodeurSens::depuis_octets`) : un classeur sur le sens est appris sur les mêmes
    /// demandes, et `classer` mélange ses probabilités à celles des mots. Aussi pour les réponses
    /// aux e-mails et les prompts.
    pub fn ajouter_sens(&mut self, encodeur: std::sync::Arc<crate::preentrainement::EncodeurSens>) {
        self.ajouter_sens_sans_apprendre(encodeur);
        self.apprendre();
    }

    /// Branche l'encodeur de sens sans apprendre son classeur (`reprendre_classeurs` ou `apprendre`).
    pub fn ajouter_sens_sans_apprendre(&mut self, encodeur: std::sync::Arc<crate::preentrainement::EncodeurSens>) {
        self.encodeur = Some(encodeur.clone());
        self.sens = None;
        for sous in [&mut self.reponses, &mut self.prompts].into_iter().flatten() {
            sous.ajouter_sens_sans_apprendre(encodeur.clone());
        }
    }

    /// L'encodeur de sens branché, s'il y en a un.
    pub fn encodeur_sens(&self) -> Option<std::sync::Arc<crate::preentrainement::EncodeurSens>> {
        self.encodeur.clone()
    }

    // ——— Poids figés (poids/appris.bin, section de la session performance) ———

    /// L'empreinte de ce que les classeurs apprennent : version de l'apprentissage, modèles et
    /// demandes apprises des trois bibliothèques, et l'encodeur de sens (son sens de quelques
    /// phrases fixes). Des poids figés ne sont repris que si elle est identique.
    pub fn empreinte(&self) -> u64 {
        let mut h = Fnv(0xcbf2_9ce4_8422_2325);
        h.u64(u64::from(VERSION_APPRENTISSAGE));
        h.u64(D as u64);
        h.u64(PASSES_SENS as u64);
        self.empreinte_dans(&mut h);
        h.0
    }

    fn empreinte_dans(&self, h: &mut Fnv) {
        h.u64(u64::from(self.sans_signature));
        h.u64(self.modeles.len() as u64);
        for m in &self.modeles {
            h.texte(&m.id);
            for (en, d) in m.demandes_apprises() {
                h.u64(u64::from(*en));
                h.texte(d);
            }
        }
        match &self.encodeur {
            Some(e) => {
                h.u64(1);
                for phrase in ["Écris une lettre de démission.", "Reply to this email: thank you for your help", "prompt pour une image"] {
                    for x in e.encoder(phrase) {
                        h.u64(u64::from(x.to_bits()));
                    }
                }
            }
            None => h.u64(0),
        }
        for sous in [&self.reponses, &self.prompts] {
            match sous {
                Some(b) => {
                    h.u64(1);
                    b.empreinte_dans(h);
                }
                None => h.u64(0),
            }
        }
    }

    /// Tous les poids appris (mots, et sens s'il est branché) des trois bibliothèques, précédés
    /// de l'empreinte. Relus par `reprendre_classeurs`.
    pub fn classeurs_en_octets(&self) -> Vec<u8> {
        let mut o = b"PBIB1".to_vec();
        o.extend(self.empreinte().to_le_bytes());
        self.classeurs_dans(&mut o);
        o
    }

    fn classeurs_dans(&self, o: &mut Vec<u8>) {
        let u32s = |o: &mut Vec<u8>, x: usize| o.extend((x as u32).to_le_bytes());
        let f32s = |o: &mut Vec<u8>, v: &[f32]| {
            o.extend((v.len() as u32).to_le_bytes());
            for x in v {
                o.extend(x.to_le_bytes());
            }
        };
        o.push(u8::from(self.appris));
        let mut cases: Vec<(&u32, &u32)> = self.lignes.iter().collect();
        cases.sort();
        u32s(o, cases.len());
        for (c, d) in cases {
            o.extend(c.to_le_bytes());
            o.extend(d.to_le_bytes());
        }
        f32s(o, &self.valeurs);
        match &self.sens {
            Some(s) => {
                o.push(1);
                for v in [&s.moyenne, &s.ecart, &s.w, &s.b] {
                    f32s(o, v);
                }
            }
            None => o.push(0),
        }
        for sous in [&self.reponses, &self.prompts] {
            match sous {
                Some(b) => {
                    o.push(1);
                    b.classeurs_dans(o);
                }
                None => o.push(0),
            }
        }
    }

    /// Reprend des poids écrits par `classeurs_en_octets` si leur empreinte est celle de cette
    /// bibliothèque (préparée avec `nouvelle_sans_apprendre`, et `ajouter_sens_sans_apprendre`
    /// s'il y a un encodeur). Sinon `false`, rien n'est changé : il faut `apprendre`.
    pub fn reprendre_classeurs(&mut self, o: &[u8]) -> bool {
        if o.get(..5) != Some(b"PBIB1".as_slice()) || o.get(5..13).map(|x| u64::from_le_bytes(x.try_into().unwrap())) != Some(self.empreinte()) {
            return false;
        }
        let mut lu = Lecteur { o, i: 13 };
        let Some(poids) = self.lire_classeurs(&mut lu) else { return false };
        if lu.i != o.len() {
            return false;
        }
        self.poser_classeurs(poids);
        true
    }

    /// Lit (sans rien changer) les poids de cette bibliothèque et de ses sous-bibliothèques.
    fn lire_classeurs(&self, lu: &mut Lecteur) -> Option<Classeurs> {
        let c = self.modeles.len();
        let appris = lu.octet()? == 1;
        let n = lu.u32()? as usize;
        let mut lignes = std::collections::HashMap::with_capacity(n);
        for _ in 0..n {
            let (case, debut) = (lu.u32()?, lu.u32()?);
            lignes.insert(case, debut);
        }
        let valeurs = lu.f32s()?;
        if lignes.values().any(|&d| d as usize + c > valeurs.len()) {
            return None;
        }
        let sens = match lu.octet()? {
            0 => None,
            1 => {
                let encodeur = self.encodeur.clone()?;
                let (moyenne, ecart, w, b) = (lu.f32s()?, lu.f32s()?, lu.f32s()?, lu.f32s()?);
                let dz = moyenne.len();
                if ecart.len() != dz || w.len() != c * dz || b.len() != c {
                    return None;
                }
                Some(SensAppris { encodeur, moyenne, ecart, w, b })
            }
            _ => return None,
        };
        let mut sous = Vec::new();
        for b in [&self.reponses, &self.prompts] {
            let present = lu.octet()? == 1;
            if present != b.is_some() {
                return None;
            }
            sous.push(match b {
                Some(b) => Some(b.lire_classeurs(lu)?),
                None => None,
            });
        }
        Some(Classeurs { appris, lignes, valeurs, sens, sous })
    }

    fn poser_classeurs(&mut self, k: Classeurs) {
        self.appris = k.appris;
        self.lignes = k.lignes;
        self.valeurs = k.valeurs;
        self.sens = k.sens;
        for (b, s) in [&mut self.reponses, &mut self.prompts].into_iter().zip(k.sous) {
            if let (Some(b), Some(s)) = (b, s) {
                b.poser_classeurs(s);
            }
        }
    }

    /// Ressemblance (cosinus) des centres de deux modèles.
    pub fn voisinage(&self, i: usize, j: usize) -> f32 {
        cosinus(&self.centres[i], &self.centres[j])
    }

    /// Le modèle de la demande d'exemple la plus proche (cosinus des vecteurs TF-IDF) : (indice, cosinus).
    pub fn plus_proche(&self, demande_masquee: &str) -> Option<(usize, f32)> {
        let x = self.vecteur(demande_masquee);
        let mut meilleur: Option<(usize, f32)> = None;
        for e in &self.exemples {
            let s = cosinus(&x, &e.mots);
            if meilleur.is_none_or(|m| s > m.1) {
                meilleur = Some((e.modele, s));
            }
        }
        meilleur.filter(|m| m.1 > 0.0)
    }

    /// Le modèle choisi, s'il est assez probable, nettement devant le deuxième, et si la
    /// demande d'exemple la plus proche est de ce même modèle (sinon Pioupiou hésite).
    pub fn choisir(&self, demande_masquee: &str) -> Option<usize> {
        let c = self.classer(demande_masquee);
        let (premier, s1) = *c.first()?;
        let s2 = c.get(1).map_or(0.0, |x| x.1);
        // Deux avis doivent concorder : le classeur et la demande d'exemple la plus proche.
        // Avec le sens appris, le mélange mots + sens est déjà un second avis ; sans lui,
        // la demande d'exemple la plus proche doit confirmer.
        let accord = self.sens.is_some() || self.plus_proche(demande_masquee).is_some_and(|(j, _)| j == premier);
        let seuil = if c.get(1).is_some_and(|x| self.voisinage(premier, x.0) >= VOISINS) { SEUIL_VOISINS } else { SEUIL };
        (s1 >= seuil && s1 - s2 >= MARGE && accord).then_some(premier)
    }

    /// Quand Pioupiou hésite (`choisir` ne choisit pas) : les 2 ou 3 modèles entre lesquels il
    /// hésite, du plus probable au moins probable, pour que l'utilisateur choisisse (« Préavis de
    /// départ, ou congé donné par le propriétaire ? »). Vide s'il est sûr (`choisir` suffit) ou
    /// s'il n'a aucune idée (les 3 premiers ensemble n'atteignent pas `COUVERTURE`).
    pub fn proposer(&self, demande_masquee: &str) -> Vec<usize> {
        if self.choisir(demande_masquee).is_some() {
            return Vec::new();
        }
        self.candidats(demande_masquee)
    }

    /// Le choix d'une réponse à un mail : `choisir`, puis deux contrôles sur la consigne de
    /// l'utilisateur (« Dis que le poste est déjà pourvu : … »), qui décide du type de réponse.
    /// Pioupiou s'abstient si un mot de la consigne lui est inconnu (il ne comprend pas ce
    /// qu'on lui demande), ou si les deux premiers modèles sont voisins et que la consigne seule
    /// n'en désigne pas le même. Récompense du 25/11 (validation croisée, réponses aux mails,
    /// juste +1, fausse −10) : 383 justes / 5 faux → 376 / 2, score 333 → 356.
    pub fn choisir_reponse(&self, demande_masquee: &str) -> Option<usize> {
        let i = self.choisir(demande_masquee)?;
        let (consigne, _) = separer_consigne(demande_masquee);
        if consigne.trim().is_empty() {
            return Some(i);
        }
        if self.mot_inconnu(consigne) {
            return None;
        }
        let c = self.classer(demande_masquee);
        let voisin = c.get(1).is_some_and(|x| self.voisinage(i, x.0) >= VOISINS);
        if voisin && self.classer(consigne).first().is_none_or(|x| x.0 != i) {
            return None;
        }
        Some(i)
    }

    /// Un mot d'au moins 4 lettres jamais vu dans les demandes apprises.
    fn mot_inconnu(&self, texte: &str) -> bool {
        let propre: String = texte.to_lowercase().chars().map(sans_accents).collect();
        propre
            .split(|c: char| !c.is_alphanumeric())
            .filter(|m| m.chars().count() >= 4 && !m.chars().any(|c| c.is_ascii_digit()) && !VIDES.contains(m))
            .any(|m| !self.idf.contains_key(&cle(m)))
    }

    /// Les 2 ou 3 modèles entre lesquels Pioupiou hésite (voir `proposer`), sans regarder s'il est sûr.
    fn candidats(&self, demande_masquee: &str) -> Vec<usize> {
        let c = self.classer(demande_masquee);
        // Les deux premiers ; le troisième seulement si les deux ne suffisent pas.
        let mut pris = Vec::new();
        let mut somme = 0.0;
        for (k, &(i, p)) in c.iter().take(3).enumerate() {
            if p < PROPOSITION_MIN || (k == 2 && somme >= COUVERTURE) {
                break;
            }
            pris.push(i);
            somme += p;
        }
        if somme >= COUVERTURE && pris.len() >= 2 { pris } else { Vec::new() }
    }

    /// Les titres des modèles proposés (`proposer`), dans la langue voulue.
    pub fn titres(&self, modeles: &[usize], en: bool) -> Vec<String> {
        modeles.iter().map(|&i| if en { self.modeles[i].titre_en.clone() } else { self.modeles[i].titre_fr.clone() }).collect()
    }

    /// Le texte du modèle, rempli.
    pub fn ecrire(&self, i: usize, champs: &Champs, en: bool) -> String {
        let m = &self.modeles[i];
        remplir(if en { &m.corps_en } else { &m.corps_fr }, champs, en)
    }
}

// ——— Le sujet d'un prompt ———

/// Le sujet d'une demande de prompt : ce qui suit le mot du genre de prompt (« image »,
/// « article », « résumer », « code »…) après « prompt », sans le petit mot de liaison
/// (« de », « d' », « sur », « of »…). « Écris un prompt pour une image d'un chat astronaute »
/// → « un chat astronaute ». `None` sans le mot « prompt » (ou « consigne », « instructions »)
/// ou sans sujet.
pub fn sujet_du_prompt(demande: &str) -> Option<String> {
    const GENRES: &[&str] = &[
        "image", "images", "photo", "photos", "illustration", "illustrations", "logo", "logos", "dessin", "dessins", "visuel", "visuels", "picture",
        "pictures", "article", "articles", "texte", "textes", "blog", "redaction", "text", "resume", "resumer", "resumes", "summary", "summarize",
        "summarise", "traduire", "traduction", "translate", "translation", "code", "programme", "fonction", "script", "function", "program",
        "e-mail", "email", "mail", "courriel", "idees", "ideas", "brainstorming", "expliquer", "explication", "cours", "explain", "lesson",
        "post", "publication", "tweet", "video", "videos", "youtube", "tiktok", "assistant", "role", "personnage", "character", "corriger",
        "relire", "correction", "proofread", "correct", "ameliorer", "improve",
    ];
    const LIAISONS: &[&str] = &["de", "d'", "d’", "du", "sur", "about", "of", "on", ":", "-", "à", "a", "to"];
    // Les mots de la demande avec leur position, et leur forme comparable (minuscules, sans accents).
    let mut tous: Vec<(usize, &str, String)> = Vec::new();
    let mut i = 0;
    for m in demande.split_inclusive(char::is_whitespace) {
        let t = m.trim_end();
        if !t.is_empty() {
            tous.push((i, t, t.to_lowercase().chars().map(sans_accents).collect()));
        }
        i += m.len();
    }
    let apres_prompt = tous.iter().position(|(_, _, b)| b.contains("prompt") || b.starts_with("consigne") || b.starts_with("instruction"))? + 1;
    let mots: Vec<(usize, &str, &str)> = tous[apres_prompt..].iter().map(|(p, m, b)| (*p, *m, b.as_str())).collect();
    let nu = |m: &str| m.trim_matches(|c: char| !c.is_alphanumeric() && c != '-' && c != '\'' && c != '’').to_string();
    // Le mot du genre (« image », « d'image », « l'article »).
    let genre = |b: &str| {
        let n = nu(b);
        let n = n.rsplit(['\'', '’']).next().unwrap_or("").to_string();
        GENRES.contains(&n.as_str())
    };
    let apres_genre = mots.iter().position(|(_, _, b)| genre(b));
    let mut k = match apres_genre {
        Some(g) => g + 1,
        // Sans mot de genre : ce qui suit « prompt pour / sur / for … ».
        None => mots.iter().position(|(_, _, b)| ["pour", "sur", "for", "about"].contains(&nu(b).as_str()) || *b == ":").map_or(0, |p| p + 1),
    };
    // Les petits mots de liaison (« d'un » → « un »).
    let mut debut = None;
    while let Some(&(pos, m, b)) = mots.get(k) {
        if LIAISONS.contains(&nu(b).as_str()) || b == ":" {
            k += 1;
            continue;
        }
        for elision in ["d'", "d’", "D'", "D’"] {
            if let Some(reste) = m.strip_prefix(elision).filter(|r| !r.is_empty()) {
                debut = Some(pos + m.len() - reste.len());
            }
        }
        debut = debut.or(Some(pos));
        break;
    }
    let sujet = demande[debut?..].trim();
    let sujet = sujet.trim_end_matches(|c: char| matches!(c, '.' | '!' | '?' | ' '));
    let mut s = sujet.to_string();
    for fin in [" stp", " svp", " please", " merci", " s'il te plaît", " s'il vous plaît", ","] {
        if s.to_lowercase().ends_with(fin) {
            s.truncate(s.len() - fin.len());
        }
    }
    let s = s.trim().to_string();
    (!s.is_empty()).then_some(s)
}

// ——— Lire un e-mail reçu ———

/// Un nombre de la réponse qui ne vient pas du mail (Pioupiou n'invente rien).
fn invente_un_nombre(reponse: &str, mail: &str) -> bool {
    reponse.split(|c: char| !c.is_ascii_digit()).any(|n| !n.is_empty() && !mail.contains(n))
}

/// Sépare la consigne de l'utilisateur (« Réponds oui à ce mail : ») du mail lui-même.
pub fn separer_consigne(demande: &str) -> (&str, &str) {
    const VERBES: &[&str] = &[
        "réponds", "reponds", "répond", "repond", "répondre", "repondre", "accepte", "accepter", "décline", "decline", "refuse", "refuser",
        "propose", "confirme", "dis", "dites", "écris", "ecris", "rédige", "redige", "fais", "accuse", "prépare", "prepare", "aide",
        "reply", "respond", "answer", "accept", "turn", "say", "tell", "write", "draft", "confirm", "suggest", "acknowledge", "help",
        "peux", "pourrais", "can", "could", "please", "stp", "voici", "here",
        // 25/11 (récompense) : « Point out that… », « Indique que… ».
        "point", "mention", "mentionne", "indique", "signale", "explique", "explain", "rappelle", "remind",
    ];
    let debut = demande.trim_start();
    let premier = debut.split(|c: char| !c.is_alphanumeric() && c != '\'' && c != '’').next().unwrap_or("").to_lowercase();
    if let Some(d) = debut.find(':').filter(|&d| d <= 160 && VERBES.contains(&premier.as_str())) {
        // « Objet : … » n'est pas une consigne.
        return (&debut[..d], &debut[d + 1..]);
    }
    ("", debut)
}

/// Une seule valeur relevée, ou aucune : avec deux montants (ou deux dates…), Pioupiou ne
/// devine pas lequel va dans la réponse (il reste entre crochets).
fn unique(liste: Option<String>) -> Option<String> {
    let mut v: Vec<String> = liste?.lines().map(|l| l.trim_start_matches("• ").trim().to_string()).filter(|l| !l.is_empty()).collect();
    v.dedup();
    (v.len() == 1).then(|| v.remove(0))
}

/// Ce que dit le mail : nom de l'expéditeur, montant, date, référence.
pub fn champs_du_mail(mail: &str) -> Champs {
    Champs {
        destinataire: expediteur(mail),
        montant: unique(crate::outils::montants(mail)),
        // Une vraie date (« 12 mars », « lundi 4 mai ») : un jour de la semaine seul (« Sunday »)
        // reste dans le texte du mail.
        date: unique(crate::outils::dates(mail).map(|l| l.lines().filter(|d| d.chars().any(|c| c.is_ascii_digit())).collect::<Vec<_>>().join("\n")).filter(|l| !l.is_empty())),
        reference: unique(crate::outils::references(mail)).map(|r| r.trim_start_matches("n° ").to_string()),
    }
}

/// Le nom de l'expéditeur : « De : Paul Martin », « From: … », ou la signature après la
/// formule de politesse (« Cordialement, Paul Martin »). Un nom : 1 à 4 mots à majuscule
/// (« M. », « Mme », « Dr » permis), sans chiffre.
pub fn expediteur(mail: &str) -> Option<String> {
    let nom_valide = |t: &str| -> Option<String> {
        let t = t.split([',', '\n', '|', '<', '(']).next()?.split(" - ").next()?.trim().trim_end_matches('.').trim();
        let mots: Vec<&str> = t.split_whitespace().collect();
        let civilite = |m: &str| ["M.", "Mme", "Mlle", "Mr", "Mr.", "Mrs", "Mrs.", "Ms", "Ms.", "Dr", "Dr.", "Me"].contains(&m);
        let ok = (1..=4).contains(&mots.len())
            && t.chars().count() <= 40
            && !t.chars().any(|c| c.is_ascii_digit() || c == '@')
            && mots.iter().all(|m| civilite(m) || m.chars().next().is_some_and(char::is_uppercase))
            && !mots.iter().all(|m| civilite(m));
        ok.then(|| t.to_string())
    };
    for ligne in mail.lines() {
        let l = ligne.trim();
        for entete in ["De :", "De:", "From:", "From :"] {
            if let Some(reste) = l.strip_prefix(entete) {
                if let Some(n) = nom_valide(reste) {
                    return Some(n);
                }
            }
        }
    }
    let (_, fin) = derniere_formule(mail)?;
    let reste = mail[fin..].trim_start_matches(|c: char| c.is_whitespace() || matches!(c, ',' | '.' | '!' | ';' | '-'));
    nom_valide(reste)
}

/// La dernière formule de politesse du mail : (début, fin), en octets.
fn derniere_formule(mail: &str) -> Option<(usize, usize)> {
    const FORMULES: &[&str] = &[
        "bien cordialement", "cordialement", "bien à vous", "bien a vous", "bonne journée", "bonne journee", "bonne soirée", "bonne soiree",
        "à bientôt", "a bientot", "merci d'avance", "merci par avance", "merci beaucoup", "merci encore", "merci", "salutations distinguées",
        "salutations", "amitiés", "amities", "bien amicalement", "amicalement", "bien à toi", "bien a toi", "bisous", "bises", "belle journée",
        "all the best", "take care", "talk soon", "warmly", "best regards", "kind regards", "warm regards", "regards", "best wishes",
        "sincerely", "yours faithfully", "yours sincerely", "many thanks", "thanks again", "thank you", "thanks", "cheers", "best",
    ];
    let bas = mail.to_lowercase();
    // La dernière formule du mail (la signature est à la fin).
    let mut meilleure: Option<(usize, usize)> = None;
    for f in FORMULES {
        if let Some(p) = bas.rfind(f) {
            let fin = p + f.len();
            // Un mot entier, et la plus tardive (puis la plus longue).
            let entier = bas[..p].chars().last().is_none_or(|c| !c.is_alphanumeric()) && bas[fin..].chars().next().is_none_or(|c| !c.is_alphanumeric());
            if entier && meilleure.is_none_or(|(q, g)| p > q || (p == q && fin > g)) {
                meilleure = Some((p, fin));
            }
        }
    }
    // `bas` et `mail` ont les mêmes positions tant que les minuscules gardent la taille ; sinon on renonce.
    if bas.len() != mail.len() {
        return None;
    }
    meilleure
}

/// Le mail sans sa fin (« Merci, Paul Martin », « Best regards, {destinataire} ») : la formule
/// est retirée seulement si elle est dans le dernier tiers et que seul un nom (ou rien) la suit.
pub fn retirer_signature(mail: &str) -> &str {
    let Some((debut, fin)) = derniere_formule(mail) else { return mail };
    let reste = mail[fin..].trim_matches(|c: char| c.is_whitespace() || matches!(c, ',' | '.' | '!' | ';' | '-'));
    let court = reste.chars().count() <= 40 && !reste.contains(['.', '?', '!']);
    if debut * 3 >= mail.len() * 2 && court { mail[..debut].trim_end() } else { mail }
}

/// Le mail est-il en anglais ? (petits mots les plus courants de chaque langue)
pub fn mail_en_anglais(mail: &str) -> bool {
    const FR: &[&str] = &["le", "la", "les", "de", "du", "des", "pour", "une", "un", "et", "je", "vous", "nous", "est", "pas", "que", "bonjour", "merci", "votre", "mon", "ma", "mes", "sur", "avec", "au", "aux", "ce", "cette", "suis", "avons"];
    const EN: &[&str] = &["the", "of", "for", "to", "a", "an", "and", "i", "you", "we", "is", "not", "that", "hello", "hi", "dear", "thanks", "your", "my", "on", "with", "at", "this", "am", "are", "have", "be", "would", "could", "please"];
    let mots: Vec<String> = mail.to_lowercase().split(|c: char| !c.is_alphanumeric()).map(String::from).collect();
    let compte = |l: &[&str]| mots.iter().filter(|m| l.contains(&m.as_str())).count();
    compte(EN) > compte(FR)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_fichiers_se_lisent() {
        let mut ids = std::collections::HashSet::new();
        for s in &SOURCES {
            for m in lire(s).unwrap() {
                assert!(ids.insert(m.id.clone()), "modèle en double : {}", m.id);
                assert!(!m.titre_fr.is_empty() && !m.titre_en.is_empty(), "{} : titre", m.id);
                // Seuls les champs connus sont permis entre accolades.
                for c in [&m.corps_fr, &m.corps_en] {
                    for morceau in c.split('{').skip(1) {
                        let nom = morceau.split(['}', '|']).next().unwrap_or("");
                        assert!(["destinataire", "montant", "date", "reference"].contains(&nom), "{} : champ inconnu {{{nom}}}", m.id);
                    }
                }
            }
        }
        assert!(ids.len() >= 10);
    }

    #[test]
    fn remplissage() {
        let c = Champs { destinataire: Some("M. Martin".into()), montant: Some("1 240 €".into()), ..Default::default() };
        assert_eq!(remplir("{destinataire|Madame, Monsieur},\nMontant : {montant}, le {date}.", &c, false), "M. Martin,\nMontant : 1 240 €, le [date].");
        assert_eq!(remplir("{destinataire|Dear Sir or Madam}, ref {reference}", &Champs::default(), true), "Dear Sir or Madam, ref [reference]");
        assert_eq!(c.masquer("Relance M. Martin pour 1 240 €"), "Relance {destinataire} pour {montant}");
    }

    #[test]
    fn modeles_officiels_choisis() {
        let b = Bibliotheque::nouvelle().unwrap();
        let cas = [
            ("Rédige la lettre pour faire opposition sur mon chéquier volé", "off.opposition_cheque"),
            ("Prépare ma demande de congé sabbatique", "off.conge_sabbatique"),
            ("Lettre de rétractation pour un achat sur internet", "off.retractation_achat_distance"),
            ("Write a letter to my landlord saying I'll put up a satellite dish", "off.antenne_parabolique"),
            ("Écris ma plainte avec constitution de partie civile pour le juge d'instruction", "off.plainte_partie_civile"),
        ];
        let mut ratees = Vec::new();
        for (d, id) in cas {
            let c = b.classer(d);
            let choix = b.choisir(d).map(|i| b.modeles[i].id.as_str());
            if choix != Some(id) {
                ratees.push(format!("{d} → {:?} (en tête {} {:.2})", choix, b.modeles[c[0].0].id, c[0].1));
            }
        }
        assert!(ratees.is_empty(), "{ratees:#?}");
    }

    #[test]
    fn reponses_et_prompts_se_lisent() {
        for (sources, permis) in [(&REPONSES[..], &["destinataire", "montant", "date", "reference"][..]), (&PROMPTS[..], &["sujet"][..])] {
            for s in sources {
                for m in lire(s).unwrap() {
                    for c in [&m.corps_fr, &m.corps_en] {
                        assert!(!c.chars().any(|x| x.is_ascii_digit()), "{} : chiffre dans le corps", m.id);
                        for morceau in c.split('{').skip(1) {
                            let nom = morceau.split(['}', '|']).next().unwrap_or("");
                            assert!(permis.contains(&nom), "{} : champ {{{nom}}}", m.id);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn sujet_d_un_prompt() {
        assert_eq!(sujet_du_prompt("Écris-moi un prompt pour une image d'un chat astronaute stp").as_deref(), Some("un chat astronaute"));
        assert_eq!(sujet_du_prompt("Fais un prompt pour un article sur le compost en ville.").as_deref(), Some("le compost en ville"));
        assert_eq!(sujet_du_prompt("Give me a prompt for a Python function that sorts a list").as_deref(), Some("that sorts a list"));
        assert_eq!(sujet_du_prompt("prompt : la Révolution française expliquée aux enfants").as_deref(), Some("la Révolution française expliquée aux enfants"));
        assert_eq!(sujet_du_prompt("Écris un poème"), None);
        let b = Bibliotheque::nouvelle().unwrap();
        let (titre, texte) = b.ecrire_prompt("Écris-moi un prompt pour une image d'un chat astronaute sur la Lune").expect("prompt d'image");
        assert!(titre.to_lowercase().contains("image"), "{titre}");
        assert!(texte.contains("un chat astronaute sur la Lune"), "{texte}");
    }

    #[test]
    fn lire_un_mail() {
        assert_eq!(expediteur("Bonjour, vous avez reçu mon CV ? Merci, Paul Martin").as_deref(), Some("Paul Martin"));
        assert_eq!(expediteur("Hi, invoice attached.\nBest regards,\nEmma Wilson\nSales manager").as_deref(), Some("Emma Wilson"));
        assert_eq!(expediteur("De : Mme Leroy <leroy@exemple.fr>\nObjet : rendez-vous").as_deref(), Some("Mme Leroy"));
        assert_eq!(expediteur("Je vous remercie. Bien amicalement, M. Garnier").as_deref(), Some("M. Garnier"));
        assert_eq!(expediteur("Cordialement, le service client"), None, "pas un nom");
        let (consigne, mail) = separer_consigne("Décline poliment ce mail : Objet : invitation. Bonjour…");
        assert_eq!((consigne.trim(), mail.trim()), ("Décline poliment ce mail", "Objet : invitation. Bonjour…"));
        assert_eq!(separer_consigne("Objet : facture F-12. Bonjour").0, "");
        // Deux dates : Pioupiou ne choisit pas laquelle va dans la réponse.
        assert_eq!(champs_du_mail("Le 12 mars ou le 14 mars ?").date, None);
        assert_eq!(champs_du_mail("Facture F-2026-118 de 1 250 € échue le 12 mars.").montant.as_deref(), Some("1 250 €"));
    }

    #[test]
    fn repondre_a_un_mail() {
        let b = Bibliotheque::nouvelle().unwrap();
        let mail = "Objet : Relance facture F-2026-118. Bonjour, sauf erreur de notre part, la facture F-2026-118 de 1 250 € arrivée à échéance le 12 mars reste impayée. Merci de régulariser. Cordialement, Paul Martin";
        let (titre, texte) = b.repondre_mail(&format!("Réponds que c'est déjà réglé : {mail}")).expect("relance payée");
        assert!(titre.contains("payée") || titre.contains("réglée"), "{titre}");
        for v in ["Paul Martin", "F-2026-118", "1 250 €"] {
            assert!(texte.contains(v), "{v} manque : {texte}");
        }
        // Une valeur donnée dans la consigne serait perdue : Pioupiou ne répond pas.
        assert!(b.repondre_mail(&format!("Réponds que je paierai le 30 avril : {mail}")).is_none());
        // Rien d'inventé : aucun nombre absent du mail.
        assert!(!texte.split(|c: char| !c.is_ascii_digit()).any(|n| !n.is_empty() && !mail.contains(n)));
        let en = "Hello, are you open on Sunday mornings? Kind regards, John Smith";
        let (_, texte) = b.repondre_mail(&format!("Reply to this email: {en}")).expect("information");
        assert!(texte.starts_with("Dear John Smith,"), "{texte}");
    }

    /// Avec l'encodeur pré-entraîné (s'il est là) : le sens est branché partout, les choix sûrs
    /// restent justes et une réponse ne perd rien.
    #[test]
    fn avec_le_sens_appris() {
        let Ok(o) = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/poids-preentraines/leger/encodeur.bin")) else { return };
        let mut b = Bibliotheque::nouvelle().unwrap();
        b.ajouter_sens(std::sync::Arc::new(crate::preentrainement::EncodeurSens::depuis_octets(&o).unwrap()));
        assert!(b.encodeur_sens().is_some() && b.reponses.as_ref().unwrap().encodeur_sens().is_some() && b.prompts.as_ref().unwrap().encodeur_sens().is_some());
        let somme: f32 = b.classer("Prépare ma demande de congé sabbatique").iter().map(|x| x.1).sum();
        assert!((somme - 1.0).abs() < 1e-3);
        for (d, id) in [("Prépare ma demande de congé sabbatique", "off.conge_sabbatique"), ("Rédige la lettre pour faire opposition sur mon chéquier volé", "off.opposition_cheque")] {
            assert_eq!(b.choisir(d).map(|i| b.modeles[i].id.as_str()), Some(id), "{d}");
        }
        let mail = "Réponds que c'est déjà réglé : Bonjour, la facture F-2026-118 de 1 250 € reste impayée. Cordialement, Paul Martin";
        let (_, texte) = b.repondre_mail(mail).expect("réponse");
        assert!(texte.contains("F-2026-118") && texte.contains("1 250 €") && texte.contains("Paul Martin"), "{texte}");
    }

    /// Poids figés : repris tels quels (mêmes classements), refusés si la bibliothèque a changé
    /// ou si le fichier est abîmé.
    #[test]
    fn classeurs_figes_puis_repris() {
        let b = Bibliotheque::nouvelle().unwrap();
        let o = b.classeurs_en_octets();
        let demandes = ["Prépare ma demande de congé sabbatique", "lettre de démission stp"];
        let mails = ["Réponds que c'est déjà réglé : Bonjour, la facture F-2026-118 de 1 250 € reste impayée. Cordialement, Paul Martin"];
        let mut r = Bibliotheque::nouvelle_sans_apprendre().unwrap();
        assert!(r.reprendre_classeurs(&o));
        for d in demandes {
            assert_eq!(b.classer(d), r.classer(d), "{d}");
        }
        assert_eq!(b.repondre_mail(mails[0]), r.repondre_mail(mails[0]));
        assert_eq!(b.ecrire_prompt("Écris un prompt pour une image d'un phare"), r.ecrire_prompt("Écris un prompt pour une image d'un phare"));
        // Abîmé ou tronqué : refusé, rien n'est changé.
        let mut x = Bibliotheque::nouvelle_sans_apprendre().unwrap();
        assert!(!x.reprendre_classeurs(&o[..o.len() - 3]));
        let mut faux = o.clone();
        faux[8] ^= 1;
        assert!(!x.reprendre_classeurs(&faux));
        assert_eq!(x.choisir(demandes[0]), None, "sans classeur, pas de choix");
        // Une bibliothèque différente (un modèle de moins) : empreinte différente.
        let mut m = Bibliotheque::nouvelle_sans_apprendre().unwrap();
        m.modeles.pop();
        assert!(!m.reprendre_classeurs(&o));
        // Avec le sens (si l'encodeur est là) : poids du sens figés aussi.
        let Ok(e) = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/poids-preentraines/leger/encodeur.bin")) else { return };
        let e = std::sync::Arc::new(crate::preentrainement::EncodeurSens::depuis_octets(&e).unwrap());
        let mut bs = Bibliotheque::nouvelle().unwrap();
        bs.ajouter_sens(e.clone());
        let os = bs.classeurs_en_octets();
        let mut rs = Bibliotheque::nouvelle_sans_apprendre().unwrap();
        assert!(!rs.reprendre_classeurs(&os), "encodeur pas encore branché : empreinte différente");
        rs.ajouter_sens_sans_apprendre(e);
        assert!(rs.reprendre_classeurs(&os));
        for d in demandes {
            assert_eq!(bs.classer(d), rs.classer(d), "{d}");
        }
        assert_eq!(bs.repondre_mail(mails[0]), rs.repondre_mail(mails[0]));
        assert!(!rs.reprendre_classeurs(&o), "poids sans le sens refusés quand le sens est branché");
    }

    #[test]
    fn propositions_quand_pioupiou_hesite() {
        let b = Bibliotheque::nouvelle().unwrap();
        // Sûr : rien à proposer.
        assert!(b.proposer("Prépare ma demande de congé sabbatique").is_empty());
        // Une demande entre deux modèles voisins : 2 ou 3 propositions, les titres dans la langue voulue.
        let d = "Écris un courrier pour un chèque sans provision";
        if b.choisir(d).is_none() {
            let p = b.proposer(d);
            assert!((2..=3).contains(&p.len()), "{:?}", b.titres(&p, false));
            assert!(b.titres(&p, false).iter().any(|t| t.to_lowercase().contains("chèque")), "{:?}", b.titres(&p, false));
        }
        // Sans rapport : ni choix ni propositions.
        assert!(b.choisir("xq zz wv").is_none() && b.proposer("xq zz wv").is_empty());
    }

    #[test]
    fn commentaire_avant_le_modele_suivant() {
        let m = lire("=== a\ntitre: a | a\nfr: x\nfr: y\nen: x\nen: y\n--- fr\nBonjour\n--- en\nHello\n\n# Source : modèle R1\n=== b\ntitre: b | b\nfr: x\nfr: y\nen: x\nen: y\n--- fr\nSalut\n--- en\nHi").unwrap();
        assert_eq!(m[0].corps_en, "Hello");
        assert_eq!(m[1].corps_en, "Hi");
    }

    #[test]
    fn format_refuse_les_erreurs() {
        assert!(lire("titre: x").is_err());
        assert!(lire("=== a\ntitre: a | a\nfr: x\nen: y\n--- fr\nbonjour").is_err(), "pas de corps en, une seule demande");
    }
}
