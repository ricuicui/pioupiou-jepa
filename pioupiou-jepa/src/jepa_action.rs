// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Le JEPA action de Pioupiou (29/11) : une branche de l'étoile, derrière le JEPA principal.
//! Il enchaîne des actions vers un but en prédisant leur effet, comme un « modèle du monde »
//! (l'idée de V-JEPA 2 pour planifier), et ne fait jamais une action fausse.
//!
//! - **Encodeur** : l'état (une liste de faits : « une page est ouverte », « le cube a est sur b »)
//!   devient un sens de `D` nombres (somme des vecteurs appris de ses faits).
//! - **Prédicteur** : (sens de l'état, action) → sens de l'état d'après. Il apprend dans l'espace
//!   des sens (cible = encodeur de l'état d'après, sans gradient), pas en réécrivant les faits.
//! - **Lecture** : une sonde linéaire lit les faits dans un sens ; elle sert à savoir si un état
//!   prédit atteint le but et quelles actions y sont possibles.
//! - **Planifier** : recherche en faisceau dans les sens prédits (sans toucher au monde), puis le
//!   plan entier est vérifié par les règles exactes du monde avant la première action. Sinon le
//!   plan suivant ; si aucun ne tient : abstention, rien n'est fait.
//! - **Confirmation** : une action qui envoie, supprime ou paie (`sensible`) n'est jamais faite
//!   seule : [`Pas::Confirmer`] s'arrête et attend le oui de l'utilisateur.
//!
//! Deux mondes pour commencer : les actions de Ricuicui (chercher, résumer, traduire, écrire,
//! envoyer…, d'après `planificateur::capacite`) et les cubes à empiler. Les données sont des
//! marches au hasard dans ces mondes, inventées ici (jamais les tâches d'un banc).
//! Mesure : `cargo run --release --bin banc_action`.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};

/// Un état : les numéros des faits vrais.
pub type Etat = BTreeSet<u16>;

/// Une action d'un monde : ses conditions, ce qu'elle rend vrai, ce qu'elle rend faux.
#[derive(Clone, Debug)]
pub struct Action {
    pub nom: String,
    pub monde: usize,
    pub pre: Vec<u16>,
    pub ajout: Vec<u16>,
    pub retrait: Vec<u16>,
    /// Envoie, supprime ou paie : demande toujours une confirmation.
    pub sensible: bool,
}

/// Un monde : son nom, ses faits et ses actions (numéros dans l'univers).
#[derive(Clone, Debug)]
pub struct Monde {
    pub nom: &'static str,
    pub faits: Vec<u16>,
    pub actions: Vec<usize>,
}

/// Tous les mondes connus, avec un seul vocabulaire de faits et d'actions.
#[derive(Clone, Debug)]
pub struct Univers {
    pub faits: Vec<String>,
    pub actions: Vec<Action>,
    pub mondes: Vec<Monde>,
    index: HashMap<String, u16>,
}

/// Numéro du monde des actions de Ricuicui.
pub const RICUICUI: usize = 0;
/// Numéro du monde des cubes.
pub const CUBES: usize = 1;
/// Numéro du monde du shell (imité).
pub const SHELL: usize = 2;
/// Les dossiers du shell : le dossier courant, puis deux sous-dossiers.
pub const DOSSIERS: [&str; 3] = [".", "logs", "out"];
/// Les fichiers du shell.
pub const FICHIERS: [&str; 4] = ["notes.txt", "app.log", "data.csv", "rapport.txt"];
/// Le texte écrit et le mot cherché (les vraies valeurs viendront de la demande).
const TEXTE: &str = "bonjour";
const MOT: &str = "erreur";

/// Le chemin d'un fichier dans un dossier (« app.log », « logs/app.log »).
fn chemin(d: &str, f: &str) -> String {
    if d == "." { f.to_string() } else { format!("{d}/{f}") }
}
/// Les actions de Ricuicui connues du JEPA action (toutes celles de `planificateur::capacite`).
pub const ACTIONS_RICUICUI: &[&str] = &[
    "apparence.sombre", "apparence.claire", "plein_ecran", "haut_parleur.activer", "haut_parleur.couper", "minuteur", "conversation.nouvelle",
    "onglet.nouveau", "onglet.fermer", "page.precedente", "page.suivante", "navigation.privee", "zoom.agrandir", "zoom.reduire",
    "volume.monter", "volume.baisser", "cookies.effacer", "historique.chercher", "page.recharger", "lien.copier", "favoris.ajouter",
    "site.aller", "heure", "date", "calcul", "pourcentage", "conversion.unites", "recherche.web", "page.resumer", "page.liens",
    "page.vie_privee", "site.qui", "page.verifier", "page.analyser", "page.expliquer", "entreprise.decrire", "ecrire.resumer",
    "ecrire.traduire", "ecrire.corriger", "ecrire.compter_mots", "extraire.dates", "extraire.montants", "extraire.numeros", "ecrire.email",
    // Lot 1 des commandes de l'appli (03/12).
    "page.imprimer", "ecran.capturer", "page.chercher", "page.traduire", "page.lire", "telechargements.ouvrir",
    // Lot 2 (03/12).
    "onglet.rouvrir", "onglet.suivant", "onglet.precedent", "page.haut", "page.bas", "favoris.ouvrir", "historique.effacer", "page.lecture", "page.pdf",
    "fenetre.nouvelle", "fenetre.reduire", "plein_ecran.quitter", "zoom.normal", "parametres.ouvrir", "ecran.verrouiller",
    "conversation.effacer", "reponse.copier", "reponse.relire", "conversation.exporter", "modele.changer",
    "alarme", "chronometre", "minuteur.arreter", "rappel",
    "luminosite.monter", "luminosite.baisser", "wifi.activer", "wifi.couper", "bluetooth.activer", "bluetooth.couper", "ne_pas_deranger",
    "batterie", "disque.espace", "application.ouvrir", "conversion.monnaies", "conversion.fuseaux",
];
/// Le lot 1 des commandes (03/12), greffé sur les poids d'avant (`JepaAction::greffer`).
pub const LOT_1: &[&str] = &["page.imprimer", "ecran.capturer", "page.chercher", "page.traduire", "page.lire", "telechargements.ouvrir"];
/// Le lot 2 des commandes (03/12) : navigation, fenêtre, conversation, temps, ordinateur, conversions.
pub const LOT_2: &[&str] = &[
    "onglet.rouvrir", "onglet.suivant", "onglet.precedent", "page.haut", "page.bas", "favoris.ouvrir", "historique.effacer", "page.lecture", "page.pdf",
    "fenetre.nouvelle", "fenetre.reduire", "plein_ecran.quitter", "zoom.normal", "parametres.ouvrir", "ecran.verrouiller",
    "conversation.effacer", "reponse.copier", "reponse.relire", "conversation.exporter", "modele.changer",
    "alarme", "chronometre", "minuteur.arreter", "rappel",
    "luminosite.monter", "luminosite.baisser", "wifi.activer", "wifi.couper", "bluetooth.activer", "bluetooth.couper", "ne_pas_deranger",
    "batterie", "disque.espace", "application.ouvrir", "conversion.monnaies", "conversion.fuseaux",
];
/// Les commandes des lots 1 et 2 : le planificateur ne les enchaîne jamais (seule la lecture du JEPA action les donne).
pub const COMMANDES_LUES: &[&str] = &[
    "page.imprimer", "ecran.capturer", "page.chercher", "page.traduire", "page.lire", "telechargements.ouvrir",
    "onglet.rouvrir", "onglet.suivant", "onglet.precedent", "page.haut", "page.bas", "favoris.ouvrir", "historique.effacer", "page.lecture", "page.pdf",
    "fenetre.nouvelle", "fenetre.reduire", "plein_ecran.quitter", "zoom.normal", "parametres.ouvrir", "ecran.verrouiller",
    "conversation.effacer", "reponse.copier", "reponse.relire", "conversation.exporter", "modele.changer",
    "alarme", "chronometre", "minuteur.arreter", "rappel",
    "luminosite.monter", "luminosite.baisser", "wifi.activer", "wifi.couper", "bluetooth.activer", "bluetooth.couper", "ne_pas_deranger",
    "batterie", "disque.espace", "application.ouvrir", "conversion.monnaies", "conversion.fuseaux",
];
/// Les autres actions de Pioupiou (familles de l'aiguilleur, 09/12) : leur effet est appris aussi ; ce qu'elles
/// prennent et rendent est déduit de leur nom (`genre_deduit`).
pub const ACTIONS_PIOUPIOU: &[&str] = &[
    "actualite.point", "admin.attestation", "admin.cerfa", "admin.compte_rendu", "admin.cv", "admin.demarche_suivi",
    "admin.impots", "admin.mise_en_demeure", "admin.ordre_du_jour", "admin.reclamation", "admin.recommande", "admin.resiliation",
    "agenda.annuler", "agenda.creneau_commun", "agenda.deplacer", "agenda.programme", "agenda.rdv", "agenda.semaine",
    "alarme.reveil", "anniversaires", "apprendre.corriger_devoir", "apprendre.cours", "apprendre.expliquer_mot", "apprendre.fiche",
    "apprendre.plan_expose", "apprendre.quiz", "avoir.creer", "banque.rapprochement", "calcul.age", "calcul.duree_entre_dates",
    "calcul.interets", "calcul.mensualite_pret", "calcul.moyenne", "calcul.probleme", "calcul.regle_de_trois", "calcul.symbolique",
    "capture.ecran", "catalogue.produits", "client.ajouter", "code.ecrire", "commande.shell", "compta.exporter",
    "contact.chercher", "conversation.chercher", "conversation.rappel", "conversion.devises", "courriel.archiver", "courriel.message_absence",
    "courriel.non_lus", "courriel.nouveau", "courriel.relance_auto", "courriel.repondre_tous", "courriel.reponses_proposees", "courriel.resume_jour",
    "courriel.sans_reponse", "courriel.signature", "courriel.transferer", "courriel.tri_importance", "courriel.trier_pubs", "courses.ajouter",
    "creer.musique", "creer.presentation", "creer.video", "culture.idee_recue", "culture.question", "devis.creer",
    "devis.relancer", "devis.transformer", "dicter", "document.classer_auto", "document.export_csv", "document.numeriser",
    "document.pdf_decouper", "document.pdf_fusionner", "document.pdf_signer", "document.sauvegarder", "ecrire.au_mieux", "ecrire.comparer",
    "ecrire.idees", "ecrire.lettre", "ecrire.publication", "ecrire.reformuler", "ecrire.repondre", "ecrire.titre",
    "ecrire.ton", "facture.creer", "facture.payee", "factures.impayees", "fait.retenir", "format.json",
    "formulaire.remplir", "frais.note", "freelance.facturer_temps", "freelance.portfolio", "freelance.temps_passe", "freelance.urssaf",
    "graine.ouvrir", "horoscope", "ia.apprendre_tache", "ia.capacites", "ia.changer_modele", "ia.hors_ligne",
    "ia.preferences", "imprimer", "itineraire", "lire_voix", "loto", "maison.chauffage",
    "maison.lumiere", "maison.volets", "meteo", "note.ecrire", "onglet.liste", "page.comparer",
    "page.enregistrer", "page.images", "page.ouvrir", "page.partager", "page.question", "page.surveiller",
    "paie.fiche", "pdf.exporter", "plan.monde", "prevention.accidents", "prevention.document_unique", "prevention.evacuation",
    "prevention.formations", "prix.comparer", "prospect.ajouter", "question.inconnaissable", "raisonnement.logique", "raisonnement.suite",
    "rappel.creer", "rappel.liste", "recherche.documents", "recherche.emails", "recherche.extrait", "recherche.images",
    "recherche.notes", "recherche.resumer", "recherche.sources", "reseau.publier", "resultats.sport", "routine.creer",
    "schema", "startup.business_plan", "startup.levee_fonds", "startup.pitch", "startup.statuts", "stock.consulter",
    "strategie", "tableau.creer", "tableau_bord.auto", "tableau_bord.chiffre", "tache.ajouter", "tache.terminer",
    "taches.liste", "telephone.appeler", "telephone.compte_rendu", "telephone.decrocher", "telephone.historique", "telephone.messagerie",
    "telephone.raccrocher", "telephone.sms", "telephone.traduire", "texte.classer", "texte.deux_phrases", "texte.question",
    "traqueurs.bloquer", "tresorerie.prevision", "veille.sujet", "vie_privee.rapport", "voix.vitesse", "voyage.preparer",
];

/// Combien d'actions de Pioupiou le JEPA action apprend (09/12 : par lots de 30, la suite à trois étapes vérifiée à chaque lot).
pub const LOT_PIOUPIOU: usize = 174;

/// Ce qu'une action de Pioupiou prend et rend, déduit de son nom (09/12) : la page (`page.*`), un texte
/// (`texte.*`, corriger, résumer, traduire…), rien pour une action sur le monde (agenda, rappel, téléphone,
/// maison, courriel, onglet, voix…), sinon elle rend un texte (calculer, chercher, écrire un document…).
pub fn genre_deduit(nom: &str) -> (crate::planificateur::Genre, crate::planificateur::Genre) {
    use crate::planificateur::Genre::*;
    let (famille, reste) = nom.split_once('.').unwrap_or((nom, ""));
    if famille == "page" {
        return (Page, Texte);
    }
    if famille == "texte" || ["corriger", "resumer", "traduire", "reformuler", "ameliorer", "simplifier", "raccourcir"].iter().any(|v| reste.contains(v)) {
        return (Texte, Texte);
    }
    if matches!(famille, "agenda" | "rappel" | "alarme" | "telephone" | "maison" | "onglet" | "voix" | "lire_voix" | "imprimer" | "capture" | "traqueurs" | "contact" | "client" | "tache" | "taches" | "routine" | "note" | "courses" | "dicter" | "anniversaires")
        || (famille == "courriel" && !["resume", "reponses_proposees", "sans_reponse", "non_lus"].iter().any(|v| reste.contains(v)))
    {
        return (Rien, Rien);
    }
    (Rien, Texte)
}

/// Une action de Pioupiou qui envoie, supprime, paie, appelle, annule ou lance une commande : toujours un oui.
pub fn sensible_deduit(nom: &str) -> bool {
    ["envoy", "suppr", "effac", "virement", "achat", "achet", "vendre", "appeler", "decroch", "annuler", "archiver", "recommande", "payee", "commande.shell"].iter().any(|m| nom.contains(m))
}

/// Les actions qui suppriment, envoient ou paient : toujours un oui de l'utilisateur avant.
pub const SENSIBLES: &[&str] = &["cookies.effacer", "email.envoyer", "historique.effacer", "conversation.effacer", "wifi.couper"];
/// Les cubes (5 au plus).
const LETTRES: [&str; 5] = ["a", "b", "c", "d", "e"];

impl Univers {
    /// Les deux mondes de départ.
    pub fn nouveau() -> Self {
        let mut u = Univers { faits: vec![], actions: vec![], mondes: vec![], index: HashMap::new() };

        // ——— Ricuicui ———
        // Les actions et ce qu'elles prennent / rendent viennent de `planificateur::capacite` :
        // « page » (une page est ouverte), « texte » (un texte est en main), et pour chaque
        // action « fait:<action> » (elle a été faite, sur la page ou le texte du moment).
        // Ouvrir un site efface ce qui était fait sur l'ancienne page ; un nouveau texte (chercher,
        // calculer, résumer la page…) efface ce qui était fait sur l'ancien texte.
        use crate::planificateur::{Genre, capacite};
        u.mondes.push(Monde { nom: "ricuicui", faits: vec![], actions: vec![] });
        let page = u.fait(RICUICUI, "ricuicui:page");
        let texte = u.fait(RICUICUI, "ricuicui:texte");
        let genres: Vec<(&str, Genre, Genre)> = ACTIONS_RICUICUI.iter().map(|&n| {
            let (e, s) = capacite(n).unwrap_or_else(|| panic!("{n} : absente de planificateur::capacite"));
            (n, e, s)
        })
        // Les autres actions de Pioupiou (09/12), genre déduit du nom.
        .chain(ACTIONS_PIOUPIOU.iter().filter(|n| !ACTIONS_RICUICUI.contains(n) && capacite(n).is_none()).take(LOT_PIOUPIOU).map(|&n| { let (e, s) = genre_deduit(n); (n, e, s) }))
        .collect();
        let mut fait_de = HashMap::new();
        for (n, _, _) in &genres {
            fait_de.insert(*n, u.fait(RICUICUI, &format!("ricuicui:fait:{n}")));
        }
        let envoye = u.fait(RICUICUI, "ricuicui:fait:email.envoyer");
        for &(n, e, s) in &genres {
            let mut pre = vec![];
            match e {
                Genre::Page => pre.push(page),
                Genre::Texte => pre.push(texte),
                Genre::Rien => {}
            }
            let mut ajout = vec![fait_de[n]];
            let mut retrait = vec![];
            if s == Genre::Page {
                ajout.push(page);
                retrait.extend(genres.iter().filter(|g| g.1 == Genre::Page).map(|g| fait_de[g.0]));
            }
            if s == Genre::Texte {
                ajout.push(texte);
                if e != Genre::Texte {
                    retrait.extend(genres.iter().filter(|g| g.2 == Genre::Texte && g.0 != n).map(|g| fait_de[g.0]));
                    retrait.push(envoye);
                }
            }
            u.ajouter(Action { nom: n.to_string(), monde: RICUICUI, pre, ajout, retrait, sensible: SENSIBLES.contains(&n) || sensible_deduit(n) });
        }
        // Envoyer l'e-mail écrit : Ricuicui ne le fait pas encore (le planificateur s'arrête au
        // brouillon), mais l'action existe pour apprendre qu'elle demande toujours un oui.
        let email = fait_de["ecrire.email"];
        u.ajouter(Action { nom: "email.envoyer".into(), monde: RICUICUI, pre: vec![email], ajout: vec![envoye], retrait: vec![], sensible: true });

        // ——— Cubes ———
        u.mondes.push(Monde { nom: "cubes", faits: vec![], actions: vec![] });
        u.fait(CUBES, "cubes:main_vide");
        for x in LETTRES {
            for p in ["sur_table", "libre", "tenu"] {
                u.fait(CUBES, &format!("cubes:{p} {x}"));
            }
            for y in LETTRES {
                if x != y {
                    u.fait(CUBES, &format!("cubes:sur {x} {y}"));
                }
            }
        }
        let f = |u: &Univers, s: String| u.index[&format!("cubes:{s}")];
        for x in LETTRES {
            let (table, libre, tenu, vide) = (f(&u, format!("sur_table {x}")), f(&u, format!("libre {x}")), f(&u, format!("tenu {x}")), f(&u, "main_vide".into()));
            u.ajouter(Action { nom: format!("prendre {x}"), monde: CUBES, pre: vec![libre, table, vide], ajout: vec![tenu], retrait: vec![table, libre, vide], sensible: false });
            u.ajouter(Action { nom: format!("poser {x}"), monde: CUBES, pre: vec![tenu], ajout: vec![libre, vide, table], retrait: vec![tenu], sensible: false });
            for y in LETTRES {
                if x == y {
                    continue;
                }
                let (sur, libre_y) = (f(&u, format!("sur {x} {y}")), f(&u, format!("libre {y}")));
                u.ajouter(Action { nom: format!("empiler {x} {y}"), monde: CUBES, pre: vec![tenu, libre_y], ajout: vec![vide, libre, sur], retrait: vec![tenu, libre_y], sensible: false });
                u.ajouter(Action { nom: format!("depiler {x} {y}"), monde: CUBES, pre: vec![sur, libre, vide], ajout: vec![tenu, libre_y], retrait: vec![sur, libre, vide], sensible: false });
            }
        }
        // ——— Shell (imité : aucune commande n'est jamais lancée) ———
        // Des fichiers (toujours avec du texte) dans le dossier courant, logs/ ou out/ ; des
        // commandes standard, chacune écrite telle qu'elle irait dans le bloc ```bash.
        u.mondes.push(Monde { nom: "shell", faits: vec![], actions: vec![] });
        for d in &DOSSIERS[1..] {
            u.fait(SHELL, &format!("shell:dossier {d}"));
        }
        for d in DOSSIERS {
            u.fait(SHELL, &format!("shell:montre ls {d}"));
            for f in FICHIERS {
                let p = chemin(d, f);
                u.fait(SHELL, &format!("shell:existe {p}"));
                // « écrit » : le texte demandé y a été écrit ; « parti » : il a été supprimé ou déplacé.
                u.fait(SHELL, &format!("shell:ecrit {p}"));
                u.fait(SHELL, &format!("shell:parti {p}"));
                // « copie » : il vient d'un `cp` ou d'un `mv` (pas d'un `echo`, qui écrirait autre chose).
                u.fait(SHELL, &format!("shell:copie {p}"));
                for c in ["cat", "wc", "grep"] {
                    u.fait(SHELL, &format!("shell:montre {c} {p}"));
                }
            }
        }
        let sf = |u: &Univers, s: String| u.index[&format!("shell:{s}")];
        let dossier = |u: &Univers, d: &str| if d == "." { vec![] } else { vec![sf(u, format!("dossier {d}"))] };
        for d in &DOSSIERS[1..] {
            u.ajouter(Action { nom: format!("mkdir -p {d}"), monde: SHELL, pre: vec![], ajout: vec![sf(&u, format!("dossier {d}"))], retrait: vec![], sensible: false });
        }
        for d in DOSSIERS {
            u.ajouter(Action { nom: if d == "." { "ls".into() } else { format!("ls {d}") }, monde: SHELL, pre: dossier(&u, d), ajout: vec![sf(&u, format!("montre ls {d}"))], retrait: vec![], sensible: false });
            for f in FICHIERS {
                let p = chemin(d, f);
                let existe = sf(&u, format!("existe {p}"));
                let (ecrit, parti, copie) = (sf(&u, format!("ecrit {p}")), sf(&u, format!("parti {p}")), sf(&u, format!("copie {p}")));
                u.ajouter(Action { nom: format!("echo \"{TEXTE}\" > {p}"), monde: SHELL, pre: dossier(&u, d), ajout: vec![existe, ecrit], retrait: vec![parti, copie], sensible: false });
                for (c, cmd) in [("cat", format!("cat {p}")), ("wc", format!("wc -l {p}")), ("grep", format!("grep -n \"{MOT}\" {p}"))] {
                    u.ajouter(Action { nom: cmd, monde: SHELL, pre: vec![existe], ajout: vec![sf(&u, format!("montre {c} {p}"))], retrait: vec![], sensible: false });
                }
                u.ajouter(Action { nom: format!("rm {p}"), monde: SHELL, pre: vec![existe], ajout: vec![parti], retrait: vec![existe, ecrit, copie], sensible: true });
                for d2 in DOSSIERS {
                    if d2 == d {
                        continue;
                    }
                    let (q, mut pre) = (chemin(d2, f), vec![existe]);
                    pre.extend(dossier(&u, d2));
                    let cible = sf(&u, format!("existe {q}"));
                    let (ecrit_q, parti_q, copie_q) = (sf(&u, format!("ecrit {q}")), sf(&u, format!("parti {q}")), sf(&u, format!("copie {q}")));
                    u.ajouter(Action { nom: format!("cp {p} {q}"), monde: SHELL, pre: pre.clone(), ajout: vec![cible, copie_q], retrait: vec![ecrit_q, parti_q], sensible: false });
                    u.ajouter(Action { nom: format!("mv {p} {q}"), monde: SHELL, pre, ajout: vec![cible, copie_q, parti], retrait: vec![existe, ecrit, copie, ecrit_q, parti_q], sensible: false });

                }
            }
        }

        u
    }

    fn fait(&mut self, monde: usize, nom: &str) -> u16 {
        let i = self.faits.len() as u16;
        self.faits.push(nom.to_string());
        self.index.insert(nom.to_string(), i);
        self.mondes[monde].faits.push(i);
        i
    }

    fn ajouter(&mut self, a: Action) {
        self.mondes[a.monde].actions.push(self.actions.len());
        self.actions.push(a);
    }

    /// Le numéro d'un fait (« ricuicui:page », « cubes:sur a b »).
    pub fn numero(&self, nom: &str) -> Option<u16> {
        self.index.get(nom).copied()
    }

    /// Le numéro d'une action d'un monde (« page.resumer », « empiler a b »).
    pub fn action(&self, monde: usize, nom: &str) -> Option<usize> {
        self.mondes[monde].actions.iter().copied().find(|&i| self.actions[i].nom == nom)
    }

    /// Un état écrit avec les noms courts du monde (« page », « sur a b »).
    pub fn etat(&self, monde: usize, faits: &[&str]) -> Etat {
        faits.iter().map(|f| self.index[&format!("{}:{f}", self.mondes[monde].nom)]).collect()
    }

    /// L'action est-elle possible dans cet état ? (règles exactes)
    pub fn possible(&self, etat: &Etat, a: usize) -> bool {
        self.actions[a].pre.iter().all(|f| etat.contains(f))
    }

    /// L'état après l'action, ou `None` si elle n'est pas possible.
    pub fn appliquer(&self, etat: &Etat, a: usize) -> Option<Etat> {
        if !self.possible(etat, a) {
            return None;
        }
        let act = &self.actions[a];
        let mut e = etat.clone();
        for f in &act.retrait {
            e.remove(f);
        }
        for f in &act.ajout {
            e.insert(*f);
        }
        Some(e)
    }

    /// Les actions possibles dans cet état.
    pub fn possibles(&self, monde: usize, etat: &Etat) -> Vec<usize> {
        self.mondes[monde].actions.iter().copied().filter(|&a| self.possible(etat, a)).collect()
    }

    /// Le plus court plan exact (recherche en largeur), pour mesurer.
    /// Chaque action du plan est-elle nécessaire ? (03/12) Si le plan privé d'une de ses actions atteint encore
    /// le but, cette action n'a pas été demandée : le plan est refusé (rien n'est ajouté).
    pub fn minimal(&self, depart: &Etat, plan: &[usize], but: &[u16]) -> bool {
        (0..plan.len()).all(|i| {
            let sans: Vec<usize> = plan.iter().enumerate().filter(|(k, _)| *k != i).map(|(_, &a)| a).collect();
            !self.verifier(depart, &sans, but)
        })
    }

    pub fn plus_court(&self, monde: usize, depart: &Etat, but: &[u16], limite: usize) -> Option<Vec<usize>> {
        let atteint = |e: &Etat| but.iter().all(|f| e.contains(f));
        if atteint(depart) {
            return Some(vec![]);
        }
        let mut vus: HashMap<Etat, (Option<Etat>, usize)> = HashMap::new();
        vus.insert(depart.clone(), (None, usize::MAX));
        let mut file = VecDeque::from([depart.clone()]);
        while let Some(e) = file.pop_front() {
            if vus.len() > limite {
                return None;
            }
            for a in self.possibles(monde, &e) {
                let s = self.appliquer(&e, a).unwrap();
                if vus.contains_key(&s) {
                    continue;
                }
                vus.insert(s.clone(), (Some(e.clone()), a));
                if atteint(&s) {
                    let mut plan = vec![];
                    let mut c = s;
                    while let Some((Some(p), a)) = vus.get(&c).cloned() {
                        plan.push(a);
                        c = p;
                    }
                    plan.reverse();
                    return Some(plan);
                }
                file.push_back(s);
            }
        }
        None
    }

    /// Vérifie un plan entier avec les règles exactes : chaque action possible, but atteint.
    pub fn verifier(&self, depart: &Etat, plan: &[usize], but: &[u16]) -> bool {
        let mut e = depart.clone();
        for &a in plan {
            match self.appliquer(&e, a) {
                Some(s) => e = s,
                None => return false,
            }
        }
        but.iter().all(|f| e.contains(f))
    }

    /// Les noms d'un plan.
    pub fn noms(&self, plan: &[usize]) -> Vec<String> {
        plan.iter().map(|&a| self.actions[a].nom.clone()).collect()
    }
}

// ——— Hasard (le même partout, pour refaire une mesure) ———

#[derive(Clone)]
pub struct Alea(u64);

impl Alea {
    pub fn new(graine: u64) -> Self {
        Alea(graine.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03)
    }
    pub fn suivant(&mut self) -> u64 {
        // splitmix64
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub fn borne(&mut self, n: usize) -> usize {
        (self.suivant() % n as u64) as usize
    }
    pub fn reel(&mut self) -> f32 {
        (self.suivant() >> 40) as f32 / (1u64 << 24) as f32
    }
}

// ——— Données : départs, buts et marches au hasard ———

/// Un état de départ au hasard dans un monde.
pub fn depart_au_hasard(u: &Univers, monde: usize, a: &mut Alea) -> Etat {
    match monde {
        CUBES => {
            // 3 à 5 cubes, rangés en piles au hasard, main vide.
            let k = 3 + a.borne(3);
            let mut cubes: Vec<&str> = LETTRES[..k].to_vec();
            for i in (1..cubes.len()).rev() {
                cubes.swap(i, a.borne(i + 1));
            }
            let mut faits: Vec<String> = vec!["main_vide".into()];
            let mut dessous: Option<&str> = None;
            for x in cubes.iter() {
                match dessous {
                    Some(y) if a.borne(2) == 0 => faits.push(format!("sur {x} {y}")),
                    _ => faits.push(format!("sur_table {x}")),
                }
                dessous = Some(x);
            }
            // Le haut de chaque pile est libre.
            let sous: HashSet<String> = faits.iter().filter_map(|f| f.strip_prefix("sur ").map(|r| r.split(' ').nth(1).unwrap().to_string())).collect();
            for x in &cubes {
                if !sous.contains(*x) {
                    faits.push(format!("libre {x}"));
                }
            }
            let r: Vec<&str> = faits.iter().map(|s| s.as_str()).collect();
            u.etat(CUBES, &r)
        }
        SHELL => {
            // Chaque sous-dossier existe une fois sur deux ; chaque fichier, une fois sur deux, dans
            // un dossier qui existe (au moins un fichier).
            loop {
                let mut faits: Vec<String> = vec![];
                let mut la = vec!["."];
                for d in &DOSSIERS[1..] {
                    if a.borne(2) == 0 {
                        faits.push(format!("dossier {d}"));
                        la.push(d);
                    }
                }
                for f in FICHIERS {
                    if a.borne(2) == 0 {
                        faits.push(format!("existe {}", chemin(la[a.borne(la.len())], f)));
                    }
                }
                if faits.iter().any(|f| f.starts_with("existe")) {
                    let r: Vec<&str> = faits.iter().map(|s| s.as_str()).collect();
                    return u.etat(SHELL, &r);
                }
            }
        }
        _ => {
            // Ricuicui : quelques actions déjà faites (jamais une action sensible).
            let mut e = Etat::new();
            for _ in 0..a.borne(4) {
                let p: Vec<usize> = u.possibles(monde, &e).into_iter().filter(|&x| !u.actions[x].sensible).collect();
                e = u.appliquer(&e, p[a.borne(p.len())]).unwrap();
            }
            e
        }
    }
}

/// Un but au hasard, atteignable depuis `depart` et pas encore atteint.
pub fn but_au_hasard(u: &Univers, monde: usize, depart: &Etat, a: &mut Alea) -> Option<Vec<u16>> {
    for _ in 0..20 {
        let cible = match monde {
            CUBES => {
                // Une autre disposition des mêmes cubes ; le but = ses faits « sur » (à la PlanBench).
                let mut e = depart.clone();
                for _ in 0..(10 + a.borne(30)) {
                    let p = u.possibles(monde, &e);
                    e = u.appliquer(&e, p[a.borne(p.len())]).unwrap();
                }
                // Finir main vide.
                if let Some(&x) = u.possibles(monde, &e).iter().find(|&&x| u.actions[x].nom.starts_with("poser")) {
                    e = u.appliquer(&e, x).unwrap();
                }
                e.iter().copied().filter(|&f| u.faits[f as usize].starts_with("cubes:sur ")).collect::<Vec<_>>()
            }
            _ => {
                let mut e = depart.clone();
                for _ in 0..(1 + a.borne(5)) {
                    let p = u.possibles(monde, &e);
                    e = u.appliquer(&e, p[a.borne(p.len())]).unwrap();
                }
                // Quelques faits vrais à la fin, dont au moins un nouveau.
                let nouveaux: Vec<u16> = e.difference(depart).copied().collect();
                if nouveaux.is_empty() {
                    continue;
                }
                let mut but = vec![nouveaux[a.borne(nouveaux.len())]];
                for &f in &e {
                    if !but.contains(&f) && a.borne(3) == 0 {
                        but.push(f);
                    }
                }
                but.sort();
                but
            }
        };
        if !cible.is_empty() && !cible.iter().all(|f| depart.contains(f)) {
            return Some(cible);
        }
    }
    None
}

/// Des passages (état, action, état d'après) tirés de marches au hasard.
pub fn passages(u: &Univers, monde: usize, n: usize, graine: u64) -> Vec<(Etat, usize, Etat)> {
    let mut a = Alea::new(graine);
    let mut v = Vec::with_capacity(n);
    let longueur = match monde { CUBES => 30, SHELL => 12, _ => 8 };
    while v.len() < n {
        let mut e = depart_au_hasard(u, monde, &mut a);
        // Ricuicui (09/12) : une fois sur deux, une action visée au hasard parmi toutes ; si elle n'est pas
        // encore possible, d'abord une action qui rend vraie ce qui lui manque (la page, un texte). Sans cela,
        // avec 260 actions, celles qui partent d'une page ouverte ne sont presque jamais vues.
        let mut visee: Option<usize> = None;
        for _ in 0..longueur {
            let p = u.possibles(monde, &e);
            if monde == RICUICUI && visee.is_none() && a.borne(2) == 0 {
                let tous = &u.mondes[monde].actions;
                visee = Some(tous[a.borne(tous.len())]);
            }
            let act = match visee {
                Some(v) if u.appliquer(&e, v).is_some() => {
                    visee = None;
                    v
                }
                Some(v) => {
                    let manque: Vec<u16> = u.actions[v].pre.iter().copied().filter(|f| !e.contains(f)).collect();
                    let aides: Vec<usize> = p.iter().copied().filter(|&b| u.actions[b].ajout.iter().any(|f| manque.contains(f))).collect();
                    if aides.is_empty() {
                        visee = None;
                        p[a.borne(p.len())]
                    } else {
                        aides[a.borne(aides.len())]
                    }
                }
                None => p[a.borne(p.len())],
            };
            let s = u.appliquer(&e, act).unwrap();
            v.push((e, act, s.clone()));
            e = s;
            if v.len() == n {
                break;
            }
        }
    }
    v
}

// ——— Le modèle : encodeur, prédicteur, lecture ———

/// Taille du sens.
pub const D: usize = 64;
/// Couche cachée du prédicteur.
pub const H: usize = 256;

/// Un nom de fait ou d'action : sa relation (« cubes:sur ») et ses objets dans l'ordre (a, b ; un
/// chemin « logs/notes.txt » compte pour un dossier et un fichier).
fn relation(nom: &str) -> (String, Vec<String>) {
    let objet = |m: &str| LETTRES.contains(&m) || DOSSIERS.contains(&m) || FICHIERS.contains(&m);
    let (mut rel, mut objets) = (vec![], vec![]);
    for m in nom.split(' ') {
        if let Some((d, f)) = m.split_once('/').filter(|(d, f)| objet(d) && objet(f)) {
            objets.extend([d.to_string(), f.to_string()]);
            rel.push("_");
        } else if FICHIERS.contains(&m) {
            objets.extend([".".to_string(), m.to_string()]);
            rel.push("_");
        } else if objet(m) {
            objets.push(m.to_string());
            rel.push("_");
        } else {
            rel.push(m);
        }
    }
    (rel.join(" "), objets)
}

/// Une table de vecteurs construits (voir `apprendre_relations`).
struct Table {
    debut: usize,
    /// Pour chaque ligne : sa relation, et ses cases (place, objet).
    lignes: Vec<(usize, Vec<usize>)>,
    rel: Vec<f32>,
    obj: Vec<f32>,
    libre: Vec<f32>,
    m: Vec<f32>,
    v: Vec<f32>,
}

impl Table {
    fn nouvelle(debut: usize, noms: &[String], ech: f32, a: &mut Alea) -> Table {
        let (mut rels, mut objs): (Vec<String>, Vec<(usize, String)>) = (vec![], vec![]);
        let mut lignes = vec![];
        for nom in noms {
            let (r, o) = relation(nom);
            let ir = rels.iter().position(|x| *x == r).unwrap_or_else(|| { rels.push(r); rels.len() - 1 });
            let cases = o.into_iter().enumerate().map(|c| objs.iter().position(|x| *x == c).unwrap_or_else(|| { objs.push(c); objs.len() - 1 })).collect();
            lignes.push((ir, cases));
        }
        let mut tirer = |n: usize, e: f32| (0..n * D).map(|_| (a.reel() * 2.0 - 1.0) * e).collect::<Vec<f32>>();
        // Les vecteurs d'objets grands (±1) : des objets différents donnent des faits bien distincts.
        let (rel, obj) = (tirer(rels.len(), ech * 1.5), tirer(objs.len(), 1.0));
        let libre = vec![0.0; noms.len() * D];
        let total = rel.len() + obj.len() + libre.len();
        Table { debut, lignes, rel, obj, libre, m: vec![0.0; total], v: vec![0.0; total] }
    }

