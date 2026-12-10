// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Le prédicteur JEPA à l'exécution (24/11) : l'autre moitié du JEPA, à côté de l'encodeur de
//! sens installé. L'encodeur donne le sens des phrases d'avant ; le prédicteur devine le sens
//! de la phrase qui suit. Installé (26/11 soir, accord de l'utilisateur) :
//! `poids-preentraines/leger/predicteur.bin` = `suite-bavardage-fin6/` (26/11 : celui de
//! `suite-consigne-a/` affiné 5000 + 2000 + 2000 pas avec `--part-bavardage 0.08`, `corpus/bavardage-paires.tsv`) ;
//! celui de `suite-consigne-a/` (`apprendre_suite --consigne --depart leger/predicteur-precedent.bin`,
//! 256 nombres : 1re partie de l'encodeur seulement) est gardé dans `leger/predicteur-avant-bavardage.bin`.
//! Sur l'encodeur z = 128 (26/11 18 h 33), lire aussi la 2e partie fait rater `attend_la_bonne_suite`
//! (`suite-consigne-z128/`, `suite-temoin-z128/`) ; la 1re partie seule le réussit. Il lit le mail avec la consigne devant (`mail_avec_consigne`).
//! Celui d'avant (24/11, `suite-message/`, mail sans consigne) : `leger/predicteur-avant-consigne.bin` ;
//! le plus ancien (« nouveau corpus », 256 nombres, 1re partie) : `leger/predicteur-precedent.bin`.
//!
//! Deux usages :
//! - **vérifier qu'une réponse suit bien un courrier** (`Suite::classer`) : parmi des réponses
//!   possibles, laquelle le prédicteur attend-il ? Sert de second avis à la bibliothèque ;
//!   pour les réponses aux e-mails, `Suite::classer_reponses` mêle son avis au sens du mail (26/11) ;
//! - **proposer la phrase suivante** d'un texte (`Suite::proposer`) parmi des phrases connues.
//!
//! Appris sur 3 phrases d'avant mises bout à bout (`CONTEXTE_PHRASES`) : le contexte donné est
//! réduit à ses 3 dernières phrases.

use std::sync::Arc;

use crate::preentrainement::{EncodeurSens, Predicteur, cosinus};

/// Phrases d'avant lues par le prédicteur (celles de son apprentissage).
pub const CONTEXTE_PHRASES: usize = 3;
/// Température du classement (celle de l'apprentissage par contraste).
pub const TEMPERATURE: f32 = 0.05;

pub struct Suite {
    pub encodeur: Arc<EncodeurSens>,
    pub predicteur: Predicteur,
}

/// Coupe un texte en phrases (fin : . ! ? … ou retour à la ligne), sans les vides.
pub fn phrases(texte: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut cur = String::new();
    let car: Vec<char> = texte.chars().collect();
    for (i, &c) in car.iter().enumerate() {
        if c == '\n' {
            pousser(&mut v, &mut cur);
            continue;
        }
        cur.push(c);
        // Un point suivi d'une espace (pas « 3.5 », ni « M. » seul) termine la phrase.
        let fin = matches!(c, '!' | '?' | '…') || (c == '.' && car.get(i + 1).is_none_or(|n| n.is_whitespace()) && !abreviation(&cur));
        if fin {
            pousser(&mut v, &mut cur);
        }
    }
    pousser(&mut v, &mut cur);
    v
}

fn abreviation(cur: &str) -> bool {
    let mot = cur.trim_end_matches('.').rsplit(|c: char| !c.is_alphanumeric()).next().unwrap_or("");
    matches!(mot, "M" | "Mr" | "Mme" | "Mrs" | "Ms" | "Dr" | "St" | "etc" | "cf" | "n" | "No" | "p")
}

fn pousser(v: &mut Vec<String>, cur: &mut String) {
    let t = cur.trim();
    if !t.is_empty() {
        v.push(t.to_string());
    }
    cur.clear();
}

/// Les 3 dernières phrases d'un texte, bout à bout (le contexte tel qu'appris).
pub fn contexte(texte: &str) -> String {
    let p = phrases(texte);
    p[p.len().saturating_sub(CONTEXTE_PHRASES)..].join(" ")
}