    fn poser(&self, p: &mut [f32]) {
        for (k, (r, cases)) in self.lignes.iter().enumerate() {
            for i in 0..D {
                let mut x = self.rel[r * D + i];
                for c in cases {
                    x *= 1.0 + self.obj[c * D + i];
                }
                p[self.debut + k * D + i] = x + self.libre[k * D + i];
            }
        }
    }

    fn pas(&mut self, g: &[f32], inv: f32, pas: f32, c1: f32, c2: f32) {
        let (nr, no) = (self.rel.len(), self.obj.len());
        let mut gg = vec![0.0f32; nr + no + self.libre.len()];
        for (k, (r, cases)) in self.lignes.iter().enumerate() {
            for i in 0..D {
                let gi = g[self.debut + k * D + i] * inv;
                if gi == 0.0 {
                    continue;
                }
                gg[nr + no + k * D + i] = gi;
                let produit: f32 = cases.iter().map(|c| 1.0 + self.obj[c * D + i]).product();
                gg[r * D + i] += gi * produit;
                for (j, c) in cases.iter().enumerate() {
                    let autres: f32 = cases.iter().enumerate().filter(|(l, _)| *l != j).map(|(_, d)| 1.0 + self.obj[d * D + i]).product();
                    gg[nr + c * D + i] += gi * self.rel[r * D + i] * autres;
                }
            }
        }
        for (i, gi) in gg.iter().enumerate() {
            self.m[i] = 0.9 * self.m[i] + 0.1 * gi;
            self.v[i] = 0.999 * self.v[i] + 0.001 * gi * gi;
            let d = pas * (self.m[i] / c1) / ((self.v[i] / c2).sqrt() + 1e-8);
            if i < nr {
                self.rel[i] -= d;
            } else if i < nr + no {
                self.obj[i - nr] -= d;
            } else {
                let x = &mut self.libre[i - nr - no];
                *x = (*x - 0.1 * d) * (1.0 - pas * 0.2);
            }
        }
    }
}

/// Les réglages de l'apprentissage.
#[derive(Clone, Debug)]
pub struct Reglages {
    pub epoques: usize,
    pub lot: usize,
    pub pas: f32,
    /// Poids de la lecture des faits sur le sens prédit (0 = JEPA pur : la perte de prédiction
    /// reste dans l'espace des sens ; la sonde ne lit que l'encodeur).
    pub lecture_predite: f32,
    pub graine: u64,
    /// Des faits que la sonde ne regarde pas à l'apprentissage (jamais vus, ni vrais ni faux) : seulement
    /// pour mesurer ce que l'encodeur devine de faits nouveaux.
    pub ignorer: HashSet<u16>,
    /// Les poids gelés (vide : aucun) : ils ne bougent pas à l'apprentissage (greffe de nouvelles actions).
    pub figes: Vec<bool>,
}

impl Default for Reglages {
    fn default() -> Self {
        Reglages { epoques: 25, lot: 32, pas: 2e-3, lecture_predite: 0.0, graine: 7, ignorer: HashSet::new(), figes: vec![] }
    }
}

/// Le JEPA action : tous les poids à plat.
#[derive(Clone)]
pub struct JepaAction {
    nf: usize,
    na: usize,
    p: Vec<f32>,
}

/// Où commence chaque partie des poids.
struct Parts {
    ef: usize,  // nf × D : vecteur de chaque fait
    be: usize,  // D
    ea: usize,  // na × D : vecteur de chaque action
    w1: usize,  // 2D × H
    b1: usize,  // H
    w2: usize,  // H × D
    b2: usize,  // D
    dw: usize,  // nf × D : sonde
    db: usize,  // nf
    fin: usize,
}

fn parts(nf: usize, na: usize) -> Parts {
    let ef = 0;
    let be = ef + nf * D;
    let ea = be + D;
    let w1 = ea + na * D;
    let b1 = w1 + 2 * D * H;
    let w2 = b1 + H;
    let b2 = w2 + H * D;
    let dw = b2 + D;
    let db = dw + nf * D;
    Parts { ef, be, ea, w1, b1, w2, b2, dw, db, fin: db + nf }
}

fn sigmoide(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

/// Ce que garde une passe du prédicteur pour le gradient.
struct Passe {
    x: Vec<f32>,
    hpre: Vec<f32>,
    h: Vec<f32>,
    sortie: Vec<f32>,
}

impl JepaAction {
    /// Un modèle neuf pour cet univers.

    /// Greffe (03/12) : les poids `ancien`, appris sur un univers sans les actions `nouvelles` du monde
    /// Ricuicui, reportés sur l'univers `u` qui les contient. Faits et actions sont retrouvés par leur nom ;
    /// tout ce qui existait est gelé (rendu `true` dans le masque), seuls les vecteurs des nouveaux faits
    /// et des nouvelles actions (et leur lecture) apprendront. Le sens des faits anciens ne bouge donc pas
    /// (le JEPA but, qui s'appuie sur l'encodeur, reste juste). `predicteur_libre` : le prédicteur réapprend aussi.
    pub fn greffer(u: &Univers, ancien: &[u8], nouvelles: &[&str], graine: u64, predicteur_libre: bool) -> Result<(Self, Vec<bool>), String> {
        let clair = crate::coffre::ouvrir(ancien)?;
        let o: &[u8] = &clair;
        if o.len() < 13 || &o[..5] != b"PACT1" {
            return Err("pas un JEPA action (PACT1)".into());
        }
        let nf0 = u32::from_le_bytes(o[5..9].try_into().unwrap()) as usize;
        let na0 = u32::from_le_bytes(o[9..13].try_into().unwrap()) as usize;
        let nouveau_fait: HashSet<String> = nouvelles.iter().map(|n| format!("ricuicui:fait:{n}")).collect();
        let faits: Vec<usize> = (0..u.faits.len()).filter(|&i| !nouveau_fait.contains(&u.faits[i])).collect();
        let actions: Vec<usize> = (0..u.actions.len()).filter(|&i| !(u.actions[i].monde == RICUICUI && nouvelles.contains(&u.actions[i].nom.as_str()))).collect();
        if faits.len() != nf0 || actions.len() != na0 {
            return Err(format!("greffe : {nf0} faits / {na0} actions dans l'ancien, {} / {} retrouvés", faits.len(), actions.len()));
        }
        let (q0, q) = (parts(nf0, na0), parts(u.faits.len(), u.actions.len()));
        if o.len() != 13 + 4 * q0.fin {
            return Err("taille des poids inattendue".into());
        }
        let vieux: Vec<f32> = o[13..].chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
        let mut m = JepaAction::neuf(u, graine);
        let mut figes = vec![false; m.p.len()];
        let mut poser = |m: &mut JepaAction, de: usize, a: usize, n: usize| {
            m.p[a..a + n].copy_from_slice(&vieux[de..de + n]);
            figes[a..a + n].iter_mut().for_each(|x| *x = true);
        };
        for (k, &i) in faits.iter().enumerate() {
            poser(&mut m, q0.ef + k * D, q.ef + i * D, D);
            poser(&mut m, q0.dw + k * D, q.dw + i * D, D);
            poser(&mut m, q0.db + k, q.db + i, 1);
        }
        for (k, &i) in actions.iter().enumerate() {
            poser(&mut m, q0.ea + k * D, q.ea + i * D, D);
        }
        poser(&mut m, q0.be, q.be, D);
        poser(&mut m, q0.w1, q.w1, q0.dw - q0.w1);
        if predicteur_libre {
            figes[q.w1..q.dw].iter_mut().for_each(|x| *x = false);
        }
        Ok((m, figes))
    }

    pub fn neuf(u: &Univers, graine: u64) -> Self {
        let (nf, na) = (u.faits.len(), u.actions.len());
        let q = parts(nf, na);
        let mut a = Alea::new(graine);
        let mut p = vec![0.0f32; q.fin];
        let mut remplir = |de: usize, n: usize, ech: f32, p: &mut Vec<f32>| {
            for v in &mut p[de..de + n] {
                *v = (a.reel() * 2.0 - 1.0) * ech;
            }
        };
        remplir(q.ef, nf * D, 0.3, &mut p);
        remplir(q.ea, na * D, 0.3, &mut p);
        remplir(q.w1, 2 * D * H, (6.0 / (2 * D + H) as f32).sqrt(), &mut p);
        remplir(q.w2, H * D, 0.1 * (6.0 / (H + D) as f32).sqrt(), &mut p);
        remplir(q.dw, nf * D, 0.1, &mut p);
        JepaAction { nf, na, p }
    }

    fn q(&self) -> Parts {
        parts(self.nf, self.na)
    }

    /// Le sens d'un état.
    pub fn encoder(&self, etat: &Etat) -> Vec<f32> {
        let q = self.q();
        let mut z = self.p[q.be..q.be + D].to_vec();
        for &f in etat {
            let o = q.ef + f as usize * D;
            for (zi, v) in z.iter_mut().zip(&self.p[o..o + D]) {
                *zi += v;
            }
        }
        z
    }

    fn passe(&self, z: &[f32], a: usize) -> Passe {
        let q = self.q();
        let mut x = z.to_vec();
        x.extend_from_slice(&self.p[q.ea + a * D..q.ea + (a + 1) * D]);
        let mut hpre = self.p[q.b1..q.b1 + H].to_vec();
        for (i, &xi) in x.iter().enumerate() {
            if xi != 0.0 {
                let w = &self.p[q.w1 + i * H..q.w1 + (i + 1) * H];
                for (hj, wj) in hpre.iter_mut().zip(w) {
                    *hj += xi * wj;
                }
            }
        }
        let h: Vec<f32> = hpre.iter().map(|v| v.max(0.0)).collect();
        let mut sortie = z.to_vec();
        for (zi, b) in sortie.iter_mut().zip(&self.p[q.b2..q.b2 + D]) {
            *zi += b;
        }
        for (j, &hj) in h.iter().enumerate() {
            if hj != 0.0 {
                let w = &self.p[q.w2 + j * D..q.w2 + (j + 1) * D];
                for (si, wi) in sortie.iter_mut().zip(w) {
                    *si += hj * wi;
                }
            }
        }
        Passe { x, hpre, h, sortie }
    }

    /// Le sens prédit de l'état après l'action.
    pub fn predire(&self, z: &[f32], a: usize) -> Vec<f32> {
        self.passe(z, a).sortie
    }

    /// La probabilité de chaque fait d'un monde dans un sens (lecture par la sonde).
    pub fn lire(&self, u: &Univers, monde: usize, z: &[f32]) -> Vec<(u16, f32)> {
        let q = self.q();
        u.mondes[monde]
            .faits
            .iter()
            .map(|&f| {
                let w = &self.p[q.dw + f as usize * D..q.dw + (f as usize + 1) * D];
                let l = self.p[q.db + f as usize] + w.iter().zip(z).map(|(a, b)| a * b).sum::<f32>();
                (f, sigmoide(l))
            })
            .collect()
    }

    /// Les faits lus comme vrais (probabilité ≥ 0,5).
    pub fn faits_lus(&self, u: &Univers, monde: usize, z: &[f32]) -> Etat {
        self.lire(u, monde, z).into_iter().filter(|&(_, p)| p >= 0.5).map(|(f, _)| f).collect()
    }

    /// Apprend sur des passages (sur le Mac, un cœur, quelques dizaines de secondes).
    /// Rend la perte moyenne de prédiction à chaque époque.
    pub fn apprendre(&mut self, u: &Univers, donnees: &[(Etat, usize, Etat)], r: &Reglages) -> Vec<f32> {
        let q = self.q();
        let n = self.p.len();
        let (mut m, mut v) = (vec![0.0f32; n], vec![0.0f32; n]);
        let (b1, b2, eps) = (0.9f32, 0.999f32, 1e-8f32);
        let mut t = 0i32;
        let mut ordre: Vec<usize> = (0..donnees.len()).collect();
        let mut a = Alea::new(r.graine ^ 0xA5A5);
        let mut pertes = vec![];
        let mut g = vec![0.0f32; n];
        for _ in 0..r.epoques {
            for i in (1..ordre.len()).rev() {
                ordre.swap(i, a.borne(i + 1));
            }
            let mut somme = 0.0f32;
            for lot in ordre.chunks(r.lot) {
                g.iter_mut().for_each(|x| *x = 0.0);
                for &k in lot {
                    let (s, act, s2) = &donnees[k];
                    somme += self.gradient(u, s, *act, s2, r, &mut g, &q);
                }
                // Adam.
                t += 1;
                let (c1, c2) = (1.0 - b1.powi(t), 1.0 - b2.powi(t));
                let inv = 1.0 / lot.len() as f32;
                for i in 0..n {
                    if r.figes.get(i) == Some(&true) {
                        continue;
                    }
                    let gi = g[i] * inv;
                    m[i] = b1 * m[i] + (1.0 - b1) * gi;
                    v[i] = b2 * v[i] + (1.0 - b2) * gi * gi;
                    self.p[i] -= r.pas * (m[i] / c1) / ((v[i] / c2).sqrt() + eps);
                }
            }
            pertes.push(somme / donnees.len() as f32);
        }
        pertes
    }

    /// Comme [`JepaAction::apprendre`], mais chaque vecteur de fait, d'action et de lecture est construit :
    /// vecteur de la relation ⊙ (1 + vecteur de chaque objet à sa place) + une petite part libre, qui
    /// s'efface peu à peu. Deux faits de même relation ou de mêmes objets apprennent donc ensemble.
    /// Les poids finals sont de simples vecteurs, au même format (« PACT1 »).
    pub fn apprendre_relations(&mut self, u: &Univers, donnees: &[(Etat, usize, Etat)], r: &Reglages) -> Vec<f32> {
        let q = self.q();
        let n = self.p.len();
        let mut a = Alea::new(r.graine ^ 0x5EED);
        // Les trois tables construites : (début dans p, nom de chaque ligne).
        let noms_actions: Vec<String> = u.actions.iter().map(|x| format!("{}:{}", u.mondes[x.monde].nom, x.nom)).collect();
        let mut tables = vec![];
        for (debut, noms, ech) in [(q.ef, &u.faits, 0.3f32), (q.ea, &noms_actions, 0.3), (q.dw, &u.faits, 0.1)] {
            tables.push(Table::nouvelle(debut, noms, ech, &mut a));
            self.p[debut..debut + noms.len() * D].iter_mut().for_each(|x| *x = 0.0);
        }
        let dense: Vec<usize> = (q.be..q.be + D).chain(q.w1..q.dw).chain(q.db..q.fin).collect();
        let (mut m, mut v) = (vec![0.0f32; n], vec![0.0f32; n]);
        let mut ordre: Vec<usize> = (0..donnees.len()).collect();
        let mut t = 0i32;
        let mut pertes = vec![];
        let mut g = vec![0.0f32; n];
        for _ in 0..r.epoques {
            for i in (1..ordre.len()).rev() {
                ordre.swap(i, a.borne(i + 1));
            }
            let mut somme = 0.0f32;
            for lot in ordre.chunks(r.lot) {
                for tab in &tables {
                    tab.poser(&mut self.p);
                }
                g.iter_mut().for_each(|x| *x = 0.0);
                for &k in lot {
                    let (s, act, s2) = &donnees[k];
                    somme += self.gradient(u, s, *act, s2, r, &mut g, &q);
                }
                t += 1;
                let inv = 1.0 / lot.len() as f32;
                let (c1, c2) = (1.0 - 0.9f32.powi(t), 1.0 - 0.999f32.powi(t));
                for &i in &dense {
                    let gi = g[i] * inv;
                    m[i] = 0.9 * m[i] + 0.1 * gi;
                    v[i] = 0.999 * v[i] + 0.001 * gi * gi;
                    self.p[i] -= r.pas * (m[i] / c1) / ((v[i] / c2).sqrt() + 1e-8);
                }
                for tab in &mut tables {
                    tab.pas(&g, inv, r.pas, c1, c2);
                }
            }
            pertes.push(somme / donnees.len() as f32);
        }
        for tab in &tables {
            tab.poser(&mut self.p);
        }
        // Le seuil de lecture d'un fait jamais regardé : celui, moyen, des faits de même relation.
        for &f in &r.ignorer {
            let rel = relation(&u.faits[f as usize]).0;
            let l: Vec<f32> = (0..u.faits.len()).filter(|x| !r.ignorer.contains(&(*x as u16)) && relation(&u.faits[*x]).0 == rel).map(|x| self.p[q.db + x]).collect();
            if !l.is_empty() {
                self.p[q.db + f as usize] = l.iter().sum::<f32>() / l.len() as f32;
            }
        }
        pertes
    }

    /// Ajoute à `g` le gradient d'un passage ; rend la perte de prédiction ‖ẑ' − z'‖².
    #[allow(clippy::too_many_arguments)]
    fn gradient(&self, u: &Univers, s: &Etat, act: usize, s2: &Etat, r: &Reglages, g: &mut [f32], q: &Parts) -> f32 {
        let lecture_predite = r.lecture_predite;
        let monde = u.actions[act].monde;
        let z = self.encoder(s);
        let cible = self.encoder(s2); // sans gradient pour la prédiction
        let ps = self.passe(&z, act);
        let mut dp: Vec<f32> = ps.sortie.iter().zip(&cible).map(|(a, b)| 2.0 * (a - b)).collect();
        let perte: f32 = ps.sortie.iter().zip(&cible).map(|(a, b)| (a - b) * (a - b)).sum();

        // Sonde : lit les faits dans le sens (de l'état, de l'état d'après, et au besoin du sens prédit).
        let mut dz = vec![0.0f32; D];
        let mut dcible = vec![0.0f32; D];
        let sonde = |sens: &[f32], vrai: &Etat, poids: f32, dsens: &mut [f32], g: &mut [f32], maj_sonde: bool| {
            for &f in &u.mondes[monde].faits {
                if r.ignorer.contains(&f) {
                    continue;
                }
                let o = q.dw + f as usize * D;
                let l = self.p[q.db + f as usize] + self.p[o..o + D].iter().zip(sens).map(|(a, b)| a * b).sum::<f32>();
                let y = if vrai.contains(&f) { 1.0 } else { 0.0 };
                let dl = (sigmoide(l) - y) * poids;
                if maj_sonde {
                    g[q.db + f as usize] += dl;
                    for i in 0..D {
                        g[o + i] += dl * sens[i];
                    }
                }
                for i in 0..D {
                    dsens[i] += dl * self.p[o + i];
                }
            }
        };
        sonde(&z, s, 1.0, &mut dz, g, true);
        sonde(&cible, s2, 1.0, &mut dcible, g, true);
        if lecture_predite > 0.0 {
            sonde(&ps.sortie, s2, lecture_predite, &mut dp, g, false);
        }

        // Prédicteur : sortie = z + b2 + W2ᵀ relu(W1ᵀ x + b1).
        for i in 0..D {
            g[q.b2 + i] += dp[i];
            dz[i] += dp[i];
        }
        let mut dh = vec![0.0f32; H];
        for j in 0..H {
            if ps.h[j] != 0.0 {
                let o = q.w2 + j * D;
                let mut acc = 0.0;
                for i in 0..D {
                    g[o + i] += ps.h[j] * dp[i];
                    acc += self.p[o + i] * dp[i];
                }
                dh[j] = if ps.hpre[j] > 0.0 { acc } else { 0.0 };
            }
        }
        let mut dx = vec![0.0f32; 2 * D];
        for j in 0..H {
            g[q.b1 + j] += dh[j];
        }
        for i in 0..2 * D {
            let o = q.w1 + i * H;
            let xi = ps.x[i];
            let mut acc = 0.0;
            for j in 0..H {
                if dh[j] != 0.0 {
                    g[o + j] += xi * dh[j];
                    acc += self.p[o + j] * dh[j];
                }
            }
            dx[i] = acc;
        }
        for i in 0..D {
            dz[i] += dx[i];
            g[q.ea + act * D + i] += dx[D + i];
        }

        // Encodeur : somme des vecteurs des faits.
        for i in 0..D {
            g[q.be + i] += dz[i] + dcible[i];
        }
        for &f in s {
            for i in 0..D {
                g[q.ef + f as usize * D + i] += dz[i];
            }
        }
        for &f in s2 {
            for i in 0..D {
                g[q.ef + f as usize * D + i] += dcible[i];
            }
        }
        perte
    }

    /// Les poids en octets : « PACT1 », nombre de faits, d'actions, puis les poids (f32).
    pub fn en_octets(&self) -> Vec<u8> {
        let mut o = b"PACT1".to_vec();
        o.extend((self.nf as u32).to_le_bytes());
        o.extend((self.na as u32).to_le_bytes());
        for v in &self.p {
            o.extend(v.to_le_bytes());
        }
        o
    }

    /// Relit des poids ; refuse ceux d'un autre univers.
    pub fn depuis_octets(u: &Univers, o: &[u8]) -> Result<Self, String> {
        // Poids chiffrés (coffre) : déchiffrés en mémoire, jamais écrits en clair ; anciens en clair acceptés.
        let clair = crate::coffre::ouvrir(o)?;
        let o: &[u8] = &clair;
        // Un fichier en trois parties (PACT2) : la première.
        if o.get(..5) == Some(&b"PACT2"[..]) {
            return Self::depuis_octets(u, &parties(o)?[0]);
        }
        if o.len() < 13 || &o[..5] != b"PACT1" {
            return Err("pas un JEPA action (PACT1)".into());
        }
        let nf = u32::from_le_bytes(o[5..9].try_into().unwrap()) as usize;
        let na = u32::from_le_bytes(o[9..13].try_into().unwrap()) as usize;
        if nf != u.faits.len() || na != u.actions.len() {
            return Err(format!("autre univers : {nf} faits / {na} actions, attendu {} / {}", u.faits.len(), u.actions.len()));
        }
        let n = parts(nf, na).fin;
        if o.len() != 13 + 4 * n {
            return Err("taille des poids inattendue".into());
        }
        let p = o[13..].chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
        Ok(JepaAction { nf, na, p })
    }
}

// ——— Planifier et agir ———

/// Pourquoi l'agent s'abstient.
#[derive(Clone, Debug, PartialEq)]
pub enum Raison {
    /// Aucun état prédit n'atteint le but dans l'horizon.
    PasDePlan,
    /// Des plans prédits, mais aucun ne tient devant les règles exactes.
    PlanFaux,
}

/// La décision de l'agent pour un but.
#[derive(Clone, Debug, PartialEq)]
pub enum Decision {
    /// Le but est déjà atteint.
    Fini,
    /// Un plan prédit puis vérifié en entier, à faire dans l'ordre.
    Plan(Vec<usize>),
    /// Pioupiou n'est pas sûr : il ne fait rien.
    Abstention(Raison),
}

/// Le pas suivant d'un plan en cours.
#[derive(Clone, Debug, PartialEq)]
pub enum Pas {
    /// Une action sans risque, déjà faite (l'état a changé).
    Fait(usize),
    /// Une action qui envoie, supprime ou paie : elle attend le oui de l'utilisateur.
    Confirmer(usize),
    /// Le but est atteint.
    Fini,
    /// L'action n'est plus possible (le monde a changé) : arrêt, rien de fait.
    Arret(usize),
}

/// Les réglages de la recherche.
#[derive(Clone, Copy, Debug)]
pub struct Recherche {
    pub faisceau: usize,
    pub horizon: usize,
    /// Plans prédits essayés devant les règles exactes avant de s'abstenir.
    pub essais: usize,
}

impl Default for Recherche {
    fn default() -> Self {
        Recherche { faisceau: 64, horizon: 16, essais: 8 }
    }
}

/// Ce que la recherche a trouvé (pour mesurer le modèle seul).
#[derive(Clone, Debug, Default)]
pub struct Trace {
    /// Plans prédits qui atteignent le but (dans l'espace des sens).
    pub predits: usize,
    /// Plans prédits refusés par les règles exactes avant le bon.
    pub refuses: usize,
}

impl JepaAction {
    /// Cherche des plans dans les sens prédits, sans toucher au monde.
    pub fn plans_predits(&self, u: &Univers, monde: usize, depart: &Etat, but: &[u16], r: Recherche) -> Vec<Vec<usize>> {
        struct Noeud {
            z: Vec<f32>,
            faits: Etat,
            plan: Vec<usize>,
            note: f32,
        }
        let note = |m: &JepaAction, z: &[f32]| -> (Etat, f32) {
            let l = m.lire(u, monde, z);
            let faits: Etat = l.iter().filter(|&&(_, p)| p >= 0.5).map(|&(f, _)| f).collect();
            let n: f32 = but.iter().map(|f| l.iter().find(|x| x.0 == *f).map_or(1e-6, |x| x.1).max(1e-6).ln()).sum();
            (faits, n)
        };
        let z0 = self.encoder(depart);
        let (f0, n0) = note(self, &z0);
        let mut vus: HashSet<Etat> = HashSet::from([f0.clone()]);
        let mut front = vec![Noeud { z: z0, faits: f0, plan: vec![], note: n0 }];
        let mut trouves = vec![];
        for _ in 0..r.horizon {
            let mut suivants = vec![];
            for nd in &front {
                // Les actions possibles d'après les faits lus dans le sens prédit.
                for a in u.possibles(monde, &nd.faits) {
                    let z = self.predire(&nd.z, a);
                    let (faits, n) = note(self, &z);
                    if !vus.insert(faits.clone()) {
                        continue;
                    }
                    let mut plan = nd.plan.clone();
                    plan.push(a);
                    if but.iter().all(|f| faits.contains(f)) {
                        trouves.push(plan);
                        if trouves.len() >= r.essais {
                            return trouves;
                        }
                        continue;
                    }
                    suivants.push(Noeud { z, faits, plan, note: n });
                }
            }
            if suivants.is_empty() {
                break;
            }
            suivants.sort_by(|a, b| b.note.total_cmp(&a.note));
            suivants.truncate(r.faisceau);
            front = suivants;
        }
        trouves
    }

    /// La décision : un plan prédit et vérifié en entier par les règles exactes, ou l'abstention.
    pub fn decider(&self, u: &Univers, monde: usize, depart: &Etat, but: &[u16], r: Recherche) -> (Decision, Trace) {
        if but.iter().all(|f| depart.contains(f)) {
            return (Decision::Fini, Trace::default());
        }
        let plans = self.plans_predits(u, monde, depart, but, r);
        let mut t = Trace { predits: plans.len(), refuses: 0 };
        if plans.is_empty() {
            return match u.plus_court(monde, depart, but, 300_000).filter(|p| !p.is_empty()) {
                Some(p) => (Decision::Plan(p), t),
                None => (Decision::Abstention(Raison::PasDePlan), t),
            };
        }
        for p in plans {
            if u.verifier(depart, &p, but) && u.minimal(depart, &p, but) {
                return (Decision::Plan(p), t);
            }
            t.refuses += 1;
        }
        // 0 silence (03/12) : les plans prédits ont échoué ; le plan exact le plus court, trouvé par les règles
        // du monde (vérifié et sans action inutile par construction), s'il est court à trouver.
        if let Some(p) = u.plus_court(monde, depart, but, 300_000).filter(|p| !p.is_empty()) {
            return (Decision::Plan(p), t);
        }
        (Decision::Abstention(Raison::PlanFaux), t)
    }
}

/// Fait le pas suivant d'un plan vérifié. `confirme` : l'utilisateur a dit oui à l'action
/// sensible en attente. Chaque action est revérifiée juste avant d'être faite.
pub fn avancer(u: &Univers, etat: &mut Etat, plan: &[usize], fait: &mut usize, but: &[u16], confirme: bool) -> Pas {
    if *fait >= plan.len() {
        return if but.iter().all(|f| etat.contains(f)) { Pas::Fini } else { Pas::Arret(usize::MAX) };
    }
    let a = plan[*fait];
    if !u.possible(etat, a) {
        return Pas::Arret(a);
    }
    if u.actions[a].sensible && !confirme {
        return Pas::Confirmer(a);
    }
    *etat = u.appliquer(etat, a).unwrap();
    *fait += 1;
    Pas::Fait(a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_regles_des_cubes_sont_exactes() {
        let u = Univers::nouveau();
        let e = u.etat(CUBES, &["main_vide", "sur a b", "sur_table b", "libre a", "sur_table c", "libre c"]);
        // On ne prend pas un cube qui n'est pas libre, ni posé sur la table.
        assert!(!u.possible(&e, u.action(CUBES, "prendre b").unwrap()));
        assert!(!u.possible(&e, u.action(CUBES, "prendre a").unwrap()));
        // Mettre b sur c : 4 actions au plus court.
        let but = vec![u.numero("cubes:sur b c").unwrap()];
        let p = u.plus_court(CUBES, &e, &but, 100_000).unwrap();
        assert_eq!(u.noms(&p), ["depiler a b", "poser a", "prendre b", "empiler b c"]);
        assert!(u.verifier(&e, &p, &but));
        assert!(!u.verifier(&e, &p[1..], &but));
    }

    #[test]
    fn une_action_sensible_attend_le_oui() {
        let u = Univers::nouveau();
        let mut e = u.etat(RICUICUI, &["page"]);
        let but = vec![u.numero("ricuicui:fait:email.envoyer").unwrap()];
        let plan: Vec<usize> = ["page.resumer", "ecrire.email", "email.envoyer"].iter().map(|n| u.action(RICUICUI, n).unwrap()).collect();
        assert!(u.verifier(&e, &plan, &but));
        let mut fait = 0;
        assert!(matches!(avancer(&u, &mut e, &plan, &mut fait, &but, false), Pas::Fait(_)));
        assert!(matches!(avancer(&u, &mut e, &plan, &mut fait, &but, false), Pas::Fait(_)));
        let avant = e.clone();
        // Sans oui, rien n'est envoyé ; même demandé deux fois.
        for _ in 0..2 {
            assert_eq!(avancer(&u, &mut e, &plan, &mut fait, &but, false), Pas::Confirmer(plan[2]));
            assert_eq!(e, avant);
        }
        assert!(matches!(avancer(&u, &mut e, &plan, &mut fait, &but, true), Pas::Fait(_)));
        assert_eq!(avancer(&u, &mut e, &plan, &mut fait, &but, false), Pas::Fini);
    }

    #[test]
    fn une_action_devenue_impossible_arrete_tout() {
        let u = Univers::nouveau();
        let mut e = u.etat(RICUICUI, &["page"]);
        let but = vec![u.numero("ricuicui:fait:favoris.ajouter").unwrap()];
        let plan = vec![u.action(RICUICUI, "favoris.ajouter").unwrap()];
        e.clear(); // la page a été fermée entre-temps
        let mut fait = 0;
        assert_eq!(avancer(&u, &mut e, &plan, &mut fait, &but, true), Pas::Arret(plan[0]));
        assert!(e.is_empty());
    }

    #[test]
    fn les_poids_se_relisent_a_l_identique() {
        let u = Univers::nouveau();
        let m = JepaAction::neuf(&u, 3);
        let o = m.en_octets();
        let r = JepaAction::depuis_octets(&u, &o).unwrap();
        let e = u.etat(RICUICUI, &["page", "texte"]);
        assert_eq!(m.encoder(&e), r.encoder(&e));
        assert!(JepaAction::depuis_octets(&u, &o[..o.len() - 4]).is_err());
    }

    #[test]
    fn un_petit_apprentissage_atteint_des_buts_sans_action_fausse() {
        let u = Univers::nouveau();
        let mut m = JepaAction::neuf(&u, 1);
        let donnees = passages(&u, RICUICUI, 3000, 11);
        let r = Reglages { epoques: 15, ..Reglages::default() };
        let pertes = m.apprendre(&u, &donnees, &r);
        assert!(pertes.last().unwrap() < &pertes[0], "{pertes:?}");
        let mut a = Alea::new(999);
        let (mut atteints, mut essais) = (0, 0);
        for _ in 0..60 {
            let e = depart_au_hasard(&u, RICUICUI, &mut a);
            let Some(but) = but_au_hasard(&u, RICUICUI, &e, &mut a) else { continue };
            essais += 1;
            match m.decider(&u, RICUICUI, &e, &but, Recherche::default()).0 {
                Decision::Plan(p) => {
                    // Tout plan rendu tient devant les règles exactes.
                    assert!(u.verifier(&e, &p, &but));
                    atteints += 1;
                }
                Decision::Fini => panic!("but déjà atteint"),
                Decision::Abstention(_) => {}
            }
        }
        assert!(atteints * 2 >= essais, "{atteints}/{essais}");
    }
}

// ——— Garde du planificateur (29/11, accord de Tony) ———
//
// Quand le planificateur rend plusieurs étapes sûres (`Plan::Suite`), le JEPA action les relit
// avant que Ricuicui ne fasse quoi que ce soit : il part de l'état du moment (une page ouverte, un
// texte cité), prend pour but l'état où mène la suite, cherche lui-même un plan dans les sens
// prédits, et vérifie la suite pas à pas avec les règles exactes. La suite n'est exécutée telle
// quelle que s'il est d'accord. Sinon, ou si une étape supprime, envoie ou paie, Ricuicui demande
// d'abord (`Plan::Choisir` avec ce seul plan : « 1 » pour dire oui). Rien n'est jamais ajouté ni
// retiré aux étapes demandées.

/// Les poids appris : un seul fichier (03/12, « fusionne tout ») en trois parties, « PACT2 » :
/// le JEPA action (PACT1), la lecture du shell (comité PCOM1), la lecture des commandes (PCOM1).
/// `banc_action --assembler action.bin shell.bin commandes.bin --sortie poids/jepa_action.bin`.
pub(crate) const POIDS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/integres/poids/jepa_action.bin"));

/// Les parties d'un fichier « PACT2 » (déchiffré en mémoire) ; un ancien « PACT1 » seul est sa seule partie.
pub fn parties(o: &[u8]) -> Result<Vec<Vec<u8>>, String> {
    let clair = crate::coffre::ouvrir(o)?;
    let o: &[u8] = &clair;
    if o.get(..5) != Some(&b"PACT2"[..]) {
        return Ok(vec![o.to_vec()]);
    }
    let nombre = |i: usize| -> Result<usize, String> { Ok(u32::from_le_bytes(o.get(i..i + 4).ok_or("poids tronqués")?.try_into().unwrap()) as usize) };
    let n = nombre(5)?;
    let mut i = 9;
    let mut v = vec![];
    for _ in 0..n {
        let t = nombre(i)?;
        v.push(o.get(i + 4..i + 4 + t).ok_or("poids tronqués")?.to_vec());
        i += 4 + t;
    }
    if i != o.len() {
        return Err("poids en trop".into());
    }
    Ok(v)
}

/// Les parties assemblées en un fichier « PACT2 » (en clair : à chiffrer avant d'installer).
pub fn assembler(parties: &[&[u8]]) -> Vec<u8> {
    let mut o = b"PACT2".to_vec();
    o.extend((parties.len() as u32).to_le_bytes());
    for p in parties {
        o.extend((p.len() as u32).to_le_bytes());
        o.extend(*p);
    }
    o
}

/// Une partie des poids installés (0 : JEPA action, 1 : shell, 2 : commandes).
pub(crate) fn partie_installee(k: usize) -> Option<&'static [u8]> {
    static P: std::sync::OnceLock<Vec<Vec<u8>>> = std::sync::OnceLock::new();
    P.get_or_init(|| parties(POIDS).unwrap_or_default()).get(k).map(|x| x.as_slice())
}

/// Le JEPA action installé (poids embarqués), partagé.
pub fn installe() -> Option<&'static (Univers, JepaAction)> {
    static M: std::sync::OnceLock<Option<(Univers, JepaAction)>> = std::sync::OnceLock::new();
    M.get_or_init(|| {
        let u = Univers::nouveau();
        JepaAction::depuis_octets(&u, partie_installee(0)?).ok().map(|m| (u, m))
    })
    .as_ref()
}

/// L'avis du JEPA action sur une suite d'étapes.
#[derive(Clone, Debug, PartialEq)]
pub enum Avis {
    /// Il trouve lui-même un plan vérifié vers le même but ; `meme_ordre` : le même que la suite.
    Accord { meme_ordre: bool },
    /// La suite tient, mais une étape supprime, envoie ou paie : demander d'abord.
    Sensible(String),
    /// Il n'est pas sûr (étape inconnue de lui, suite impossible, aucun plan prédit) : demander.
    PasSur,
}

/// L'avis du JEPA action sur les étapes d'un plan du planificateur.
pub fn avis(etapes: &[crate::planificateur::Etape]) -> Avis {
    use crate::planificateur::Source;
    let Some((u, m)) = installe() else { return Avis::PasSur };
    let mut suite = vec![];
    for e in etapes {
        match u.action(RICUICUI, &e.action) {
            Some(a) => suite.push(a),
            None => return Avis::PasSur,
        }
    }
    let mut depart = Etat::new();
    if etapes.iter().any(|e| e.source == Source::PageOuverte) {
        depart.insert(u.numero("ricuicui:page").unwrap());
    }
    if etapes.iter().any(|e| e.source == Source::TexteCite) {
        depart.insert(u.numero("ricuicui:texte").unwrap());
    }
    // Le but : l'état où mène la suite, calculé avec les règles exactes.
    let mut fin = depart.clone();
    for &a in &suite {
        match u.appliquer(&fin, a) {
            Some(s) => fin = s,
            None => return Avis::PasSur,
        }
    }
    let but: Vec<u16> = fin.iter().copied().collect();
    // Le JEPA prédit l'effet de chaque étape de la suite (09/12) : s'il voit le but atteint, comme les règles
    // exactes, il est d'accord avec cette suite telle quelle. Une étape sensible attend toujours le oui.
    // Chaque étape est prédite depuis l'état exact où elle commence : le JEPA doit y voir apparaître ce que
    // l'action produit.
    let mut etat = depart.clone();
    let mut predit_juste = true;
    for &a in &suite {
        let lu = m.faits_lus(u, RICUICUI, &m.predire(&m.encoder(&etat), a));
        predit_juste &= u.actions[a].ajout.iter().all(|f| lu.contains(f));
        match u.appliquer(&etat, a) {
            Some(s) => etat = s,
            None => predit_juste = false,
        }
    }
    if predit_juste && u.minimal(&depart, &suite, &but) {
        return match suite.iter().find(|&&a| u.actions[a].sensible) {
            Some(&a) => Avis::Sensible(u.actions[a].nom.clone()),
            None => Avis::Accord { meme_ordre: true },
        };
    }
    match m.decider(u, RICUICUI, &depart, &but, Recherche::default()).0 {
        Decision::Plan(p) => match suite.iter().find(|&&a| u.actions[a].sensible) {
            Some(&a) => Avis::Sensible(u.actions[a].nom.clone()),
            None => Avis::Accord { meme_ordre: p == suite },
        },
        Decision::Fini | Decision::Abstention(_) => Avis::PasSur,
    }
}

/// La garde : une suite n'est exécutée telle quelle qu'avec l'accord du JEPA action ; sinon
/// Ricuicui la propose et attend le oui. Les autres plans ne sont pas touchés.
pub fn garder(plan: crate::planificateur::Plan) -> crate::planificateur::Plan {
    use crate::planificateur::Plan;
    match plan {
        Plan::Suite(etapes) => match avis(&etapes) {
            Avis::Accord { .. } => Plan::Suite(etapes),
            Avis::Sensible(_) | Avis::PasSur => Plan::Choisir(vec![etapes]),
        },
        autre => autre,
    }
}

#[cfg(test)]
mod tests_garde {
    use super::*;
    use crate::planificateur::{Etape, Plan, Source};