impl Suite {
    pub fn depuis_octets(predicteur: &[u8], encodeur: Arc<EncodeurSens>) -> Result<Self, String> {
        let predicteur = Predicteur::depuis_octets(predicteur)?;
        // Encodeur double (24/11) : le prédicteur a appris sur la 1re partie (256 nombres).
        let encodeur = match encodeur.parties() {
            Some((premier, _)) if predicteur.z() != encodeur.dims.z && predicteur.z() == premier.dims.z => Arc::new(premier.clone()),
            _ => encodeur,
        };
        if predicteur.z() != encodeur.dims.z {
            return Err("le prédicteur ne va pas avec cet encodeur".into());
        }
        Ok(Suite { encodeur, predicteur })
    }

    /// Le prédicteur du dépôt (`poids-preentraines/leger/`), avec l'encodeur installé (outils de
    /// développement, bancs, tests). `None` si un fichier manque.
    pub fn du_depot() -> Option<Self> {
        let d = crate::dossier_poids().join("poids-preentraines/leger");
        let enc = EncodeurSens::depuis_octets(&std::fs::read(d.join("encodeur.bin")).ok()?).ok()?;
        Self::depuis_octets(&std::fs::read(d.join("predicteur.bin")).ok()?, Arc::new(enc)).ok()
    }

    /// Le sens deviné de ce qui suit `texte` (ses 3 dernières phrases).
    pub fn prevoir(&self, texte: &str) -> Vec<f32> {
        self.predicteur.avant(&self.encodeur.encoder(&contexte(texte))).1
    }

    /// Le sens deviné de la réponse à un message, d'après tout le message (`message_entier`) et
    /// non ses 3 dernières phrases : essai du 24/11 sur les questions écrites de l'Assemblée,
    /// bonne réponse en tête parmi 100 : 15,3 % → 25,2 % (prédicteur suite-echanges, sans réapprendre).
    pub fn prevoir_reponse(&self, message: &str) -> Vec<f32> {
        self.predicteur.avant(&self.encodeur.encoder(&message_entier(message))).1
    }

    /// Cosinus entre la suite devinée après `texte` et le sens de `suite`.
    pub fn accord(&self, texte: &str, suite: &str) -> f32 {
        cosinus(&self.prevoir(texte), &self.encodeur.encoder(suite))
    }

    /// Les suites possibles classées : (indice, probabilité), de la plus à la moins attendue
    /// (softmax des cosinus / `TEMPERATURE`). Les probabilités ne valent qu'entre ces candidates.
    pub fn classer(&self, texte: &str, candidates: &[&str]) -> Vec<(usize, f32)> {
        let p = self.prevoir(texte);
        let sens: Vec<Vec<f32>> = candidates.iter().map(|c| self.encodeur.encoder(c)).collect();
        classer_sens(&p, &sens)
    }

    /// Les sens des réponses possibles, lus une fois pour `classer_reponses` (corps remplis).
    pub fn reponses_possibles(&self, corps: &[String]) -> ReponsesPossibles {
        let reprises = corps.iter().map(|c| self.encodeur.encoder(reprise(c))).collect();
        let entieres = corps.iter().map(|c| self.encodeur.encoder(&message_entier(&phrases_de_lettre(c).join(" ")))).collect();
        ReponsesPossibles { reprises, entieres }
    }

    /// Les réponses possibles à un mail (avec sa consigne : `mail_avec_consigne`), de la plus à la
    /// moins attendue (somme de probabilités).
    /// Moitié prédicteur (sa reprise, comme appris), moitié sens du mail comparé à chaque réponse
    /// entière. Mesure du 26/11, 18 modèles : le prédicteur seul a appris ses 12 modèles par cœur
    /// (en tête 79 % de ceux-là, 11 % des 6 jamais appris) ; mêlé, 72 % et 24 %.
    pub fn classer_reponses(&self, mail: &str, r: &ReponsesPossibles) -> Vec<(usize, f32)> {
        let predit = classer_sens(&self.prevoir_reponse(mail), &r.reprises);
        let direct = classer_sens(&self.encodeur.encoder(&message_entier(mail)), &r.entieres);
        let mut somme = vec![0f32; r.reprises.len()];
        for &(i, p) in &predit {
            somme[i] += POIDS_PREDIT * p;
        }
        for &(i, p) in &direct {
            somme[i] += (1.0 - POIDS_PREDIT) * p;
        }
        let mut v: Vec<(usize, f32)> = somme.into_iter().enumerate().collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        v
    }
}

/// Part du prédicteur dans `classer_reponses` (le reste : sens du mail contre réponse entière).
pub const POIDS_PREDIT: f32 = 0.5;

/// Les réponses possibles lues de deux façons : leur reprise (2e ligne non vide, la 1re phrase
/// utile après « Bonjour, ») pour le prédicteur, et la réponse entière pour le sens du mail.
pub struct ReponsesPossibles {
    pub reprises: Vec<Vec<f32>>,
    pub entieres: Vec<Vec<f32>>,
}

/// Les modèles de réponses aux e-mails jamais appris par le prédicteur réentraîné
/// (`apprendre_suite`) : la mesure « jamais vu » se fait sur eux (`banc_suite`).
pub const REPONSES_GARDEES: &[&str] = &["rep.suivi_commande", "rep.prospection_decliner", "rep.annulation_rdv", "rep.invitation_decliner", "rep.relance_facture_payee", "rep.candidature_refus"];

/// Longueur maximale (en caractères) d'un message lu en entier.
pub const MESSAGE_MAX: usize = 1500;

/// Tout un message en une ligne (phrases bout à bout), coupé à `MESSAGE_MAX` caractères.
pub fn message_entier(message: &str) -> String {
    phrases(message).join(" ").chars().take(MESSAGE_MAX).collect()
}

/// Les paires d'un échange : la 1re phrase de la réponse devinée d'après tout le message, les
/// suivantes d'après leurs 3 phrases d'avant (fin du message puis début de la réponse).
pub fn paires_echange(message: &[String], reponse: &[String]) -> Vec<(String, String)> {
    let Some(premiere) = reponse.first() else { return Vec::new() };
    let mut v = vec![(message.join(" ").chars().take(MESSAGE_MAX).collect(), premiere.clone())];
    let doc: Vec<String> = message.iter().chain(reponse).cloned().collect();
    v.extend(paires_du_document(&doc).into_iter().skip(message.len()));
    v
}

/// Les paires d'un mail d'exemple suivi de la réponse d'un modèle (`paires_echange`).
/// `avec_consigne` (26/11) : le mail lu avec la consigne devant (`mail_avec_consigne`), plus une
/// paire « tout le mail → reprise de la réponse », celle que mesure `classer_reponses`.
pub fn paires_mail_reponse(demande: &str, m: &crate::bibliotheque::ModeleTexte, en: bool, k: usize, avec_consigne: bool) -> Vec<(String, String)> {
    let corps = crate::bibliotheque::remplir(if en { &m.corps_en } else { &m.corps_fr }, &crate::bibliotheque::Champs::default(), en);
    if !avec_consigne {
        return paires_echange(&phrases(&mail_concret(demande, k)), &phrases_de_lettre(&corps));
    }
    let mail = mail_avec_consigne(demande, k);
    let mut v = paires_echange(&phrases(&mail), &phrases_de_lettre(&corps));
    v.push((message_entier(&mail), reprise(&corps).to_string()));
    v
}

/// La reprise d'une réponse : sa 2e ligne non vide, la 1re phrase utile après « Bonjour, ».
pub fn reprise(corps: &str) -> &str {
    corps.lines().map(str::trim).filter(|l| !l.is_empty()).nth(1).unwrap_or("")
}

/// Le mail précédé de la consigne de l'utilisateur (« Décline poliment. Bonjour, … ») : dans les
/// modèles de réponses, « accepter » et « refuser » ont le même mail, seule la consigne change.
pub fn mail_avec_consigne(demande: &str, k: usize) -> String {
    let consigne = crate::bibliotheque::separer_consigne(demande).0.trim();
    let mail = mail_concret(demande, k);
    if consigne.is_empty() { mail } else { format!("{consigne}. {}", mail.trim_start()) }
}