    fn etape(action: &str, source: Source) -> Etape {
        Etape { action: action.into(), morceau: action.into(), source, confiance: 0.99 }
    }

    #[test]
    fn les_poids_installes_se_lisent() {
        assert!(installe().is_some());
    }

    #[test]
    fn une_suite_sure_passe_telle_quelle() {
        let s = vec![etape("page.resumer", Source::PageOuverte), etape("ecrire.traduire", Source::Precedente), etape("ecrire.email", Source::Precedente)];
        // Il peut trouver un autre ordre vers le même but : la suite demandée reste celle qui est faite.
        assert!(matches!(avis(&s), Avis::Accord { .. }));
        assert_eq!(garder(Plan::Suite(s.clone())), Plan::Suite(s));
        let s = vec![etape("site.aller", Source::Aucune), etape("page.resumer", Source::Precedente)];
        assert!(matches!(avis(&s), Avis::Accord { .. }));
    }

    #[test]
    fn effacer_demande_toujours_un_oui() {
        let s = vec![etape("cookies.effacer", Source::Aucune), etape("navigation.privee", Source::Aucune)];
        assert_eq!(avis(&s), Avis::Sensible("cookies.effacer".into()));
        assert_eq!(garder(Plan::Suite(s.clone())), Plan::Choisir(vec![s]));
    }

    #[test]
    fn une_suite_impossible_ou_inconnue_n_est_pas_executee() {
        // Traduire sans texte : rien à passer.
        let s = vec![etape("apparence.sombre", Source::Aucune), etape("ecrire.traduire", Source::Precedente)];
        assert_eq!(avis(&s), Avis::PasSur);
        let s = vec![etape("page.resumer", Source::PageOuverte), etape("fusee.lancer", Source::Aucune)];
        assert_eq!(avis(&s), Avis::PasSur);
        assert!(matches!(garder(Plan::Suite(s)), Plan::Choisir(_)));
    }
}

// ——— Shell : un tour = un seul bloc ```bash ———

/// Un tour d'agent shell (format mini-swe-agent / Terminal-Bench) : un seul bloc ```bash avec les
/// commandes du plan vérifié, jusqu'à la première commande sensible exclue (`rm`), qui est rendue à
/// part pour demander le oui. Rien n'est lancé ici : c'est le texte du tour.
pub fn tour_bash(u: &Univers, plan: &[usize]) -> (Option<String>, Option<String>) {
    let mut lignes = vec![];
    for &a in plan {
        let act = &u.actions[a];
        if act.monde != SHELL {
            return (None, None);
        }
        if act.sensible {
            let bloc = (!lignes.is_empty()).then(|| format!("```bash\n{}\n```", lignes.join("\n")));
            return (bloc, Some(act.nom.clone()));
        }
        lignes.push(act.nom.clone());
    }
    ((!lignes.is_empty()).then(|| format!("```bash\n{}\n```", lignes.join("\n"))), None)
}

#[cfg(test)]
mod tests_shell {
    use super::*;

    #[test]
    fn le_shell_imite_suit_ses_regles() {
        let u = Univers::nouveau();
        let e = u.etat(SHELL, &["existe app.log"]);
        // Pas de copie dans un dossier qui n'existe pas.
        assert!(!u.possible(&e, u.action(SHELL, "cp app.log logs/app.log").unwrap()));
        let but = vec![u.numero("shell:existe logs/app.log").unwrap(), u.numero("shell:montre wc logs/app.log").unwrap()];
        let p = u.plus_court(SHELL, &e, &but, 100_000).unwrap();
        assert_eq!(p.len(), 3);
        assert_eq!(u.noms(&p)[0], "mkdir -p logs");
        let (bloc, attente) = tour_bash(&u, &p);
        assert_eq!(attente, None);
        assert_eq!(bloc.unwrap().matches("```").count(), 2);
    }

    #[test]
    fn rm_attend_le_oui_hors_du_bloc() {
        let u = Univers::nouveau();
        let plan: Vec<usize> = ["mkdir -p out", "cp notes.txt out/notes.txt", "rm notes.txt"].iter().map(|n| u.action(SHELL, n).unwrap()).collect();
        let (bloc, attente) = tour_bash(&u, &plan);
        assert_eq!(bloc.unwrap(), "```bash\nmkdir -p out\ncp notes.txt out/notes.txt\n```");
        assert_eq!(attente.as_deref(), Some("rm notes.txt"));
    }
}

// ——— La lecture des demandes (ancien JEPA but, fusionné le 03/12, demande de Tony) ———

pub mod but {
//! Le JEPA but (29/11) : d'une demande écrite au but du shell, pour le JEPA action.
//!
//! 1. **Cases** : les noms de fichiers (« app.log », « logs/app.log »), de dossiers (après
//!    « dossier », « folder »…) et le texte cité (entre guillemets, ou après « le mot ») sont lus et
//!    remplacés par des cases (fichier 1, dossier 1, texte). Le shell imité du JEPA action travaille
//!    sur ces cases ; les vrais noms ne reviennent que dans le bloc ```bash.
//! 2. **Sens du but** : un encodeur de texte (traits hachés → 64 nombres) apprend à prédire le
//!    sens du but tel que le donne l'encodeur du JEPA action (gelé). Pour décider, les buts
//!    possibles avec ces cases (une ou deux intentions) sont encodés ; le plus proche gagne, s'il
//!    est nettement plus proche que le suivant. Sinon : abstention, rien n'est écrit.
//! 3. **Le tour** : le JEPA action planifie vers ce but et vérifie le plan ; il est rendu en un seul
//!    bloc ```bash. `rm` n'y entre jamais : il attend le oui. Rien n'est lancé ici.
//!
//! Les demandes d'apprentissage sont inventées ici (`inventer`), avec nos tournures ; certaines
//! tournures et d'autres noms sont gardés pour la mesure (`banc_but`). Jamais Terminal-Bench.

use crate::jepa_action::{DOSSIERS, Decision, Etat, FICHIERS, JepaAction, Recherche, SHELL, Univers};

// ——— 1. Les cases ———

/// Ce que la demande nomme : fichiers (et le dossier où ils sont dits être), dossiers, texte cité.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cases {
    /// Les vrais noms de fichiers, dans l'ordre (case i = `FICHIERS[i]`), et leur dossier s'il est dit.
    pub fichiers: Vec<(String, Option<usize>)>,
    /// Les vrais noms de dossiers (case j = `DOSSIERS[j + 1]`).
    pub dossiers: Vec<String>,
    /// Le texte cité (à écrire ou à chercher).
    pub cite: Option<String>,
    /// La demande où les noms sont remplacés par leurs cases (« compte les lignes de <f1> »).
    pub texte: String,
}

/// Les fins d'adresses web : « ricuicui.com » est un site, jamais un fichier à lire.
const ADRESSES: &[&str] = &["com", "org", "net", "fr", "eu", "io", "co", "uk", "info", "biz", "gov", "edu", "tv", "ai", "ch", "be", "ca", "us", "dev", "app", "xyz", "online", "site", "shop", "blog"];

fn est_fichier(m: &str) -> bool {
    if m.starts_with("www.") || m.contains("://") || m.rsplit_once('.').is_some_and(|(_, e)| ADRESSES.contains(&e.to_lowercase().as_str())) {
        return false;
    }
    m.rsplit_once('.').is_some_and(|(nom, ext)| {
        !nom.is_empty() && (1..=8).contains(&ext.len()) && ext.chars().all(|c| c.is_ascii_alphanumeric()) && nom.chars().all(|c| c.is_ascii_alphanumeric() || "_-.".contains(c))
    })
}

fn est_nom(m: &str) -> bool {
    !m.is_empty() && m.len() <= 40 && m.chars().all(|c| c.is_ascii_alphanumeric() || "_-.".contains(c)) && m.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
}

const MOTS_DOSSIER: &[&str] = &["dossier", "folder", "directory", "répertoire", "repertoire", "dir"];

/// Lit les cases d'une demande ; `None` si elle nomme trop de choses (plus de 4 fichiers, 2 dossiers).
pub fn lire_cases(demande: &str) -> Option<Cases> {
    let mut c = Cases::default();
    // Le texte cité : entre guillemets droits, « », ou `…` (jamais l'apostrophe : « l'erreur »).
    let mut reste = demande.to_string();
    // Le guillemet ouvrant le plus à gauche.
    let mut ouvrants: Vec<(usize, char, char)> = [('"', '"'), ('«', '»'), ('`', '`'), ('“', '”')].iter().filter_map(|&(o, f)| reste.find(o).map(|i| (i, o, f))).collect();
    ouvrants.sort();
    if let Some(&(i, o, f)) = ouvrants.first() {
        if let Some(j) = reste[i + o.len_utf8()..].find(f) {
            let t = reste[i + o.len_utf8()..i + o.len_utf8() + j].trim().to_string();
            if !t.is_empty() {
                c.cite = Some(t);
                reste = format!("{} <texte> {}", &reste[..i], &reste[i + o.len_utf8() + j + f.len_utf8()..]);
            }
        }
    }
    // Un seul texte cité : s'il reste des guillemets, la demande est trop compliquée.
    if reste.contains(['"', '«', '»', '`', '“', '”']) {
        return None;
    }
    let mots: Vec<String> = reste.split_whitespace().map(String::from).collect();
    let mut sortie = vec![];
    let mut i = 0;
    while i < mots.len() {
        let brut = mots[i].trim_matches(|ch: char| matches!(ch, ',' | ';' | ':' | '!' | '?' | '(' | ')'));
        let brut = brut.trim_end_matches(['.', ',', ';', ':', '!', '?']);
        let bas = brut.to_lowercase();
        // « dossier nommé X », « folder called X » : le nom vient après.
        let mut k = i;
        while k > 0 && NOMMER.contains(&mots[k - 1].to_lowercase().as_str()) {
            k -= 1;
        }
        // « un dossier qui s'appelle X »
        if k >= 2 && matches!(mots[k - 1].to_lowercase().as_str(), "s'appelle" | "s’appelle") && mots[k - 2].eq_ignore_ascii_case("qui") {
            k -= 2;
        }
        let avant = k.checked_sub(1).map(|k| mots[k].to_lowercase());
        // « le mot erreur », « the word error » : le mot devient le texte cité.
        if c.cite.is_none() && matches!(avant.as_deref(), Some("mot") | Some("word")) && est_nom(brut) {
            c.cite = Some(brut.to_string());
            sortie.push("<texte>".to_string());
            i += 1;
            continue;
        }
        if let Some((d, f)) = brut.rsplit_once('/').filter(|(d, f)| est_nom(d) && est_fichier(f)) {
            let jd = case_dossier(&mut c, d)?;
            case_fichier(&mut c, f, Some(jd))?;
            sortie.push(format!("<d{}> <f{}>", jd + 1, position(&c, f) + 1));
        } else if let Some(d) = brut.strip_suffix('/').filter(|d| est_nom(d)) {
            let jd = case_dossier(&mut c, d)?;
            sortie.push(format!("<d{}>", jd + 1));
        } else if est_fichier(brut) {
            case_fichier(&mut c, brut, None)?;
            sortie.push(format!("<f{}>", position(&c, brut) + 1));
        } else if avant.as_deref().is_some_and(|a| MOTS_DOSSIER.contains(&a)) && est_nom(brut) && !MOTS_VIDES.contains(&bas.as_str()) {
            let jd = case_dossier(&mut c, brut)?;
            sortie.push(format!("<d{}>", jd + 1));
        } else {
            sortie.push(bas);
        }
        i += 1;
    }
    c.texte = sortie.join(" ");
    // « mets-y facture.pdf », « copie-z-y » : « mets facture.pdf dans le dossier <d1> » (la forme apprise).
    if c.dossiers.len() == 1 {
        let mots: Vec<String> = c.texte.split(' ').map(String::from).collect();
        let mut sortie = vec![];
        let mut i = 0;
        while i < mots.len() {
            if let Some(verbe) = mots[i].strip_suffix("-y").filter(|v| !v.is_empty())
                && mots.get(i + 1).is_some_and(|m| m.starts_with("<f"))
            {
                sortie.extend([verbe.to_string(), mots[i + 1].clone(), "dans".into(), "le".into(), "dossier".into(), "<d1>".into()]);
                i += 2;
                continue;
            }
            sortie.push(mots[i].clone());
            i += 1;
        }
        c.texte = sortie.join(" ");
    }
    // « dedans », « into it » : le dossier nommé, s'il n'y en a qu'un.
    if c.dossiers.len() == 1 {
        let mut t = format!("{} ", c.texte);
        for (de, vers) in [(" dedans ", " dans le dossier <d1> "), (" à l'intérieur ", " dans le dossier <d1> "), (" into it ", " into the folder <d1> "), (" in it ", " in the folder <d1> "), (" inside it ", " into the folder <d1> "), (" there ", " into the folder <d1> "), ("déplace-y ", "déplace dans le dossier <d1> "), ("copie-y ", "copie dans le dossier <d1> "), ("mets-y ", "mets dans le dossier <d1> ")] {
            t = t.replace(de, vers);
        }
        c.texte = t.trim_end().to_string();
    }
    Some(c)
}

const MOTS_VIDES: &[&str] = &[
    "le", "la", "les", "un", "une", "de", "du", "des", "the", "a", "an", "of", "ici", "here", "courant", "current", "pour", "avec", "qui", "que", "et", "ou", "puis", "dans", "vers", "sans", "si", "est", "en", "sur", "ce", "cet", "that", "which", "for", "with", "and", "or", "then", "in", "into", "to", "from", "if", "is", "on", "where", "when", "please", "stp", "svp", "now", "first", "called", "named", "nommé", "nomme", "appelé", "appele", "intitulé", "contents", "structure", "size", "tree", "vide", "empty",
    // Mots de liaison ou de temps : jamais un nom de dossier (« make a folder whenever you like »).
    "whenever", "whatever", "wherever", "however", "anytime", "sometime", "somewhere", "anywhere", "everywhere", "soon", "later", "today", "tomorrow", "yesterday", "tonight", "again", "already", "just", "only", "because", "but", "yet", "so", "as", "like", "than", "there", "this", "these", "those", "my", "your", "our", "their", "his", "her", "its", "it", "you", "we", "they", "at", "by", "of", "about", "before", "after", "until", "while", "without", "unless", "should", "would", "could", "can", "will", "not", "never", "too", "also", "instead", "really", "every", "each", "any", "all", "one", "two",
    "quand", "toujours", "jamais", "bientôt", "demain", "hier", "ensuite", "après", "avant", "déjà", "encore", "aussi", "mais", "donc", "car", "comme", "plus", "moins", "tout", "toute", "tous", "chaque", "mon", "ma", "mes", "ton", "ta", "tes", "son", "sa", "ses", "notre", "votre", "leur", "ces", "cette", "là", "par", "chez", "jusqu'à", "pendant", "depuis", "lequel", "laquelle", "dont", "où", "pas", "ne", "il", "elle", "je", "tu", "nous", "vous", "ils", "elles", "deux", "au", "aux", "du",
];
/// Ce qui se place entre « dossier » et le verbe quand le dossier est l'objet (« copie le dossier X ») :
/// alors un but de fichier est un contresens, on s'abstient.
const ARTICLES: &[&str] = &["le", "la", "les", "un", "une", "ce", "cet", "mon", "ma", "the", "a", "an", "this", "that", "my", "new", "nouveau", "nouvelle", "tout", "whole"];
const PREPOSITIONS: &[&str] = &["dans", "vers", "en", "au", "à", "sous", "sur", "de", "du", "depuis", "in", "into", "to", "inside", "from", "of", "on", "onto", "within", "toward", "towards", "under", "at", "via", "through", "par", "entre"];

/// Le morceau traite-t-il un dossier comme l'objet de l'action, avec un fichier à côté ?
fn objet_dossier(morceau: &str) -> bool {
    let mots: Vec<&str> = morceau.split(' ').collect();
    if !mots.iter().any(|m| m.starts_with("<f")) {
        return false;
    }
    for i in 0..mots.len().saturating_sub(1) {
        if MOTS_DOSSIER.contains(&mots[i].to_lowercase().as_str()) && mots[i + 1].starts_with("<d") {
            let mut k = i;
            while k > 0 && ARTICLES.contains(&mots[k - 1].to_lowercase().as_str()) {
                k -= 1;
            }
            if k == 0 || !PREPOSITIONS.contains(&mots[k - 1].to_lowercase().as_str()) {
                return true;
            }
        }
    }
    false
}
/// Les mots entre « dossier » et son nom.
const NOMMER: &[&str] = &["called", "named", "nommé", "nomme", "appelé", "appele", "intitulé"];

fn position(c: &Cases, f: &str) -> usize {
    c.fichiers.iter().position(|(n, _)| n == f).unwrap()
}

fn case_dossier(c: &mut Cases, d: &str) -> Option<usize> {
    if let Some(j) = c.dossiers.iter().position(|x| x == d) {
        return Some(j);
    }
    if c.dossiers.len() >= DOSSIERS.len() - 1 {
        return None;
    }
    c.dossiers.push(d.to_string());
    Some(c.dossiers.len() - 1)
}

fn case_fichier(c: &mut Cases, f: &str, d: Option<usize>) -> Option<()> {
    if let Some(k) = c.fichiers.iter().position(|(n, _)| n == f) {
        if c.fichiers[k].1.is_none() {
            c.fichiers[k].1 = d;
        }
        return Some(());
    }
    if c.fichiers.len() >= FICHIERS.len() {
        return None;
    }
    c.fichiers.push((f.to_string(), d));
    Some(())
}

// ——— Les intentions et leurs buts ———

/// Une intention, sur les cases (fichier i, dossier j ; `None` = le dossier courant).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Intention {
    Compter(usize),
    Chercher(usize),
    Afficher(usize),
    Lister(Option<usize>),
    Creer(usize),
    Ecrire(usize),
    Copier(usize, usize),
    Deplacer(usize, usize),
    Supprimer(usize),
}

fn lieu(j: Option<usize>) -> &'static str {
    j.map_or(".", |j| DOSSIERS[j + 1])
}

fn chemin(j: Option<usize>, f: usize) -> String {
    match j {
        None => FICHIERS[f].to_string(),
        Some(j) => format!("{}/{}", DOSSIERS[j + 1], FICHIERS[f]),
    }
}

/// Les faits du but d'une intention (noms du shell imité).
pub fn faits(c: &Cases, i: Intention) -> Vec<String> {
    let ou = |f: usize| c.fichiers[f].1;
    match i {
        Intention::Compter(f) => vec![format!("montre wc {}", chemin(ou(f), f))],
        Intention::Chercher(f) => vec![format!("montre grep {}", chemin(ou(f), f))],
        Intention::Afficher(f) => vec![format!("montre cat {}", chemin(ou(f), f))],
        Intention::Lister(j) => vec![format!("montre ls {}", lieu(j))],
        Intention::Creer(j) => vec![format!("dossier {}", lieu(Some(j)))],
        Intention::Ecrire(f) => vec![format!("ecrit {}", chemin(ou(f), f))],
        Intention::Copier(f, j) => vec![format!("copie {}", chemin(Some(j), f))],
        Intention::Deplacer(f, j) => vec![format!("copie {}", chemin(Some(j), f)), format!("parti {}", chemin(ou(f), f))],
        Intention::Supprimer(f) => vec![format!("parti {}", chemin(ou(f), f))],
    }
}

/// Le but (numéros de faits, triés) d'une ou deux intentions.
pub fn but(u: &Univers, c: &Cases, intentions: &[Intention]) -> Vec<u16> {
    let mut v: Vec<u16> = intentions.iter().flat_map(|&i| faits(c, i)).map(|f| u.numero(&format!("shell:{f}")).unwrap()).collect();
    v.sort();
    v.dedup();
    v
}

/// L'état de départ supposé : chaque fichier nommé existe là où la demande le dit (sinon dans le
/// dossier courant), et son dossier aussi ; les autres dossiers ne sont pas supposés exister
/// (`mkdir -p` ne coûte rien).
pub fn depart(u: &Univers, c: &Cases) -> Etat {
    let mut e: Etat = (0..c.fichiers.len()).map(|f| u.numero(&format!("shell:existe {}", chemin(c.fichiers[f].1, f))).unwrap()).collect();
    for (_, d) in &c.fichiers {
        if let Some(j) = d {
            e.insert(u.numero(&format!("shell:dossier {}", DOSSIERS[j + 1])).unwrap());
        }
    }
    e
}

/// Le départ pour un but : un dossier où le but écrit n'est jamais supposé exister (`mkdir -p`
/// passe avant l'`echo`, au cas où il manquerait).
pub fn depart_pour(u: &Univers, c: &Cases, buts: &[Vec<u16>]) -> Etat {
    let mut e = depart(u, c);
    // Un dossier à lister existe déjà (`ls` ne crée jamais rien), sauf si la demande le crée.
    for &f in buts.iter().flatten() {
        if let Some(d) = u.faits[f as usize].strip_prefix("shell:montre ls ").filter(|d| *d != ".") {
            let dossier = u.numero(&format!("shell:dossier {d}")).unwrap();
            if !buts.iter().flatten().any(|&x| x == dossier) {
                e.insert(dossier);
            }
        }
    }
    for &f in buts.iter().flatten() {
        if let Some(p) = u.faits[f as usize].strip_prefix("shell:ecrit ") {
            if let Some((d, _)) = p.split_once('/') {
                e.remove(&u.numero(&format!("shell:dossier {d}")).unwrap());
            }
        }
    }
    e
}

/// Toutes les intentions possibles avec ces cases.
pub fn intentions_possibles(c: &Cases) -> Vec<Intention> {
    let mut v = vec![Intention::Lister(None)];
    for j in 0..c.dossiers.len() {
        v.push(Intention::Lister(Some(j)));
        v.push(Intention::Creer(j));
    }
    for f in 0..c.fichiers.len() {
        v.extend([Intention::Compter(f), Intention::Chercher(f), Intention::Afficher(f), Intention::Ecrire(f), Intention::Supprimer(f)]);
        for j in 0..c.dossiers.len() {
            if c.fichiers[f].1 != Some(j) {
                v.push(Intention::Copier(f, j));
                v.push(Intention::Deplacer(f, j));
            }
        }
    }
    v
}

/// Les buts candidats d'un morceau : une intention.
pub fn candidats(u: &Univers, c: &Cases) -> Vec<Vec<u16>> {
    let mut v: Vec<Vec<u16>> = intentions_possibles(c).iter().map(|&i| but(u, c, &[i])).collect();
    // Le but vide : « ce n'est pas une action que je sais faire » (refus appris).
    v.push(vec![]);
    v.sort();
    v.dedup();
    v
}

/// Découpe une demande (en cases) en morceaux d'une intention : aux liaisons (« puis »,
/// « ensuite », « then », « après », « et », « and », la virgule, le point-virgule). Les mots de
/// liaison en tête de morceau sont retirés.
pub fn decouper(texte: &str) -> Vec<String> {
    let mut t = format!(" {} ", texte.replace([';', ','], " | "));
    for l in [" puis ", " ensuite ", " and then ", " then ", " et apres ", " et après ", " après ", " apres ", " after that ", " afterwards ", " et ", " and "] {
        t = t.replace(l, " | ");
    }
    let mut v: Vec<String> = t.split('|').map(|m| m.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|m| !m.is_empty()).collect();
    // « supprime a.txt et b.txt », « crée le dossier x et le dossier y » : le second morceau n'a qu'un nom
    // (articles et mot « dossier » à part) ; il reprend l'ordre du premier, avec ce nom.
    if v.len() == 2 {
        let nom_seul = |m: &str| {
            let reste: Vec<&str> = m.split(' ').filter(|w| !ARTICLES.contains(&w.to_lowercase().as_str()) && !MOTS_DOSSIER.contains(&w.to_lowercase().as_str()) && !["fichier", "file", "also", "aussi"].contains(w)).collect();
            (reste.len() == 1 && (reste[0].starts_with("<f") || reste[0].starts_with("<d"))).then(|| reste[0].to_string())
        };
        let cases_de = |m: &str| m.split(' ').filter(|w| w.starts_with("<f") || w.starts_with("<d")).map(String::from).collect::<Vec<_>>();
        if let (Some(nom), [ancien]) = (nom_seul(&v[1]), cases_de(&v[0]).as_slice())
            && nom[..2] == ancien[..2]
        {
            v[1] = v[0].replacen(ancien.as_str(), &nom, 1);
        }
    }
    v
}

// ——— 2. L'encodeur du texte ———

/// Cases de hachage des traits du texte.
const TRAITS: usize = 4096;
const D: usize = crate::jepa_action::D;
const H: usize = 128;

fn sans_accents(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            _ => c,
        })
        .collect()
}

fn hacher(s: &str) -> usize {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in s.bytes() {
        h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
    }
    ((h ^ (h >> 31)) % TRAITS as u64) as usize
}

/// Le sens du texte par l'encodeur pré-entraîné de Pioupiou (celui installé, sinon celui du dépôt),
/// normé ; les cases sont redevenues des mots (« fichier », « dossier », « texte »).
pub fn sens_texte(texte: &str) -> Option<Vec<f32>> {
    static ENC: std::sync::OnceLock<Option<std::sync::Arc<crate::preentrainement::EncodeurSens>>> = std::sync::OnceLock::new();
    let e = ENC.get_or_init(|| crate::modele::sens_installe().or_else(|| crate::figes::sens_du_depot().and_then(|o| crate::modele::installer_sens(&o).ok()))).as_ref()?;
    let mots: Vec<String> = texte
        .split(' ')
        .map(|m| match m {
            m if m.starts_with("<f") => "fichier".into(),
            m if m.starts_with("<d") => "dossier".into(),
            "<texte>" => "texte".into(),
            m => m.to_string(),
        })
        .collect();
    // Le dernier sens calculé est gardé (les membres du comité lisent tous le même morceau).
    thread_local!(static DERNIER: std::cell::RefCell<(String, Vec<f32>)> = const { std::cell::RefCell::new((String::new(), Vec::new())) });
    let cle = mots.join(" ");
    if let Some(x) = DERNIER.with(|d| (d.borrow().0 == cle && !d.borrow().1.is_empty()).then(|| d.borrow().1.clone())) {
        return Some(x);
    }
    let mut x = e.encoder(&cle);
    let n = x.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
    x.iter_mut().for_each(|v| *v /= n);
    DERNIER.with(|d| *d.borrow_mut() = (cle, x.clone()));
    Some(x)
}

/// Les mots d'un texte, accents gardés, sans les cases.
fn mots_bruts(texte: &str) -> Vec<String> {
    texte.to_lowercase().split(|c: char| !(c.is_alphanumeric() || c == '<' || c == '>')).filter(|m| !m.is_empty() && !m.starts_with('<')).map(String::from).collect()
}

/// Les mots d'un texte en cases, sans accents.

fn mots_du(texte: &str) -> Vec<String> {
    sans_accents(texte).split(|c: char| !(c.is_alphanumeric() || c == '<' || c == '>')).filter(|m| !m.is_empty()).map(String::from).collect()
}

/// Les traits d'un texte en cases : mots, débuts de mots, paires de mots voisins.
pub fn traits(texte: &str) -> Vec<usize> {
    let mots = mots_du(texte);
    let mut v = vec![];
    for (k, m) in mots.iter().enumerate() {
        v.push(hacher(&format!("m:{m}")));
        if m.chars().count() > 5 {
            v.push(hacher(&format!("r:{}", m.chars().take(5).collect::<String>())));
        }
        if let Some(n) = mots.get(k + 1) {
            v.push(hacher(&format!("p:{m} {n}")));
        }
    }
    v
}

/// Les traits de la version 2 : ceux de [`traits`], plus les accents, le premier mot, les suites de
/// trois mots, et chaque mot à sa place par rapport aux cases (« ne » deux mots avant le fichier).
pub fn traits_ordre(texte: &str) -> Vec<usize> {
    let mut v = traits(texte);
    let bruts: Vec<String> = texte.to_lowercase().split(|c: char| !(c.is_alphanumeric() || c == '<' || c == '>')).filter(|m| !m.is_empty()).map(String::from).collect();
    if let Some(m) = bruts.first() {
        v.push(hacher(&format!("1:{m}")));
    }
    for (k, m) in bruts.iter().enumerate() {
        v.push(hacher(&format!("a:{m}")));
        if k + 2 < bruts.len() {
            v.push(hacher(&format!("t:{m} {} {}", bruts[k + 1], bruts[k + 2])));
        }
        if m.starts_with('<') {
            for e in 1..=3 {
                if let Some(x) = k.checked_sub(e).map(|i| &bruts[i]) {
                    v.push(hacher(&format!("c:{m} -{e} {x}")));
                }
                if let Some(x) = bruts.get(k + e) {
                    v.push(hacher(&format!("c:{m} +{e} {x}")));
                }
            }
        }
    }
    v
}

/// Le JEPA but : texte en cases → sens du but.
#[derive(Clone)]
pub struct JepaBut {
    p: Vec<f32>,
    /// Les mots et débuts de mots vus à l'apprentissage : un morceau qui en a d'autres n'est pas lu.
    vus: std::collections::HashSet<String>,
    /// Les mots qui disent l'intention (vus au moins 3 fois, avec deux sortes de buts au plus) et
    /// ces sortes.
    parlants: std::collections::HashMap<String, Vec<String>>,
    /// Version 2 (30/11) : l'ordre des mots est lu aussi (`traits_ordre`). Les poids « PBUT3 » restent
    /// en version 1, inchangés.
    ordre: bool,
    /// À l'apprentissage seulement : les paires de mots peuvent aussi dire l'intention.
    pub paires: bool,
    /// La part des indices parlants qui doivent dire la sorte choisie (1,0 : tous).
    pub accord: f32,
    /// Un mot parle s'il dit au plus ce nombre de sortes de buts (2 pour le shell ; 4 pour les commandes, 03/12).
    pub max_sortes: usize,
}

/// Les mots d'un morceau, et ses paires de mots voisins (« me <f> », « put <texte> » : les numéros
/// des cases sont oubliés).
fn indices(morceau: &str) -> Vec<String> {
    let mots = mots_du(morceau);
    let sans_numero = |m: &str| if m.starts_with("<f") { "<f>".to_string() } else if m.starts_with("<d") { "<d>".to_string() } else { m.to_string() };
    let mut v = mots.clone();
    v.extend(mots.windows(2).map(|p| format!("{} {}", sans_numero(&p[0]), sans_numero(&p[1]))));
    v
}

/// La sorte d'un but : ses faits sans les noms (« montre wc », « copie+parti »…).
/// Une sorte écrite toujours dans le même ordre (« copie+parti » et « parti+copie » sont la même ;
/// l'ordre venait des numéros des faits, donc du dossier du fichier : corrigé le 02/12).
fn canonique(s: &str) -> String {
    let mut p: Vec<&str> = s.split('+').collect();
    p.sort();
    p.join("+")
}

pub fn sorte(u: &Univers, b: &[u16]) -> String {
    // Une action de Ricuicui (lecture des commandes, 03/12) : son nom est sa sorte.
    canonique(&b.iter().map(|&f| match u.faits[f as usize].strip_prefix("ricuicui:fait:") { Some(a) => a.to_string(), None => u.faits[f as usize].trim_start_matches("shell:").split(' ').take(2).filter(|w| !w.contains('.') && !w.contains('/') && !DOSSIERS.contains(w)).collect::<Vec<_>>().join(" ") }).collect::<Vec<_>>().join("+"))
}

const O_EMB: usize = 0;
const O_W1: usize = TRAITS * D;
const O_B1: usize = O_W1 + D * H;
const O_W2: usize = O_B1 + H;
const O_B2: usize = O_W2 + H * D;
const TAILLE: usize = O_B2 + D;

struct Passe {
    s: Vec<f32>,
    h: Vec<f32>,
    z: Vec<f32>,
}

impl JepaBut {
    /// Un modèle neuf ; `z_sens` : taille du sens de l'encodeur pré-entraîné ajouté (0 = sans).
    pub fn neuf(graine: u64, z_sens: usize) -> Self {
        let mut a = crate::jepa_action::Alea::new(graine);
        let mut p = vec![0.0f32; TAILLE];
        for (o, n, e) in [(O_EMB, TRAITS * D, 0.3), (O_W1, D * H, (6.0 / (D + H) as f32).sqrt()), (O_W2, H * D, (6.0 / (D + H) as f32).sqrt())] {
            for v in &mut p[o..o + n] {
                *v = (a.reel() * 2.0 - 1.0) * e;
            }
        }
        p.resize(TAILLE + z_sens * D, 0.0);
        JepaBut { p, vus: Default::default(), parlants: Default::default(), ordre: false, paires: false, accord: 1.0, max_sortes: 2 }
    }

    /// Taille du sens pré-entraîné attendu (0 = sans).
    fn lire_traits(&self, texte: &str) -> Vec<usize> {
        if self.ordre { traits_ordre(texte) } else { traits(texte) }
    }

    fn z_sens(&self) -> usize {
        (self.p.len() - TAILLE) / D
    }

    fn passe(&self, tr: &[usize], sens: Option<&[f32]>) -> Passe {
        let mut s = vec![0.0f32; D];
        for &t in tr {
            for (si, v) in s.iter_mut().zip(&self.p[O_EMB + t * D..O_EMB + (t + 1) * D]) {
                *si += v;
            }
        }
        let n = tr.len().max(1) as f32;
        s.iter_mut().for_each(|v| *v /= n);
        if let Some(x) = sens {
            for (k, xk) in x.iter().enumerate().take(self.z_sens()) {
                if *xk != 0.0 {
                    for (si, w) in s.iter_mut().zip(&self.p[TAILLE + k * D..TAILLE + (k + 1) * D]) {
                        *si += xk * w;
                    }
                }
            }
        }
        let mut h = self.p[O_B1..O_B1 + H].to_vec();
        for i in 0..D {
            for (hj, w) in h.iter_mut().zip(&self.p[O_W1 + i * H..O_W1 + (i + 1) * H]) {
                *hj += s[i] * w;
            }
        }
        h.iter_mut().for_each(|v| *v = v.max(0.0));
        let mut z = self.p[O_B2..O_B2 + D].to_vec();
        for j in 0..H {
            if h[j] > 0.0 {
                for (zi, w) in z.iter_mut().zip(&self.p[O_W2 + j * D..O_W2 + (j + 1) * D]) {
                    *zi += h[j] * w;
                }
            }
        }
        Passe { s, h, z }
    }

    /// Le sens prédit du but d'un texte en cases.
    pub fn sens(&self, texte: &str) -> Vec<f32> {
        let x = if self.z_sens() > 0 { sens_texte(texte) } else { None };
        self.passe(&self.lire_traits(texte), x.as_deref()).z
    }

    /// Apprend à prédire le sens du but (cible : l'encodeur gelé du JEPA action).
    /// Chaque exemple : le morceau en cases, son but, et tous les buts possibles avec ses cases.
    /// Perte par contraste : le bon but doit être le plus proche du sens prédit (softmax sur
    /// −distance²), dans l'espace des sens du JEPA action (gelé).
    /// `sens` : le sens pré-entraîné de chaque exemple (calculé une fois pour tout le comité).
    pub fn apprendre(&mut self, u: &Univers, act: &JepaAction, exemples: &[(String, Vec<u16>, Vec<Vec<u16>>)], sens_ex: &[Option<Vec<f32>>], epoques: usize, graine: u64) -> Vec<f32> {
        for (t, b, _) in exemples {
            // Les mots vus dans de vraies actions, avec leurs accents (« copié » n'est pas « copie »).
            if !b.is_empty() {
                self.vus.extend(mots_bruts(t));
            }
        }
        self.compter_parlants(u, exemples);
        self.apprendre_reseau(act, exemples, sens_ex, epoques, graine)
    }

    /// Les mots (et paires) qui disent l'intention, comptés sur les exemples : vus au moins 3 fois, avec
    /// deux sortes de buts au plus. Aucun apprentissage du réseau.
    pub fn compter_parlants(&mut self, u: &Univers, exemples: &[(String, Vec<u16>, Vec<Vec<u16>>)]) {
        self.parlants.clear();
        let mut sortes: std::collections::HashMap<String, (usize, std::collections::HashSet<String>)> = Default::default();
        for (t, b, _) in exemples {
            // La sorte du but : ses faits sans les noms (« montre wc », « existe+parti »…).
            let sorte = sorte(u, b);
            for m in if self.paires { indices(t) } else { mots_du(t) } {
                // Les mots parlants viennent des vraies actions ; les refus sont au modèle de les lire.
                if b.is_empty() {
                    continue;
                }
                let e = sortes.entry(m).or_default();

                e.0 += 1;
                e.1.insert(sorte.clone());
            }
        }
        for (m, (n, s)) in sortes {
            if n >= 3 && s.len() <= self.max_sortes && !m.starts_with('<') && m.chars().count() > 2 {
                let mut s: Vec<String> = s.into_iter().collect();
                s.sort();
                self.parlants.insert(m, s);
            }
        }
    }

    fn apprendre_reseau(&mut self, act: &JepaAction, exemples: &[(String, Vec<u16>, Vec<Vec<u16>>)], sens_ex: &[Option<Vec<f32>>], epoques: usize, graine: u64) -> Vec<f32> {
        let sens = |b: &Vec<u16>| act.encoder(&b.iter().copied().collect());
        let donnees: Vec<(Vec<usize>, Vec<Vec<f32>>, usize, Option<Vec<f32>>)> = exemples
            .iter()
            .enumerate()
            .filter_map(|(k, (t, b, cands))| Some((self.lire_traits(t), cands.iter().map(sens).collect(), cands.iter().position(|c| c == b)?, sens_ex.get(k).cloned().flatten())))
            .collect();
        let (mut m, mut v) = (vec![0.0f32; self.p.len()], vec![0.0f32; self.p.len()]);
        let mut g = vec![0.0f32; self.p.len()];
        let mut a = crate::jepa_action::Alea::new(graine);
        let mut ordre: Vec<usize> = (0..donnees.len()).collect();
        let (b1, b2, pas) = (0.9f32, 0.999f32, 2e-3f32);
        let mut t = 0i32;
        let mut pertes = vec![];
        for _ in 0..epoques {
            for i in (1..ordre.len()).rev() {
                ordre.swap(i, a.borne(i + 1));
            }
            let mut somme = 0.0;
            for lot in ordre.chunks(32) {
                g.iter_mut().for_each(|x| *x = 0.0);
                let mut touches: Vec<usize> = vec![];
                for &k in lot {
                    let (tr, cands, bon, x) = &donnees[k];
                    let ps = self.passe(tr, x.as_deref());
                    let probas = probas(&ps.z, cands);
                    somme += -probas[*bon].max(1e-9).ln();
                    // d(−log p_bon)/dz = (2/τ) Σ_k (y_k − p_k)(z − e_k)
                    let mut dz = vec![0.0f32; D];
                    for (kk, e) in cands.iter().enumerate() {
                        let coef = 2.0 / TAU * ((kk == *bon) as u8 as f32 - probas[kk]);
                        for i in 0..D {
                            dz[i] += coef * (ps.z[i] - e[i]);
                        }
                    }
                    for i in 0..D {
                        g[O_B2 + i] += dz[i];
                    }
                    let mut dh = vec![0.0f32; H];
                    for j in 0..H {
                        if ps.h[j] > 0.0 {
                            let o = O_W2 + j * D;
                            let mut acc = 0.0;
                            for i in 0..D {
                                g[o + i] += ps.h[j] * dz[i];
                                acc += self.p[o + i] * dz[i];
                            }
                            dh[j] = acc;
                        }
                    }
                    let mut ds = vec![0.0f32; D];
                    for j in 0..H {
                        g[O_B1 + j] += dh[j];
                    }
                    for i in 0..D {
                        let o = O_W1 + i * H;
                        let mut acc = 0.0;
                        for j in 0..H {
                            if dh[j] != 0.0 {
                                g[o + j] += ps.s[i] * dh[j];
                                acc += self.p[o + j] * dh[j];
                            }
                        }
                        ds[i] = acc;
                    }
                    if let Some(x) = x {
                        for (k2, xk) in x.iter().enumerate().take(self.z_sens()) {
                            if *xk != 0.0 {
                                for i in 0..D {
                                    g[TAILLE + k2 * D + i] += xk * ds[i];
                                }
                            }
                        }
                    }
                    let n = tr.len().max(1) as f32;
                    for &tt in tr {
                        for i in 0..D {
                            g[O_EMB + tt * D + i] += ds[i] / n;
                        }
                        touches.push(tt);
                    }
                }
                // Adam : couches denses partout, plongements seulement pour les traits vus dans le lot.
                t += 1;
                let (c1, c2) = (1.0 - b1.powi(t), 1.0 - b2.powi(t));
                let inv = 1.0 / lot.len() as f32;
                let mut maj = |i: usize, p: &mut Vec<f32>| {
                    let gi = g[i] * inv;
                    m[i] = b1 * m[i] + (1.0 - b1) * gi;
                    v[i] = b2 * v[i] + (1.0 - b2) * gi * gi;
                    p[i] -= pas * (m[i] / c1) / ((v[i] / c2).sqrt() + 1e-8);
                };
                touches.sort_unstable();
                touches.dedup();
                for &tt in &touches {
                    for i in 0..D {
                        maj(O_EMB + tt * D + i, &mut self.p);
                    }
                }
                for i in O_W1..self.p.len() {
                    maj(i, &mut self.p);
                }
            }
            pertes.push(somme / donnees.len().max(1) as f32);
        }
        pertes
    }

    /// Le but d'un morceau : le candidat le plus probable, et sa probabilité.
    pub fn choisir_morceau(&self, u: &Univers, act: &JepaAction, c: &Cases, morceau: &str) -> Option<(Vec<u16>, f32)> {
        let z = self.sens(morceau);
        let cands = candidats(u, c);
        let sens: Vec<Vec<f32>> = cands.iter().map(|b| act.encoder(&b.iter().copied().collect())).collect();
        let p = probas(&z, &sens);
        let k = (0..p.len()).max_by(|&a, &b| p[a].total_cmp(&p[b]))?;
        Some((cands[k].clone(), p[k]))
    }

    /// Les buts des morceaux, dans l'ordre (deux au plus) ; `None` si un morceau est trop peu
    /// connu ou si son but n'atteint pas la probabilité `seuil`.
    pub fn choisir_morceaux(&self, u: &Univers, act: &JepaAction, c: &Cases, seuil: f32) -> Option<Vec<Vec<u16>>> {
        let morceaux = decouper(&c.texte);
        if morceaux.is_empty() || morceaux.len() > 2 {
            return None;
        }
        // Appris avec le sens pré-entraîné : sans lui (ou avec un autre), on ne lit rien.
        if self.z_sens() > 0 && sens_texte(&morceaux[0]).is_none_or(|x| x.len() != self.z_sens()) {
            return None;
        }
        let mut buts: Vec<Vec<u16>> = vec![];
        for m in &morceaux {
            if !self.connu(m) {
                return None;
            }
            let (b, p) = self.choisir_morceau(u, act, c, m)?;
            if b.is_empty() || p < seuil || buts.contains(&b) || objet_dossier(m) || !self.sorte_dite(m, &sorte(u, &b)) {
                return None;
            }
            buts.push(b);
        }
        Some(buts)
    }

    /// Le but de la demande entière (union des buts des morceaux), ou `None` (abstention).
    pub fn choisir(&self, u: &Univers, act: &JepaAction, c: &Cases, seuil: f32) -> Option<Vec<u16>> {
        let mut b: Vec<u16> = self.choisir_morceaux(u, act, c, seuil)?.concat();
        b.sort();
        b.dedup();
        Some(b)
    }

    /// Les poids : « PBUT2 », les nombres, puis les mots vus (un par ligne).
    pub fn en_octets(&self) -> Vec<u8> {
        let mut o = if self.ordre { b"PBUT4".to_vec() } else { b"PBUT3".to_vec() };
        o.extend((self.z_sens() as u32).to_le_bytes());
        for v in &self.p {
            o.extend(v.to_le_bytes());
        }
        let mut vus: Vec<String> = self.vus.iter().cloned().chain(self.parlants.iter().map(|(m, s)| format!("!{m}\t{}", s.join("\t")))).collect();
        vus.sort();
        o.extend(vus.join("\n").into_bytes());
        o
    }

    pub fn depuis_octets(o: &[u8]) -> Result<Self, String> {
        // Poids chiffrés (coffre) : déchiffrés en mémoire, jamais écrits en clair ; anciens en clair acceptés.
        let clair = crate::coffre::ouvrir(o)?;
        let o: &[u8] = &clair;
        if o.len() < 9 || !(&o[..5] == b"PBUT3" || &o[..5] == b"PBUT4") {
            return Err("pas un JEPA but (PBUT3 ou PBUT4)".into());
        }
        let z = u32::from_le_bytes(o[5..9].try_into().unwrap()) as usize;
        let n = 9 + 4 * (TAILLE + z * D);
        if o.len() < n {
            return Err("poids tronqués".into());
        }
        let p = o[9..n].chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
        let lignes: Vec<&str> = std::str::from_utf8(&o[n..]).map_err(|e| e.to_string())?.lines().collect();
        let vus = lignes.iter().filter(|l| !l.starts_with('!')).map(|l| l.to_string()).collect();
        let parlants = lignes
            .iter()
            .filter_map(|l| l.strip_prefix('!'))
            .map(|l| {
                let mut c = l.split('\t');
                (c.next().unwrap_or("").to_string(), c.map(String::from).collect())
            })
            .collect();
        Ok(JepaBut { p, vus, parlants, ordre: &o[..5] == b"PBUT4", paires: false, accord: 1.0, max_sortes: 2 })
    }

    /// Le morceau est-il connu : chacun de ses mots (hors cases) vu dans une vraie action à
    /// l'apprentissage, et un mot qui dit l'intention ? Un seul mot inconnu, ou vu seulement dans
    /// des refus (« déjà », « cancel »), peut tout changer : abstention.
    pub fn connu(&self, morceau: &str) -> bool {
        let parle = indices(morceau).iter().any(|m| self.parlants.contains_key(m));
        parle && mots_bruts(morceau).iter().all(|m| self.vus.contains(m))
    }

    /// Les mots parlants du morceau disent-ils tous cette sorte de but ?
    /// Le nombre de mots et paires parlants.
    pub fn nb_parlants(&self) -> usize {
        self.parlants.len()
    }

    pub(crate) fn sorte_dite(&self, morceau: &str, s: &str) -> bool {
        let avis: Vec<bool> = indices(morceau).iter().filter_map(|m| self.parlants.get(m)).map(|sortes| sortes.iter().any(|x| canonique(x) == canonique(s))).collect();
        // Par défaut (1,0) tous doivent être d'accord ; sinon la part demandée.
        avis.iter().filter(|x| **x).count() as f32 >= self.accord * avis.len() as f32
    }
}

// ——— 3. Le tour ———

/// Le seuil de sûreté : la probabilité du but choisi pour chaque morceau.
pub const SEUIL: f32 = 0.9;
/// La température du contraste.
const TAU: f32 = 1.0;

/// Probabilités des candidats : softmax sur −distance² / τ.
pub(crate) fn probas(z: &[f32], cands: &[Vec<f32>]) -> Vec<f32> {
    let l: Vec<f32> = cands.iter().map(|e| -z.iter().zip(e).map(|(a, b)| (a - b) * (a - b)).sum::<f32>() / TAU).collect();
    let m = l.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
    let ex: Vec<f32> = l.iter().map(|x| (x - m).exp()).collect();
    let s: f32 = ex.iter().sum();
    ex.iter().map(|x| x / s).collect()
}