/// Les paires (3 phrases d'avant bout à bout, phrase suivante) d'un document.
pub fn paires_du_document(doc: &[String]) -> Vec<(String, String)> {
    (1..doc.len()).map(|k| (doc[k.saturating_sub(CONTEXTE_PHRASES)..k].join(" "), doc[k].clone())).collect()
}

/// Le mail tel que le prédicteur le lit : sans consigne, sans signature, valeurs d'exemple
/// (`k` les fait varier).
pub fn mail_concret(demande: &str, k: usize) -> String {
    const NOMS: &[&str] = &["Paul Martin", "Mme Leroy", "Sophie Bernard", "John Smith", "Emma Wilson", "M. Garnier"];
    const MONTANTS: &[&str] = &["450 €", "1 250 €", "89,90 €", "$1,200"];
    const DATES: &[&str] = &["12 mars", "3 November 2026", "lundi 4 mai", "June 18"];
    const REFS: &[&str] = &["F-2026-118", "CMD-5532", "DOS-7781"];
    let mut m = crate::bibliotheque::separer_consigne(demande).1.to_string();
    for (c, v) in [("{destinataire}", NOMS[k % NOMS.len()]), ("{montant}", MONTANTS[k % MONTANTS.len()]), ("{date}", DATES[k % DATES.len()]), ("{reference}", REFS[k % REFS.len()])] {
        m = m.replace(c, v);
    }
    crate::bibliotheque::retirer_signature(&m).to_string()
}

/// Une phrase candidate est « déjà dite » quand son sens est à ce point proche d'une phrase du
/// texte. Le prédicteur fait écho à son contexte (banc du 24/11 : sur les lettres, sa 1re idée
/// était une phrase déjà écrite 730 fois sur 975) ; les écarter fait passer la vraie suite en
/// tête de 13,5 % à 33,8 %.
pub const DEJA_DIT: f32 = 0.9;

/// Des phrases connues, avec leur sens calculé une fois, parmi lesquelles proposer la suite.
/// Les sens sont rangés normés, à plat (`z` nombres par phrase) : un cosinus n'est plus qu'un
/// produit scalaire, sans copie à chaque proposition.
pub struct Stock {
    pub phrases: Vec<String>,
    unites: Vec<f32>,
    z: usize,
}

/// Le vecteur divisé par sa norme.
fn unite(v: &[f32]) -> Vec<f32> {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
    v.iter().map(|x| x / n).collect()
}

/// Produit scalaire par paquets de 8 (celui du pré-entraînement).
use crate::preentrainement::dot as produit;

impl Stock {
    pub fn nouveau(s: &Suite, mut phrases: Vec<String>) -> Self {
        phrases.sort();
        phrases.dedup();
        let sens = crate::parallele::en_parallele(&phrases, |p| unite(&s.encodeur.encoder(p)));
        Stock { phrases, unites: sens.concat(), z: s.encodeur.dims.z }
    }

    fn sens(&self, i: usize) -> &[f32] {
        &self.unites[i * self.z..(i + 1) * self.z]
    }

    /// Les phrases des corps de lettres (champs laissés entre [crochets], sans les lignes qui
    /// ne sont qu'un champ comme « [Votre nom] »), dans une langue.
    pub fn des_lettres(s: &Suite, modeles: &[crate::bibliotheque::ModeleTexte], en: bool) -> Self {
        let vide = crate::bibliotheque::Champs::default();
        let p = modeles.iter().flat_map(|m| phrases_de_lettre(&crate::bibliotheque::remplir(if en { &m.corps_en } else { &m.corps_fr }, &vide, en))).collect();
        Self::nouveau(s, p)
    }
}

/// Les phrases d'une lettre, sans celles qui ne sont qu'un champ à remplir.
pub fn phrases_de_lettre(corps: &str) -> Vec<String> {
    phrases(corps).into_iter().filter(|p| !(p.starts_with('[') && p.ends_with(']')) && p.chars().count() > 3).collect()
}