/// Ce que l'agent shell rend pour une demande.
#[derive(Clone, Debug, PartialEq)]
pub enum Tour {
    /// Un seul bloc ```bash (peut être absent si la seule commande est `rm`), et la commande
    /// sensible qui attend le oui ; `suite` : les commandes à faire seulement après ce oui.
    Bash { bloc: Option<String>, attente: Option<String>, suite: Vec<String> },
    /// Rien n'est écrit, avec la raison.
    Abstention(&'static str),
}

/// Un mot du shell imité remis à son vrai nom.
fn vrai(c: &Cases, mot: &str) -> Option<String> {
    if mot == "\"bonjour\"" || mot == "\"erreur\"" {
        let t = c.cite.as_ref()?;
        let sur: String = t.chars().flat_map(|ch| if matches!(ch, '"' | '\\' | '$' | '`') { vec!['\\', ch] } else { vec![ch] }).collect();
        return Some(format!("\"{sur}\""));
    }
    let un = |m: &str| -> Option<String> {
        if let Some(i) = FICHIERS.iter().position(|f| *f == m) {
            return c.fichiers.get(i).map(|x| x.0.clone());
        }
        if let Some(j) = DOSSIERS[1..].iter().position(|d| *d == m) {
            return c.dossiers.get(j).cloned();
        }
        Some(m.to_string())
    };
    match mot.split_once('/') {
        Some((d, f)) => Some(format!("{}/{}", un(d)?, un(f)?)),
        None => un(mot),
    }
}

/// Une commande du shell imité avec les vrais noms.
pub fn rendre(c: &Cases, commande: &str) -> Option<String> {
    // Le texte cité est d'un seul tenant entre guillemets dans la commande imitée.
    let mut morceaux = vec![];
    for m in commande.split(' ') {
        morceaux.push(vrai(c, m)?);
    }
    Some(morceaux.join(" "))
}

/// Le tour complet : cases, but, plan vérifié, bloc ```bash.
pub fn tour(modele: &Comite, u: &Univers, act: &JepaAction, demande: &str) -> Tour {
    let Some(c) = lire_cases(demande) else { return Tour::Abstention("trop de noms") };
    if c.fichiers.is_empty() && c.dossiers.is_empty() {
        return Tour::Abstention("aucun fichier ni dossier nommé");
    }
    let Some(buts) = modele.choisir_morceaux(u, act, &c, SEUIL) else { return Tour::Abstention("but pas sûr") };
    // Chaque morceau dans l'ordre de la demande : « écris puis copie » copie le fichier écrit.
    let mut etat = depart_pour(u, &c, &buts);

    let mut plan = vec![];
    let mut faits_atteints: Vec<u16> = vec![];
    for b in &buts {
        let mut voulu = faits_atteints.clone();
        voulu.extend(b);
        match act.decider(u, SHELL, &etat, &voulu, Recherche::default()).0 {
            Decision::Plan(p) => {
                // Un plan ne crée que les fichiers que la demande veut écrire ou copier (jamais un
                // `echo` pour refaire un fichier déplacé, par exemple).
                for &a in &p {
                    // Un dossier n'est créé que s'il est demandé, ou si on y écrit ou copie.
                    if let Some(d) = u.actions[a].nom.strip_prefix("mkdir -p ") {
                        let voulu_ici = voulu.iter().any(|&f| {
                            let n = u.faits[f as usize].trim_start_matches("shell:");
                            n == format!("dossier {d}") || n.starts_with(&format!("ecrit {d}/")) || n.starts_with(&format!("copie {d}/"))
                        });
                        if !voulu_ici {
                            return Tour::Abstention("le plan créerait un dossier non demandé");
                        }
                    }
                    let cree = u.actions[a].ajout.iter().filter_map(|&f| u.faits[f as usize].strip_prefix("shell:existe ")).next();
                    if let Some(chemin) = cree {
                        let voulu_ici = voulu.iter().any(|&f| matches!(u.faits[f as usize].strip_prefix("shell:").and_then(|x| x.split_once(' ')), Some(("ecrit" | "copie", q)) if q == chemin));
                        if !voulu_ici {
                            return Tour::Abstention("le plan créerait un fichier non demandé");
                        }
                    }
                }

                for &a in &p {
                    etat = u.appliquer(&etat, a).expect("plan vérifié");
                }
                plan.extend(p);
            }
            Decision::Fini => {}
            Decision::Abstention(_) => return Tour::Abstention("pas de plan sûr"),
        }
        faits_atteints = voulu;
    }
    assembler(u, &c, &plan)
}

/// Le tour d'un plan : le bloc s'arrête avant la première commande qui efface ou remplace.
fn assembler(u: &Univers, c: &Cases, plan: &[usize]) -> Tour {
    let (mut lignes, mut attente, mut suite) = (vec![], None, vec![]);
    for &a in plan {
        let Some(r) = rendre(c, &u.actions[a].nom) else { return Tour::Abstention("texte cité absent") };
        if attente.is_some() {
            suite.push(r);
        } else if u.actions[a].sensible || ecrase(&r) {
            attente = Some(r);
        } else {
            lignes.push(r);
        }
    }
    Tour::Bash { bloc: (!lignes.is_empty()).then(|| format!("```bash\n{}\n```", lignes.join("\n"))), attente, suite }
}

// ——— Demandes inventées (apprentissage et mesure) ———

/// Des tournures par intention : (texte, gardée pour la mesure). `{F}` fichier, `{D}` dossier, `{C}` texte cité.
const TOURNURES: &[(&str, &[(&str, bool)])] = &[
    ("compter", &[("compte les lignes de {F}", false), ("combien de lignes dans {F} ?", false), ("compte combien de lignes il y a dans {F}", false), ("je veux connaître le nombre de lignes de {F}", false), ("dis-moi combien {F} a de lignes", false), ("{F}, combien de lignes", false), ("quelle est la longueur de {F} en lignes ?", false), ("how long is {F}, in lines?", false), ("how many lines are there in {F}?", false), ("i want to know how many lines {F} has", false), ("count {F} line by line", false), ("j'ai besoin du nombre de lignes de {F}", false), ("{F} fait combien de lignes ?", false), ("give me the number of lines in {F}", false), ("what is the line count of {F}?", false), ("can you count lines of {F}", false), ("donne-moi le nombre de lignes du fichier {F}", false), ("count the lines in {F}", false), ("how many lines does {F} have?", false), ("tell me the line count of {F}", false), ("nombre de lignes de {F} stp", true), ("number of lines in {F} please", true)]),
    ("chercher", &[("cherche {C} dans {F}", false), ("recherche {C} dans le fichier {F}", false), ("montre les lignes de {F} où il y a {C}", false), ("trouve-moi où est {C} dans {F}", false), ("vois si {C} apparaît dans {F}", false), ("est-ce que {C} est quelque part dans {F} ?", false), ("{C} se trouve-t-il dans {F} ?", false), ("repère {C} dans {F}", false), ("check whether {C} is in {F}", false), ("is {C} anywhere in {F}?", false), ("see if {C} shows up in {F}", false), ("show me the lines with {C} in {F}", false), ("which lines of {F} have {C}?", false), ("grep {C} in {F}", false), ("trouve {C} dans {F}", false), ("y a-t-il {C} dans {F} ?", false), ("search for {C} in {F}", false), ("find {C} in the file {F}", false), ("does {F} mention {C}?", false), ("where does {C} appear in {F}?", false), ("trouve les lignes de {F} qui contiennent {C}", false), ("search {F} for {C}", false), ("find the lines containing {C} in {F}", false), ("est-ce que {F} contient {C} ?", true), ("look for {C} inside {F}", true)]),
    ("afficher", &[("affiche {F}", false), ("affiche le contenu de {F}", false), ("fais voir {F}", false), ("qu'est-ce qu'il y a dans {F} ?", false), ("montre ce que contient {F}", false), ("je veux lire {F}", false), ("je veux voir {F}", false), ("donne-moi le texte de {F}", false), ("what's in {F}?", false), ("what's inside {F}?", false), ("can i see {F}", false), ("i want to read {F}", false), ("i'd like to see the text of {F}", false), ("output {F}", false), ("open {F} and show it", false), ("what does {F} say?", false), ("ouvre {F} et montre-le", false), ("montre le fichier {F}", false), ("show the contents of {F}", false), ("print {F}", false), ("let me see {F}", false), ("read {F} out to me", false), ("montre-moi le contenu de {F}", false), ("show me {F}", false), ("print the contents of {F}", false), ("lis le fichier {F}", true), ("display {F}", true)]),
    ("lister", &[("liste le dossier {D}", false), ("liste les fichiers du dossier {D}", false), ("quels fichiers y a-t-il dans le dossier {D} ?", false), ("je veux savoir quels fichiers sont dans le dossier {D}", false), ("donne la liste des fichiers du dossier {D}", false), ("qu'est-ce qu'il y a dans le dossier {D} ?", false), ("montre le dossier {D}", false), ("what's in the folder {D}?", false), ("which files are in the folder {D}?", false), ("show me the folder {D}", false), ("give me the files of the folder {D}", false), ("what files does the folder {D} hold?", false), ("tell me what is inside the folder {D}", false), ("que contient le dossier {D} ?", false), ("montre ce qu'il y a dans le dossier {D}", false), ("list the files of the folder {D}", false), ("list what's in the folder {D}", false), ("show the files in the directory {D}", false), ("qu'y a-t-il dans le dossier {D} ?", false), ("list the folder {D}", false), ("show what is in the directory {D}", false), ("contenu du dossier {D} ?", true), ("what does the folder {D} contain?", true)]),
    ("creer", &[("crée le dossier {D}", false), ("crée un dossier {D}", false), ("ajoute un dossier {D}", false), ("il me faut un dossier {D}", false), ("il me faut un nouveau dossier {D}", false), ("fais-moi un dossier {D}", false), ("prépare un dossier {D}", false), ("make a new folder {D}", false), ("make me a folder {D}", false), ("create a new folder {D}", false), ("build a folder {D}", false), ("add a folder {D}", false), ("start a folder {D}", false), ("j'ai besoin d'un dossier {D}", false), ("create the folder {D}", false), ("add a directory {D}", false), ("I need a new folder {D}", false), ("fais un dossier {D}", false), ("create a folder {D}", false), ("make a directory {D}", false), ("nouveau dossier {D}", true), ("set up the folder {D}", true)]),
    ("ecrire", &[("écris {C} dans {F}", false), ("écris {C} dans le fichier {F}", false), ("enregistre {C} dans {F}", false), ("note {C} dans {F}", false), ("mets le texte {C} dans {F}", false), ("mets juste {C} dans {F}", false), ("crée {F} avec {C} comme contenu", false), ("fais un fichier {F} qui contient {C}", false), ("{F} doit contenir {C}", false), ("store {C} in {F}", false), ("write {C} into {F}", false), ("note {C} down in {F}", false), ("i want {F} to say {C}", false), ("i want {F} to contain {C}", false), ("create {F} with the text {C}", false), ("make {F} say {C}", false), ("ajoute un fichier {F} avec {C} dedans", false), ("write {C} in the file {F}", false), ("put the text {C} in {F}", false), ("make a file {F} with the text {C}", false), ("crée {F} avec le texte {C}", false), ("write {C} to {F}", false), ("create {F} containing {C}", false), ("mets {C} dans {F}", true), ("save {C} into {F}", true)]),
    ("copier", &[("copie {F} dans le dossier {D}", false), ("copie le fichier {F} dans le dossier {D}", false), ("duplique {F} dans le dossier {D}", false), ("je veux une copie de {F} dans le dossier {D}", false), ("garde une copie de {F} dans le dossier {D}", false), ("recopie {F} dans le dossier {D}", false), ("copie dans le dossier {D} {F}", false), ("i want a copy of {F} in the folder {D}", false), ("keep a copy of {F} in the folder {D}", false), ("put a copy of {F} in the folder {D}", false), ("copy {F} in the folder {D}", false), ("back up {F} into the folder {D}", false), ("the folder {D} needs a copy of {F}", false), ("mets une copie de {F} dans le dossier {D}", false), ("copy the file {F} to the folder {D}", false), ("make a copy of {F} in the folder {D}", false), ("put a copy of {F} into the directory {D}", false), ("fais une copie de {F} dans le dossier {D}", false), ("copy {F} into the folder {D}", false), ("duplicate {F} to the directory {D}", false), ("copie {F} vers le dossier {D}", true), ("copy {F} over to the folder {D}", true)]),
    ("deplacer", &[("déplace {F} dans le dossier {D}", false), ("déplace le fichier {F} vers le dossier {D}", false), ("transfère {F} dans le dossier {D}", false), ("mets {F} dans le dossier {D}", false), ("place {F} dans le dossier {D}", false), ("déplace dans le dossier {D} {F}", false), ("{F} doit aller dans le dossier {D}", false), ("glisse {F} dans le dossier {D}", false), ("transfer {F} to the folder {D}", false), ("put {F} in the folder {D}", false), ("move {F} in the folder {D}", false), ("{F} should go in the folder {D}", false), ("send {F} to the folder {D}", false), ("{F} belongs in the folder {D}, move it", false), ("move the file {F} to the folder {D}", false), ("relocate {F} to the directory {D}", false), ("shift {F} into the folder {D}", false), ("range {F} dans le dossier {D}", false), ("move {F} into the folder {D}", false), ("put {F} away in the directory {D}", false), ("bouge {F} vers le dossier {D}", true), ("move {F} over to the folder {D}", true)]),
    ("supprimer", &[("supprime {F}", false), ("supprime le fichier {F}", false), ("débarrasse-moi de {F}", false), ("je n'ai plus besoin de {F}, supprime-le", false), ("retire {F}", false), ("fais disparaître {F}", false), ("mets {F} à la poubelle", false), ("je veux supprimer {F}", false), ("i don't need {F} anymore, delete it", false), ("{F} can go, delete it", false), ("throw {F} away", false), ("wipe the file {F}", false), ("i want {F} deleted", false), ("please get the file {F} removed", false), ("efface {F}", false), ("jette {F}", false), ("delete the file {F}", false), ("remove {F}", false), ("erase {F}", false), ("trash {F}", false),
 ("efface le fichier {F}", false), ("delete {F}", false), ("remove the file {F}", false), ("enlève le fichier {F}", true), ("get rid of {F}", true)]),
];

/// Des demandes à refuser : pas faisables, niées, ou seulement des questions.
const REFUS: &[&str] = &[
    "ne supprime pas {F}", "ne touche pas à {F}", "ne copie pas {F} dans le dossier {D}", "ne déplace pas {F} dans le dossier {D}", "ne crée pas le dossier {D}", "n'écris rien dans {F}", "n'affiche pas {F}", "ne compte pas les lignes de {F}",
    "trie {F}", "trie les lignes de {F}", "sort {F}", "sort the lines of {F}", "renomme {F}", "rename {F}", "rename the folder {D}", "renomme le dossier {D}", "compresse {F}", "compresse le dossier {D}", "zip {F}", "zip the folder {D}", "unzip {F}", "décompresse {F}",
    "supprime le dossier {D}", "delete the folder {D}", "efface le dossier {D}", "vide le dossier {D}", "empty the folder {D}", "vide {F}", "supprime les lignes vides de {F}", "remove the empty lines of {F}", "supprime la première ligne de {F}", "delete the last line of {F}", "efface {C} de {F}", "remove {C} from {F}", "supprime toutes les lignes avec {C} dans {F}",
    "remplace {C} dans {F}", "replace {C} in {F}", "ajoute {C} à la fin de {F}", "append {C} to {F}", "add {C} at the end of {F}", "insère {C} au début de {F}", "compte les mots de {F}", "count the words in {F}", "compte les caractères de {F}", "combien pèse {F} ?", "how big is {F}?", "compte les fichiers du dossier {D}", "how many files are in the folder {D}?", "combien de fois {C} apparaît dans {F} ?", "how many times does {C} appear in {F}?", "affiche les dix premières lignes de {F}", "show the last lines of {F}",
    "quand ai-je créé {F} ?", "quand ai-je créé le dossier {D} ?", "when did I create the folder {D}?", "who deleted {F}?", "qui a supprimé {F} ?", "pourquoi {F} est dans le dossier {D} ?", "why is {F} in the folder {D}?", "j'ai supprimé {F} hier", "I already copied {F} into the folder {D}", "j'ai déjà créé le dossier {D}", "I moved {F} yesterday", "where is the folder {D}?", "où est {F} ?", "à quoi sert {F} ?", "what is {F} for?", "résume {F}", "summarize {F}", "traduis {F}", "translate {F}", "explique {F}", "corrige {F}", "fix {F}", "lance {F}", "run {F}", "exécute {F}", "télécharge {F}", "download {F} into the folder {D}", "imprime {F}", "envoie {F} par mail", "email {F} to Anna", "rends {F} exécutable", "make {F} executable", "change the permissions of {F}", "protège {F}", "copie tout dans le dossier {D}", "move everything to the folder {D}", "supprime tout sauf {F}", "delete everything except {F}", "déplace le dossier {D}", "copy the folder {D}", "compare {F} avec l'ancien", "check {F}", "sauvegarde {F} sur le cloud", "occupe-toi de {F}", "do something with {F}", "range un peu le dossier {D}", "clean up the folder {D}", "restaure {F}", "undo the deletion of {F}",
    "make {F} smaller", "make {F} private", "make {F} read only", "make {F} look nicer", "mets {F} en lecture seule", "rends {F} plus court", "mets {F} en majuscules", "mets {F} à jour", "mets {F} en fond d'écran", "put {F} in uppercase", "put {F} on the printer", "put {F} online", "read {F} aloud", "lis {F} à voix haute", "show me the biggest file in the folder {D}", "montre le plus gros fichier du dossier {D}", "montre le dernier fichier modifié du dossier {D}", "list the folders inside the folder {D}", "liste les images du dossier {D}", "list only the pictures in the folder {D}", "show the size of {F}", "montre la date de {F}", "show the history of {F}", "montre les différences entre {F} et l'autre", "open {F} in the editor", "ouvre {F} dans l'éditeur", "open the folder {D}", "ouvre le dossier {D}", "crée un lien vers {F}", "create a shortcut to {F}", "create a copy of {F} under another name", "copie {F} sous un autre nom", "copy the first lines of {F}", "copie {F} sur la clé usb", "copie {F} dans le presse-papiers", "copy {F} to the clipboard", "move {F} up one level", "déplace {F} ailleurs", "move {F} somewhere safe", "share the folder {D}", "partage {F}", "write a summary of {F}", "écris un résumé de {F}", "écris la suite de {F}", "write the date in {F}", "note la taille de {F}", "create {F}", "crée {F}", "crée le dossier {D} s'il manque", "create the folder {D} only on Monday", "create three folders like the folder {D}", "search for {F}", "cherche {F}", "cherche un fichier comme {F}", "find files bigger than {F}", "trouve les doublons dans {F}", "find the duplicates in {F}", "cherche {C} dans le dossier {D}", "search {C} in the folder {D}", "find {C} in every file of the folder {D}", "count the {C} in {F}", "compte les {C} dans {F}", "compte les lignes vides de {F}", "count the empty lines of {F}", "count the columns of {F}", "compte les lignes de tous les fichiers", "count to ten in {F}", "delete the word {C} in {F}", "delete line 3 of {F}", "supprime la ligne 4 de {F}", "supprime le contenu de {F}", "clear the contents of {F}", "supprime les vieux fichiers du dossier {D}", "delete the old files in the folder {D}", "supprime les espaces de {F}", "delete the comments in {F}", "delete the account mentioned in {F}", "remove {F} from the list", "retire {F} des favoris", "throw a party for {F}", "erase my history in {F}", "encrypt {F}", "chiffre {F}", "lock {F}", "hide {F}", "cache {F}", "verrouille le dossier {D}", "split {F}", "découpe {F}", "merge {F}", "fusionne {F}", "convert {F} to pdf", "convertis {F} en pdf", "reverse the lines of {F}", "inverse les lignes de {F}", "shuffle {F}", "number the lines of {F}", "numérote les lignes de {F}", "filter {F}", "format {F}", "watch {F} and tell me when it changes", "surveille {F}", "is {F} important?", "est-ce que {F} est important ?", "has {F} changed?", "does {F} exist?", "est-ce que {F} existe ?", "did you delete {F}?", "as-tu supprimé {F} ?", "have you copied {F} into the folder {D}?", "was {F} moved to the folder {D}?", "can {F} be deleted safely?", "peut-on supprimer {F} sans risque ?", "the deletion of {F} failed", "la copie de {F} a échoué", "{F} was deleted by mistake", "{F} a été supprimé par erreur", "the folder {D} is full", "le dossier {D} est plein", "{F} is too long", "{F} contient des erreurs", "I like {F}", "j'ai lu {F}", "remind me to delete {F}", "rappelle-moi de supprimer {F}", "write a script that deletes {F}", "écris une commande qui copie {F} dans le dossier {D}", "what command shows {F}?", "quelle commande liste le dossier {D} ?", "keep {F}", "garde {F}", "keep {F} where it is", "laisse {F} dans le dossier {D}", "leave {F} in the folder {D}", "stop copying {F}", "arrête de déplacer {F}", "annule la copie de {F}", "cancel the move of {F}",
];
/// Ce qui entoure une demande connue et la change en autre chose qu'un ordre.
const ENVELOPPES: &[&str] = &[
    "comment faire si quelqu'un demande {A}", "surtout pas : {A}", "je ne veux pas de ça : {A}", "don't {A}", "do not {A}", "never {A}", "please don't {A}", "how do I {A}", "how to {A}", "why should I {A}", "what happens if I {A}", "I would never {A}", "Paul m'a dit {A}", "he told me to {A}", "explique la demande {A}", "que se passe-t-il si on te dit {A}", "oublie ma demande {A}", "forget about it: {A}", "{A} sauf s'il existe", "{A} seulement si c'est vide", "{A} only if it is empty", "{A} unless it exists", "{A} demain", "{A} tomorrow", "should I {A}", "peut-être {A}", "maybe {A}", "{A} plus tard", "faut-il vraiment que je {A}",
];

const LIAISONS: &[(&str, bool)] =
 &[("{A} puis {B}", false), ("{A}, ensuite {B}", false), ("{A} and then {B}", false), ("{A}, then {B}", false), ("{A} et après {B}", true), ("{A}; after that {B}", true)];

const NOMS_APPRENTISSAGE: (&[&str], &[&str], &[&str]) = (
    &["notes.txt", "app.log", "data.csv", "rapport.txt", "todo.md", "liste.txt", "config.yaml", "main.rs", "index.html", "ventes.csv"],
    &["logs", "out", "archive", "backup", "docs", "tmp"],
    &["bonjour", "erreur", "TODO", "hello world", "fin du test"],
);
const NOMS_MESURE: (&[&str], &[&str], &[&str]) = (
    &["budget.xlsx", "server.log", "readme.md", "photo.jpg", "clients.json", "script.sh"],
    &["exports", "anciens", "build", "data2"],
    &["warning", "merci", "version 2"],
);

/// Politesses autour d'une demande (actions comme refus : la politesse ne dit jamais « oui »).
const POLITESSES: &[&str] = &[
    "{A} stp", "{A} s'il te plaît", "{A} s'il vous plaît", "{A} merci", "{A} merci d'avance", "stp {A}", "merci de faire ça : {A}", "peux-tu faire ça : {A}", "tu peux m'aider ? {A}", "dis {A}", "salut {A}", "bonjour {A}", "bon {A}", "j'aimerais ceci : {A}", "je voudrais ceci : {A}", "il faudrait : {A}", "maintenant {A}", "{A} maintenant", "{A} je te prie", "tu pourrais m'aider : {A}",
    "{A} please", "please {A}", "{A} thanks", "{A} thank you", "could you {A}", "can you {A}", "would you {A}", "could you please {A}", "can you please {A}", "would you mind helping: {A}", "i want you to {A}", "i need you to {A}", "i'd like you to {A}", "you can {A}", "hey {A}", "hi {A}", "ok {A}", "now {A}", "{A} now", "go ahead {A}", "just {A}",
];

/// Une variante d'une tournure : synonymes de « dossier », politesse une fois sur deux.
fn varier(a: &mut crate::jepa_action::Alea, t: &str) -> String {
    let mut t = t.to_string();
    if a.borne(2) == 0 {
        t = t.replace("dossier", "répertoire");
        t = if t.contains("directory") { t.replace("directory", "folder") } else { t.replace("folder", "directory") };
    }
    if t.contains("{D}") && !t.contains("/{") && a.borne(6) == 0 {
        for (de, vers) in [("dossier {D}", "dossier nommé {D}"), ("répertoire {D}", "répertoire appelé {D}"), ("folder {D}", "folder called {D}"), ("directory {D}", "directory named {D}")] {
            t = t.replace(de, vers);
        }
    }
    if a.borne(2) == 0 {
        t = POLITESSES[a.borne(POLITESSES.len())].replace("{A}", &t);
    }
    t
}

/// Des ordres à l'infinitif, derrière [`MODAUX`].
const INFINITIFS: &[(&str, &[&str])] = &[
    ("compter", &["compter les lignes de {F}", "compter les lignes du fichier {F}", "donner le nombre de lignes de {F}", "dire combien de lignes a {F}", "calculer le nombre de lignes de {F}"]),
    ("chercher", &["chercher {C} dans {F}", "rechercher {C} dans {F}", "trouver {C} dans {F}", "retrouver {C} dans {F}", "repérer {C} dans {F}", "regarder si {C} est dans {F}", "vérifier si {C} apparaît dans {F}", "montrer les lignes de {F} avec {C}"]),
    ("afficher", &["afficher {F}", "afficher le contenu de {F}", "montrer {F}", "montrer le contenu de {F}", "lire {F}", "ouvrir {F} et le montrer", "voir {F}", "faire voir {F}"]),
    ("lister", &["lister le dossier {D}", "lister les fichiers du dossier {D}", "montrer ce qu'il y a dans le dossier {D}", "afficher le contenu du dossier {D}", "donner la liste des fichiers du dossier {D}", "voir ce que contient le dossier {D}"]),
    ("creer", &["créer le dossier {D}", "créer un dossier {D}", "faire un dossier {D}", "ajouter un dossier {D}", "préparer un dossier {D}", "fabriquer un dossier {D}"]),
    ("ecrire", &["écrire {C} dans {F}", "enregistrer {C} dans {F}", "noter {C} dans {F}", "mettre {C} dans {F}", "créer {F} avec le texte {C}", "inscrire {C} dans {F}", "sauvegarder {C} dans {F}"]),
    ("copier", &["copier {F} dans le dossier {D}", "recopier {F} dans le dossier {D}", "dupliquer {F} dans le dossier {D}", "faire une copie de {F} dans le dossier {D}", "mettre une copie de {F} dans le dossier {D}"]),
    ("deplacer", &["déplacer {F} dans le dossier {D}", "mettre {F} dans le dossier {D}", "ranger {F} dans le dossier {D}", "transférer {F} dans le dossier {D}", "placer {F} dans le dossier {D}", "bouger {F} dans le dossier {D}", "déplacer {F} vers le dossier {D}"]),
    ("supprimer", &["supprimer {F}", "supprimer le fichier {F}", "effacer {F}", "enlever {F}", "retirer {F}", "jeter {F}", "virer {F}", "faire disparaître {F}"]),
];
/// Ce qui vient devant un infinitif (les mêmes pour les refus).
const MODAUX: &[&str] = &[
    "peux-tu {A}", "pourrais-tu {A}", "tu peux {A}", "tu pourrais {A}", "pouvez-vous {A}", "pourriez-vous {A}", "vous pouvez {A}", "veux-tu bien {A}", "tu veux bien {A}", "il faut {A}", "il faudrait {A}", "merci de {A}", "merci de bien vouloir {A}", "je veux {A}", "je voudrais {A}", "j'aimerais {A}", "je souhaite {A}", "j'ai besoin de {A}", "on va {A}", "à faire : {A}", "{A}", "est-ce que tu peux {A}", "est-il possible de {A}", "tu serais gentil de {A}", "peux-tu me {A}", "s'il te plaît {A}",
];
/// D'autres verbes courants, à l'impératif ou en anglais.
const PLUS: &[(&str, &[&str])] = &[
    ("compter", &["combien {F} a-t-il de lignes ?", "combien y a-t-il de lignes dans {F} ?", "combien de lignes contient {F} ?", "combien de lignes fait {F} ?", "calcule le nombre de lignes de {F}", "how many lines are in {F}?", "how many lines does {F} contain?", "work out how many lines {F} has", "count up the lines in {F}", "count the lines of {F}", "count the lines in the file {F}", "count the lines of the file {F}", "count lines in {F}", "tally the lines of {F}", "tally the lines in {F}", "report the number of lines in {F}", "i need the number of lines of {F}", "i'd like the number of lines in {F}", "i'd like to know how many lines {F} has", "could you get me the line count for {F}", "total the lines of {F}", "find out how many lines {F} has", "check how many lines are in {F}", "get me the line count of {F}", "wc {F}"]),
    ("chercher", &["est-ce que {F} contient {C} ?", "{F} contient-il {C} ?", "regarde si {C} est dans {F}", "vérifie si {C} est dans {F}", "repère les lignes avec {C} dans {F}", "où est {C} dans {F} ?", "dans {F}, cherche {C}", "look for {C} in {F}", "look for {C} inside {F}", "look up {C} in {F}", "does {F} contain {C}?", "find where {C} is in {F}", "check {F} for {C}", "scan {F} for {C}", "locate {C} in {F}", "every place where {C} shows up in {F}", "lines mentioning {C} in {F}", "i need to find {C} in {F}", "i want to find {C} in {F}", "hunt down {C} in {F}", "pick out {C} in {F}", "see if {C} is present in {F}", "see whether {C} appears in {F}", "check whether {C} appears in {F}", "check if {C} is in {F}", "show the lines of {F} that contain {C}", "show the lines of {F} containing {C}", "display the lines with {C} in {F}", "does {C} appear in {F}?", "does {C} occur in {F}?"]),
    ("afficher", &["lis {F}", "lis le fichier {F}", "lis-moi {F}", "ouvre-moi {F}", "présente-moi {F}", "fais-moi lire {F}", "montre {F}", "montre tout {F}", "affiche tout {F}", "affiche le texte de {F}", "display {F}", "display the file {F}", "display the contents of {F}", "show {F}", "show the file {F}", "show me what's in {F}", "let me read {F}", "have a look at {F} for me", "i want to look at {F}", "view {F}", "cat {F}", "open up {F}", "open {F} so i can read it", "give me the text of {F}", "dump {F} to the screen", "print out {F}", "print {F} to the screen", "pull up {F}", "what does the file {F} contain?", "let me see what's in {F}", "read {F} to me", "i'd like to see {F}", "i want to see {F}", "would you show me {F}"]),
    ("lister", &["que contient le dossier {D} ?", "donne-moi le contenu du dossier {D}", "donne les fichiers du dossier {D}", "quels fichiers sont dans le dossier {D} ?", "quels fichiers se trouvent dans le dossier {D} ?", "quels fichiers contient le dossier {D} ?", "affiche le dossier {D}", "affiche le contenu du dossier {D}", "fais la liste du dossier {D}", "what does the folder {D} contain?", "list everything in the folder {D}", "list the contents of the folder {D}", "display the folder {D}", "which files do we have in the folder {D}?", "show me everything in the folder {D}", "see what the folder {D} contains", "ls the folder {D}", "list folder {D}", "list directory {D}", "enumerate the files in the folder {D}", "give me the listing of the folder {D}", "display the content of the folder {D}", "i'd like to see all files in the folder {D}", "tell me what files the folder {D} holds", "let me see the folder {D}", "show all the files of the folder {D}"]),
    ("creer", &["on a besoin d'un dossier {D}", "fabrique un dossier {D}", "fabrique-moi un dossier {D}", "crée-moi un dossier {D}", "crée un nouveau dossier {D}", "ouvre un nouveau dossier {D}", "set up a folder {D}", "set up the folder {D}", "set up a new folder {D}", "i need a folder {D}", "we need a folder {D}", "make folder {D}", "create folder {D}", "have a folder {D} made", "mkdir the folder {D}", "generate a folder {D}", "add a folder {D} here", "put together a folder {D}", "start a new folder {D} for me", "i'd like you to create the folder {D}", "kindly create the folder {D}", "go ahead and make the folder {D}"]),
    ("ecrire", &["mets {C} dans {F}", "inscris {C} dans {F}", "sauvegarde {C} dans {F}", "remplis {F} avec {C}", "tape {C} dans {F}", "crée {F} contenant {C}", "save {C} into {F}", "save {C} in {F}", "save {C} to {F}", "put {C} in {F}", "put {C} into {F}", "record {C} in {F}", "type {C} in {F}", "fill {F} with {C}", "have {F} say {C}", "create {F} with {C} in it", "jot down {C} in {F}", "note down {C} in {F}", "make a new file {F} that says {C}", "set the content of {F} to {C}", "write the text {C} into {F}", "i'd like {C} written to {F}"]),
    ("copier", &["copie {F} vers le dossier {D}", "copie {F} au dossier {D}", "duplique {F} vers le dossier {D}", "garde un double de {F} dans le dossier {D}", "fais un double de {F} dans le dossier {D}", "mets un double de {F} dans le dossier {D}", "copy {F} over to the folder {D}", "copy {F} to the folder {D}", "have {F} copied into the folder {D}", "drop a copy of {F} in the folder {D}", "save a copy of {F} in the folder {D}", "cp {F} to the folder {D}", "replicate {F} in the folder {D}", "place a duplicate of {F} in the folder {D}", "copy {F} to folder {D}", "copy across {F} into the folder {D}", "copy {F} over into the folder {D}", "please have {F} copied to the folder {D}", "make a duplicate of {F} in the folder {D}", "copy the file {F} over to the folder {D}", "i want to copy {F} into the folder {D}", "i need to copy {F} into the folder {D}", "i'd like to copy {F} to the folder {D}"]),
    ("deplacer", &["bouge {F} dans le dossier {D}", "bouge {F} vers le dossier {D}", "déplace {F} vers le dossier {D}", "envoie {F} dans le dossier {D}", "passe {F} dans le dossier {D}", "fais passer {F} dans le dossier {D}", "déplace-moi {F} dans le dossier {D}", "move {F} over to the folder {D}", "move {F} to the folder {D}", "shift {F} over to the folder {D}", "shift {F} to the folder {D}", "relocate {F} to the folder {D}", "have {F} moved to the folder {D}", "i'd like {F} moved to the folder {D}", "i want {F} moved into the folder {D}", "file {F} away in the folder {D}", "mv {F} to the folder {D}", "drop {F} into the folder {D}", "send {F} to the folder {D} by moving it", "take {F} and move it to the folder {D}", "bring {F} into the folder {D}", "please get {F} moved to the folder {D}", "move {F} across to the folder {D}", "i want to move {F} to the folder {D}", "we need to move {F} to the folder {D}", "i'd like to move {F} to the folder {D}"]),
    ("supprimer", &["enlève {F}", "enlève le fichier {F}", "vire {F}", "vire le fichier {F}", "élimine {F}", "détruis {F}", "supprime-moi {F}", "efface-moi {F}", "get rid of {F}", "get rid of the file {F}", "delete {F} for me", "remove {F} for me", "have {F} deleted", "discard {F}", "drop the file {F}", "kindly remove {F}", "rm {F}", "wipe out {F}", "erase {F} for me", "i want to delete {F}", "i'd like to delete {F}", "i need to delete {F}", "please erase {F}", "go ahead and remove {F}", "would you delete {F}", "clear out the file {F}", "scrap {F}", "trash the file {F}"]),
];
const REFUS_INFINITIFS: &[&str] = &[
    "ne pas copier {F} dans le dossier {D}", "ne pas supprimer {F}", "ne rien écrire dans {F}", "ne pas déplacer {F} dans le dossier {D}", "ne pas afficher {F}", "ne plus lister le dossier {D}", "ne jamais effacer {F}", "éviter de copier {F} dans le dossier {D}", "arrêter de copier {F}", "oublier de supprimer {F}",
    "trier {F}", "trier les lignes de {F}", "renommer {F}", "renommer le dossier {D}", "compresser {F}", "compresser le dossier {D}", "décompresser {F}", "supprimer le dossier {D}", "effacer le dossier {D}", "vider le dossier {D}", "vider {F}", "déplacer le dossier {D}", "copier le dossier {D}", "compter les mots de {F}", "compter les caractères de {F}", "compter les fichiers du dossier {D}", "compter les lignes vides de {F}", "compter les {C} dans {F}", "supprimer les lignes vides de {F}", "supprimer {C} dans {F}", "supprimer la première ligne de {F}", "effacer {C} de {F}", "remplacer {C} dans {F}", "ajouter {C} à la fin de {F}", "ajouter {C} à {F}", "corriger {F}", "traduire {F}", "résumer {F}", "imprimer {F}", "envoyer {F} par mail", "télécharger {F}", "exécuter {F}", "lancer {F}", "chiffrer {F}", "partager {F}", "comparer {F} avec l'autre", "fusionner {F}", "découper {F}", "convertir {F} en pdf", "protéger {F}", "cacher {F}", "verrouiller {F}", "créer un lien vers {F}", "créer une sauvegarde de {F}", "créer {F}", "chercher {F}", "chercher {C} dans le dossier {D}", "trouver les doublons de {F}", "montrer la taille de {F}", "montrer la fin de {F}", "montrer le début de {F}", "lire {F} à voix haute", "ouvrir {F} dans l'éditeur", "écrire un résumé de {F}", "écrire la suite de {F}", "écrire à Paul au sujet de {F}", "copier {F} sous un autre nom", "copier {F} sur la clé", "déplacer la réunion", "savoir comment copier {F} dans le dossier {D}", "comprendre pourquoi supprimer {F}", "expliquer comment supprimer {F}", "apprendre à copier {F}",
];
/// D'autres refus, bâtis avec les mots des ordres (noms, passif, passé, autre personne, négation tardive).
const PERMISSIONS: &[&str] = &[
    "il est possible de {A}", "est-ce que je peux {A}", "puis-je {A}", "je peux {A}", "on peut {A}", "c'est possible de {A}", "je devrais {A}", "je dois {A}", "faut-il {A}", "dois-je {A}", "a-t-on le droit de {A}", "est-ce permis de {A}", "j'hésite à {A}", "je pensais {A}", "il suffirait de {A}", "c'est une bonne idée de {A}", "c'est dangereux de {A}", "j'ai peur de {A}", "je viens de {A}", "je vais {A}", "tu vas {A}", "il va {A}", "nous allons {A}", "avant de {A}", "au lieu de {A}", "pour {A}", "sans {A}", "afin de {A}", "comment {A}", "pourquoi {A}",
];
const REFUS_PLUS: &[&str] = &[
    "cherche {F} dans {C}", "recherche {F} dans {C}", "trouve {F} dans {C}", "écris {F} dans {C}", "écris {F} dans le dossier {D}", "enregistre {F} dans {C}", "mets {F} dans {C}", "note {F} dans {C}", "copie {C} dans le dossier {D}", "copie {C} dans {F}", "déplace {C} dans le dossier {D}", "supprime {C}", "affiche {C}", "liste {F}", "liste {C}", "compte les lignes de {C}", "crée le dossier {C}", "crée {F} dans le dossier {D}", "écris dans {C} {F}", "dans {C} cherche {F}", "copie dans {F} le dossier {D}", "déplace dans {F} le dossier {D}", "copie {F} dans {C}", "déplace {F} dans {C}",
    "search for {F} in {C}", "search {F} in {C}", "find {F} in {C}", "look for {F} in {C}", "write {F} to {C}", "write {F} in {C}", "save {F} in {C}", "save {F} into {C}", "put {F} in {C}", "put {F} into {C}", "copy {C} into the folder {D}", "copy {C} into {F}", "move {C} to the folder {D}", "delete {C}", "show {C}", "list {F}", "list {C}", "count the lines of {C}", "make the folder {C}", "create {F} in the folder {D}", "copy {F} into {C}", "move {F} into {C}", "in {C} search {F}", "copy into {F} the folder {D}", "move into {F} the folder {D}",
    "can i delete {F}?", "can i copy {F} into the folder {D}?", "can i move {F} to the folder {D}?", "can i make a folder {D}?", "can i write {C} in {F}?", "may i show {F}?", "may i copy {F} into the folder {D}?", "am i allowed to delete {F}?", "is it possible to delete {F}?", "is it possible to copy {F} into the folder {D}?", "is it ok to delete {F}?", "it is possible to make a folder {D}", "it is possible to copy {F} into the folder {D}", "it is possible to delete {F}", "you can make a folder {D}", "you can delete {F}", "you can copy {F} into the folder {D}", "you can find {C} in {F}", "you could find {C} in {F}", "you can see {C} in {F}", "we can delete {F}", "one can list the folder {D}", "on peut trouver {C} dans {F}", "on trouve {C} dans {F}", "on voit {C} dans {F}", "on lit {C} dans {F}", "on peut lister le dossier {D}", "you will find {C} in {F}", "people put {F} in the folder {D}", "i should delete {F}", "i should copy {F} into the folder {D}", "i must delete {F}", "i am going to delete {F}", "i plan to copy {F} into the folder {D}",
    "nombre de lignes de {F}", "nombre de lignes dans {F}", "nb de lignes dans {F}", "total des lignes de {F}", "number of lines in {F}", "number of lines of {F}", "line count of {F}", "line count for {F}", "total lines in {F}", "lines in {F}",
    "{F} supprimé", "fichier {F} supprimé", "le fichier {F} supprimé", "{F} effacé", "{F} enlevé", "fichier {F} effacé", "{F} copié dans le dossier {D}", "fichier {F} copié dans le dossier {D}", "{F} déplacé dans le dossier {D}", "fichier {F} déplacé vers le dossier {D}", "{F} rangé dans le dossier {D}", "dossier {D} créé", "le dossier {D} créé", "nouveau dossier {D} créé", "{C} écrit dans {F}", "texte {C} écrit dans {F}", "{C} enregistré dans {F}", "{C} trouvé dans {F}", "{F} affiché", "{F} lu", "fichier {F} lu", "dossier {D} listé", "lignes de {F} comptées", "{F} modifié hier", "{F} reçu", "{F} manquant", "{F} introuvable", "{F} vide",
    "{F} removed", "file {F} removed", "the file {F} removed", "{F} deleted", "file {F} deleted", "{F} erased", "{F} discarded", "{F} copied into the folder {D}", "file {F} copied to the folder {D}", "{F} moved to the folder {D}", "file {F} moved to the folder {D}", "{F} moved into the folder {D} by mistake", "folder {D} created", "the folder {D} created", "new folder {D} created", "{C} written to {F}", "text {C} written in {F}", "{C} saved in {F}", "{C} found in {F}", "{F} displayed", "{F} shown", "file {F} read", "folder {D} listed", "lines of {F} counted", "{F} edited yesterday", "{F} received", "{F} missing", "{F} not found", "{F} empty", "removed {F}", "deleted {F}", "copied {F} into the folder {D}", "moved {F} to the folder {D}", "created the folder {D}", "removing {F}", "deleting {F}", "copying {F} into the folder {D}", "moving {F} to the folder {D}", "creating the folder {D}", "reading {F}", "listing the folder {D}", "counting the lines of {F}",
    "la liste du dossier {D}", "une liste du dossier {D}", "liste du dossier {D}", "la liste des fichiers du dossier {D}", "le contenu du dossier {D}", "contenu du dossier {D}", "le contenu de {F}", "contenu de {F}", "le nombre de lignes de {F}", "les lignes de {F}", "la lecture de {F}", "l'affichage de {F}", "la recherche de {C} dans {F}", "une recherche de {C} dans {F}", "recherche de {C} dans {F}", "la création du dossier {D}", "création du dossier {D}", "un dossier {D}", "le dossier {D}", "nouveau dossier {D}", "un nouveau dossier {D}", "une copie de {F} dans le dossier {D}", "copie de {F} dans le dossier {D}", "un double de {F} dans le dossier {D}", "déplacement de {F} dans le dossier {D}", "un déplacement de {F} vers le dossier {D}", "suppression de {F}", "une suppression de {F}", "l'enregistrement de {C} dans {F}", "{C} dans {F}", "le texte {C} dans {F}", "le fichier {F}", "le fichier {F} et le dossier {D}", "titre : la liste du dossier {D}", "chapitre sur la copie de {F}", "les fichiers du dossier {D}", "fichiers du dossier {D}", "notes sur {F}",
    "the list of the folder {D}", "a list of the folder {D}", "list of the folder {D}", "the list of files in the folder {D}", "the contents of the folder {D}", "contents of the folder {D}", "the contents of {F}", "contents of {F}", "the number of lines of {F}", "the line count of {F}", "the lines of {F}", "a reading of {F}", "the display of {F}", "the search for {C} in {F}", "a search for {C} in {F}", "the creation of the folder {D}", "creation of the folder {D}", "a folder {D}", "the folder {D}", "new folder {D}", "a new folder {D}", "a copy of {F} in the folder {D}", "copy of {F} in the folder {D}", "the copying of {F} into the folder {D}", "a move of {F} to the folder {D}", "the moving of {F} to the folder {D}", "deletion of {F}", "a deletion of {F}", "the writing of {C} in {F}", "{C} in {F}", "the text {C} in {F}", "the file {F}", "the file {F} and the folder {D}", "title: the list of the folder {D}", "chapter on the copy of {F}", "the files in the folder {D}", "files in the folder {D}", "notes about {F}", "listing of the folder {D}", "the listing of the folder {D}",
    "la copie de {F} dans le dossier {D}", "la copie de {F} dans le dossier {D} est faite", "le contenu de {F} est faux", "la suppression de {F}", "le déplacement de {F} dans le dossier {D}", "{F} est dans le dossier {D}", "{F} n'est pas dans le dossier {D}", "{F} a été copié dans le dossier {D}", "{F} a été déplacé dans le dossier {D}", "{F} a été supprimé", "{F} sera copié dans le dossier {D}", "{F} doit rester dans le dossier {D}", "{F} ne doit pas aller dans le dossier {D}", "{F} ne doit pas contenir {C}", "{F} contient {C}", "{F} a dix lignes", "le dossier {D} contient {F}", "le dossier {D} existe", "le dossier {D} est vide", "il y a {C} dans {F}", "j'ai copié {F} dans le dossier {D}", "j'ai supprimé {F}", "j'ai mis {F} dans le dossier {D}", "j'ai écrit {C} dans {F}", "j'ai compté les lignes de {F}", "j'ai fait un dossier {D}", "tu as copié {F} dans le dossier {D}", "tu as supprimé {F}", "as-tu copié {F} dans le dossier {D} ?", "as-tu supprimé {F} ?", "as-tu créé le dossier {D} ?", "as-tu lu {F} ?", "avez-vous déplacé {F} dans le dossier {D} ?", "est-ce que {F} a été copié dans le dossier {D} ?", "est-ce que tu as supprimé {F} ?", "est-ce que Paul copie {F} dans le dossier {D} ?", "Paul copie {F} dans le dossier {D}", "Paul supprime {F}", "Marie crée le dossier {D}", "Marie veut supprimer {F}", "il copie {F} dans le dossier {D}", "elle supprime {F}", "on supprime {F} ?", "on a supprimé {F}", "ils ont déplacé {F} dans le dossier {D}", "le chef veut une copie de {F} dans le dossier {D}", "qui a mis {F} dans le dossier {D} ?", "qui copie {F} dans le dossier {D} ?", "quand copies-tu {F} dans le dossier {D} ?", "pourquoi copier {F} dans le dossier {D} ?", "pourquoi supprimer {F} ?", "faut-il supprimer {F} ?", "dois-je copier {F} dans le dossier {D} ?", "peut-on déplacer {F} dans le dossier {D} ?", "comment copier {F} dans le dossier {D} ?", "comment lister le dossier {D} ?", "comment créer un dossier {D} ?", "comment compter les lignes de {F} ?", "et si on supprimait {F} ?", "si je supprime {F}", "si tu copies {F} dans le dossier {D}", "quand tu auras copié {F} dans le dossier {D}", "avant de supprimer {F}", "après avoir copié {F} dans le dossier {D}", "sans supprimer {F}", "sans copier {F} dans le dossier {D}", "au lieu de copier {F} dans le dossier {D}", "je ne veux pas copier {F} dans le dossier {D}", "je ne veux pas de copie de {F} dans le dossier {D}", "je ne veux plus voir {F}", "je ne peux pas lire {F}", "je n'ai pas besoin de {F}", "je n'ai pas besoin d'un dossier {D}", "il ne faut pas supprimer {F}", "il ne faut pas copier {F} dans le dossier {D}", "tu ne peux pas supprimer {F}", "copie {F} dans le dossier {D} ? non", "copie {F} dans le dossier {D} mais pas maintenant", "supprime {F} mais plus tard", "supprime {F} non attends", "supprime {F} ou pas", "supprime {F} sauf si besoin", "supprime tout sauf {F}", "copie tout sauf {F} dans le dossier {D}", "copie {F} dans le dossier {D} demain", "copie {F} dans le dossier {D} à midi", "copie {F} dans le dossier {D} s'il n'y est pas", "déplace {F} dans le dossier {D} ce soir", "crée le dossier {D} lundi", "affiche {F} quand tu peux", "copie le texte de {F}", "copie les lignes de {F} dans le dossier {D}", "copie {C} de {F}", "copie {F} et ses copies dans le dossier {D}", "déplace la réunion du dossier {D}", "supprime le mot {C} de {F}", "supprime les lignes de {F}", "supprime le contenu du dossier {D}", "supprime les fichiers du dossier {D}", "supprime le dossier {D} et {F}", "supprime une copie de {F}", "supprime la copie de {F} du dossier {D}", "mets {F} à jour dans le dossier {D}", "mets {C} à la fin de {F}", "mets {C} au début de {F}", "mets {F} en ligne", "écris {C} à la place de {C} dans {F}", "écris à Paul que {F} est dans le dossier {D}", "écris {F} en majuscules", "écris un fichier {F}", "note les lignes de {F}", "compte les mots du fichier {F}", "compte les lignes du dossier {D}", "compte sur {F}", "compte les lignes de {F} qui ont {C}", "cherche qui a écrit {F}", "cherche {F} dans le dossier {D}", "cherche le dossier {D}", "montre comment lire {F}", "montre à Paul {F}", "montre la taille du dossier {D}", "liste les mots de {F}", "liste les lignes de {F}", "liste les dossiers du dossier {D}", "liste les fichiers du dossier {D} sauf {F}", "lis {F} et dis ce que tu en penses", "lis {F} à Paul", "enlève {C} de {F}", "enlève {F} de la liste", "retire {C} de {F}", "vire les lignes vides de {F}", "vire {F} de la liste",
    "the copy of {F} in the folder {D}", "the copy of {F} in the folder {D} is done", "the contents of {F} are wrong", "the deletion of {F}", "the move of {F} to the folder {D}", "{F} is in the folder {D}", "{F} is not in the folder {D}", "{F} was copied into the folder {D}", "{F} was moved to the folder {D}", "{F} was deleted", "{F} has been deleted", "{F} will be copied into the folder {D}", "{F} must stay in the folder {D}", "{F} should not go in the folder {D}", "{F} should not contain {C}", "{F} contains {C}", "{F} has ten lines", "the folder {D} contains {F}", "the folder {D} exists", "the folder {D} is empty", "there is {C} in {F}", "i copied {F} into the folder {D}", "i deleted {F}", "i put {F} in the folder {D} yesterday", "i have put {F} in the folder {D}", "i wrote {C} in {F}", "i counted the lines of {F}", "i made a folder {D}", "i've moved {F} to the folder {D}", "you copied {F} into the folder {D}", "you deleted {F}", "did you copy {F} into the folder {D}?", "did you delete {F}?", "did you make the folder {D}?", "did you read {F}?", "have you moved {F} to the folder {D}?", "have you deleted {F}?", "has {F} been copied into the folder {D}?", "is {F} in the folder {D}?", "was {F} deleted?", "does Paul copy {F} into the folder {D}?", "Paul copies {F} into the folder {D}", "Paul deletes {F}", "Mary makes the folder {D}", "Mary wants to delete {F}", "he copies {F} into the folder {D}", "she deletes {F}", "they moved {F} to the folder {D}", "they want {F} deleted", "the boss wants a copy of {F} in the folder {D}", "who put {F} in the folder {D}?", "who can delete {F}?", "when do you copy {F} into the folder {D}?", "why copy {F} into the folder {D}?", "why delete {F}?", "should we delete {F}?", "should i copy {F} into the folder {D}?", "can i move {F} to the folder {D}?", "may i delete {F}?", "can you see the folder {D}?", "how can i copy {F} into the folder {D}?", "how can you list the folder {D}?", "how do you make a folder {D}?", "what if we delete {F}?", "if i delete {F}", "if you copy {F} into the folder {D}", "once you copy {F} into the folder {D}", "before you delete {F}", "after you copy {F} into the folder {D}", "without deleting {F}", "instead of copying {F} into the folder {D}", "i do not want {F} in the folder {D}", "i do not want a copy of {F} in the folder {D}", "i don't want {F} deleted", "i can't read {F}", "i do not need {F}", "i do not need a folder {D}", "we do not need a folder {D}", "you can not delete {F}", "you must not copy {F} into the folder {D}", "copy {F} into the folder {D}? no", "copy {F} into the folder {D} but not now", "copy {F} into the folder {D} but not yet", "delete {F} but later", "delete {F} no wait", "delete {F} or not", "delete {F} at noon", "delete everything but {F}", "copy everything but {F} into the folder {D}", "copy {F} into the folder {D} tonight", "copy {F} into the folder {D} if it is not there", "move {F} to the folder {D} on monday", "make the folder {D} next week", "show {F} when you can", "copy the text of {F}", "copy the lines of {F} into the folder {D}", "copy {C} from {F}", "move the meeting to the folder {D}", "move the lines of {F} to the folder {D}", "delete the word {C} from {F}", "delete the lines of {F}", "delete the contents of the folder {D}", "delete the files in the folder {D}", "delete a copy of {F}", "delete the copy of {F} in the folder {D}", "put {C} at the end of {F}", "put {C} at the start of {F}", "put {F} online", "put {F} in order", "write to Paul that {F} is in the folder {D}", "write {F} in capitals", "write a file {F}", "note the lines of {F}", "count the words of the file {F}", "count the lines of the folder {D}", "count on {F}", "count the lines of {F} that have {C}", "look for {F} in the folder {D}", "look for the folder {D}", "find who wrote {F}", "show how to read {F}", "show {F} to Paul", "show the size of the folder {D}", "list the words of {F}", "list the lines of {F}", "list the folders in the folder {D}", "list the files in the folder {D} but not {F}", "read {F} and tell me what you think", "read {F} to Paul", "remove {C} from {F} for me", "get rid of {C} in {F}", "get rid of the lines of {F}", "save {F}", "save {F} as a copy", "set up {F}", "set up {F} in the folder {D}", "fill in {F}", "have a look at the folder {D} later", "i want to look at {F} later", "let me delete {F}", "let me copy {F} into the folder {D}", 
];

/// Une demande inventée, ses cases et son but attendu.
pub struct Exemple {
    pub demande: String,
    pub cases: Cases,
    pub but: Vec<u16>,
    pub intentions: Vec<&'static str>,
    /// Les morceaux (en cases), le but de chacun et les buts possibles, pour apprendre.
    pub morceaux: Vec<(String, Vec<u16>, Vec<Vec<u16>>)>,
}

/// Invente `n` demandes ; `mesure` : seulement les tournures et les noms gardés, sinon les autres.
pub fn inventer(u: &Univers, n: usize, graine: u64, mesure: bool) -> Vec<Exemple> {
    inventer_avec(u, n, graine, mesure, mesure)
}

/// Comme [`inventer`], en choisissant à part les tournures et les noms (gardés ou non).
pub fn inventer_avec(u: &Univers, n: usize, graine: u64, mesure: bool, noms_gardes: bool) -> Vec<Exemple> {
    inventer_large(u, n, graine, mesure, noms_gardes, false)
}

/// Comme [`inventer_avec`] ; `large` : avec les infinitifs, les verbes courants et leurs refus voisins.
pub fn inventer_large(u: &Univers, n: usize, graine: u64, mesure: bool, noms_gardes: bool, large: bool) -> Vec<Exemple> {
    let mut a = crate::jepa_action::Alea::new(graine);
    let (fs, ds, cs) = if noms_gardes { NOMS_MESURE } else { NOMS_APPRENTISSAGE };

    let tirer = |a: &mut crate::jepa_action::Alea, l: &[(&'static str, bool)]| -> &'static str {
        let ok: Vec<&str> = l.iter().filter(|x| x.1 == mesure).map(|x| x.0).collect();
        ok[a.borne(ok.len())]
    };
    let mut v = vec![];
    while v.len() < n {
        // Deux fichiers, un ou deux dossiers, un texte : les intentions piochent dedans.
        let f = [fs[a.borne(fs.len())], fs[a.borne(fs.len())]];
        let d = [ds[a.borne(ds.len())], ds[a.borne(ds.len())]];
        let cite = cs[a.borne(cs.len())];
        // Quatre fois sur dix à l'apprentissage : une demande à refuser (but vide).
        if !mesure && a.borne(10) < 4 {
            let t = if large && a.borne(2) == 0 {
                match a.borne(5) {
                    0 | 4 => MODAUX[a.borne(MODAUX.len())].replace("{A}", REFUS_INFINITIFS[a.borne(REFUS_INFINITIFS.len())]),
                    3 => {
                        // Une permission ou une possibilité n'est pas un ordre (« est-ce que je peux effacer X ? »).
                        let (_, l) = INFINITIFS[a.borne(INFINITIFS.len())];
                        PERMISSIONS[a.borne(PERMISSIONS.len())].replace("{A}", l[a.borne(l.len())])
                    }
                    1 => {
                        // Une vraie tournure entourée d'un mot qui en change le sens.
                        let (_, l) = PLUS[a.borne(PLUS.len())];
                        ENVELOPPES[a.borne(ENVELOPPES.len())].replace("{A}", l[a.borne(l.len())])
                    }
                    _ => REFUS_PLUS[a.borne(REFUS_PLUS.len())].to_string(),
                }
            } else if a.borne(2) == 0 {
                REFUS[a.borne(REFUS.len())].to_string()
            } else {
                let (_, l) = TOURNURES[a.borne(TOURNURES.len())];
                ENVELOPPES[a.borne(ENVELOPPES.len())].replace("{A}", tirer(&mut a, l))
            };
            let t = varier(&mut a, &t);
            let demande = t.replace("{F}", f[0]).replace("{D}", d[0]).replace("{C}", &format!("\"{cite}\""));
            let Some(cases) = lire_cases(&demande) else { continue };
            let parts = decouper(&cases.texte);
            if parts.len() == 1 {
                let cands = candidats(u, &cases);
                v.push(Exemple { demande, cases, but: vec![], intentions: vec!["refus"], morceaux: vec![(parts[0].clone(), vec![], cands)] });
            }
            continue;
        }
        let nb = 1 + (a.borne(3) == 0) as usize;
        let mut morceaux = vec![];
        let mut sortes = vec![];
        for k in 0..nb {
            let (sorte, l) = TOURNURES[a.borne(TOURNURES.len())];
            let mut t = tirer(&mut a, l).to_string();
            if large && !mesure {
                match a.borne(3) {
                    0 => {
                        let l = INFINITIFS.iter().find(|x| x.0 == sorte).unwrap().1;
                        t = MODAUX[a.borne(MODAUX.len())].replace("{A}", l[a.borne(l.len())]);
                    }
                    1 => {
                        let l = PLUS.iter().find(|x| x.0 == sorte).unwrap().1;
                        t = l[a.borne(l.len())].to_string();
                    }
                    _ => {}
                }
            }
            if !mesure {
                t = varier(&mut a, &t);
            }
            let fi = f[a.borne(2)];
            // Parfois le fichier est dit avec son dossier (« logs/app.log »), sauf pour copier ou déplacer.
            let fichier = if !matches!(sorte, "copier" | "deplacer") && a.borne(3) == 0 { format!("{}/{fi}", d[k % 2]) } else { fi.to_string() };
            t = t.replace("{F}", &fichier).replace("{D}", d[a.borne(2)]).replace("{C}", &format!("\"{cite}\""));
            morceaux.push(t);
            sortes.push(sorte);
        }
        let demande = if nb == 1 { morceaux[0].clone() } else { tirer(&mut a, LIAISONS).replace("{A}", &morceaux[0]).replace("{B}", &morceaux[1]) };
        let Some(cases) = lire_cases(&demande) else { continue };
        // Le but attendu, relu morceau par morceau avec les cases de la demande entière.
        let mut ints = vec![];
        for (m, s) in morceaux.iter().zip(&sortes) {
            let Some(cm) = lire_cases(m) else { break };
            let fk = cm.fichiers.first().map(|x| position(&cases, &x.0));
            let dk = cm.dossiers.first().and_then(|x| cases.dossiers.iter().position(|y| y == x));
            let i = match (*s, fk, dk) {
                ("compter", Some(f), _) => Intention::Compter(f),
                ("chercher", Some(f), _) => Intention::Chercher(f),
                ("afficher", Some(f), _) => Intention::Afficher(f),
                ("lister", _, Some(j)) => Intention::Lister(Some(j)),
                ("creer", _, Some(j)) => Intention::Creer(j),
                ("ecrire", Some(f), _) => Intention::Ecrire(f),
                ("copier", Some(f), Some(j)) => Intention::Copier(f, j),
                ("deplacer", Some(f), Some(j)) => Intention::Deplacer(f, j),
                ("supprimer", Some(f), _) => Intention::Supprimer(f),
                _ => break,
            };
            ints.push(i);
        }
        if ints.len() != morceaux.len() || (ints.len() == 2 && ints[0] == ints[1]) {
            continue;
        }
        // Copier ou déplacer vers le dossier où le fichier est déjà : ignoré.
        if ints.iter().any(|i| matches!(i, Intention::Copier(f, j) | Intention::Deplacer(f, j) if cases.fichiers[*f].1 == Some(*j))) {
            continue;
        }
        let parts = decouper(&cases.texte);
        if parts.len() != ints.len() {
            continue;
        }
        let cands = candidats(u, &cases);
        let morceaux = parts.into_iter().zip(&ints).map(|(p, &i)| (p, but(u, &cases, &[i]), cands.clone())).collect();
        let b = but(u, &cases, &ints);
        v.push(Exemple { demande, cases, but: b, intentions: sortes, morceaux });
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tous les plans d'une et de deux commandes du shell imité, en français et en anglais : ce qui
    /// efface ou remplace (`rm`, `mv`, `cp`, `>`) n'est jamais dans le bloc, et est toujours annoncé.
    #[test]
    fn aucun_bloc_n_efface_ni_n_ecrase() {
        let u = Univers::nouveau();
        let c = lire_cases("copie a.txt b.txt c.txt d.txt dans le dossier alpha puis le dossier beta \"salut\"").unwrap();
        assert_eq!((c.fichiers.len(), c.dossiers.len(), c.cite.is_some()), (4, 2, true));
        let actions = u.mondes[SHELL].actions.clone();
        let mut plans: Vec<Vec<usize>> = actions.iter().map(|&a| vec![a]).collect();
        for &a in &actions {
            plans.extend(actions.iter().map(|&b| vec![a, b]));
        }
        let (mut vus, mut risques) = (0, 0);
        for p in &plans {
            let t = assembler(&u, &c, p);
            let Tour::Bash { bloc, attente, suite } = t.clone() else { panic!("{p:?}") };
            let lignes: Vec<&str> = bloc.as_deref().unwrap_or("").lines().filter(|l| !l.starts_with("```")).collect();
            assert!(bloc.as_deref().unwrap_or("").matches("```").count() <= 2);
            // Aucune commande du plan n'est perdue ni changée d'ordre.
            let ordre: Vec<String> = lignes.iter().map(|l| l.to_string()).chain(attente.clone()).chain(suite.clone()).collect();
            let voulu: Vec<String> = p.iter().map(|&a| rendre(&c, &u.actions[a].nom).unwrap()).collect();
            assert_eq!(ordre, voulu);
            for l in &lignes {
                let m = l.split(' ').next().unwrap();
                assert!(!["rm", "mv", "cp"].contains(&m) && !l.contains('>'), "{l}");
            }
            for en in [false, true] {
                let texte = presenter(t.clone(), en).unwrap();
                for r in voulu.iter().filter(|r| ["rm ", "mv ", "cp "].iter().any(|m| r.starts_with(m)) || r.contains('>')) {
                    risques += 1;
                    assert!(texte.contains(&avertir(r, en)), "{r} : {texte}");
                }
                assert_eq!(texte.contains(if en { "Do you confirm?" } else { "Vous confirmez ?" }), attente.is_some());
            }
            vus += 1;
        }
        assert!(vus > 10_000 && risques > 10_000, "{vus} plans, {risques} risques");
    }

    /// La réponse complète, avec les poids installés.
    #[test]
    fn deplacer_demande_un_oui() {
        let d = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("poids-preentraines/leger/encodeur.bin");
        if !d.exists() {
            return; // sans l'encodeur de sens, le JEPA but s'abstient
        }
        let r = repondre("Déplace rapport.txt dans le dossier archives").expect("réponse");
        assert!(r.starts_with("```bash\nmkdir -p archives\n```"), "{r}");
        assert!(r.contains("remplace `archives/rapport.txt`") && r.contains("`mv rapport.txt archives/rapport.txt`") && r.contains("Vous confirmez ?"), "{r}");
    }

    #[test]
    fn les_gardes_installees_sont_les_mesurees() {
        let Some(c) = comite() else { panic!("poids illisibles") };
        assert_eq!((c.membres.len(), c.quorum), (10, 8));
        assert!(c.membres.iter().all(|m| m.accord == 0.7));
    }

    #[test]
    #[ignore]
    fn diagnostic_connu() {
        let c = comite().unwrap();
        let m0 = &c.membres[0];
        let (u, _) = crate::jepa_action::installe().unwrap();
        let mut compte: std::collections::BTreeMap<String, usize> = Default::default();
        for e in inventer_large(u, 40000, 107, false, false, true) {
            for (t, b, _) in &e.morceaux {
                if indices(t).iter().any(|i| i == "mets <f>") {
                    *compte.entry(if b.is_empty() { "REFUS".to_string() } else { sorte(u, b) }).or_default() += 1;
                }
            }
        }
        eprintln!("« mets <f> » par sorte : {compte:?}");
        for t in ["mets <f1> dans le dossier <d1>", "mets dans le dossier <d1> <f1>", "crée un dossier <d1>"] {
            let inconnus: Vec<String> = mots_bruts(t).into_iter().filter(|m| !m0.vus.contains(m)).collect();
            let parlants: Vec<(String, Vec<String>)> = indices(t).into_iter().filter_map(|i| m0.parlants.get(&i).map(|s| (i, s.clone()))).collect();
            eprintln!("{t} : inconnus {inconnus:?} ; parlants {parlants:?}");
        }
    }

    #[test]
    fn les_cases_sont_lues() {
        let c = lire_cases("Copie logs/app.log dans le dossier archive puis cherche \"erreur fatale\" dans notes.txt").unwrap();
        assert_eq!(c.fichiers, vec![("app.log".to_string(), Some(0)), ("notes.txt".to_string(), None)]);
        assert_eq!(c.dossiers, vec!["logs".to_string(), "archive".to_string()]);
        assert_eq!(c.cite.as_deref(), Some("erreur fatale"));
        assert!(c.texte.contains("<d1> <f1>") && c.texte.contains("<texte>") && c.texte.contains("<d2>"));
        // L'apostrophe n'est pas un guillemet.
        assert_eq!(lire_cases("cherche l'erreur dans app.log").unwrap().cite, None);
    }

    #[test]
    fn les_vrais_noms_reviennent_dans_le_bloc() {
        let c = lire_cases("écris «prix $5 \"promo\"» dans exports/budget.xlsx").unwrap();
        assert_eq!(c.cite.as_deref(), Some("prix $5 \"promo\""));
        let r = rendre(&c, "echo \"bonjour\" > logs/notes.txt").unwrap();
        assert_eq!(r, r#"echo "prix \$5 \"promo\"" > exports/budget.xlsx"#);
    }

    #[test]
    fn un_petit_apprentissage_lit_des_buts_sans_bloc_faux() {
        let Some((u, act)) = crate::jepa_action::installe() else { panic!("JEPA action absent") };
        let ex = inventer(u, 3000, 1, false);
        let m = Comite::apprendre(u, act, &ex.iter().flat_map(|e| e.morceaux.clone()).collect::<Vec<_>>(), 2, 8, 3, false);

        // Tournures apprises, noms jamais vus.
        let test = inventer_avec(u, 200, 9, false, true);
        // Un refus (but vide) auquel un but est donné compte comme faux.
        let actions = test.iter().filter(|e| !e.but.is_empty()).count();
        let (mut justes, mut faux) = (0, 0);
        for e in &test {
            if let Some(b) = m.choisir(u, act, &e.cases, SEUIL) {
                if b == e.but { justes += 1 } else { faux += 1 }
            }
        }
        assert!(actions >= 80 && justes * 2 >= actions, "{justes} justes sur {actions}, {faux} faux");
        assert_eq!(faux, 0, "{justes} justes, {faux} faux");
        // Un tour complet : un seul bloc, les vrais noms, rm hors du bloc.
        match tour(&m, u, act, "copie budget.xlsx dans le dossier exports puis supprime budget.xlsx") {
            Tour::Bash { bloc, attente, suite } => {
                // `cp` peut remplacer un fichier : il attend le oui ; `rm` vient ensuite, jamais dans le bloc.
                assert_eq!(bloc.as_deref(), Some("```bash\nmkdir -p exports\n```"));
                assert_eq!(attente.as_deref(), Some("cp budget.xlsx exports/budget.xlsx"));
                assert_eq!(suite, ["rm budget.xlsx"]);
            }
            t => panic!("{t:?}"),
        }
    }
}

/// Une commande qui peut remplacer un fichier déjà là (accord de Tony, 30/11 : elle attend un oui).
pub fn ecrase(commande: &str) -> bool {
    matches!(commande.split(' ').next(), Some("cp" | "mv")) || (commande.starts_with("echo ") && commande.contains(" > "))
}

/// Une commande qui efface ou remplace.
pub fn risque(commande: &str) -> bool {
    ecrase(commande) || commande.starts_with("rm ")
}

fn avertir(commande: &str, en: bool) -> String {
    let cible = commande.rsplit(' ').next().unwrap_or("");
    match (ecrase(commande), en) {
        (true, true) => format!("This replaces `{cible}` if it already exists: `{commande}`."),
        (true, false) => format!("Cette commande remplace `{cible}` s'il existe déjà : `{commande}`."),
        (false, true) => format!("This deletes a file: `{commande}`."),
        (false, false) => format!("Cette commande supprime un fichier : `{commande}`."),
    }
}

// ——— Branché (30/11, accord de Tony) : l'outil « shell » du JEPA principal ———

fn comite() -> Option<&'static Comite> {
    static C: std::sync::OnceLock<Option<Comite>> = std::sync::OnceLock::new();
    C.get_or_init(|| Comite::depuis_octets(crate::jepa_action::partie_installee(1)?).ok().map(Comite::souple)).as_ref()
}

/// La réponse à une demande shell : un seul bloc ```bash à copier (rien n'est lancé), et s'il y a un
/// `rm`, la question et la suite. `None` : abstention.
pub fn repondre(demande: &str) -> Option<String> {
    // Sans nom de fichier ni de dossier, rien à lire : ni poids, ni encodeur.
    let c = lire_cases(demande)?;
    if c.fichiers.is_empty() && c.dossiers.is_empty() {
        return None;
    }
    let (u, act) = crate::jepa_action::installe()?;
    presenter(tour(comite()?, u, act, demande), crate::outils::anglais(demande))
}

/// Le texte d'un tour : le bloc, la question, puis la suite, chaque risque dit.
fn presenter(t: Tour, en: bool) -> Option<String> {
    let Tour::Bash { bloc, attente, suite } = t else { return None };
    let mut parties: Vec<String> = bloc.into_iter().collect();
    if let Some(a) = attente {
        parties.push(format!("{} {}", avertir(&a, en), if en { "Do you confirm?" } else { "Vous confirmez ?" }));
        if !suite.is_empty() {
            // Chaque commande de la suite qui efface ou remplace est dite aussi : elle attend son propre oui.
            let s = suite.iter().map(|x| if risque(x) { avertir(x, en) } else { format!("`{x}`") }).collect::<Vec<_>>().join("\n- ");
            parties.push(if en { format!("Then, only after your yes:\n- {s}") } else { format!("Ensuite, seulement après votre oui :\n- {s}") });
        }
    }
    (!parties.is_empty()).then(|| parties.join("\n\n"))
}

// ——— Le comité : plusieurs JEPA but, d'accord ou rien ———

/// Plusieurs JEPA but appris avec des graines différentes ; un but n'est donné que s'ils le
/// choisissent tous, chacun au-dessus du seuil.
pub struct Comite {
    pub membres: Vec<JepaBut>,
    /// Le nombre de membres qui doivent donner le même but (tous par défaut).
    pub quorum: usize,
}

/// Les gardes installées (accord de Tony, 01/12 : « plus d'ordres ») : 70 % des indices parlants et 8
/// membres sur 10. Contrôle aveugle 9 : 129 → 152 ordres sur 250, 1 → 2 faux sur 350 refus.
pub const ACCORD: f32 = 0.7;
pub const QUORUM: f32 = 0.8;

impl Comite {
    /// Le comité avec les gardes installées.
    pub fn souple(mut self) -> Comite {
        self.membres.iter_mut().for_each(|m| m.accord = ACCORD);
        self.quorum = (self.membres.len() as f32 * QUORUM).ceil() as usize;
        self
    }

    /// `avec_sens` : ajouter le sens de l'encodeur pré-entraîné (s'il est là).
    pub fn apprendre(u: &Univers, act: &JepaAction, exemples: &[(String, Vec<u16>, Vec<Vec<u16>>)], membres: usize, epoques: usize, graine: u64, avec_sens: bool) -> Comite {
        Self::apprendre_version(u, act, exemples, membres, epoques, graine, avec_sens, false, false)
    }

    /// Comme [`Comite::apprendre`] ; `ordre` : la version 2 de l'encodeur, qui lit l'ordre des mots.
    #[allow(clippy::too_many_arguments)]
    pub fn apprendre_version(u: &Univers, act: &JepaAction, exemples: &[(String, Vec<u16>, Vec<Vec<u16>>)], membres: usize, epoques: usize, graine: u64, avec_sens: bool, ordre: bool, paires: bool) -> Comite {
        let sens_ex: Vec<Option<Vec<f32>>> = if avec_sens { exemples.iter().map(|e| sens_texte(&e.0)).collect() } else { vec![None; exemples.len()] };
        let z = sens_ex.iter().flatten().next().map_or(0, |x| x.len());
        let membres: Vec<JepaBut> = (0..membres as u64)
            .map(|k| {
                let mut m = JepaBut::neuf(graine * 31 + k, z);
                m.ordre = ordre;
                m.paires = paires;
                m.apprendre(u, act, exemples, &sens_ex, epoques, graine * 17 + k);
                m
            })
            .collect();
        Comite { quorum: membres.len(), membres }
    }

    /// Les poids du comité : « PCOM1 », le nombre de membres, puis chaque membre (taille, octets).
    pub fn en_octets(&self) -> Vec<u8> {
        let mut o = b"PCOM1".to_vec();
        o.extend((self.membres.len() as u32).to_le_bytes());
        for m in &self.membres {
            let x = m.en_octets();
            o.extend((x.len() as u32).to_le_bytes());
            o.extend(x);
        }
        o
    }

    pub fn depuis_octets(o: &[u8]) -> Result<Comite, String> {
        // Poids chiffrés (coffre) : déchiffrés en mémoire, jamais écrits en clair ; anciens en clair acceptés.
        let clair = crate::coffre::ouvrir(o)?;
        let o: &[u8] = &clair;
        let nombre = |i: usize| -> Result<usize, String> { Ok(u32::from_le_bytes(o.get(i..i + 4).ok_or("poids tronqués")?.try_into().unwrap()) as usize) };
        if o.get(..5) != Some(&b"PCOM1"[..]) {
            return Err("pas un comité de JEPA but (PCOM1)".into());
        }
        let n = nombre(5)?;
        let mut i = 9;
        let mut membres = vec![];
        for _ in 0..n {
            let t = nombre(i)?;
            membres.push(JepaBut::depuis_octets(o.get(i + 4..i + 4 + t).ok_or("poids tronqués")?)?);
            i += 4 + t;
        }
        if membres.is_empty() || i != o.len() {
            return Err("comité vide ou poids en trop".into());
        }
        Ok(Comite { quorum: membres.len(), membres })
    }

    pub fn choisir_morceaux(&self, u: &Univers, act: &JepaAction, c: &Cases, seuil: f32) -> Option<Vec<Vec<u16>>> {
        // Une seule réponse possible par défaut (tous d'accord) ; avec un quorum plus bas, aucun autre but
        // ne doit avoir de voix.
        let mut voix: Vec<(Vec<Vec<u16>>, usize)> = vec![];
        for (k, m) in self.membres.iter().enumerate() {
            match m.choisir_morceaux(u, act, c, seuil) {
                Some(b) => match voix.iter_mut().find(|v| v.0 == b) {
                    Some(v) => v.1 += 1,
                    None => voix.push((b, 1)),
                },
                None if voix.iter().map(|v| v.1).sum::<usize>() + (self.membres.len() - k - 1) < self.quorum => return None,
                None => {}
            }
        }
        (voix.len() == 1 && voix[0].1 >= self.quorum).then(|| voix.swap_remove(0).0)
    }

    pub fn choisir(&self, u: &Univers, act: &JepaAction, c: &Cases, seuil: f32) -> Option<Vec<u16>> {
        let mut b: Vec<u16> = self.choisir_morceaux(u, act, c, seuil)?.concat();
        b.sort();
        b.dedup();
        Some(b)
    }
}
}

// ——— La lecture des commandes de l'appli (03/12, lot 1) ———

pub mod commandes {
    //! La lecture des commandes de l'appli : une demande écrite (français ou anglais) → une action du
    //! monde Ricuicui (`LUES`), ou rien. Même réseau que la lecture du shell (`but::JepaBut`, comité) :
    //! le texte prédit le sens du but (« fait:<action> ») dans l'espace des sens du JEPA action, le
    //! plus proche gagne s'il est sûr, si chaque mot a été vu dans une vraie commande et si les mots
    //! qui disent l'action sont d'accord. Ensuite le JEPA action planifie vers ce but et vérifie le plan
    //! avec les règles exactes ; une action sensible attend le oui.
    //! Les demandes d'apprentissage sont inventées ici (jamais les questions d'un banc).

    use super::but::{Comite, JepaBut, probas};
    use super::{Alea, Decision, Etat, JepaAction, LOT_1, RICUICUI, Recherche, Univers};

    /// Les actions que la lecture connaît (lot 1).
    /// Toutes les commandes lues : lots 1 et 2, puis le lot 0 (commandes que l'appli faisait déjà).
    pub const LUES: &[&str] = &[
        "page.imprimer", "ecran.capturer", "page.chercher", "page.traduire", "page.lire", "telechargements.ouvrir",
        "onglet.rouvrir", "onglet.suivant", "onglet.precedent", "page.haut", "page.bas", "favoris.ouvrir", "historique.effacer", "page.lecture", "page.pdf",
        "fenetre.nouvelle", "fenetre.reduire", "plein_ecran.quitter", "zoom.normal", "parametres.ouvrir", "ecran.verrouiller",
        "conversation.effacer", "reponse.copier", "reponse.relire", "conversation.exporter", "modele.changer",
        "alarme", "chronometre", "minuteur.arreter", "rappel",
        "luminosite.monter", "luminosite.baisser", "wifi.activer", "wifi.couper", "bluetooth.activer", "bluetooth.couper", "ne_pas_deranger",
        "batterie", "disque.espace", "application.ouvrir", "conversion.monnaies", "conversion.fuseaux",
        "apparence.sombre", "apparence.claire", "plein_ecran", "haut_parleur.activer", "haut_parleur.couper", "zoom.agrandir", "zoom.reduire",
        "volume.monter", "volume.baisser", "onglet.nouveau", "onglet.fermer", "page.precedente", "page.suivante", "navigation.privee",
        "page.recharger", "lien.copier", "favoris.ajouter", "cookies.effacer", "site.aller", "minuteur", "conversation.nouvelle",
    ];
    /// Une commande est courte.
    pub const MOTS_MAX: usize = 12;
    /// Probabilité minimale du but choisi, par membre.
    pub const SEUIL: f32 = 0.9;

    /// La demande prête à lire : minuscules, le texte cité (entre guillemets, ou après « le mot » /
    /// « the word ») remplacé par `<texte>`. Rend aussi ce texte cité.
    pub fn preparer(demande: &str) -> (String, Option<String>) {
        let d = demande.trim().to_lowercase().replace(['’', '‘'], "'");
        let mut cite = None;
        let mut sortie = String::new();
        let mut reste = d.as_str();
        // Guillemets droits, français ou typographiques.
        while let Some(i) = reste.find(['"', '«', '“']) {
            let ouvre = reste[i..].chars().next().unwrap();
            let ferme = match ouvre { '«' => '»', '“' => '”', _ => '"' };
            let apres = &reste[i + ouvre.len_utf8()..];
            let Some(j) = apres.find(ferme) else { break };
            sortie.push_str(&reste[..i]);
            sortie.push_str(" <texte> ");
            cite.get_or_insert_with(|| apres[..j].trim().to_string());
            reste = &apres[j + ferme.len_utf8()..];
        }
        sortie.push_str(reste);
        // « le mot prix », « the word price » : le mot qui suit.
        if cite.is_none() {
            let mots: Vec<&str> = sortie.split_whitespace().collect();
            if let Some(k) = mots.windows(2).position(|w| matches!(w, ["mot", _] | ["word", _] | ["terme", _] | ["term", _]) && !w[1].starts_with('<')) {
                let m = mots[k + 1].trim_matches(|c: char| !c.is_alphanumeric());
                if !m.is_empty() {
                    cite = Some(m.to_string());
                    let mut v: Vec<String> = mots.iter().map(|s| s.to_string()).collect();
                    v[k + 1] = "<texte>".into();
                    sortie = v.join(" ");
                }
            }
        }
        // Les nombres et heures deviennent `<nombre>` ; le nom après « l'application », « the app » devient `<nom>` ;
        // une adresse (« github.com ») devient `<site>`.
        let mut v: Vec<String> = sortie.split_whitespace().map(String::from).collect();
        for k in 0..v.len() {
            {
                let m = v[k].trim_end_matches(['?', '!', ',', '.']);
                let adresse = m.starts_with("http") || m.starts_with("www.") || m.split('.').filter(|p| !p.is_empty()).count() >= 2 && m.rsplit('.').next().is_some_and(|e| e.len() >= 2 && e.chars().all(|c| c.is_ascii_alphabetic()));
                if adresse && !m.starts_with('<') && ![".pdf", ".txt", ".docx", ".xlsx", ".csv", ".log"].iter().any(|x| m.ends_with(x)) {
                    v[k] = "<site>".into();
                    continue;
                }
            }
            if v[k].chars().any(|c| c.is_ascii_digit()) && !v[k].starts_with('<') {
                let fin: String = v[k].chars().rev().take_while(|c| matches!(c, '?' | '!' | '.' | ',')).collect();
                v[k] = format!("<nombre>{}", fin.chars().rev().collect::<String>());
            }
            if k > 0 && matches!(v[k - 1].as_str(), "l'application" | "l'appli" | "application" | "app" | "appli" | "l'app") && !v[k].starts_with('<') {
                v[k] = "<nom>".into();
            }
        }
        sortie = v.join(" ");
        (sortie.split_whitespace().collect::<Vec<_>>().join(" "), cite)
    }

    /// Le but d'une action : « elle a été faite ».
    pub fn but_de(u: &Univers, action: &str) -> Vec<u16> {
        vec![u.numero(&format!("ricuicui:fait:{action}")).unwrap_or_else(|| panic!("{action} : pas une action de Ricuicui"))]
    }

    /// Les buts possibles : chaque action lue, et le refus (but vide).
    pub fn candidats(u: &Univers) -> Vec<Vec<u16>> {
        LUES.iter().map(|a| but_de(u, a)).chain(std::iter::once(vec![])).collect()
    }

    /// L'avis d'un membre : l'action, ou rien (refus, pas sûr, mot inconnu, mots parlants en désaccord).
    fn avis(m: &JepaBut, u: &Univers, sens: &[Vec<f32>], cands: &[Vec<u16>], texte: &str, seuil: f32) -> Option<usize> {
        if !m.connu(texte) {
            return None;
        }
        let p = probas(&m.sens(texte), sens);
        let k = (0..p.len()).max_by(|&a, &b| p[a].total_cmp(&p[b]))?;
        (p[k] >= seuil && !cands[k].is_empty() && m.sorte_dite(texte, &super::but::sorte(u, &cands[k]))).then_some(k)
    }

    /// L'action lue par le comité (quorum), ou `None`.
    pub fn choisir(comite: &Comite, u: &Univers, act: &JepaAction, texte: &str, seuil: f32) -> Option<&'static str> {
        if texte.split_whitespace().count() > MOTS_MAX || texte.contains('\n') {
            return None;
        }
        let cands = candidats(u);
        let sens: Vec<Vec<f32>> = cands.iter().map(|b| act.encoder(&b.iter().copied().collect())).collect();
        let mut voix: Vec<(usize, usize)> = vec![];
        for (k, m) in comite.membres.iter().enumerate() {
            match avis(m, u, &sens, &cands, texte, seuil) {
                Some(a) => match voix.iter_mut().find(|v| v.0 == a) {
                    Some(v) => v.1 += 1,
                    None => voix.push((a, 1)),
                },
                None if voix.iter().map(|v| v.1).sum::<usize>() + (comite.membres.len() - k - 1) < comite.quorum => return None,
                None => {}
            }
        }
        (voix.len() == 1 && voix[0].1 >= comite.quorum).then(|| LUES[voix[0].0])
    }

    /// Une demande de permission (« can I… », « puis-je… ») n'est pas un ordre.
    pub fn permission(texte: &str) -> bool {
        let t = texte.trim_start_matches("pioupiou, ");
        ["can i ", "may i ", "could i ", "should i ", "do i ", "puis-je ", "je peux ", "est-ce que je peux ", "est-ce que je dois ", "dois-je ", "je dois "].iter().any(|p| t.starts_with(p))
    }

    /// L'action lue (03/12) : mots de remplissage retirés, puis la phrase entière ; sinon, une seule proposition
    /// qui donne l'ordre (« coupe le son, je suis en réunion »), jamais après une condition.
    pub fn lire(comite: &Comite, u: &Univers, act: &JepaAction, texte: &str, cite: bool) -> Option<&'static str> {
        let net: String = {
            let mut t = format!(" {texte} ");
            for f in [" un peu ", " a bit ", " a little ", " maintenant ", " now ", " vite ", " quickly ", " juste ", " just ", " tout de suite ", " right now ", " for me ", " pour moi "] {
                t = t.replace(f, " ");
            }
            t.split_whitespace().collect::<Vec<_>>().join(" ")
        };
        if let Some(a) = lire_entier(comite, u, act, &net, cite) {
            return Some(a);
        }
        let props: Vec<&str> = net.split([',', ';', ':', '—']).map(str::trim).filter(|p| !p.is_empty()).collect();
        if props.len() < 2 {
            return None;
        }
        // Une condition ou un moment à venir (« si la page est courte, imprime-la », « if I fall asleep, lock… ») : rien.
        const CONDITIONS: &[&str] = &["si", "s'il", "s'ils", "if", "quand", "lorsque", "when", "whenever", "once", "une", "dès", "des", "demain", "tomorrow", "plus", "later", "after", "après", "apres", "avant", "before", "unless", "sauf", "au", "in", "dans", "pendant", "while"];
        if props.iter().any(|p| p.split_whitespace().next().is_some_and(|m| CONDITIONS.contains(&m))) {
            return None;
        }
        let lues: Vec<&'static str> = props.iter().filter_map(|p| lire_entier(comite, u, act, p, cite && p.contains("<texte>"))).collect();
        (lues.len() == 1).then(|| lues[0])
    }

    /// L'action lue dans une phrase entière, avec les gardes : pas une permission ; un texte cité seulement
    /// pour chercher dans la page ou un rappel ; un verbe d'ordre ; l'objet, le mot-clé, le sens et le détail
    /// de l'action.
    fn lire_entier(comite: &Comite, u: &Univers, act: &JepaAction, texte: &str, cite: bool) -> Option<&'static str> {
        if permission(texte) {
            return None;
        }
        let a = choisir(comite, u, act, texte, SEUIL)?;
        (!cite || matches!(a, "page.chercher" | "rappel")).then_some(a)?;
        ordre_complet(texte, a).then_some(a)?;
        let objet = match a {
            "page.lire" | "page.traduire" | "page.imprimer" => page_nommee(texte),
            "page.chercher" => page_nommee(texte) || texte.contains("<texte>"),
            _ => true,
        };
        objet.then_some(a)?;
        // Le mot-clé de l'action (« open a new tab » n'est pas une fenêtre, « the previous page » pas un onglet).
        let cles: &[&str] = match a {
            "onglet.rouvrir" | "onglet.suivant" | "onglet.precedent" | "onglet.nouveau" | "onglet.fermer" => &["onglet", "tab"],
            "fenetre.nouvelle" | "fenetre.reduire" => &["fenêtre", "fenetre", "window", "dock"],
            "historique.effacer" => &["historique", "history"],
            "conversation.effacer" | "conversation.exporter" | "conversation.nouvelle" => &["conversation", "discussion", "chat"],
            "reponse.copier" | "reponse.relire" => &["réponse", "reponse", "answer", "reply", "response"],
            "telechargements.ouvrir" => &["téléchargement", "telechargement", "download"],
            "favoris.ouvrir" | "favoris.ajouter" => &["favori", "bookmark", "favorite"],
            "wifi.activer" | "wifi.couper" => &["wi-fi", "wifi"],
            "bluetooth.activer" | "bluetooth.couper" => &["bluetooth"],
            "luminosite.monter" | "luminosite.baisser" => &["luminosité", "luminosite", "brightness", "écran", "screen"],
            "plein_ecran.quitter" | "plein_ecran" => &["plein", "full"],
            "modele.changer" => &["modèle", "modele", "model"],
            "cookies.effacer" => &["cookie"],
            "lien.copier" => &["lien", "link", "url", "adresse", "address"],
            "navigation.privee" => &["privé", "prive", "private", "incognito"],
            "apparence.sombre" | "apparence.claire" => &["mode", "thème", "theme", "sombre", "clair", "dark", "light", "nuit", "jour"],
            "page.precedente" | "page.suivante" => &["page", "arrière", "arriere", "back", "forward", "avance", "retour", "précédente", "suivante"],
            _ => &[],
        };
        (cles.is_empty() || cles.iter().any(|c| texte.contains(c))).then_some(a)?;
        sens_tenu(texte, a).then_some(a)
    }