impl Suite {
    /// Les `n` phrases du stock les plus attendues après `texte` : (phrase, probabilité parmi le
    /// stock). Les phrases déjà dites dans le texte (`DEJA_DIT`) sont écartées. Ce sont des
    /// propositions à choisir, jamais une suite donnée comme sûre.
    pub fn proposer(&self, texte: &str, stock: &Stock, n: usize) -> Vec<(String, f32)> {
        let dites: Vec<Vec<f32>> = phrases(texte).iter().map(|p| unite(&self.encodeur.encoder(p))).collect();
        self.meilleures(texte, &dites, stock, n)
    }

    /// Les `n` meilleures phrases du stock (hors phrases déjà dites, sens normés `dites`), avec
    /// leur probabilité parmi toutes les phrases gardées. Sélection partielle, pas de tri complet.
    fn meilleures(&self, texte: &str, dites: &[Vec<f32>], stock: &Stock, n: usize) -> Vec<(String, f32)> {
        let p = unite(&self.prevoir(texte));
        // (indice, cosinus / température) des phrases qui ne sont pas déjà dites.
        let mut s: Vec<(usize, f32)> = (0..stock.phrases.len())
            .filter(|&i| !dites.iter().any(|d| produit(d, stock.sens(i)) > DEJA_DIT))
            .map(|i| (i, produit(&p, stock.sens(i)) / TEMPERATURE))
            .collect();
        if s.is_empty() {
            return Vec::new();
        }
        let m = s.iter().map(|x| x.1).fold(f32::MIN, f32::max);
        let somme: f32 = s.iter().map(|x| (x.1 - m).exp()).sum();
        let n = n.min(s.len());
        if n < s.len() {
            s.select_nth_unstable_by(n, |a, b| b.1.total_cmp(&a.1));
            s.truncate(n);
        }
        s.sort_by(|a, b| b.1.total_cmp(&a.1));
        s.into_iter().map(|(i, x)| (stock.phrases[i].clone(), (x - m).exp() / somme)).collect()
    }

    /// Une séquence de `n` phrases possibles après `texte`, choisies une à une : chaque phrase
    /// choisie est ajoutée au texte avant de deviner la suivante (elle ne peut donc pas revenir).
    /// (phrase, probabilité de ce choix parmi le stock). Un brouillon à relire, jamais une suite sûre.
    pub fn proposer_sequence(&self, texte: &str, stock: &Stock, n: usize) -> Vec<(String, f32)> {
        let mut t = texte.trim_end().to_string();
        // Les sens des phrases déjà dites, calculés une fois ; chaque phrase choisie y ajoute le
        // sien (déjà dans le stock), sans réencoder le texte.
        let mut dites: Vec<Vec<f32>> = phrases(&t).iter().map(|p| unite(&self.encodeur.encoder(p))).collect();
        let index: std::collections::HashMap<&str, usize> = stock.phrases.iter().enumerate().map(|(i, p)| (p.as_str(), i)).collect();
        let mut v = Vec::new();
        for _ in 0..n {
            let Some(p) = self.meilleures(&t, &dites, stock, 1).into_iter().next() else { break };
            t.push('\n');
            t.push_str(&p.0);
            dites.push(stock.sens(index[p.0.as_str()]).to_vec());
            v.push(p);
        }
        v
    }

    /// Tout le stock classé après `texte`, sans (`exclure`) ou avec les phrases déjà dites.
    pub fn proposer_parmi(&self, texte: &str, stock: &Stock, exclure: bool) -> Vec<(String, f32)> {
        let dites: Vec<Vec<f32>> = if exclure { phrases(texte).iter().map(|p| unite(&self.encodeur.encoder(p))).collect() } else { Vec::new() };
        self.meilleures(texte, &dites, stock, usize::MAX)
    }
}

/// Le bavardage (26/11) : (clé, réponse fr, réponse en). Le prédicteur choisit la réponse d'après
/// la demande (`Suite::bavardage`), appris sur `corpus/bavardage-paires.tsv` (`apprendre_suite
/// --part-bavardage`) ; l'assistant donne ensuite la réponse entière de cette clé.
pub const BAVARDAGE: &[(&str, &str, &str)] = &[
    ("salut", "Bonjour ! Je suis Pioupiou, le modèle de Ricuicui. Que puis-je faire pour vous ?", "Hello! I'm Pioupiou, Ricuicui's model. What can I do for you?"),
    ("ca_va", "Très bien, merci ! Que puis-je faire pour vous ?", "Very well, thank you! What can I do for you?"),
    ("merci", "Avec plaisir !", "You're welcome!"),
    ("au_revoir", "Au revoir, à bientôt !", "Goodbye, see you soon!"),
    ("test", "Je suis là et je fonctionne ! Que puis-je faire pour vous ?", "I'm here and working! What can I do for you?"),
    ("sait", "Je peux écrire des lettres et des e-mails, résumer ou traduire un texte, calculer et donner la date ou l'heure.", "I can write letters and emails, summarise or translate a text, do calculations and tell you the date or time."),
    ("qui", "Je suis Pioupiou, le modèle de Ricuicui : je fonctionne en local, sur votre ordinateur.", "I'm Pioupiou, Ricuicui's model: I run locally, on your computer."),
];

/// Ce qui suit une demande qui n'est pas du bavardage (écrire, résumer, traduire, calculer…) :
/// classé avec `BAVARDAGE` ; s'il vient en tête, ce n'est pas du bavardage (rien n'est répondu).
pub const PAS_BAVARDAGE: &[(&str, &str, &str)] = &[
    ("autre_texte", "Voici le texte demandé :", "Here is the text you asked for:"),
    ("autre_resume", "Voici le résumé :", "Here is the summary:"),
    ("autre_traduction", "Voici la traduction :", "Here is the translation:"),
    ("autre_calcul", "Voici le résultat du calcul :", "Here is the result of the calculation:"),
    ("autre_reglage", "C'est fait, le réglage est changé.", "Done, the setting has been changed."),
    ("autre_heure", "Voici la date et l'heure :", "Here are the date and time:"),
    ("autre_general", "Posez-moi la question autrement, je vous répondrai.", "Ask me another way and I'll answer."),
];

/// Probabilité minimale de la 1re réponse de bavardage : en dessous, Pioupiou ne répond rien.
pub const BAVARDAGE_SUR: f32 = 0.7;

impl Suite {
    /// La clé de bavardage (`BAVARDAGE`) que le prédicteur attend après `demande`, et sa
    /// probabilité ; `None` s'il n'est pas sûr (`BAVARDAGE_SUR`) ou si ce qu'il attend est une
    /// réponse à autre chose (`PAS_BAVARDAGE`).
    pub fn bavardage(&self, demande: &str, en: bool) -> Option<(&'static str, f32)> {
        let toutes: Vec<&(&str, &str, &str)> = BAVARDAGE.iter().chain(PAS_BAVARDAGE).collect();
        let c: Vec<&str> = toutes.iter().map(|b| if en { b.2 } else { b.1 }).collect();
        let r = self.classer(demande, &c);
        (r[0].0 < BAVARDAGE.len() && r[0].1 >= BAVARDAGE_SUR).then(|| (toutes[r[0].0].0, r[0].1))
    }
}

/// Les paires de `corpus/bavardage-paires.tsv` (clé⇥langue⇥demande) : (demande, réponse de la clé).
pub fn paires_bavardage(tsv: &str) -> Vec<(String, String)> {
    tsv.lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let mut c = l.split('\t');
            let (cle, langue, demande) = (c.next()?, c.next()?, c.next()?);
            let b = BAVARDAGE.iter().chain(PAS_BAVARDAGE).find(|b| b.0 == cle)?;
            Some((demande.to_string(), if langue == "en" { b.2 } else { b.1 }.to_string()))
        })
        .collect()
}