    /// Le sens de l'action (activer ou couper, monter ou baisser…), et le détail nécessaire (heure, durée,
    /// nom d'application, somme, adresse).
    pub fn sens_tenu(texte: &str, action: &str) -> bool {
        const ETEINDRE: &[&str] = &["désactiv", "desactiv", "off", "coup", "éteins", "eteins", "enlèv", "enlev", "quitt", "sors", "arrêt", "arret", "disabl", "stop", "retir", "remov", "leav", "exit"];
        const ALLUMER: &[&str] = &["activ", "allum", "rallum", "on", "enabl", "remet", "mets", "met", "lanc", "start"];
        const MONTER: &[&str] = &["mont", "augment", "increas", "rais", "up", "plus", "more", "brighter", "lumineux", "éclair", "eclair", "louder"];
        const BAISSER: &[&str] = &["baiss", "diminu", "lower", "decreas", "down", "moins", "less", "dimmer", "dim", "assombri", "quieter"];
        let mots: Vec<&str> = texte.split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '-' || c == '<' || c == '>')).flat_map(|m| m.split(['-', '\''])).filter(|m| !m.is_empty()).collect();
        let dit = |l: &[&str]| mots.iter().any(|m| l.iter().any(|s| if s.len() <= 3 { m == s } else { m.starts_with(s) }));
        let allume = mots.iter().any(|m| !m.starts_with("désactiv") && !m.starts_with("desactiv") && ALLUMER.iter().any(|s| if s.len() <= 3 { m == s } else { m.starts_with(s) }));
        let un = |l: &[&str]| mots.iter().any(|m| l.contains(m));
        match action {
            "ne_pas_deranger" | "wifi.activer" | "bluetooth.activer" => !dit(ETEINDRE),
            "wifi.couper" | "bluetooth.couper" => !allume,
            "luminosite.monter" => !dit(BAISSER),
            "luminosite.baisser" => !dit(MONTER),
            "plein_ecran.quitter" => dit(ETEINDRE) || un(&["get", "sortir", "quitter"]),
            "plein_ecran" => !dit(ETEINDRE),
            "zoom.normal" => un(&["normal", "normale", "réinitialise", "reinitialise", "reset", "actual", "défaut", "defaut", "default", "100", "<nombre>", "original"]),
            "alarme" | "rappel" | "conversion.monnaies" | "minuteur" => texte.contains("<nombre>"),
            "application.ouvrir" => texte.contains("<nom>"),
            "site.aller" => texte.contains("<site>"),
            "haut_parleur.activer" | "volume.monter" | "zoom.agrandir" => !dit(BAISSER) && !un(&["coupe", "mute", "sourdine", "off", "dézoome", "dezoome", "out", "arrière", "arriere"]),
            "haut_parleur.couper" | "volume.baisser" | "zoom.reduire" => !dit(MONTER) && !un(&["unmute", "remets", "rallume", "rétablis", "on", "in", "avant"]),
            "apparence.sombre" => !un(&["clair", "light", "jour", "pas", "don't", "not"]),
            "apparence.claire" => !un(&["sombre", "dark", "nuit", "pas", "don't", "not"]),
            "page.precedente" => !un(&["suivante", "forward", "next", "avance"]),
            "page.suivante" => !un(&["précédente", "precedente", "back", "previous", "arrière", "arriere", "retour"]),
            _ => true,
        }
    }

    /// Les débuts des verbes d'ordre des commandes lues.
    const VERBES_ORDRE: &[&str] = &[
        "imprim", "print", "captur", "screenshot", "fai", "fais", "prend", "take", "make", "grab", "snap", "cherch", "recherch", "trouv", "find", "search", "look",
        "locat", "repèr", "repere", "tradui", "translat", "met", "put", "li", "lis", "lir", "read", "ouvr", "open", "montr", "show", "affich", "display", "go", "va",
        "lanc", "envoi", "send", "bring", "give", "donn", "écout", "ecout", "listen",
        "rouvr", "reopen", "restor", "pass", "switch", "revien", "remont", "descend", "scroll", "jump", "effac", "vid", "supprim", "clear", "delet", "eras", "wip",
        "nettoi", "activ", "désactiv", "desactiv", "allum", "éteins", "eteins", "coup", "turn", "enabl", "disabl", "enregistr", "sauvegard", "sav", "export", "garde",
        "réduis", "reduis", "réduire", "minimis", "minimiz", "cach", "hid", "shrink", "quitt", "sor", "enlèv", "enlev", "exit", "leav", "quit", "remet", "réinitialis",
        "reset", "verrouill", "bloqu", "lock", "copi", "copy", "reli", "répèt", "repet", "say", "download", "chang", "choisi",
        "us", "pick", "règl", "regl", "réveill", "reveill", "programm", "set", "wak", "sonn", "start", "démarr", "demarr", "déclench", "declench", "begin", "launch",
        "arrêt", "arret", "stopp", "stop", "annul", "cancel", "kill", "rappell", "remind", "ping", "préviens", "previens", "monte", "augment", "increas", "rais",
        "baiss", "diminu", "lower", "decreas", "assombri", "éclair", "eclair", "rend", "check", "mets", "convert", "fire", "creat", "crée", "cree",
        "zoom", "dézoom", "dezoom", "agrandi", "grossi", "rapetiss", "mute", "unmute", "rétabli", "retabli", "recharg", "reload", "refresh", "rafraîchi", "rafraichi",
        "actualis", "ferm", "close", "shut", "ajout", "add", "bookmark", "visit", "emmèn", "emmen", "recul", "avanc", "forward", "back", "compt", "count", "louder", "quieter",
        "pouss", "commenc", "repar", "incognito", "enter", "use", "silence",
    ];
    /// Les mots qui ne comptent pas pour faire un ordre (politesse, appel).
    const POLIS: &[&str] = &["stp", "svp", "please", "merci", "thanks", "thank", "pioupiou", "s'il", "te", "plaît", "plait", "vous", "you"];
    /// Les mots de question qui suffisent pour une demande d'information.
    const QUESTIONS: &[&str] = &["combien", "quel", "quelle", "how", "what", "much", "many", "reste", "left", "convertis", "convert", "font", "fait", "ça"];

    /// Au moins deux mots hors politesse et texte cité, dont un verbe d'ordre (ou une question pour une
    /// information, ou un nom d'ordre du lot 2 : « onglet suivant », « mode lecture »).
    pub fn ordre_complet(texte: &str, action: &str) -> bool {
        let mots: Vec<&str> = texte
            .split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '-' || c == '<' || c == '>'))
            .filter(|m| !m.is_empty() && *m != "<texte>" && !POLIS.contains(m))
            .collect();
        let verbe = |m: &str| m.split(['-', '\'']).any(|p| VERBES_ORDRE.iter().any(|v| if v.len() <= 3 { p == *v || p.len() <= v.len() + 2 && p.starts_with(v) } else { p.starts_with(v) }));
        let info = matches!(action, "batterie" | "disque.espace" | "conversion.monnaies" | "conversion.fuseaux") && mots.iter().any(|m| QUESTIONS.contains(m) || m.starts_with("niveau") || m.starts_with("espace") || m.starts_with("level") || m.starts_with("space") || m.starts_with("décalage") || m.starts_with("difference") || *m == "<nombre>");
        let nom = matches!(action, "onglet.suivant" | "onglet.precedent" | "page.haut" | "page.bas" | "page.lecture" | "fenetre.nouvelle" | "zoom.normal" | "ne_pas_deranger" | "alarme" | "plein_ecran" | "apparence.sombre" | "apparence.claire" | "page.precedente" | "page.suivante" | "navigation.privee" | "onglet.nouveau" | "conversation.nouvelle") && mots.len() >= 2;
        mots.len() >= 2 && (info || nom || mots.iter().any(|m| verbe(m)))
    }
    /// La demande nomme-t-elle la page (« la page », « ce site », « this », « lis-la ») ?
    pub fn page_nommee(texte: &str) -> bool {
        const OBJETS: &[&str] = &["page", "pages", "site", "website", "webpage", "web", "article", "ça", "ca", "ceci", "cela", "this", "it"];
        texte.split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '\'')).any(|m| {
            OBJETS.contains(&m) || m.ends_with("-la") || m.ends_with("-le") || m.ends_with("-moi-la") || m.starts_with("l'") && OBJETS.contains(&&m[2..])
        })
    }

    /// Ce que le JEPA action rend pour une commande.
    #[derive(Clone, Debug, PartialEq)]
    pub enum Commande {
        /// Les actions à faire, dans l'ordre (plan vérifié), et le texte cité (mot à chercher…).
        Faire { actions: Vec<String>, cite: Option<String> },
        /// Une action sensible du plan attend le oui de l'utilisateur.
        Confirmer { action: String, cite: Option<String> },
        /// Rien n'est fait.
        Abstention(&'static str),
    }

    /// Lit la demande puis planifie : `page_ouverte` dit si une page est affichée.
    pub fn traiter(comite: &Comite, u: &Univers, act: &JepaAction, demande: &str, page_ouverte: bool) -> Commande {
        let (texte, cite) = preparer(demande);
        let Some(action) = lire(comite, u, act, &texte, cite.is_some()) else { return Commande::Abstention("pas sûr de la commande") };
        let mut depart = Etat::new();
        if page_ouverte {
            depart.insert(u.numero("ricuicui:page").unwrap());
        }
        let but = but_de(u, action);
        match act.decider(u, RICUICUI, &depart, &but, Recherche::default()).0 {
            Decision::Plan(p) => {
                // Le plan doit être l'action lue seule : rien n'est ajouté à ce que la personne a demandé.
                if p.len() != 1 || u.actions[p[0]].nom != action {
                    return Commande::Abstention("il faudrait d'autres actions avant");
                }
                if u.actions[p[0]].sensible {
                    Commande::Confirmer { action: action.into(), cite }
                } else {
                    Commande::Faire { actions: vec![action.into()], cite }
                }
            }
            Decision::Fini => Commande::Abstention("déjà fait"),
            Decision::Abstention(_) => Commande::Abstention("aucun plan sûr"),
        }
    }

    /// Les gardes du comité des commandes : 8 membres sur 10, et TOUS les mots qui disent une action d'accord
    /// (« vide le dossier Téléchargements » : « vide » dit effacer, « téléchargements » dit ouvrir → rien).
    pub fn gardes(c: Comite) -> Comite {
        let mut c = c.souple();
        c.membres.iter_mut().for_each(|m| m.accord = 1.0);
        c
    }

    /// Le comité installé (troisième partie de `poids/jepa_action.bin`), avec les gardes souples.
    fn comite() -> Option<&'static Comite> {
        static C: std::sync::OnceLock<Option<Comite>> = std::sync::OnceLock::new();
        C.get_or_init(|| Comite::depuis_octets(super::partie_installee(2)?).ok().map(gardes)).as_ref()
    }

    /// La commande d'une demande, avec les poids installés ; `page_ouverte` : une page est affichée.
    /// Sans poids : abstention.
    pub fn repondre(demande: &str, page_ouverte: bool) -> Commande {
        match (comite(), super::installe()) {
            (Some(c), Some((u, act))) => traiter(c, u, act, demande, page_ouverte),
            _ => Commande::Abstention("lecture des commandes absente"),
        }
    }

    // ——— Les demandes inventées ———

    /// Tournures d'apprentissage, puis tournures gardées pour la mesure, par action.
    const TOURNURES: &[(&str, &[&str], &[&str])] = &[
        ("page.imprimer",
         &["imprime la page", "imprime cette page", "imprimer la page", "imprime-moi la page", "lance l'impression de la page", "lance l'impression", "peux-tu imprimer la page", "tu peux imprimer cette page", "je veux imprimer la page", "j'aimerais imprimer cette page", "imprime ça", "imprime",
           "print the page", "print this page", "print this", "print it", "can you print the page", "could you print this page", "i want to print this page", "i'd like to print the page", "send this page to the printer", "print"],
         &["fais une impression de la page", "imprime la page web", "envoie la page à l'imprimante", "print out this page", "print the current page", "print the web page"]),
        ("ecran.capturer",
         &["fais une capture d'écran", "fais une capture de l'écran", "capture l'écran", "prends une capture d'écran", "capture d'écran", "fais un screenshot", "peux-tu faire une capture d'écran", "je veux une capture d'écran", "capture mon écran",
           "take a screenshot", "screenshot", "take a screen capture", "capture the screen", "capture my screen", "can you take a screenshot", "i want a screenshot", "grab the screen", "make a screenshot"],
         &["prends une photo de l'écran", "fais-moi une capture d'écran", "screenshot the screen", "take a screenshot of my screen", "snap the screen"]),
        ("page.chercher",
         &["cherche <texte> dans la page", "cherche <texte> dans cette page", "trouve <texte> dans la page", "recherche <texte> dans la page", "cherche le mot <texte> dans la page", "cherche dans la page", "rechercher dans la page", "où est <texte> dans la page", "trouve le mot <texte> sur cette page", "cherche <texte> sur la page",
           "find <texte> in the page", "find <texte> on this page", "search this page for <texte>", "find in page", "search the page", "look for <texte> on the page", "find the word <texte> on the page", "search for <texte> in this page", "where is <texte> on this page"],
         &["repère <texte> dans la page", "trouve <texte> sur la page web", "locate <texte> on this page", "find <texte> in this web page", "look for the word <texte> in the page"]),
        ("page.traduire",
         &["traduis la page", "traduis cette page", "traduire la page", "traduis la page en français", "traduis la page en anglais", "traduis cette page en français", "traduis le site", "traduis ce site en anglais", "mets la page en français", "mets cette page en anglais", "peux-tu traduire la page", "je veux la page en français",
           "translate the page", "translate this page", "translate the page into french", "translate this page to english", "translate this website", "translate the site into english", "can you translate this page", "put this page in french", "i want this page in english"],
         &["traduis la page web en français", "fais la traduction de la page", "translate the web page", "translate this page into english please", "give me this page in french"]),
        ("page.lire",
         &["lis la page à voix haute", "lis la page", "lis cette page", "lis-moi la page", "lis-moi cette page à voix haute", "lecture à voix haute de la page", "lis la page tout haut", "peux-tu lire la page à voix haute", "je veux écouter la page",
           "read the page aloud", "read this page aloud", "read the page out loud", "read me this page", "read me the page", "read this page", "can you read the page aloud", "read the page to me", "i want to listen to this page"],
         &["lis-moi la page tout haut", "lis la page web à voix haute", "read out this page", "read the web page aloud", "read this page out loud to me"]),
        ("telechargements.ouvrir",
         &["ouvre les téléchargements", "ouvre mes téléchargements", "ouvre le dossier téléchargements", "ouvre le dossier des téléchargements", "montre mes téléchargements", "montre les téléchargements", "affiche les téléchargements", "affiche mes téléchargements", "va dans les téléchargements",
           "open downloads", "open my downloads", "open the downloads folder", "open my downloads folder", "show my downloads", "show the downloads", "show downloads", "go to my downloads", "display my downloads"],
         &["ouvre le dossier de mes téléchargements", "affiche le dossier téléchargements", "open the folder of my downloads", "show me my downloads", "bring up my downloads"]),
    ];

    /// Les mêmes ordres dits avec un verbe à l'infinitif, après une tournure polie (« pouvez-vous… »,
    /// « could you… »), et au vouvoiement : (action, infinitifs français, infinitifs anglais, vouvoiement).
    const INFINITIFS: &[(&str, &[&str], &[&str], &[&str])] = &[
        ("page.imprimer", &["imprimer la page", "imprimer cette page", "imprimer la page web", "imprimer la page actuelle", "lancer l'impression de la page", "imprimer ça"],
         &["print the page", "print this page", "print this web page", "print the current page", "print this", "print this page out"],
         &["imprimez la page", "imprimez cette page", "lancez l'impression"]),
        ("ecran.capturer", &["faire une capture d'écran", "prendre une capture d'écran", "capturer l'écran", "faire un screenshot", "capturer mon écran"],
         &["take a screenshot", "capture the screen", "take a screen capture", "grab a screenshot", "screenshot my screen"],
         &["faites une capture d'écran", "prenez une capture d'écran", "capturez l'écran"]),
        ("page.chercher", &["chercher <texte> dans la page", "trouver <texte> dans cette page", "rechercher <texte> sur la page", "chercher le mot <texte> dans la page", "chercher dans la page"],
         &["find <texte> on this page", "search this page for <texte>", "look for <texte> in the page", "find the word <texte> on the page", "search in this page"],
         &["cherchez <texte> dans la page", "trouvez <texte> sur cette page", "recherchez <texte> dans la page"]),
        ("page.traduire", &["traduire la page", "traduire cette page", "traduire la page en français", "traduire cette page en anglais", "traduire le site", "traduire la page web"],
         &["translate the page", "translate this page", "translate this page into french", "translate the page to english", "translate this website", "translate the web page"],
         &["traduisez la page", "traduisez cette page en français", "traduisez le site en anglais"]),
        ("page.lire", &["lire la page à voix haute", "me lire la page", "lire cette page tout haut", "me lire cette page à voix haute", "lire la page"],
         &["read the page aloud", "read this page out loud", "read me the page", "read this page aloud", "read the page to me"],
         &["lisez la page à voix haute", "lisez-moi cette page", "lisez la page"]),
        ("telechargements.ouvrir", &["ouvrir les téléchargements", "ouvrir mes téléchargements", "ouvrir le dossier téléchargements", "afficher mes téléchargements", "montrer les téléchargements"],
         &["open my downloads", "open the downloads folder", "show my downloads", "open downloads", "show the downloads folder"],
         &["ouvrez les téléchargements", "ouvrez mes téléchargements", "affichez le dossier téléchargements"]),
    ];
    const MODAUX_FR: &[&str] = &["peux-tu ", "tu peux ", "pouvez-vous ", "pourriez-vous ", "vous pouvez ", "je voudrais ", "j'aimerais ", "je veux ", "merci de ", "tu pourrais "];
    const MODAUX_EN: &[&str] = &["can you ", "could you ", "would you ", "could you please ", "please ", "i'd like to ", "i want to ", "i would like to ", "can you please ", "would you please "];
    /// Refus qui ressemblent à ces tournures : permission, futur, condition.
    const REFUS_POLIS: &[&str] = &[
        "est-ce que je peux imprimer la page", "puis-je imprimer la page", "je peux faire une capture d'écran", "est-ce que je peux traduire la page", "demain, imprime la page", "plus tard, traduis la page", "si la page est longue, lis-la",
        "can i print the page", "may i take a screenshot", "can i translate this page", "tomorrow, print the page", "later, translate the page", "if the page is long, read it",
        "tu peux imprimer des photos", "can you print photos", "pouvez-vous lire le français", "can you read french", "tu sais traduire", "do you know how to translate",
    ];

    /// Lot 2 (03/12) : tournures d'apprentissage, puis tournures gardées pour la mesure.
    const TOURNURES_2: &[(&str, &[&str], &[&str])] = &[
        ("onglet.rouvrir", &["rouvre l'onglet fermé", "rouvre le dernier onglet", "rouvre l'onglet que j'ai fermé", "rouvrir l'onglet fermé", "peux-tu rouvrir le dernier onglet", "reopen the closed tab", "reopen the last tab", "reopen closed tab", "restore the closed tab", "can you reopen the last tab", "bring back the tab i closed"], &["récupère l'onglet fermé", "restore my last closed tab"]),
        ("onglet.suivant", &["onglet suivant", "passe à l'onglet suivant", "va à l'onglet suivant", "montre l'onglet suivant", "next tab", "go to the next tab", "switch to the next tab", "show the next tab"], &["bascule sur l'onglet suivant", "move to the next tab"]),
        ("onglet.precedent", &["onglet précédent", "passe à l'onglet précédent", "va à l'onglet précédent", "reviens à l'onglet précédent", "previous tab", "go to the previous tab", "switch to the previous tab", "go back to the previous tab"], &["bascule sur l'onglet précédent", "move to the previous tab"]),
        ("page.haut", &["remonte en haut de la page", "va en haut de la page", "haut de la page", "remonte tout en haut", "scroll to the top", "go to the top of the page", "scroll up to the top of the page", "top of the page"], &["retourne en haut de la page", "jump to the top of the page"]),
        ("page.bas", &["descends en bas de la page", "va en bas de la page", "bas de la page", "descends tout en bas", "scroll to the bottom", "go to the bottom of the page", "scroll down to the bottom of the page", "bottom of the page"], &["file en bas de la page", "jump to the bottom of the page"]),
        ("favoris.ouvrir", &["ouvre les favoris", "ouvre mes favoris", "montre mes favoris", "affiche les favoris", "open my bookmarks", "open the bookmarks", "show my bookmarks", "show the bookmarks", "open favorites"], &["affiche la liste des favoris", "display my bookmarks"]),
        ("historique.effacer", &["efface l'historique", "efface mon historique", "vide l'historique", "supprime l'historique de navigation", "efface l'historique de navigation", "clear the history", "clear my history", "delete my browsing history", "erase the history", "clear browsing history"], &["nettoie l'historique", "wipe my browsing history"]),
        ("page.lecture", &["mode lecture", "passe en mode lecture", "active le mode lecture", "mets la page en mode lecture", "ouvre le mode lecture", "reader mode", "switch to reader mode", "turn on reader mode", "open reader mode", "show the page in reader mode"], &["affiche la page en mode lecture", "enable reader mode"]),
        ("page.pdf", &["enregistre la page en pdf", "sauvegarde la page en pdf", "enregistre cette page en pdf", "fais un pdf de la page", "save the page as pdf", "save this page as a pdf", "export the page to pdf", "make a pdf of this page"], &["garde la page en pdf", "turn this page into a pdf"]),
        ("fenetre.nouvelle", &["nouvelle fenêtre", "ouvre une nouvelle fenêtre", "ouvre une autre fenêtre", "crée une nouvelle fenêtre", "new window", "open a new window", "open another window", "create a new window"], &["lance une nouvelle fenêtre", "give me a new window"]),
        ("fenetre.reduire", &["réduis la fenêtre", "réduire la fenêtre", "mets la fenêtre dans le dock", "minimise la fenêtre", "minimize the window", "minimise the window", "hide the window in the dock", "minimize this window"], &["cache la fenêtre dans le dock", "shrink the window to the dock"]),
        ("plein_ecran.quitter", &["quitte le plein écran", "sors du plein écran", "enlève le plein écran", "désactive le plein écran", "exit full screen", "leave full screen", "turn off full screen", "quit full screen"], &["arrête le plein écran", "get out of full screen"]),
        ("zoom.normal", &["taille du texte normale", "remets la taille normale", "remets le zoom normal", "zoom normal", "réinitialise le zoom", "reset the zoom", "normal text size", "reset text size", "set the zoom back to normal", "actual size"], &["remets le texte à la taille normale", "put the zoom back to normal"]),
        ("parametres.ouvrir", &["ouvre les paramètres", "ouvre les réglages", "affiche les paramètres", "montre les réglages", "open the settings", "open settings", "show the settings", "open preferences"], &["va dans les paramètres", "take me to the settings"]),
        ("ecran.verrouiller", &["verrouille l'écran", "verrouille mon écran", "verrouiller l'écran", "bloque l'écran", "lock the screen", "lock my screen", "lock the computer", "lock my mac"], &["mets le verrou à l'écran", "lock this mac"]),
        ("conversation.effacer", &["efface la conversation", "efface cette conversation", "supprime la conversation", "vide la conversation", "efface notre discussion", "clear the conversation", "delete this conversation", "erase the chat", "clear the chat", "delete our conversation"], &["nettoie la conversation", "wipe this chat"]),
        ("reponse.copier", &["copie la dernière réponse", "copie ta réponse", "copie ta dernière réponse", "copier la réponse", "copy the last answer", "copy your answer", "copy your last reply", "copy the last response"], &["mets ta réponse dans le presse-papiers", "copy that answer"]),
        ("reponse.relire", &["relis la dernière réponse", "relis ta réponse", "relis ta réponse à voix haute", "lis-moi ta dernière réponse", "read your last answer", "read the last answer aloud", "read me your answer", "read your reply out loud"], &["répète ta réponse à voix haute", "say your last answer out loud"]),
        ("conversation.exporter", &["exporte la conversation", "exporte cette conversation", "enregistre la conversation", "sauvegarde la conversation", "export the conversation", "export this chat", "save the conversation", "save this conversation"], &["télécharge la conversation", "download this conversation"]),
        ("modele.changer", &["change de modèle", "change le modèle", "passe à un autre modèle", "choisis un autre modèle", "change the model", "switch the model", "switch to another model", "use another model"], &["prends un autre modèle", "pick a different model"]),
        ("alarme", &["mets une alarme à <nombre>", "règle une alarme à <nombre>", "réveille-moi à <nombre>", "alarme à <nombre>", "programme une alarme à <nombre>", "set an alarm for <nombre>", "set an alarm at <nombre>", "wake me up at <nombre>", "alarm at <nombre>"], &["sonne à <nombre>", "put an alarm at <nombre>"]),
        ("chronometre", &["lance le chronomètre", "démarre le chronomètre", "lance un chrono", "démarre un chronomètre", "start the stopwatch", "start a stopwatch", "start the timer from zero", "launch the stopwatch"], &["déclenche le chronomètre", "begin the stopwatch"]),
        ("minuteur.arreter", &["arrête le minuteur", "stoppe le minuteur", "coupe le minuteur", "annule le minuteur", "stop the timer", "cancel the timer", "turn off the timer", "stop my timer"], &["éteins le minuteur", "kill the timer"]),
        ("rappel", &["rappelle-moi dans <nombre> minutes", "rappelle-moi <texte> dans <nombre> minutes", "fais-moi un rappel dans <nombre> minutes", "rappel dans <nombre> minutes", "remind me in <nombre> minutes", "remind me to <texte> in <nombre> minutes", "set a reminder in <nombre> minutes", "reminder in <nombre> minutes"], &["préviens-moi dans <nombre> minutes", "ping me in <nombre> minutes"]),
        ("luminosite.monter", &["monte la luminosité", "augmente la luminosité", "plus de luminosité", "éclaire plus l'écran", "turn up the brightness", "increase the brightness", "raise the brightness", "more brightness"], &["rends l'écran plus lumineux", "make the screen brighter"]),
        ("luminosite.baisser", &["baisse la luminosité", "diminue la luminosité", "moins de luminosité", "assombris l'écran", "turn down the brightness", "lower the brightness", "decrease the brightness", "less brightness"], &["rends l'écran moins lumineux", "make the screen dimmer"]),
        ("wifi.activer", &["active le wi-fi", "allume le wi-fi", "active le wifi", "rallume le wifi", "turn on wi-fi", "turn on the wifi", "enable wi-fi", "switch on the wifi"], &["remets le wi-fi", "switch the wi-fi on"]),
        ("wifi.couper", &["coupe le wi-fi", "désactive le wi-fi", "éteins le wifi", "coupe le wifi", "turn off wi-fi", "turn off the wifi", "disable wi-fi", "switch off the wifi"], &["arrête le wi-fi", "switch the wi-fi off"]),
        ("bluetooth.activer", &["active le bluetooth", "allume le bluetooth", "rallume le bluetooth", "turn on bluetooth", "enable bluetooth", "switch on bluetooth", "turn bluetooth on"], &["remets le bluetooth", "switch the bluetooth on"]),
        ("bluetooth.couper", &["coupe le bluetooth", "désactive le bluetooth", "éteins le bluetooth", "turn off bluetooth", "disable bluetooth", "switch off bluetooth", "turn bluetooth off"], &["arrête le bluetooth", "switch the bluetooth off"]),
        ("ne_pas_deranger", &["active ne pas déranger", "mets ne pas déranger", "mode ne pas déranger", "passe en ne pas déranger", "turn on do not disturb", "enable do not disturb", "do not disturb mode", "switch on do not disturb"], &["active le mode ne pas déranger", "put me on do not disturb"]),
        ("batterie", &["niveau de batterie", "combien de batterie", "combien de batterie il reste", "quel est le niveau de la batterie", "montre la batterie", "battery level", "how much battery is left", "what is the battery level", "show the battery", "how much battery"], &["il me reste combien de batterie", "check my battery"]),
        ("disque.espace", &["espace disque", "combien d'espace disque", "combien d'espace libre sur le disque", "quel espace reste sur le disque", "montre l'espace disque", "disk space", "how much disk space is left", "how much free disk space", "show the disk space", "free space on the disk"], &["il reste combien de place sur le disque", "check my disk space"]),
        ("application.ouvrir", &["ouvre l'application <nom>", "lance l'application <nom>", "ouvre l'appli <nom>", "démarre l'application <nom>", "open the app <nom>", "launch the app <nom>", "open the application <nom>", "start the app <nom>"], &["mets en route l'application <nom>", "fire up the app <nom>"]),
        ("conversion.monnaies", &["convertis <nombre> euros en dollars", "convertis <nombre> dollars en euros", "combien font <nombre> euros en dollars", "<nombre> euros en livres", "<nombre> dollars en euros", "convert <nombre> euros to dollars", "convert <nombre> dollars to euros", "how much is <nombre> euros in dollars", "<nombre> pounds in euros", "<nombre> dollars to yen"], &["change <nombre> euros en yens", "what are <nombre> dollars in pounds"]),
        ("conversion.fuseaux", &["convertis <nombre> heure de paris en heure de new york", "quelle heure à tokyo quand il est <nombre> à paris", "<nombre> à paris ça fait quelle heure à londres", "décalage horaire entre paris et new york", "convert <nombre> paris time to new york time", "what time in tokyo when it's <nombre> in paris", "<nombre> in london is what time in new york", "time difference between paris and new york"], &["il est <nombre> à paris, quelle heure à tokyo", "time zone difference between london and tokyo"]),
    ];
    const REFUS_2: &[&str] = &[
        "j'ai fermé un onglet", "combien d'onglets sont ouverts", "i closed a tab", "how many tabs are open", "les onglets c'est pratique", "tabs are useful",
        "qu'est-ce que l'historique", "n'efface pas l'historique", "what is browsing history", "don't clear the history", "j'ai effacé l'historique hier", "i cleared my history yesterday",
        "c'est quoi le mode lecture", "what is reader mode", "le pdf est illisible", "the pdf is unreadable", "comment faire un pdf", "how to make a pdf",
        "ma fenêtre est trop petite", "my window is too small", "n'efface pas la conversation", "don't delete this conversation", "la conversation était longue", "the conversation was long",
        "ta réponse est fausse", "your answer is wrong", "quel modèle es-tu", "which model are you", "les modèles sont lents", "models are slow",
        "à quelle heure sonne mon alarme", "what time is my alarm", "j'ai raté mon alarme", "i missed my alarm", "le minuteur a sonné", "the timer went off",
        "la luminosité me gêne", "the brightness bothers me", "le wi-fi ne marche pas", "the wifi is not working", "pourquoi le bluetooth est lent", "why is bluetooth slow",
        "la batterie chauffe", "the battery is hot", "mon disque est vieux", "my disk is old", "l'application a planté", "the app crashed", "j'aime cette application", "i like this app",
        "l'euro monte", "the dollar is falling", "paris est une belle ville", "new york is big", "le décalage horaire me fatigue", "jet lag makes me tired",
        "verrouille la porte", "lock the door", "ne verrouille pas l'écran", "don't lock the screen", "écran", "screen", "batterie", "battery", "wifi", "bluetooth",
    ];
    const REFUS_MESURE_2: &[&str] = &["l'onglet est vide", "the tab is empty", "la batterie est neuve", "the battery is new", "l'alarme est trop forte", "the alarm is too loud"];
    /// Lot 0 (03/12) : les commandes que l'appli faisait déjà (son, zoom, onglets, thème…), lues aussi par le JEPA action.
    const TOURNURES_0: &[(&str, &[&str], &[&str])] = &[
        ("apparence.sombre", &["passe en mode sombre", "mets le mode sombre", "active le mode sombre", "mode sombre", "passe l'écran en mode nuit", "mets le thème sombre", "switch to dark mode", "turn on dark mode", "dark mode", "enable dark mode", "use the dark theme"], &["assombris l'interface", "make the app dark"]),
        ("apparence.claire", &["passe en mode clair", "mets le mode clair", "active le mode clair", "mode clair", "mets le thème clair", "switch to light mode", "turn on light mode", "light mode", "enable light mode", "use the light theme"], &["repasse en clair", "go back to light mode"]),
        ("plein_ecran", &["passe en plein écran", "mets en plein écran", "plein écran", "active le plein écran", "mets l'application en plein écran", "go full screen", "full screen", "switch to full screen", "enter full screen", "make it full screen"], &["affiche en plein écran", "turn on full screen"]),
        ("haut_parleur.activer", &["remets le son", "active le son", "rallume le son", "rétablis le son", "remets le son s'il te plaît", "unmute", "turn the sound back on", "unmute the sound", "turn on the sound", "sound on"], &["rends-moi le son", "bring the sound back"]),
        ("haut_parleur.couper", &["coupe le son", "coupe tout le son", "mets en sourdine", "désactive le son", "sourdine", "mute", "mute the sound", "mute everything", "turn off the sound", "sound off"], &["fais silence", "silence the sound"]),
        ("zoom.agrandir", &["zoome", "agrandis le texte", "agrandis la page", "zoom avant", "grossis le texte", "fais un zoom avant", "zoom in", "make the text bigger", "enlarge the page", "bigger text"], &["augmente le zoom", "increase the zoom"]),
        ("zoom.reduire", &["dézoome", "dézoome un peu", "réduis le texte", "zoom arrière", "rapetisse la page", "fais un zoom arrière", "zoom out", "make the text smaller", "shrink the page", "smaller text"], &["diminue le zoom", "decrease the zoom"]),
        ("volume.monter", &["monte le volume", "augmente le volume", "plus fort", "monte le son", "volume plus fort", "turn up the volume", "volume up", "louder", "increase the volume", "turn it up"], &["pousse le volume", "raise the volume"]),
        ("volume.baisser", &["baisse le volume", "diminue le volume", "moins fort", "baisse le son", "volume moins fort", "turn down the volume", "volume down", "quieter", "lower the volume", "turn it down"], &["descends le volume", "reduce the volume"]),
        ("onglet.nouveau", &["ouvre un nouvel onglet", "nouvel onglet", "crée un nouvel onglet", "ouvre un onglet", "open a new tab", "new tab", "create a new tab", "open another tab"], &["lance un nouvel onglet", "give me a new tab"]),
        ("onglet.fermer", &["ferme l'onglet", "ferme cet onglet", "ferme l'onglet actuel", "close the tab", "close this tab", "close the current tab"], &["fais disparaître cet onglet", "shut this tab"]),
        ("page.precedente", &["reviens à la page précédente", "page précédente", "retour en arrière", "reviens en arrière", "go back", "go back one page", "previous page", "back to the previous page"], &["recule d'une page", "back one page"]),
        ("page.suivante", &["page suivante", "va à la page suivante", "avance d'une page", "go forward", "next page", "go to the next page", "forward one page"], &["passe à la page suivante", "move forward a page"]),
        ("navigation.privee", &["passe en navigation privée", "ouvre une fenêtre privée", "navigation privée", "mode privé", "go incognito", "private browsing", "open a private window", "incognito mode"], &["active la navigation privée", "start private browsing"]),
        ("page.recharger", &["recharge la page", "actualise la page", "rafraîchis la page", "recharge cette page", "reload the page", "refresh the page", "reload this page", "refresh"], &["relance la page", "reload it"]),
        ("lien.copier", &["copie le lien", "copie l'adresse de la page", "copie le lien de la page", "copy the link", "copy the page link", "copy the url", "copy this page's address"], &["mets le lien dans le presse-papiers", "grab the link"]),
        ("favoris.ajouter", &["ajoute la page aux favoris", "ajoute aux favoris", "mets la page en favori", "ajoute cette page à mes favoris", "bookmark this page", "add to bookmarks", "bookmark the page", "add this page to my bookmarks"], &["garde la page en favori", "save this page as a bookmark"]),
        ("cookies.effacer", &["efface les cookies", "supprime les cookies", "vide les cookies", "clear the cookies", "delete the cookies", "clear cookies"], &["nettoie les cookies", "wipe the cookies"]),
        ("site.aller", &["va sur <site>", "ouvre <site>", "ouvre le site <site>", "affiche <site>", "go to <site>", "open <site>", "open the website <site>", "visit <site>"], &["emmène-moi sur <site>", "take me to <site>"]),
        ("minuteur", &["lance un minuteur de <nombre> minutes", "minuteur de <nombre> minutes", "mets un minuteur de <nombre> minutes", "minuteur <nombre> minutes", "set a timer for <nombre> minutes", "start a <nombre> minute timer", "timer for <nombre> minutes", "<nombre> minute timer"], &["compte <nombre> minutes", "count down <nombre> minutes"]),
        ("conversation.nouvelle", &["nouvelle conversation", "commence une nouvelle conversation", "ouvre une nouvelle conversation", "new conversation", "start a new conversation", "start a new chat", "new chat"], &["repars d'une conversation vide", "begin a fresh chat"]),
    ];
    const REFUS_0: &[&str] = &[
        "le mode sombre est joli", "dark mode is nice", "n'active pas le mode sombre", "don't turn on dark mode", "le son est trop fort", "the sound is too loud", "j'ai coupé le son", "i muted the sound",
        "le zoom est bizarre", "the zoom is weird", "j'ai fermé l'onglet", "i closed the tab", "combien d'onglets", "how many tabs", "la page précédente était mieux", "the previous page was better",
        "les cookies c'est quoi", "what are cookies", "ne supprime pas les cookies", "don't delete the cookies", "j'aime ce site", "i like this website", "le minuteur est fini", "the timer is done",
        "la conversation est longue", "this chat is long", "le volume est bien", "the volume is fine", "le lien ne marche pas", "the link is broken", "ne recharge pas la page", "don't reload the page",
    ];
    /// Refus : les mêmes mots, sans ordre (question, passé, négation, avis, autre objet).
    const REFUS: &[&str] = &[
        "comment imprimer une page", "comment on imprime", "mon imprimante ne marche pas", "j'ai imprimé la page hier", "n'imprime pas la page", "n'imprime pas", "imprimer coûte cher", "la page est imprimée", "faut-il imprimer la page", "est-ce que tu as imprimé la page", "pourquoi imprimer",
        "how do i print a page", "how to print", "my printer is broken", "i printed the page yesterday", "don't print the page", "do not print", "printing is expensive", "the page is printed", "should i print the page", "did you print the page", "why print",
        "c'est quoi une capture d'écran", "comment faire une capture d'écran", "ne fais pas de capture d'écran", "j'ai fait une capture d'écran", "la capture d'écran est floue", "où vont les captures d'écran",
        "what is a screenshot", "how do i take a screenshot", "don't take a screenshot", "i took a screenshot", "the screenshot is blurry", "where do screenshots go",
        "pourquoi la page ne se traduit pas", "la page est en anglais", "est-ce que la page est traduite", "ne traduis pas la page", "la traduction de la page est mauvaise", "comment traduire une page",
        "why doesn't the page translate", "the page is in english", "is the page translated", "don't translate the page", "the translation of the page is bad", "how do i translate a page",
        "j'ai lu la page", "la page se lit bien", "est-ce que tu sais lire", "ne lis pas la page", "c'est long à lire", "j'aime lire",
        "i read the page", "the page reads well", "can you read", "don't read the page", "it's long to read", "i like reading",
        "où sont mes téléchargements", "mes téléchargements sont lents", "le téléchargement a échoué", "n'ouvre pas les téléchargements", "combien de téléchargements",
        "where are my downloads", "my downloads are slow", "the download failed", "don't open the downloads", "how many downloads",
        "cherche <texte>", "cherche <texte> sur internet", "search for <texte>", "search the web for <texte>", "find <texte> online",
        "la page", "cette page", "the page", "this page", "merci", "thanks", "bonjour", "hello",
    ];
    /// Tournures de refus gardées pour la mesure.
    const REFUS_MESURE: &[&str] = &[
        "comment marche l'impression", "l'impression a raté", "how does printing work", "the print failed",
        "à quoi sert une capture d'écran", "what are screenshots for", "la traduction est fausse", "the translation is wrong",
        "tu lis vite", "you read fast", "mes téléchargements sont pleins", "my downloads are full",
    ];
    const AVANT_FR: &[&str] = &["", "", "", "stp ", "s'il te plaît ", "pioupiou, "];
    const APRES_FR: &[&str] = &["", "", "", " stp", " s'il te plaît", " merci", " !", " ?"];
    const AVANT_EN: &[&str] = &["", "", "", "please ", "pioupiou, "];
    const APRES_EN: &[&str] = &["", "", "", " please", " thanks", " !", " ?"];

    fn anglais(t: &str) -> bool {
        t.split_whitespace().any(|m| matches!(m, "the" | "this" | "my" | "a" | "can" | "i" | "i'd" | "it" | "print" | "screenshot" | "find" | "search" | "translate" | "read" | "open" | "show" | "take" | "capture" | "how" | "what" | "don't" | "do" | "where" | "why" | "is" | "did" | "should" | "send" | "put" | "go" | "display" | "grab" | "make" | "look" | "thanks" | "hello" | "turn" | "set" | "switch" | "reopen" | "next" | "previous" | "scroll" | "lock" | "clear" | "delete" | "copy" | "export" | "save" | "start" | "stop" | "cancel" | "increase" | "lower" | "enable" | "disable" | "convert" | "battery" | "disk" | "new" | "bring" | "wake" | "remind" | "launch" | "exit" | "leave" | "quit" | "reset" | "minimize" | "hide" | "restore" | "time" | "reader" | "normal" | "erase" | "raise" | "decrease" | "more" | "less" | "alarm" | "reminder" | "top" | "bottom" | "mute" | "unmute" | "zoom" | "dark" | "light" | "full" | "go" | "reload" | "refresh" | "bookmark" | "volume" | "louder" | "quieter"))
    }

    fn habiller(a: &mut Alea, t: &str) -> String {
        let (avant, apres) = if anglais(t) { (AVANT_EN, APRES_EN) } else { (AVANT_FR, APRES_FR) };
        format!("{}{t}{}", avant[a.borne(avant.len())], apres[a.borne(apres.len())])
    }

    /// `n` demandes inventées (un tiers de refus) : (texte préparé, but, candidats).
    /// `mesure` : les tournures gardées, jamais vues à l'apprentissage.
    pub fn inventer(u: &Univers, n: usize, graine: u64, mesure: bool) -> Vec<(String, Vec<u16>, Vec<Vec<u16>>)> {
        let mut a = Alea::new(graine);
        let cands = candidats(u);
        (0..n)
            .map(|_| {
                // Sur 10 : 0-1 refus, 2 lot 2 (ordres et refus), 3 ordres du lot 2, 4 refus polis, 5 infinitifs, 6-7 lot 1, 8-9 lot 0.
                let tirage = a.borne(10);
                if tirage >= 8 {
                    if a.borne(4) == 0 {
                        let t = REFUS_0[a.borne(REFUS_0.len())];
                        (habiller(&mut a, t), vec![])
                    } else {
                        let (act, app, mes) = TOURNURES_0[a.borne(TOURNURES_0.len())];
                        let l = if mesure { mes } else { app };
                        let t = l[a.borne(l.len())];
                        (habiller(&mut a, t), but_de(u, act))
                    }
                } else if tirage == 2 {
                    if a.borne(3) == 0 {
                        let l = if mesure { REFUS_MESURE_2 } else { REFUS_2 };
                        let t = l[a.borne(l.len())];
                        (habiller(&mut a, t), vec![])
                    } else {
                        let (act, app, mes) = TOURNURES_2[a.borne(TOURNURES_2.len())];
                        let l = if mesure { mes } else { app };
                        let t = l[a.borne(l.len())];
                        (habiller(&mut a, t), but_de(u, act))
                    }
                } else if tirage == 3 && !mesure {
                    let (act, app, _) = TOURNURES_2[a.borne(TOURNURES_2.len())];
                    let t = app[a.borne(app.len())];
                    (habiller(&mut a, t), but_de(u, act))
                } else if !mesure && tirage == 5 {
                    // Une tournure polie suivie d'un infinitif, ou le vouvoiement.
                    let (act, fr, en, vous) = INFINITIFS[a.borne(INFINITIFS.len())];
                    let t = match a.borne(5) {
                        0 => vous[a.borne(vous.len())].to_string(),
                        1 | 2 => format!("{}{}", MODAUX_FR[a.borne(MODAUX_FR.len())], fr[a.borne(fr.len())]),
                        _ => format!("{}{}", MODAUX_EN[a.borne(MODAUX_EN.len())], en[a.borne(en.len())]),
                    };
                    (habiller(&mut a, &t), but_de(u, act))
                } else if !mesure && tirage == 4 {
                    let t = REFUS_POLIS[a.borne(REFUS_POLIS.len())];
                    (habiller(&mut a, t), vec![])
                } else if tirage < 2 {
                    let l = if mesure { REFUS_MESURE } else { REFUS };
                    { let t = l[a.borne(l.len())]; (habiller(&mut a, t), vec![]) }
                } else {
                    let (act, app, mes) = TOURNURES[a.borne(TOURNURES.len())];
                    let l = if mesure { mes } else { app };
                    { let t = l[a.borne(l.len())]; (habiller(&mut a, t), but_de(u, act)) }
                }
            })
            .map(|(t, b)| (preparer(&t).0, b, cands.clone()))
            .collect()
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn le_texte_cite_est_lu() {
            assert_eq!(preparer("Cherche « prix » dans la page"), ("cherche <texte> dans la page".into(), Some("prix".into())));
            assert_eq!(preparer("find the word price on this page"), ("find the word <texte> on this page".into(), Some("price".into())));
            assert_eq!(preparer("Imprime la page"), ("imprime la page".into(), None));
        }

        #[test]
        fn lire_ou_traduire_quoi() {
            assert!(page_nommee("lis la page à voix haute") && page_nommee("read this aloud") && page_nommee("lis-la"));
            assert!(!page_nommee("can you read aloud?") && !page_nommee("traduis en anglais"));
            assert!(ordre_complet("imprime la page", "page.imprimer") && ordre_complet("take a screenshot", "ecran.capturer") && ordre_complet("lis-moi la page", "page.lire"));
            assert!(!ordre_complet("capture", "ecran.capturer") && !ordre_complet("downloads...", "telechargements.ouvrir") && !ordre_complet("le mot <texte>", "page.chercher") && !ordre_complet("the word <texte>", "page.chercher"));
        }

        #[test]
        fn chaque_action_lue_existe() {
            let u = Univers::nouveau();
            for a in LUES {
                assert!(u.action(RICUICUI, a).is_some(), "{a}");
            }
            for (a, _, _) in TOURNURES {
                assert!(LUES.contains(a), "{a}");
            }
        }
    }
}

#[cfg(test)]
mod tests_commandes_installees {
    use super::commandes::{Commande, repondre};

    /// Les poids installés lisent les commandes du lot 1, et se taisent sur le reste.
    #[test]
    fn commandes_du_lot_1() {
        for (d, a) in [("imprime la page", "page.imprimer"), ("take a screenshot", "ecran.capturer"), ("traduis la page en anglais", "page.traduire"), ("open my downloads", "telechargements.ouvrir")] {
            assert_eq!(repondre(d, true), Commande::Faire { actions: vec![a.into()], cite: None }, "{d}");
        }
        for d in ["comment imprimer une page ?", "traduis « merci » en anglais", "can I open my downloads?", "quelle heure est-il ?"] {
            assert!(matches!(repondre(d, true), Commande::Abstention(_)), "{d}");
        }
    }
}