/// Les paires (cause, effet) d'un texte anglais (27/11, pour apprendre les causes au prédicteur) :
/// « Y because X », « Because X, Y », « X, so Y », « X led to Y », « X. As a result, Y »
/// (et « Therefore, » / « Consequently, »). Chaque côté devient une phrase (majuscule, point),
/// de 3 à 20 mots ; les lignes coupées d'un paragraphe sont recollées.
pub fn paires_cause_effet(texte: &str) -> Vec<(String, String)> {
    fn propre(t: &str) -> Option<String> {
        let t = t.trim().trim_matches(|c: char| c == ',' || c == '"' || c == '\'' || c == '“' || c == '”').trim();
        let t = t.trim_end_matches(['.', '!', '?', ';', ':', ',']).trim();
        let n = t.split_whitespace().count();
        if !(3..=20).contains(&n) || t.chars().any(|c| c.is_ascii_digit() || matches!(c, '[' | ']' | '{' | '}' | '|' | '=' | '<' | '>' | '_' | '*' | '#')) {
            return None;
        }
        let mut c = t.chars();
        let premier = c.next()?;
        if !premier.is_alphabetic() {
            return None;
        }
        Some(format!("{}{}.", premier.to_uppercase(), c.as_str()))
    }
    let mut v = Vec::new();
    let mut pousser = |c: &str, e: &str| {
        if let (Some(c), Some(e)) = (propre(c), propre(e)) {
            v.push((c, e));
        }
    };
    for paragraphe in texte.split("\n\n") {
        let ph = phrases(&paragraphe.replace('\n', " "));
        for (k, p) in ph.iter().enumerate() {
            if p.split_whitespace().count() > 40 {
                continue;
            }
            let bas = p.to_lowercase();
            // « X. As a result, Y. » : la phrase d'avant est la cause.
            if k > 0 {
                let avant = &ph[k - 1];
                if let Some(m) = ["as a result, ", "therefore, ", "consequently, "].iter().find(|m| bas.starts_with(*m)) {
                    pousser(avant, &p[m.len()..]);
                    continue;
                }
            }
            if let Some(reste) = bas.strip_prefix("because ")
                && !reste.starts_with("of ")
                && let Some(i) = reste.find(", ")
            {
                let d = "because ".len();
                pousser(&p[d..d + i], &p[d + i + 2..]);
                continue;
            }
            let coupe = |avant: &str| avant.rsplit([';', ':', '(']).next().unwrap_or("").to_string();
            let fin = |apres: &str| apres.split([';', ':', ')']).next().unwrap_or("").to_string();
            if let Some(i) = bas.find(" because ").filter(|&i| !bas[i + 9..].starts_with("of ")) {
                pousser(&fin(&p[i + 9..]), &coupe(&p[..i]));
            } else if let Some(i) = bas.find(", so ").filter(|&i| !["that", "much", "far", "many", "long", "to "].iter().any(|m| bas[i + 5..].starts_with(m))) {
                pousser(&coupe(&p[..i]), &fin(&p[i + 5..]));
            } else if let Some(i) = bas.find(" led to ") {
                pousser(&coupe(&p[..i]), &fin(&p[i + 8..]));
            }
        }
    }
    v
}

/// Classement d'une prédiction parmi des sens déjà calculés (pour ne pas réencoder un grand stock).
pub fn classer_sens(prevu: &[f32], sens: &[Vec<f32>]) -> Vec<(usize, f32)> {
    let s: Vec<f32> = sens.iter().map(|z| cosinus(prevu, z) / TEMPERATURE).collect();
    let m = s.iter().cloned().fold(f32::MIN, f32::max);
    let somme: f32 = s.iter().map(|x| (x - m).exp()).sum();
    let mut v: Vec<(usize, f32)> = s.iter().enumerate().map(|(i, x)| (i, (x - m).exp() / somme)).collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trouve_causes_et_effets() {
        let p = paires_cause_effet("The street was wet because it rained all night. Because he was\ntired, he went to bed early.\n\nThe pipe froze, so the water stopped. The storm lasted three days. As a result, the roads were closed. He was late so that he missed it.");
        assert_eq!(p, vec![
            ("It rained all night.".into(), "The street was wet.".into()),
            ("He was tired.".into(), "He went to bed early.".into()),
            ("The pipe froze.".into(), "The water stopped.".into()),
            ("The storm lasted three days.".into(), "The roads were closed.".into()),
        ]);
    }

    #[test]
    fn coupe_les_phrases() {
        assert_eq!(phrases("Bonjour M. Durand. Le prix est 3.5 €. Merci !\nCordialement"), vec!["Bonjour M. Durand.", "Le prix est 3.5 €.", "Merci !", "Cordialement"]);
        assert_eq!(contexte("Un. Deux. Trois. Quatre."), "Deux. Trois. Quatre.");
    }

    #[test]
    fn predicteur_relu_a_l_identique() {
        let Some(s) = Suite::du_depot() else { return };
        let o = s.predicteur.en_octets();
        let r = Predicteur::depuis_octets(&o).unwrap();
        let x = s.encodeur.encoder("Bonjour, pouvez-vous m'envoyer un devis ?");
        assert_eq!(s.predicteur.avant(&x).1, r.avant(&x).1);
    }

    #[test]
    fn attend_la_bonne_suite() {
        let Some(s) = Suite::du_depot() else { return };
        let c = s.classer(
            "Bonjour, je vous écris au sujet de la facture n° 1234 du mois dernier. Elle n'est toujours pas réglée.",
            &["Je vous remercie de procéder au paiement dans les meilleurs délais.", "Le chat dort sur le canapé.", "La recette demande trois œufs et du sucre."],
        );
        assert_eq!(c[0].0, 0, "{c:?}");
    }

    #[test]
    fn classe_les_reponses_au_mail() {
        let Some(s) = Suite::du_depot() else { return };
        let corps = ["Bonjour,\nMerci pour votre commande, elle sera expédiée demain.\nCordialement,", "Bonjour,\nLa recette demande trois œufs et du sucre.\nCordialement,"].map(String::from);
        let r = s.reponses_possibles(&corps);
        let c = s.classer_reponses("Bonjour, où en est ma commande passée la semaine dernière ? Merci.", &r);
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].0, 0, "{c:?}");
        assert!((c.iter().map(|x| x.1).sum::<f32>() - 1.0).abs() < 1e-4, "{c:?}");
    }

    #[test]
    fn ne_propose_pas_ce_qui_est_deja_dit() {
        let Some(s) = Suite::du_depot() else { return };
        let stock = Stock::nouveau(&s, ["Madame, Monsieur,", "Objet : Démission", "Je vous informe de ma décision de démissionner de mon poste.", "Le chat dort."].map(String::from).to_vec());
        let texte = "Objet : Démission\nMadame, Monsieur,";
        let p = s.proposer(texte, &stock, 3);
        assert!(p.iter().all(|x| x.0 != "Madame, Monsieur," && x.0 != "Objet : Démission"), "{p:?}");
        assert_eq!(p.len(), 2);
        assert_eq!(s.proposer_parmi(texte, &stock, false).len(), 4);
    }

    #[test]
    fn sequence_sans_repetition() {
        let Some(s) = Suite::du_depot() else { return };
        let phrases = ["Madame, Monsieur,", "Je vous informe de ma décision de démissionner de mon poste.", "Mon préavis prendra fin le [date].", "Je vous prie d'agréer mes salutations distinguées.", "Le chat dort."];
        let stock = Stock::nouveau(&s, phrases.map(String::from).to_vec());
        let q = s.proposer_sequence("Objet : Démission\nMadame, Monsieur,", &stock, 3);
        assert_eq!(q.len(), 3, "{q:?}");
        let mut vues: Vec<&str> = q.iter().map(|x| x.0.as_str()).collect();
        vues.sort();
        vues.dedup();
        assert_eq!(vues.len(), 3, "une phrase revient : {q:?}");
        assert!(q.iter().all(|x| x.0 != "Madame, Monsieur,"), "{q:?}");
        // Le stock s'épuise : plus de phrases demandées que de phrases nouvelles possibles.
        assert_eq!(s.proposer_sequence("Madame, Monsieur,", &stock, 10).len(), 4);
    }
}
