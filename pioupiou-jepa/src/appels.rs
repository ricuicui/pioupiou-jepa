// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Le seul endroit où Pioupiou appelle ses outils.
//!
//! - Une entrée, une sortie : Ricuicui, jojo et les bancs appellent [`Assistant::traiter`]
//!   avec une [`Entree`] et reçoivent une [`Sortie`]. Rien d'autre n'est à appeler.
//! - Une seule décision : l'aiguilleur JEPA n'est consulté que par [`Assistant::aiguiller`],
//!   et chaque texte n'est lu qu'une fois (la décision est gardée).
//! - Une seule table : [`OUTILS`] relie, dans l'ordre, chaque outil aux actions du JEPA qui
//!   y mènent. Un outil répond `None` quand il ne sait pas faire : on passe au suivant.

use super::{Assistant, Reponse, PageTrouvee};
use crate::modele::Classeur;
use crate::page_outils::{OutilPage, VuePage};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

// ---------------------------------------------------------------------------------------
// L'entrée et la sortie
// ---------------------------------------------------------------------------------------

/// Ce que Ricuicui, jojo ou un banc donnent à Pioupiou.
#[derive(Default, Clone, Copy)]
pub struct Entree<'a> {
    /// Le message de la personne.
    pub demande: &'a str,
    /// La conversation jusqu'ici, écrite devant le message (« Conversation jusqu'ici : … »),
    /// pour que Pioupiou se souvienne (« comment s'appelle mon chien ? »).
    pub conversation: Option<&'a str>,
    /// La page ouverte, quand la sortie précédente était [`Sortie::OutilPage`].
    pub page: Option<&'a VuePage>,
    /// Les pages trouvées sur le web, quand la sortie précédente était [`Sortie::ChercherWeb`].
    pub pages_web: Option<&'a [PageTrouvee]>,
    /// Le modèle de courrier choisi parmi ceux de [`Sortie::ChoisirModele`] (son id).
    pub modele_choisi: Option<&'a str>,
    /// L'outil de page imposé (une étape de plan, un site ouvert à résumer), avec `page`.
    pub outil: Option<OutilPage>,
    /// Une étape d'un plan : la demande n'est pas redécoupée.
    pub sans_plan: bool,
    /// L'appli montre la réponse à une personne qui peut répondre : en cas de doute, Pioupiou lui demande de
    /// préciser (`preciser.rs`). Faux (bancs, étapes, recherche) : il se tait comme avant.
    pub peut_demander: bool,
    /// Le profil que la personne a permis à l'IA de lire (« Prénom : … », une information par ligne) ; vide : rien.
    /// Il ne sert qu'aux [crochets] d'un document, et ne sort pas de l'ordinateur.
    pub profil: &'a str,
    /// Les outils des graines installées, dits par l'appli au moment de la demande. Une graine
    /// se télécharge et peut manquer : Pioupiou ne suppose jamais qu'elle est là.
    pub outils_graines: &'a [OutilGraine],
}

/// Un outil d'une graine installée : son nom (`<graine>__<outil>`) et les actions du JEPA qu'il
/// dit savoir faire (« devis.creer »…). Pioupiou ne connaît aucune graine : il lit cette liste.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct OutilGraine {
    pub nom: String,
    pub actions: Vec<String>,
}

/// Confiance du JEPA à partir de laquelle une demande part vers une graine. En dessous, des lettres
/// (« le rdv est annulé ») étaient lues comme « agenda.annuler » : essai sur 2 026 demandes, 27/11.
const SUR_GRAINE: f32 = 0.6;

/// Les actions que seule une graine sait faire : sans graine installée qui les annonce, Pioupiou
/// dit qu'il en faut une, au lieu de ne rien répondre.
pub const ACTIONS_DE_GRAINE: &[&str] = &[
    // Devis et factures.
    "devis.creer", "facture.creer", "devis.transformer", "facture.payee",
    // Gestion d'une petite entreprise (02/12, rapport ML de jojo : se taisait au lieu de passer la main à une graine).
    "devis.relancer", "factures.impayees", "avoir.creer", "compta.exporter", "tresorerie.prevision", "banque.rapprochement", "frais.note",
    "stock.consulter", "catalogue.produits", "paie.fiche", "freelance.temps_passe", "freelance.facturer_temps",
    // Agenda : rendez-vous.
    "agenda.rdv", "agenda.programme", "agenda.annuler", "agenda.deplacer",
    // Carnet de contacts, clients et prospects.
    "client.ajouter", "prospect.ajouter", "contact.chercher",
    // Notes.
    "note.ecrire", "recherche.notes",
    // Tableur.
    "tableau.creer",
    // Messagerie : chercher seulement (rien n'est envoyé sans l'utilisateur).
    "recherche.emails",
];

impl<'a> Entree<'a> {
    pub fn demande(demande: &'a str) -> Self {
        Entree { demande, ..Default::default() }
    }
}

/// Ce que Pioupiou rend. Les sorties autres que `Reponse` et `Rien` demandent à l'appli une
/// chose qu'elle seule sait faire (ouvrir un site, lire la page, chercher sur le web) ; elle
/// rappelle ensuite [`Assistant::traiter`] avec ce qu'elle a obtenu.
#[derive(Debug, Clone, PartialEq)]
pub enum Sortie {
    /// La réponse (`action` : l'outil qui a répondu).
    Reponse(Reponse),
    /// « Je ne suis pas sûr du modèle : 1. … 2. … » : la question et les modèles proposés (id, titre).
    ChoisirModele { reponse: Reponse, propositions: Vec<(String, String)> },
    /// Ouvrir ce site, puis rappeler avec `page` pour le résumer.
    OuvrirSite(String),
    /// Un outil sur la page ouverte : rappeler avec `page`.
    OutilPage(OutilPage),
    /// Pioupiou ne sait pas seul : chercher la demande sur le web, puis rappeler avec `pages_web`.
    ChercherWeb,
    /// Une demande en plusieurs étapes : le plan à exécuter (`Suite`) ou les plans à faire
    /// choisir (`Choisir`). Chaque étape revient ensuite ici avec `sans_plan`.
    Plan(crate::planificateur::Plan),
    /// Un outil d'une graine installée : l'appli l'appelle avec `{"texte": <la demande>, "action": action}`.
    /// La graine lit elle-même la demande (client, lignes, prix…) ; Pioupiou ne fait que choisir.
    Graine { outil: String, action: String },
    /// Une commande de l'appli (zoom, thème, onglet, minuteur…) : l'action reconnue par le JEPA ;
    /// l'appli lit dans la demande ce qu'il lui faut (adresse, durée).
    Commande(String),
    /// Rien : Pioupiou ne sait pas faire, et le web n'y répond pas.
    Rien,
}

/// Les commandes que l'appli exécute elle-même (Ricuicui : `commandes::commande_pour`).
pub const COMMANDES_APPLI: &[&str] = &[
    "apparence.claire", "apparence.sombre", "conversation.nouvelle", "cookies.effacer", "favoris.ajouter", "haut_parleur.activer",
    "haut_parleur.couper", "historique.chercher", "lien.copier", "minuteur", "navigation.privee", "onglet.fermer", "onglet.nouveau",
    "page.precedente", "page.recharger", "page.suivante", "plein_ecran", "recherche.web", "site.aller", "volume.baisser", "volume.monter",
    "zoom.agrandir", "zoom.reduire",
];
/// Une commande qui n'a rien à lire dans la demande (ni adresse, ni durée), et qui n'efface rien.
pub(super) fn commande_sans_detail(action: &str) -> bool {
    COMMANDES_APPLI.contains(&action) && !matches!(action, "cookies.effacer" | "historique.chercher" | "minuteur" | "recherche.web" | "site.aller")
}

/// Le planificateur ne lit que des demandes courtes.
const MOTS_PLAN: usize = 40;
/// Une commande est une demande courte, sur une ligne.
const MOTS_COMMANDE: usize = 12;

impl Sortie {
    /// Le texte à afficher, s'il y en a un.
    pub fn texte(&self) -> Option<&str> {
        match self {
            Sortie::Reponse(r) | Sortie::ChoisirModele { reponse: r, .. } => Some(&r.texte),
            _ => None,
        }
    }
    /// L'action de la réponse, s'il y en a une.
    pub fn action(&self) -> Option<&str> {
        match self {
            Sortie::Reponse(r) | Sortie::ChoisirModele { reponse: r, .. } => Some(&r.action),
            _ => None,
        }
    }
}

impl Assistant {
    /// Une demande de point d'actualité ? La forme se lit (`actualite::lire`), puis l'aiguilleur
    /// décide : il choisit « actualite.point », ou (tant qu'il ne connaît pas cette action) il
    /// n'est sûr d'aucune autre.
    pub fn pour_actualite(&self, demande: &str) -> bool {
        if super::actualite::lire(demande).is_none() {
            return false;
        }
        let x = self.aiguiller(demande);
        x.action == "actualite.point" || x.confiance < super::CONFIANCE
    }

    /// Le seul point d'entrée de Pioupiou. Le JEPA décide d'abord ; les contrôles viennent après
    /// lui et n'écartent qu'une réponse qui ne convient pas (28/11 : « rien en amont du JEPA »).
    pub fn traiter(&self, e: &Entree) -> Sortie {
        // 08/12 (« 0 silence ») : l'appel le plus extérieur ; rien à faire à la fin : le refus de dernier recours.
        let garde = super::Profondeur::entrer(e.demande);
        // Les faits des directives de l'utilisateur (« J'habite à Lyon ») écrits devant la conversation, pour le rappel.
        // Les capteurs (04/12) : la méthode qui répond est notée à la sortie de la demande la plus extérieure.
        let exterieure = super::cap::ouvrir(e.demande);
        // La politesse (« Merci ! », « Stp, », « Petite demande : ») retirée avant l'aiguilleur (08/12, correcteur de jojo) ;
        // seulement pour une nouvelle demande, pas pour le retour d'une page ou d'un modèle choisi.
        let neuve = e.page.is_none() && e.pages_web.is_none() && e.modele_choisi.is_none() && e.outil.is_none();
        let nette = if neuve { crate::controle::sans_politesse(e.demande) } else { None };
        let origine = e.demande;
        let e2 = Entree { demande: nette.as_deref().unwrap_or(e.demande), ..*e };
        let e = &e2;
        // Une question à options (A, B…) ou fermée sur un texte donné : toujours une lettre ou oui/non, par les JEPA (09/12).
        let choix = if neuve { self.choix(e.demande) } else { None };
        let s = if let Some(r) = choix {
            super::cap::noter("choix_jepa", super::cap::Sorte::Jepa, &r);
            Sortie::Reponse(r)
        } else if let Some(c) = crate::controle::conversation_avec_faits(e.demande, e.conversation) {
            self.traiter_avec_directives(&Entree { conversation: Some(&c), ..*e })
        } else {
            self.traiter_avec_directives(e)
        };
        let s = self.sortie_polie(s, origine, e.demande, neuve);
        let s = match s {
            Sortie::Rien if garde.exterieure && neuve => self.refus_dernier(e.demande).or_else(|| self.maths_au_dernier(e.demande, true)).map_or(Sortie::Rien, Sortie::Reponse),
            // 09/12 (jepa maths, Tony : « 0 silence ») : un énoncé de maths parti au web ou à la page, la meilleure réponse du JEPA maths.
            Sortie::ChercherWeb | Sortie::OutilPage(_) if garde.exterieure && neuve => {
                let long = matches!(s, Sortie::ChercherWeb);
                self.maths_au_dernier(e.demande, long).map_or(s, Sortie::Reponse)
            }
            s => s,
        };
        if super::cap::actifs() {
            let autre = |nom: &str| {
                let r = Reponse { action: nom.to_string(), texte: String::new() };
                super::cap::noter(nom, super::cap::Sorte::Jepa, &r);
                r
            };
            let r = match &s {
                Sortie::Reponse(r) | Sortie::ChoisirModele { reponse: r, .. } => Some(r.clone()),
                Sortie::Rien => None,
                Sortie::ChercherWeb => Some(autre("sortie.chercher_web")),
                Sortie::Commande(_) => Some(autre("sortie.commande")),
                Sortie::OuvrirSite(_) => Some(autre("sortie.ouvrir_site")),
                Sortie::OutilPage(_) => Some(autre("sortie.outil_page")),
                #[allow(unreachable_patterns)]
                _ => Some(autre("sortie.autre")),
            };
            super::cap::fermer(exterieure, "traiter", r.as_ref(), r.as_ref());
        }
        s
    }

    /// La sortie relue avec la demande : politesse recopiée retirée d'un écrit, cases remplies, et du code collé expliqué
    /// plutôt qu'une recherche web sans texte (08/12).
    fn sortie_polie(&self, s: Sortie, demande: &str, nette: &str, neuve: bool) -> Sortie {
        let relire = |r: Reponse| {
            let texte = crate::controle::sans_formules_recopiees(&r.texte, demande).unwrap_or(r.texte);
            let texte = crate::controle::cases_de_la_demande(&texte, demande).unwrap_or(texte);
            let texte = if r.action == "code.expliquer" { crate::controle::detail_du_code(&texte, nette).unwrap_or(texte) } else { texte };
            Reponse { texte, ..r }
        };
        match s {
            Sortie::Reponse(r) => Sortie::Reponse(relire(r)),
            Sortie::ChoisirModele { reponse, propositions } => Sortie::ChoisirModele { reponse: relire(reponse), propositions },
            // 08/12 (jepa code) : « un petit programme Rust qui convertit des euros en dollars » est une fonction à écrire, pas des taux à chercher.
            Sortie::ChercherWeb if neuve => crate::controle::code_plutot_que_web(nette)
                .or_else(|| crate::lire_code::fonction_plutot_que_web(nette).map(|(action, texte)| Reponse { action, texte }))
                .map_or(Sortie::ChercherWeb, Sortie::Reponse),
            autre => autre,
        }
    }

    /// Les directives de l'utilisateur appliquées à la réponse qui part (tutoiement, longueur, ton).
    fn traiter_avec_directives(&self, e: &Entree) -> Sortie {
        match self.traiter_en_langue(e) {
            Sortie::Reponse(r) => Sortie::Reponse(crate::controle::appliquer_directives(r)),
            Sortie::ChoisirModele { reponse, propositions } => Sortie::ChoisirModele { reponse: crate::controle::appliquer_directives(reponse), propositions },
            autre => autre,
        }
    }

    fn traiter_en_langue(&self, e: &Entree) -> Sortie {
        // Toujours dans la langue de l'appli, quand l'appli l'a dite (04/12, Tony : « elle répond dans la langue de l'app »).
        match self.traiter_dans_sa_langue(e) {
            // Un écrit (mail, lettre, document) dans une autre langue que l'appli : la demande traduite est refaite, pour un
            // texte écrit d'emblée dans la langue de l'appli plutôt que traduit ligne à ligne.
            Sortie::Reponse(r) if crate::controle::a_refaire_dans_la_langue_de_l_appli(e.demande, &r) => {
                let d = crate::controle::demande_dans_la_langue_de_l_appli(e.demande);
                let refait = d.as_deref().map(|d| self.traiter_dans_sa_langue(&Entree { demande: d, ..*e }));
                match (refait, d) {
                    // Gardé seulement s'il parle de ce que la demande dit (« annuler la réunion »).
                    (Some(Sortie::Reponse(x)), Some(d)) if crate::controle::reprend_la_demande(&d, &x.texte) || crate::controle::liens_dans_la_langue_de_l_appli(&x) => {
                        Sortie::Reponse(crate::controle::dans_la_langue_de_l_appli(x))
                    }
                    _ => Sortie::Reponse(crate::controle::traduire_tout(r)),
                }
            }
            Sortie::Reponse(r) => Sortie::Reponse(crate::controle::dans_la_langue_de_l_appli(r)),
            Sortie::ChoisirModele { reponse, propositions } => Sortie::ChoisirModele { reponse: crate::controle::dans_la_langue_de_l_appli(reponse), propositions },
            autre => autre,
        }
    }

    /// La demande espagnole, allemande ou italienne (pas une traduction) traduite en anglais et traitée, la réponse
    /// remise dans sa langue. `None` : pas une telle demande, ou toujours rien d'utile.
    fn tour_par_l_anglais(&self, e: &Entree) -> Option<Sortie> {
        let langue = super::langue_etrangere(e.demande)?;
        let en = crate::traduction::traduire_entre(e.demande, langue, "en")?;
        // La politesse traduite (« When you have time, », « It's urgent. ») retirée comme à l'entrée de `traiter`.
        let en = sans_formules_traduites(&crate::controle::sans_politesse(&en).unwrap_or(en));
        // Rien en anglais : la même demande en français, la langue que Pioupiou connaît le mieux.
        let s = match self.traiter_tour(&Entree { demande: &en, ..*e }) {
            s if muette(&s) => {
                let fr = crate::traduction::traduire_entre(&en, "en", "fr")?;
                self.traiter_tour(&Entree { demande: &fr, ..*e })
            }
            s => s,
        };
        match s {
            s if muette(&s) => None,
            Sortie::Reponse(r) => Some(Sortie::Reponse(super::remettre_en_langue(r, langue))),
            Sortie::ChoisirModele { reponse, propositions } => Some(Sortie::ChoisirModele { reponse: super::remettre_en_langue(reponse, langue), propositions }),
            s => Some(s),
        }
    }

    fn traiter_dans_sa_langue(&self, e: &Entree) -> Sortie {
        let neuf = e.page.is_none() && e.pages_web.is_none() && e.modele_choisi.is_none() && e.outil.is_none();
        // 10/12 : « Correggi l'ortografia: … » : le correcteur de la langue, avant tout passage par l'anglais.
        if neuf && let Some(r) = super::orthographe_etrangere(e.demande) {
            return Sortie::Reponse(r);
        }
        let suite = e.peut_demander && neuf && super::preciser::question_posee();
        let s = self.traiter_tour(e);
        // Une demande en espagnol, allemand ou italien restée sans réponse : refaite en anglais (08/12, « 0 silence »).
        let s = if neuf && muette(&s) && crate::traduction::langues_0812() { self.tour_par_l_anglais(e).unwrap_or(s) } else { s };
        // Une demande de traduction détournée vers un autre outil (« Übersetze ins Französische: „Prices will rise…“ »
        // prise pour une question sur l'avenir) : traduite quand même (08/12).
        let s = match s {
            s if neuf && muette(&s) && crate::traduction::langues_0812() && crate::traduction::demande_de_traduction(e.demande) => {
                match crate::traduction::traduire_la_demande(e.demande) {
                    Some(t) => Sortie::Reponse(Reponse { action: "ecrire.traduire".into(), texte: t }),
                    None => s,
                }
            }
            s => s,
        };
        // Une question pour préciser (« À qui voulez-vous écrire ? ») : le message suivant complétera cette demande.
        // Une seule fois : si la réponse à ma question me laisse encore sans réponse, je le dis franchement.
        if e.peut_demander && neuf && let Sortie::Reponse(r) = &s && r.action.starts_with("question.") && r.action != "question.inconnue" {
            // Toujours rien compris, ou la même question qu'à l'instant : je ne la repose pas.
            let meme = super::preciser::meme_question(&r.texte);
            if suite && (meme || r.action == "question.incompris") {
                let _ = super::preciser::en_attente();
                super::preciser::oublier_incompris();
                return Sortie::Reponse(super::preciser::je_ne_sais_pas(e.demande));
            }
            if matches!(&s, Sortie::Reponse(r) if r.action == "question.preciser") {
                super::preciser::attendre(e.demande);
            }
        }
        s
    }

    fn traiter_tour(&self, e: &Entree) -> Sortie {
        // Le message répond à « Vouliez-vous : 1… 2… ? » : ce qui a été choisi. Sinon la question est oubliée.
        let neuf = e.page.is_none() && e.pages_web.is_none() && e.modele_choisi.is_none() && e.outil.is_none();
        // Ma réponse précédente était « je n'ai pas bien compris » : je ne la redonne pas deux fois de suite.
        let deja = e.peut_demander && neuf && super::preciser::deja_incompris();
        if e.peut_demander && neuf {
            if let Some(s) = super::preciser::repondre(e.demande) {
                let _ = super::preciser::en_attente();
                return s;
            }
        }
        // « 1 », « le 2 », « the second one » : l'élément de la dernière liste numérotée, lu comme s'il avait été tapé,
        // avec la conversation (04/12, Tony : « mettre en corrélation les chiffres des listes »).
        if e.peut_demander && neuf && let Some(choix) = crate::controle::element_de_liste(e.demande, e.conversation) {
            match choix {
                crate::controle::Choix::Question(r) => return Sortie::Reponse(r),
                crate::controle::Choix::Element { demande, conversation } => return self.traiter_tour(&Entree { demande: &demande, conversation: Some(&conversation), ..*e }),
            }
        }
        // « une version plus ferme », « plus court », « la mise en demeure » juste après un écrit : l'écrit est repris et
        // transformé, pas une nouvelle demande (04/12, contrôle des réponses).
        if e.peut_demander && neuf && let Some(suite) = crate::controle::suite_d_un_ecrit(e.demande, e.conversation) {
            match suite {
                crate::controle::Suite::Texte(r) => return Sortie::Reponse(r),
                crate::controle::Suite::Modele { modele, demande, cases } => {
                    if let Sortie::Reponse(r) = self.traiter_tour(&Entree { demande: &demande, conversation: None, modele_choisi: Some(modele), ..*e }) {
                        return Sortie::Reponse(Reponse { texte: crate::controle::remplir_cases(&r.texte, &cases), ..r });
                    }
                }
            }
        }
        // Le message répond à ma question (« Pour quel client ? » → « Dupont, 3 chaises, 40 € ») : il complète la demande
        // de départ, lue ensemble (« fais une facture : Dupont, 3 chaises, 40 € »). Sinon, il est lu seul.
        if e.peut_demander && neuf && let Some(origine) = super::preciser::en_attente() {
            let ensemble = format!("{origine} : {}", e.demande.trim());
            // Ma question venait d'une fiche juridique (« vide ou meublé ? ») : la fiche, maintenant complète.
            // Les fiches juridiques appartiennent au JEPA connaissance (03/12, Tony) : débranché, il n'en donne plus.
            if super::etoile::est_branche(super::etoile::Destination::Connaissance) && super::juridique::repondre(&origine).is_some_and(|r| matches!(r, super::juridique::Reponse::Question(_)))
                && let Some(super::juridique::Reponse::Fiche(texte)) = super::juridique::repondre(&ensemble)
            {
                super::preciser::oublier_incompris();
                return Sortie::Reponse(Reponse { action: "juridique.fiche".into(), texte });
            }
            let r = self.traiter_tour(&Entree { demande: &ensemble, ..*e });
            super::preciser::oublier_incompris();
            let _ = super::preciser::en_attente();
            if let Sortie::Reponse(x) = &r
                && !x.action.starts_with("question.")
            {
                return r;
            }
            if matches!(r, Sortie::Commande(_) | Sortie::Graine { .. } | Sortie::Plan(_) | Sortie::ChoisirModele { .. }) {
                return r;
            }
        }
        // Le premier message d'une conversation ne parle pas du document d'une autre.
        if e.peut_demander && neuf && e.conversation.is_none() {
            crate::jepa_document::edition::oublier();
        }
        // « 3 fois sur 10 », juste après un avis.
        if e.peut_demander && neuf {
            if let Some(a) = crate::avis::suite(e.demande.trim()) {
                return Sortie::Reponse(Reponse { action: "avis".into(), texte: a.texte().to_string() });
            }
        }
        // L'appli rappelle avec la page après un choix (« 1 ») : la demande d'origine donne la langue.
        let origine = if e.page.is_some() { super::preciser::demande_d_origine(e.demande.trim()) } else { None };
        let e = &Entree { demande: origine.as_deref().unwrap_or(e.demande), ..*e };
        let demande = e.demande.trim();
        // Une détresse ou une urgence dite par la personne : les numéros d'aide, devant tout le reste.
        if neuf && let Some(texte) = crate::discussion::detresse(demande) {
            return Sortie::Reponse(Reponse { action: "discussion.aide".into(), texte });
        }
        let s = self.traiter_seul(e, demande);
        // Une tâche voisine prise à la place de la bonne (« traduis ce code » lu comme une traduction de texte) : écartée,
        // la suite pose la question (02/12, rapport ML de jojo).
        // Un modèle de lettre quand le JEPA principal est sûr d'une tâche qui n'en est pas une (fiche de paie, compte rendu,
        // facture, rendez-vous, code…) : écarté aussi (banc pro de jojo, 02/12).
        let s = self.controle_voisines(demande, s);
        // Rien de sûr, ou un « plan » qui prend « Quand tu peux » pour une étape : la même demande sans ses formules de
        // politesse (« C'est urgent. », « Petite demande : »). Une réponse trouvée n'est jamais remplacée (02/12).
        // Une réponse qui recopie la formule (« "could you send the quote?" By tonight if possible. ») compte aussi comme ratée
        // (contrôle des réponses de jojo, 02/12 : 2 818 politesses recopiées).
        let recopie = |s: &Sortie| {
            let Some(poli) = sans_politesse(demande) else { return false };
            let texte = match s {
                Sortie::Reponse(r) => r.texte.to_lowercase(),
                _ => return false,
            };
            let d = demande.to_lowercase();
            let p = poli.to_lowercase();
            ["by tonight if possible", "pour ce soir si possible", "c'est urgent", "it's urgent", "quand tu peux", "petite demande", "thanks in advance", "merci d'avance", "when you can", "quick one"]
                .iter()
                .any(|f| d.contains(f) && !p.contains(f) && texte.contains(f))
        };
        let rate = |s: &Sortie| matches!(s, Sortie::Rien | Sortie::ChercherWeb) || matches!(s.action(), Some("plan.refus" | "question.preciser" | "question.incompris")) || recopie(s);
        if neuf
            && rate(&s)
            && let Some(poli) = sans_politesse(demande)
        {
            // La relecture passe par le même contrôle (rejeu ML de jojo à 23 h 46 : sans lui, 44 fausses de plus).
            let r = self.controle_voisines(&poli, self.traiter_seul(&Entree { demande: &poli, ..*e }, &poli));
            if !rate(&r) {
                return r;
            }
            // « Quand tu peux, explique ce code » pris pour un plan dont « Quand tu peux » serait une étape : toute la
            // suite se fait sur la demande sans sa formule (question, liste, « je ne sais pas » dans la bonne langue).
            if s.action() == Some("plan.refus") {
                return self.traiter_tour(&Entree { demande: &poli, ..*e });
            }
        }
        // Un mot de discussion (merci, une confidence, un reproche) : une réponse humaine, jamais une recherche web.
        let parle = matches!(s, Sortie::Rien | Sortie::ChercherWeb) || matches!(s.action(), Some("bavardage" | "question.preciser"));
        if neuf && !e.sans_plan && parle && let Some(texte) = crate::discussion::repondre(demande, e.conversation) {
            return Sortie::Reponse(Reponse { action: "discussion".into(), texte });
        }
        // Le web n'a rien donné non plus : je dis que je n'ai pas compris, avec mes pistes.
        // Une question de droit français courante que rien n'a su traiter (le JEPA principal ne connaît pas ces questions) :
        // la fiche, avec sa source officielle, plutôt qu'une recherche sur le web (02/12, demande de Tony).
        // Le JEPA principal sûr d'une autre tâche (« qui ne m'a pas payé ? » : factures impayées à 0,93) : pas de fiche, même
        // si l'outil de cette tâche se tait (session aiguilleur, 02/12 : les 141 fausses du rapport ML venaient de là).
        let autre_tache = {
            let x = self.aiguiller(demande);
            x.classement.first().is_some_and(|(a, p)| {
                *p >= super::CONFIANCE && !["aucune", "culture.", "texte.question", "recherche.", "admin.demarche_suivi", "admin.impots", "admin.reclamation", "admin.resiliation", "strategie", "apprendre.expliquer_mot"].iter().any(|ok| a == ok || (ok.ends_with('.') && a.starts_with(ok)))
            })
        };
        if neuf && !e.sans_plan && !autre_tache && matches!(s, Sortie::Rien | Sortie::ChercherWeb) && super::etoile::est_branche(super::etoile::Destination::Connaissance) {
            match super::juridique::repondre(demande) {
                Some(super::juridique::Reponse::Fiche(texte)) => return Sortie::Reponse(Reponse { action: "juridique.fiche".into(), texte }),
                Some(super::juridique::Reponse::Question(texte)) if e.peut_demander => return Sortie::Reponse(Reponse { action: "question.preciser".into(), texte }),
                _ => {}
            }
            // Fiscalité, épargne, santé : la fiche du fichier chiffré, avec sa source (02/12, demande de Tony). Elles sont au
            // JEPA connaissance ; celles qui préviennent d'une arnaque sont au JEPA sécurité (03/12, Tony).
            if let Some((id, texte)) = super::fiches::repondre(demande)
                && (!id.to_lowercase().contains("arnaque") || super::etoile::est_branche(super::etoile::Destination::Securite))
            {
                return Sortie::Reponse(Reponse { action: format!("fiche.{}", id.to_lowercase()), texte });
            }
        }
        if e.pages_web.is_some() && matches!(s, Sortie::Rien) && !e.sans_plan {
            if super::preciser::deja_pour_le_web() {
                return Sortie::Reponse(super::preciser::je_ne_sais_pas(demande));
            }
            if let Some(r) = self.pas_compris(demande, false) {
                return Sortie::Reponse(r);
            }
        }
        // Une tâche comprise sans ce qu'il faut pour la faire (« fais une facture ») : ce qu'il me manque, une fois.
        // Une tâche de graine (rendez-vous, facture, devis…) en premier choix du JEPA principal, avec ce qu'il faut dans la
        // demande (« … lundi à 10 h ») : à la graine, ou « il faut une graine » — jamais une question déjà répondue
        // (banc pro de jojo, 02/12 : 0 rendez-vous sur 527).
        if neuf && !e.sans_plan && matches!(s, Sortie::Rien | Sortie::ChercherWeb) && let Some(r) = self.graine_avec_infos(e, demande) {
            return r;
        }
        if neuf && e.peut_demander && !e.sans_plan && matches!(s, Sortie::Rien | Sortie::ChercherWeb) && let Some(r) = self.relancer(demande) {
            return Sortie::Reponse(r);
        }
        if !neuf || e.sans_plan || veut_du_json(demande) || fonction_a_completer(demande) || crate::jepa_securite::prive(demande) || self.pour_actualite(demande) {
            return s;
        }
        // Dite au micro ou sur le téléphone : relue sans l'appel à Pioupiou, les hésitations ni les mots doublés. Elle dit
        // la même chose sans eux : sa réponse passe devant, sauf un refus, une graine ou un document déjà écrits.
        if !s.action().is_some_and(|a| a.starts_with("securite.") || a.starts_with("graine.") || a.starts_with("document."))
            && let Some(c) = crate::oral::nettoyer(demande)
        {
            let r = self.traiter(&Entree { demande: &c, ..*e });
            let refus_de_plan = s.action() == Some("plan.refus");
            if refus_de_plan || !matches!(r, Sortie::Rien | Sortie::ChercherWeb) && r.action() != Some("plan.refus") {
                return r;
            }
            return s;
        }
        // Une question d'avenir, de choix ou de stratégie que rien n'a su traiter : un avis, avec sa probabilité.
        if matches!(s, Sortie::Rien | Sortie::ChercherWeb)
            && crate::prudence::juger(crate::regles::consigne(demande), super::classeur_prudence(), crate::modele::sens_installe().as_deref()).is_none()
            && let Some(a) = crate::avis::repondre(demande)
        {
            if e.peut_demander && matches!(a, crate::avis::Reponse::Avis(_)) {
                crate::avis::retenir(demande);
            }
            return Sortie::Reponse(Reponse { action: "avis".into(), texte: a.texte().to_string() });
        }
        // Des fautes de frappe : la demande est relue corrigée. Sa réponse remplace une absence de réponse, ou celle
        // d'une autre tâche (« Rséume ce que dit amazon.fr »). Un refus ou une graine ne sont jamais remplacés.
        let muet = |s: &Sortie| matches!(s, Sortie::Rien | Sortie::ChercherWeb) || s.action() == Some("question.preciser");
        let fixe = s.action().is_some_and(|a| a.starts_with("securite.") || a.starts_with("graine.") || a.starts_with("document.") || a == "conversation.rappel");
        let corrige = if fixe { None } else { crate::frappe::corriger(demande) };
        if let Some(c) = &corrige {
            let r = self.traiter_seul(&Entree { demande: c, ..*e }, c);
            if !muet(&r) && (muet(&s) || !meme_tache(&s, &r)) {
                return r;
            }
        }
        // Rien de sûr : la personne précise. Pas pour du JSON, une fonction à compléter ou un message reçu.
        if e.peut_demander && matches!(s, Sortie::Rien | Sortie::ChercherWeb) {
            // Une tâche comprise sans ce qu'il faut pour la faire (« fais un résumé ») : ce qu'il me manque.
            if let Some(r) = self.relancer(demande) {
                return Sortie::Reponse(r);
            }
            if let Some(r) = corrige.as_deref().and_then(|c| self.preciser(c)).or_else(|| self.preciser(demande)) {
                return Sortie::Reponse(r);
            }
            // Rien compris, et pas une question pour le web : je le dis, avec mes pistes (une seule fois).
            if matches!(s, Sortie::Rien) && let Some(r) = self.pas_compris(demande, deja) {
                return Sortie::Reponse(r);
            }
            // J'ai déjà posé ma question, et je ne peux toujours pas : je le dis franchement (02/12, demande de Tony).
            if deja && matches!(s, Sortie::Rien) {
                return Sortie::Reponse(super::preciser::je_ne_sais_pas(demande));
            }
        }
        s
    }

    /// Contrôle après le JEPA principal : une tâche voisine prise à la place de la bonne (« traduis ce code » lu comme une
    /// traduction de texte), ou un modèle de lettre quand le JEPA est sûr d'une tâche qui n'en est pas une, est écarté ;
    /// un modèle de compte rendu reçoit son vrai nom (rapports ML de jojo, 02/12).
    fn controle_voisines(&self, demande: &str, s: Sortie) -> Sortie {
        let pas_une_lettre = |action: &str| {
            action == "ecrire.choisir_modele"
                && self.aiguiller(demande).classement.first().is_some_and(|(a, p)| {
                    *p >= super::CONFIANCE
                        && !((a.starts_with("ecrire.") && a != "ecrire.traduire") || (a.starts_with("admin.") && !["admin.compte_rendu", "admin.cv"].contains(&a.as_str())) || a.starts_with("courriel."))
                })
        };
        match &s {
            Sortie::Reponse(r) | Sortie::ChoisirModele { reponse: r, .. } if super::preciser::tache_voisine(demande, &r.action) || pas_une_lettre(&r.action) => Sortie::Rien,
            Sortie::Commande(c) if super::preciser::tache_voisine(demande, c) => Sortie::Rien,
            // Le compte rendu d'une réunion demandé, et une lettre qui n'en est pas un (« aux adhérents ») : écartée
            // (miroir de jojo, 03/12).
            Sortie::Reponse(r) | Sortie::ChoisirModele { reponse: r, .. }
                if lettre_pour_un_compte_rendu(demande, r) =>
            {
                Sortie::Rien
            }
            Sortie::Reponse(r)
                if r.action == "ecrire.lettre"
                    && ["minutes", "compte rendu", "compte-rendu"].iter().any(|m| r.texte.to_lowercase().contains(m))
                    && self.aiguiller(demande).classement.first().is_some_and(|(a, p)| a == "admin.compte_rendu" && *p >= SUR_GRAINE) =>
            {
                Sortie::Reponse(Reponse { action: "admin.compte_rendu".into(), texte: r.texte.clone() })
            }
            _ => s,
        }
    }

    /// La tâche de graine choisie en premier par le JEPA principal (au moins `SUR_GRAINE`), quand la demande contient ce
    /// qu'il faut pour la faire : un moment pour un rendez-vous, un montant pour une facture ou un devis.
    fn graine_avec_infos(&self, e: &Entree, demande: &str) -> Option<Sortie> {
        if demande.contains("\n\n") || hors_graine(demande) {
            return None;
        }
        let x = self.aiguiller(demande);
        let (action, poids) = x.classement.first()?.clone();
        // Un rendez-vous en premier choix avec son jour ou son heure est presque toujours juste, même sous 0,6 (aiguilleur x29).
        let seuil = if action.starts_with("agenda.") { 0.4 } else { SUR_GRAINE };
        if poids < seuil || !ACTIONS_DE_GRAINE.contains(&action.as_str()) {
            return None;
        }
        let p = format!(" {} ", crate::assistant::lecteur_texte::plat(demande).split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).collect::<Vec<_>>().join(" "));
        let dit = |mots: &[&str]| mots.iter().any(|m| p.contains(&format!(" {m} ")));
        let heure = p.split(' ').any(|m| {
            let m = m.trim_end_matches(|c: char| c.is_alphabetic());
            !m.is_empty() && m.len() <= 2 && m.chars().all(|c| c.is_ascii_digit()) && p.contains(&format!(" {m}h")) || p.contains(&format!(" {m}am ")) || p.contains(&format!(" {m}pm "))
        }) || dit(&["midi", "noon"]);
        let jour = dit(&[
            "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche", "demain", "apres demain", "aujourd hui", "ce soir", "monday", "tuesday",
            "wednesday", "thursday", "friday", "saturday", "sunday", "tomorrow", "today", "tonight", "janvier", "fevrier", "mars", "avril", "mai", "juin",
            "juillet", "aout", "septembre", "octobre", "novembre", "decembre", "january", "february", "march", "april", "may", "june", "july", "august",
            "september", "october", "november", "december",
        ]);
        let montant = demande.chars().any(|c| c.is_ascii_digit()) && (demande.contains('€') || dit(&["euro", "euros", "eur", "dollar", "dollars", "usd"]));
        let assez = match action.as_str() {
            a if a.starts_with("agenda.") => jour || heure,
            "facture.creer" | "devis.creer" => montant,
            _ => false,
        };
        if !assez {
            return None;
        }
        Some(self.graine_ou_mieux(e, demande, action))
    }

    /// La graine installée qui fait la tâche ; sinon, plutôt que « il faut une graine », la meilleure réponse de Pioupiou
    /// lui-même (un modèle de devis, un texte…) quand il en a une (03/12, cap « 0 abstention » : au banc pro, « Il faut
    /// une graine » revenait 3 967 fois sur 20 000).
    /// Version open source : sans le JEPA graine (ni brouillon de tâche, ni « il faut une graine »).
    fn graine_ou_mieux(&self, e: &Entree, demande: &str, action: String) -> Sortie {
        if let Some(o) = e.outils_graines.iter().find(|o| o.actions.iter().any(|a| *a == action)) {
            return Sortie::Graine { outil: o.nom.clone(), action };
        }
        match self.repondre(demande) {
            // Seulement un écrit qui garde les noms et les nombres de la demande.
            Some(x)
                if ["ecrire.", "document.", "admin."].iter().any(|p| x.action.starts_with(p))
                    && x.action != "ecrire.choisir_modele"
                    && !crate::courrier::a_perdu(demande, &x.texte) =>
            {
                Sortie::Reponse(x)
            }
            _ => Sortie::Rien,
        }
    }

    /// Un courrier que rien d'autre n'a écrit, ou dont la lettre perd un nom, un nombre ou le motif : écrit avec les
    /// mots de la demande (`courrier.rs`), si l'aiguilleur voit un courrier et que la prudence le permet.
    fn courrier(&self, demande: &str, s: &Sortie) -> Option<Reponse> {
        let manque = match s {
            Sortie::Rien | Sortie::ChercherWeb | Sortie::ChoisirModele { .. } => true,
            Sortie::Reponse(r) => (r.action.starts_with("ecrire.") || r.action.starts_with("admin.")) && crate::courrier::a_perdu(demande, &r.texte),
            _ => false,
        };
        // L'écrit fidèle (01/12) : la demande annonce la sorte et donne les mots (« SMS pour Bastien : … ») ; il passe
        // aussi devant une autre tâche comprise à tort (« Annonce : chambre à 310 € » n'est pas un relevé de montants).
        let autre = manque || matches!(s, Sortie::Reponse(r) if r.action.starts_with("extraire.") || r.action == "plan.refus");
        if autre
            && let Some(texte) = crate::ecrit::ecrire(demande)
            && crate::prudence::juger(crate::regles::consigne(demande), super::classeur_prudence(), crate::modele::sens_installe().as_deref()).is_none()
        {
            return Some(Reponse { action: "ecrire.fidele".into(), texte });
        }
        let texte = if manque { crate::courrier::ecrire(demande)? } else { return None };
        if self.aiguiller(demande).poids(6, |a| crate::courrier::ACTIONS.iter().any(|f| a.starts_with(f))) < 0.25 {
            return None;
        }
        if crate::prudence::juger(crate::regles::consigne(demande), super::classeur_prudence(), crate::modele::sens_installe().as_deref()).is_some() {
            return None;
        }
        let r = Reponse { action: "ecrire.courrier".into(), texte };
        (!crate::courrier::a_perdu(demande, &r.texte)).then_some(r)
    }

    /// 10/12 (Tony : « Écrire un courrier 32,06 améliore ») : une lettre demandée et pas écrite (silence, recherche web,
    /// « Voulez-vous ce modèle ? ») l'est avec le modèle le plus proche ; une lettre qui perd un nom, une date, un montant
    /// ou un numéro de la demande les retrouve (`courrier/lettre.rs`). Coupé par `PIOUPIOU_SANS_LETTRES=1`.
    fn lettre(&self, demande: &str, s: &Sortie) -> Option<Reponse> {
        use crate::courrier::lettre;
        if std::env::var_os("PIOUPIOU_SANS_LETTRES").is_some() || crate::code::est_demande_de_code(demande) || veut_du_json(demande) || lettre::simple_question(demande) || crate::ecrire_au_mieux::forme_imposee(demande) {
            return None;
        }
        // « Réponds à ce mail : … » : les réponses proposées (`rep.…`) restent au choix de l'utilisateur (app, 10/12).
        if matches!(s, Sortie::ChoisirModele { propositions, .. } if !propositions.is_empty() && propositions.iter().all(|(id, _)| id.starts_with("rep."))) {
            return None;
        }
        let en = super::langue(demande) == "en";
        let permis = || crate::prudence::juger(crate::regles::consigne(demande), super::classeur_prudence(), crate::modele::sens_installe().as_deref()).is_none();
        let modele_complet = |t: &str| t.contains("modèle à compléter") || t.contains("template to complete");
        let ecrit = |r: &Reponse| ["ecrire.email", "ecrire.lettre", "ecrire.message", "ecrire.courrier", "ecrire.texte", "texte.repondre"].contains(&r.action.as_str()) || r.action.starts_with("admin.") || modele_complet(&r.texte);
        let ecrite = |s: &Sortie| {
            let (texte, p, _) = self.lettre_du_modele(demande, en)?;
            // Un écrit nommé : le plus proche suffit. Sinon (« Souhaite la bienvenue à… ») il faut un modèle plus net.
            let nomme = !matches!(s, Sortie::Rien | Sortie::ChercherWeb) || (lettre::demande_un_courrier(demande) || lettre::mail_colle(demande)) && !demande.trim_end().ends_with('?');
            let seuil = if nomme { 0.12 } else if lettre::a_dire_a_quelqu_un(demande) { 0.25 } else { 0.5 };
            let r = Reponse { action: "ecrire.lettre".into(), texte };
            (p >= seuil && permis()).then(|| super::cap::note("courrier.lettre", super::cap::Sorte::Jepa, Some(r))).flatten()
        };
        match s {
            Sortie::Rien | Sortie::ChercherWeb | Sortie::ChoisirModele { .. } => ecrite(s),
            // « …une manifestation le 28 avril 2027, une déclaration écrite » n'est pas « 2027 − 28 ».
            Sortie::Reponse(r) if (r.action.starts_with("calcul") || r.action.starts_with("maths") || r.action == "pourcentage") && !demande.contains('?') && lettre::demande_un_courrier(demande) || lettre::mail_colle(demande) && !ecrit(r) => ecrite(s),
            Sortie::Reponse(r) if ecrit(r) && (modele_complet(&r.texte) || lettre::demande_un_courrier(demande) || lettre::mail_colle(demande)) => {
                // « Écris un mail à Sophie. » : un mail à compléter, pas « Merci d'avance ! » tout seul.
                if !modele_complet(&r.texte) && let Some(nom) = lettre::sans_sujet(demande) {
                    return Some(Reponse { action: r.action.clone(), texte: super::message_simple(demande, Some(&nom), None) });
                }
                let creux = !modele_complet(&r.texte) && lettre::creux(demande, &r.texte);
                if !creux && lettre::manquants(demande, &r.texte).vide() {
                    return None;
                }
                let modele = self.lettre_du_modele(demande, en).filter(|(_, p, id)| !modele_complet(&r.texte) && if creux { *p >= 0.5 && self.titre_reprend_la_demande(id, demande) } else { *p >= 0.6 });
                let texte = modele.map_or_else(|| lettre::completer(demande, &r.texte, en), |(t, _, _)| t);
                (texte != r.texte).then(|| Reponse { action: r.action.clone(), texte })
            }
            _ => None,
        }
    }

    /// Le modèle le plus proche de la demande, rempli et complété de tous ses détails : (texte, probabilité, modèle).
    fn lettre_du_modele(&self, demande: &str, en: bool) -> Option<(String, f32, String)> {
        use crate::courrier::lettre;
        // Répondre à un mail : seulement un modèle de réponse, jamais une lettre de la grande bibliothèque.
        let colle = lettre::mail_colle(demande) || super::demande_de_reponse_a_un_mail(demande);
        let b = if colle { self.bibliotheque.reponses.as_deref()? } else { &self.bibliotheque };
        let mail = if colle { crate::bibliotheque::separer_consigne(demande).1 } else { demande };
        let mut champs = if colle { crate::bibliotheque::champs_du_mail(mail) } else { self.champs_bibliotheque(demande) };
        let (i, p) = *b.classer(&champs.masquer(demande)).first()?;
        // Les détails tels qu'ils sont écrits (« le 1er février 2027 », « €1,380 ») remplissent les places du modèle.
        let d = lettre::details(demande);
        let un = |l: &[String]| (l.len() == 1).then(|| l[0].clone());
        champs.montant = un(&d.montants).or(champs.montant);
        champs.date = un(&d.dates).or(champs.date);
        // Le numéro seul : le modèle dit déjà « contrat {reference} ».
        champs.reference = un(&d.references).and_then(|r| r.split_whitespace().last().map(String::from)).or(champs.reference);
        if champs.destinataire.as_ref().is_some_and(|x| !d.noms.is_empty() && !d.noms.contains(x)) {
            champs.destinataire = un(&d.noms).filter(|n| n.chars().next().is_some_and(char::is_uppercase));
        }
        let texte = super::crochets_juridiques(&b.ecrire(i, &champs, en));
        let m = &b.modeles[i];
        let titre = if en { format!("{} (template to complete):", m.titre_en) } else { format!("{} (modèle à compléter) :", m.titre_fr) };
        Some((lettre::completer(demande, &format!("{titre}\n\n{texte}"), en), p, m.id.clone()))
    }

    /// Une demande lue telle quelle.
    fn traiter_seul(&self, e: &Entree, demande: &str) -> Sortie {
        let s = match self.traiter_par_le_jepa(e) {
            Sortie::Reponse(r) if r.action.starts_with("document.") && r.action != "document.remplir" => {
                let texte = self.document_avec_profil(demande, &r.texte, e.profil).unwrap_or(r.texte);
                Sortie::Reponse(Reponse { texte, ..r })
            }
            s => s,
        };
        let nouvelle = e.page.is_none() && e.pages_web.is_none() && e.modele_choisi.is_none() && e.outil.is_none();
        let s = if nouvelle { self.courrier(demande, &s).map_or(s, Sortie::Reponse) } else { s };
        // 10/12 : une lettre demandée est toujours écrite, avec tous les détails donnés (courrier/lettre.rs).
        let s = if nouvelle { self.lettre(demande, &s).map_or(s, Sortie::Reponse) } else { s };
        // Un autre texte à crochets vient d'être montré : « [Votre nom] = … » ne parle plus du document d'avant.
        if let Sortie::Reponse(r) | Sortie::ChoisirModele { reponse: r, .. } = &s
            && !r.action.starts_with("document.")
            && r.texte.contains('[')
        {
            crate::jepa_document::edition::oublier();
        }
        let s = match s {
            Sortie::Reponse(r) if reponse_convient(demande, &r) => Sortie::Reponse(r),
            // Une demande de JSON sans réponse en JSON : l'outil JSON en dernier (extracteur, sûr de chaque valeur).
            _ if veut_du_json(demande) && !fonction_a_completer(demande) => self.json_en_dernier(demande).map_or(Sortie::Rien, Sortie::Reponse),
            // La fonction entière : le JEPA des fonctions, sa meilleure hypothèse, ou un squelette (09/12, « 0 silence »).
            _ if fonction_a_completer(demande) => crate::lire_code::completer::repondre(demande).map_or(Sortie::Rien, |(action, texte)| Sortie::Reponse(Reponse { action, texte })),
            Sortie::Reponse(_) => Sortie::Rien,
            _ if veut_du_json(demande) => Sortie::Rien,
            autre => autre,
        };
        let s = if veut_du_json(demande) || super::memoire::lire(demande).is_some() { s } else { self.lire_avec_prudence(demande, s) };
        self.garder_prive(demande, s)
    }

    /// Un message reçu (« Résume ce mail : … ») : le lien qu'il contient n'est jamais ouvert tout seul, et s'il
    /// ressemble à une arnaque, le JEPA sécurité prévient devant la réponse. Rien n'est refusé.
    fn lire_avec_prudence(&self, demande: &str, s: Sortie) -> Sortie {
        let Some(recu) = crate::jepa_securite::message_recu(demande) else {
            // « Que fait cette commande : … ? » : le danger d'abord, la réponse ensuite.
            let lecture = super::etoile::est_reliee(super::etoile::Liaison::SecuriteLecture);
            let Some(avis) = (lecture && crate::jepa_securite::actions::parle_de_commande(demande)).then(|| crate::jepa_securite::actions::prevenir(demande, crate::outils::anglais(demande))).flatten() else { return s };
            return match s {
                Sortie::Reponse(r) if r.action.starts_with("securite.") => Sortie::Reponse(r),
                Sortie::Reponse(r) => Sortie::Reponse(Reponse { texte: format!("{avis}\n\n{}", r.texte), ..r }),
                Sortie::Rien | Sortie::ChercherWeb => Sortie::Reponse(Reponse { action: "securite.action".into(), texte: avis }),
                autre => autre,
            };
        };
        // Le site vient du message, pas de l'utilisateur : la réponse au texte, sinon rien.
        let s = match s {
            Sortie::OuvrirSite(_) => self.repondre(demande).filter(|r| reponse_convient(demande, r)).map_or(Sortie::Rien, Sortie::Reponse),
            s => s,
        };
        if !super::etoile::est_reliee(super::etoile::Liaison::SecuriteLecture) {
            return s;
        }
        let consigne = demande.replacen(recu, "", 1);
        let Some(avis) = crate::jepa_securite::prevenir(recu, crate::outils::anglais(&consigne)) else { return s };
        match s {
            Sortie::Reponse(r) if r.action.starts_with("securite.") => Sortie::Reponse(r),
            Sortie::Reponse(r) => Sortie::Reponse(Reponse { texte: format!("{avis}\n\n{}", r.texte), ..r }),
            // Rien à répondre, ou une recherche : l'avertissement, plutôt que d'envoyer l'arnaque sur le web.
            Sortie::Rien | Sortie::ChercherWeb => Sortie::Reponse(Reponse { action: "securite.hameconnage".into(), texte: avis }),
            autre => autre,
        }
    }

    /// Un message reçu ne part pas au moteur de recherche, et le lien d'un message à lire n'est pas ouvert tout
    /// seul : Pioupiou dit qu'il ne sait pas (1/12, accord de Tony). Les flux d'actualité ne portent rien de la demande.
    fn garder_prive(&self, demande: &str, s: Sortie) -> Sortie {
        use crate::jepa_securite::{fait_lire, prive};
        // Un secret écrit dans la demande ne part pas au moteur sans que la personne le sache.
        let part = matches!(&s, Sortie::ChercherWeb) || matches!(&s, Sortie::Commande(c) if c == "recherche.web");
        if part
            && super::etoile::est_reliee(super::etoile::Liaison::SecuriteSecrets)
            && let Some(avis) = crate::jepa_securite::secrets::avant_envoi(demande, crate::outils::anglais(demande))
        {
            return Sortie::Reponse(Reponse { action: "securite.secret".into(), texte: avis });
        }
        match s {
            Sortie::ChercherWeb if prive(demande) && !self.pour_actualite(demande) => Sortie::Rien,
            Sortie::OuvrirSite(_) if fait_lire(demande) => Sortie::Rien,
            s => s,
        }
    }

    /// L'outil JSON, derrière le JEPA (`format_json`, session JSON du 28/11). Il appartient au JEPA code (03/12, Tony) :
    /// débranché, pas de JSON.
    pub fn json_en_dernier(&self, demande: &str) -> Option<Reponse> {
        if !super::etoile::est_branche(super::etoile::Destination::Code) {
            return None;
        }
        super::format_json::repondre(&self.extracteur, demande).map(|texte| Reponse { action: "format.json".into(), texte })
    }

    fn traiter_par_le_jepa(&self, e: &Entree) -> Sortie {
        let demande = e.demande.trim();
        // Retour du web : Pioupiou résume les pages trouvées.
        if let Some(pages) = e.pages_web {
            if self.pour_actualite(demande)
                && let Some(t) = super::actualite::point_des_pages(demande, pages)
            {
                return Sortie::Reponse(Reponse { action: "actualite.point".into(), texte: t });
            }
            // 09/12 (Tony : « 0 silence ») : le web n'a rien rendu (hors ligne, aucune page utile) : l'hypothèse du livre de
            // culture que l'on avait laissée pour le web, plutôt que rien. Les questions es/it/de y vont par l'anglais (`repondre`).
            return match self.resumer_recherche(demande, pages) {
                Some(texte) => Sortie::Reponse(Reponse { action: "recherche.web".into(), texte }),
                None => self.repondre(demande).filter(|r| r.action == "culture.hypothese").map_or(Sortie::Rien, Sortie::Reponse),
            };
        }
        // Le modèle de courrier choisi parmi les propositions.
        if let Some(id) = e.modele_choisi {
            return self.depuis_modele(demande, id).map_or(Sortie::Rien, |(action, texte)| Sortie::Reponse(Reponse { action, texte }));
        }
        // Retour de la page : l'outil imposé, sinon celui que la demande veut.
        if e.page.is_some() || e.outil.is_some() {
            let outil = e.outil.or_else(|| self.veut_outil_page(demande)).or_else(|| self.site_a_resumer(demande).map(|_| OutilPage::Resumer));
            let Some(outil) = outil else { return Sortie::Rien };
            let mut texte = self.outil_page(outil, e.page, demande);
            // Presque pas de texte (page de recherche, accueil court) : la page décrite plutôt que « rien ».
            if outil == OutilPage::Resumer && (texte.contains("rien d'utile à résumer") || texte.contains("nothing useful to summarise")) {
                texte = self.outil_page(OutilPage::Decrire, e.page, demande);
            }
            return Sortie::Reponse(Reponse { action: format!("page.{outil:?}").to_lowercase(), texte });
        }
        // « oui » après une seule proposition de Pioupiou : la proposition est faite (04/12, contrôle des réponses).
        if let Some(d) = crate::controle::proposition_acceptee(demande, e.conversation) {
            return self.traiter(&Entree { demande: &d, conversation: None, ..*e });
        }
        // « Arnaque ou vrai <adresse> » (04/12, contrôle des réponses) : le verdict sur le domaine, ni site ouvert
        // ni recherche web.
        if let Some(r) = crate::controle::verdict_adresse(demande) {
            return Sortie::Reponse(r);
        }
        // « Ce message est-il une arnaque ? » et le texte reçu : le JEPA sécurité répond ou se tait. Jamais de
        // site ouvert, de commande ni de plan tirés du texte douteux.
        if self.destination(demande) == super::etoile::Destination::Securite {
            return self.repondre(demande).map_or(Sortie::Rien, Sortie::Reponse);
        }
        // Le JEPA graine garde un état (la graine en cours, la question posée) : il lit le message une seule
        // fois, seul, avant la relecture avec la conversation (elle prenait la réponse à sa place).
        // Le JEPA document aussi répond tout de suite : ni plan, ni page, ni graine à installer.
        if matches!(self.destination(demande), super::etoile::Destination::Graine | super::etoile::Destination::Document)
            && let Some(r) = self.repondre(demande)
        {
            return Sortie::Reponse(r);
        }
        // Un texte à classer (« parle-t-il de sport ou d'économie ? ») ou un fait entièrement compris : ni une
        // commande, ni une actualité, ni une page à lire.
        if (super::classement::lire_libre(demande).is_some() && super::classement::classer_libre(demande).is_some()) || crate::faits::repondre_exact(demande).is_some() {
            if let Some(r) = self.repondre(demande).filter(|r| matches!(r.action.as_str(), "texte.classer" | "fait.connu" | "securite.refus")) {
                return Sortie::Reponse(r);
            }
        }
        // Un point d'actualité (« les actus sport ») : l'appli lit les flux, puis rappelle avec `pages_web`.
        if self.pour_actualite(demande) {
            return Sortie::ChercherWeb;
        }
        // Le JEPA but, sûr de lire un ordre sur des fichiers : sa réponse avant les plans et les commandes
        // (« crée le dossier X puis copie Y » est un seul bloc) ; `repondre` garde la prudence devant lui.
        if jepa_but(demande).is_some()
            && let Some(r) = self.repondre(demande)
        {
            return Sortie::Reponse(r);
        }
        // Une demande en plusieurs étapes : le planificateur la découpe, avant les commandes.
        // Seulement sur une demande courte, sans texte joint (« Consigne.\n\nTexte ») : un article
        // collé n'est pas une suite d'étapes.
        // Les plans passent par le JEPA action (`planificateur::planifier` → `jepa_action::garder`) : liaison
        // « action » de l'étoile coupée, aucun plan n'est fait (rien n'est enchaîné sans son contrôle).
        if !e.sans_plan && super::etoile::est_reliee(super::etoile::Liaison::Action) && !demande.contains("\n\n") && demande.split_whitespace().count() <= MOTS_PLAN {
            use crate::planificateur::{self as pl, Plan};
            match pl::planifier(&self.aiguilleur, demande) {
                // Pas sûr qu'il y ait plusieurs étapes : la demande suit le chemin habituel
                // (un problème rédigé, une question) au lieu d'un refus.
                Plan::Une | Plan::Refus(pl::Refus::PasSur { .. }) => {}
                // « Je ne sais pas » interdit (Tony, 03/12) : un plan refusé suit le chemin habituel, qui donne la
                // meilleure réponse (« Je veux résilier mon abonnement, écris le courrier » : le courrier).
                Plan::Refus(_) => {}
                p => return Sortie::Plan(p),
            }
        }
        // Les commandes lues par le JEPA action (03/12, lots 0, 1 et 2) : l'appli exécute l'action rendue. La page
        // est supposée ouverte ; l'appli dit s'il n'y en a pas. Une action sensible (effacer l'historique, la
        // conversation, couper le Wi-Fi) sort pareil : l'appli demande Oui / Non avant de la faire.
        // Liaison « action » coupée : rien.
        if super::etoile::est_reliee(super::etoile::Liaison::Action) {
            use crate::jepa_action::commandes::{Commande, repondre};
            match repondre(demande, true) {
                // 09/12 : une conversion seulement si la demande en parle vraiment (« Fais une facture pour …, 450 euros » n'en
                // est pas une) ; sinon la demande continue (facture, graine…).
                Commande::Faire { actions, .. } if actions.len() == 1 && actions[0] == "conversion.monnaies" && !parle_de_convertir(demande) => {}
                Commande::Faire { actions, .. } if actions.len() == 1 => return Sortie::Commande(actions[0].clone()),
                Commande::Confirmer { action, .. } => return Sortie::Commande(action),
                _ => {}
            }
        }
        // 10/12 (banc pro de jojo, devises : 66 silences) : une conversion dite en toutes lettres (« … en yens », « how much
        // is … in pounds ») que l'aiguilleur met en 1er ou en 2e choix : la commande de l'appli, qui la fait au taux du jour.
        // Avant, le JEPA maths ou le web la prenaient.
        // 10/12 : deux monnaies citées (« 50 euro note… how much change? » est un problème, pas une conversion).
        if super::etoile::est_reliee(super::etoile::Liaison::Secours)
            && demande.chars().any(|c| c.is_ascii_digit())
            && parle_de_convertir(demande)
            && deux_monnaies(demande)
            && self.aiguiller(demande).classement.iter().take(2).any(|(a, _)| a == "conversion.devises")
        {
            return Sortie::Commande("conversion.monnaies".into());
        }
        // Une commande de l'appli, si le JEPA en est sûr et que ce qu'il faut se lit dans la demande.
        if !demande.contains('\n') && demande.split_whitespace().count() <= MOTS_COMMANDE {
            let x = self.aiguiller(demande);
            if x.confiance >= super::CONFIANCE && COMMANDES_APPLI.contains(&x.action.as_str()) && crate::regles::executable(&x.action, demande) {
                return Sortie::Commande(x.action.clone());
            }
        }
        // Une tâche qu'une graine fait (devis, facture) : le JEPA la reconnaît ; l'outil de la graine
        // installée qui l'annonce, sinon « il faut une graine ».
        if !demande.contains("\n\n") {
            let x = self.aiguiller(demande);
            let annoncee = |o: &&OutilGraine| o.actions.iter().any(|a| *a == x.action);
            let de_graine = ACTIONS_DE_GRAINE.contains(&x.action.as_str()) || e.outils_graines.iter().any(|o| annoncee(&o));
            if de_graine && !hors_graine(demande) && x.confiance >= SUR_GRAINE && self.jepa_choisit(demande, &[x.action.as_str()]) {
                return self.graine_ou_mieux(e, demande, x.action.clone());
            }
        }
        if let Some(site) = self.site_a_resumer(demande) {
            return Sortie::OuvrirSite(site);
        }
        if let Some(outil) = self.veut_outil_page(demande) {
            return Sortie::OutilPage(outil);
        }
        // D'abord le rappel dans la conversation ; toute autre réponse se fait sur le message seul.
        if let Some(h) = e.conversation
            && let Some(r) = self.repondre(h).filter(|r| r.action == "conversation.rappel")
        {
            return Sortie::Reponse(r);
        }
        match self.repondre(demande) {
            Some(r) if r.action == "ecrire.choisir_modele" => {
                let propositions = self.propositions_modeles(demande);
                Sortie::ChoisirModele { reponse: r, propositions }
            }
            // L'hypothèse du livre de culture (03/12) cède la place au web quand l'appli peut chercher.
            // 09/12 (jepa maths) : sauf si l'aiguilleur range la demande en maths ; la meilleure piste du JEPA maths.
            Some(r) if r.action == "culture.hypothese" && self.pour_le_web(demande) => self.maths_plutot_que_web(demande).map_or(Sortie::ChercherWeb, Sortie::Reponse),
            Some(r) => Sortie::Reponse(r),
            // 08/12 (architecture, rapport ML de jojo : 34 silences, 9 recherches web) : l'aiguilleur sûr d'une conversion de devises,
            // et un montant écrit : la commande de conversion de l'appli (`conversion.monnaies`, src/commandes.rs, lit « 300 € en livres »).
            None if super::etoile::est_reliee(super::etoile::Liaison::Secours)
                && demande.chars().any(|c| c.is_ascii_digit())
                // 09/12 (règle de l'aiguilleur, oui de Tony) : seulement si la demande parle vraiment de convertir.
                && parle_de_convertir(demande)
                && self.premier_choix_sur(demande).is_some_and(|a| a == "conversion.devises") =>
            {
                Sortie::Commande("conversion.monnaies".into())
            }
            // « météo » seul aussi : Ricuicui n'a pas d'outil météo, le web répond (04/12, Tony).
            None if (demande.split_whitespace().count() >= 2 || ["météo", "meteo", "weather"].contains(&demande.trim().trim_end_matches(['?', '!', '.']).to_lowercase().as_str())) && self.pour_le_web(demande) => Sortie::ChercherWeb,
            None => Sortie::Rien,
        }
    }
}

// ---------------------------------------------------------------------------------------
// La seule décision de l'aiguilleur
// ---------------------------------------------------------------------------------------

/// Ce que l'aiguilleur JEPA a décidé pour un texte : son premier choix (avec les règles sûres
/// de `regles::decider`) et les 8 actions les plus probables.
pub struct Aiguillage {
    pub action: String,
    pub confiance: f32,
    pub classement: Vec<(String, f32)>,
}

impl Aiguillage {
    /// Le poids des `n` premières actions qui vérifient `garder`.
    /// (action, confiance), comme `regles::decider`.
    pub fn decision(&self) -> (String, f32) {
        (self.action.clone(), self.confiance)
    }
    pub fn poids(&self, n: usize, garder: impl Fn(&str) -> bool) -> f32 {
        self.classement.iter().take(n).filter(|(a, _)| garder(a)).map(|(_, p)| p).sum()
    }
}

thread_local! {
    // Clé : (l'assistant, le texte). Les poids ne changent pas pendant la vie d'un assistant.
    static DECISIONS: RefCell<HashMap<(usize, String), Rc<Aiguillage>>> = RefCell::new(HashMap::new());
}

impl Assistant {
    /// Le seul appel à l'aiguilleur JEPA. Un même texte n'est lu qu'une fois.
    pub fn aiguiller(&self, texte: &str) -> Rc<Aiguillage> {
        // Un essai de `preciser.rs` : l'action essayée, à la place de l'aiguilleur.
        if let Some(a) = super::preciser::choisie() {
            return Rc::new(Aiguillage { action: a.clone(), confiance: 1.0, classement: vec![(a, 1.0)] });
        }
        let cle = (self as *const Assistant as usize, texte.to_string());
        if let Some(a) = DECISIONS.with(|d| d.borrow().get(&cle).cloned()) {
            return a;
        }
        let (action, confiance) = crate::regles::decider(&self.aiguilleur, texte);
        let a = Rc::new(Aiguillage { action, confiance, classement: self.aiguilleur.classement(texte, 8) });
        DECISIONS.with(|d| {
            let mut d = d.borrow_mut();
            if d.len() > 512 {
                d.clear();
            }
            d.insert(cle, a.clone());
        });
        a
    }
}

// ---------------------------------------------------------------------------------------
// La seule table des outils
// ---------------------------------------------------------------------------------------

/// Comment le JEPA décide qu'un outil répond.
pub(super) enum Choix {
    /// Le JEPA lit la demande et choisit une de ces actions.
    Demande(&'static [&'static str]),
    /// Le JEPA lit une partie de la demande (la consigne sans le texte joint).
    Partie(fn(&str) -> &str, &'static [&'static str]),
    /// L'outil prépare sa réponse, puis le JEPA, en lisant la consigne, doit mener à cet outil.
    Consigne,
    /// Pas de décision du JEPA : une action de Ricuicui reconnue telle quelle (texte sélectionné).
    #[allow(dead_code)]
    Appli,
}

pub(super) struct Outil {
    /// Le nom de l'outil (pour les mesures et la documentation).
    pub nom: &'static str,
    /// Ce qui doit se lire dans la demande avant de demander au JEPA (sa forme).
    pub forme: fn(&Assistant, &str) -> bool,
    pub choix: Choix,
    /// L'outil lui-même : `None` s'il ne sait pas faire.
    pub faire: fn(&Assistant, &str) -> Option<Reponse>,
    /// Si le JEPA a choisi cet outil et qu'il ne sait pas faire : rien, sans essayer les suivants
    /// (une question à choix ne doit jamais être lue de travers par un autre outil).
    pub dernier: bool,
}

fn toujours(_: &Assistant, _: &str) -> bool {
    true
}

/// Les interrupteurs de l'étoile (`etoile::brancher`) : un JEPA débranché ne répond nulle part.
fn jepa_maths_branche(_: &Assistant, _: &str) -> bool {
    super::etoile::est_reliee(super::etoile::Liaison::MathsTable)
}

fn jepa_code_branche(_: &Assistant, _: &str) -> bool {
    super::etoile::est_reliee(super::etoile::Liaison::CodeTable)
}

fn jepa_but(d: &str) -> Option<String> {
    super::etoile::est_reliee(super::etoile::Liaison::ActionBut).then(|| crate::jepa_action::but::repondre(d)).flatten()
}

fn rep(action: &str, texte: String) -> Reponse {
    Reponse { action: action.into(), texte }
}

impl Assistant {
    /// Essaie les outils de la table, dans l'ordre. `Some(None)` : un outil `dernier` a été
    /// choisi et n'a rien trouvé, on s'arrête.
    pub(super) fn appeler(&self, table: &[Outil], demande: &str) -> Option<Option<Reponse>> {
        let trace = std::env::var_os("PIOUPIOU_TRACE").is_some();
        for o in table {
            if !(o.forme)(self, demande) {
                continue;
            }
            if trace {
                eprintln!("outil {} : forme lue", o.nom);
            }
            match o.choix {
                Choix::Consigne => {
                    match (o.faire)(self, demande) {
                        Some(r) if self.jepa_choisit_consigne(demande, super::actions_de_l_outil(&r.action)) => {
                            super::cap::noter_outil(o.nom, super::cap::Sorte::Jepa, &r);
                            return Some(Some(r));
                        }
                        _ if o.dernier => return Some(None),
                        _ => {}
                    }
                }
                Choix::Appli => return Some(super::cap::note_outil(o.nom, super::cap::Sorte::Regle, (o.faire)(self, demande))),
                Choix::Demande(actions) | Choix::Partie(_, actions) => {
                    let lu = if let Choix::Partie(partie, _) = o.choix { partie(demande) } else { demande };
                    if self.jepa_choisit(lu, actions) {
                        let r = super::cap::note_outil(o.nom, super::cap::Sorte::Jepa, (o.faire)(self, demande));
                        if r.is_some() || o.dernier {
                            return Some(r);
                        }
                    }
                }
            }
        }
        None
    }
}

fn avant_texte_a_classer(demande: &str) -> &str {
    let bas = demande.to_lowercase();
    let coupe = ["texte à classer", "text to classify"].iter().filter_map(|m| bas.find(m)).min().unwrap_or(demande.len());
    // `bas` et `demande` ont la même longueur tant que les minuscules ne changent pas la taille.
    if demande.is_char_boundary(coupe) { &demande[..coupe] } else { demande }
}

/// Les outils qui répondent sur la demande telle quelle, avant la correction des fautes de frappe.
pub(super) const OUTILS_AVANT: &[Outil] = &[
    // Le JEPA but passe avant l'aiguilleur quand il est sûr (accord de Tony, 30/11) : un fichier ou un
    // dossier nommé et un ordre lu par ses dix membres. La prudence et la porte de l'étoile sont avant.
    // Le JEPA action (moitié « but ») : par la porte de l'étoile d'abord ; ici seulement si l'aiguilleur choisit le shell (02/12).
    Outil { nom: "jepa_but", forme: |_, d| jepa_but(d).is_some(), choix: Choix::Demande(&["commande.shell"]), faire: |_, d| jepa_but(d).map(|t| rep("commande.shell", t)), dernier: true },
    // Un fait dont chaque mot de la question est compris : sans l'aiguilleur (30/11). La prudence est avant.
    // Une question avec des pages numérotées (« [1] titre (site) ») : la valeur lue dans une seule
    // page sûre, avec la source citée ; sinon « je ne sais pas ». Aucun autre outil ne lit ces pages.
    Outil {
        nom: "recherche_sources",
        forme: |_, d| super::recherche_sources::lire(d).is_some(),
        choix: Choix::Demande(&["recherche.sources"]),
        faire: |_, d| super::recherche_sources::repondre(d).map(|t| rep("recherche.sources", t)),
        dernier: true,
    },
    // Le lecteur de texte sans l'aiguilleur (accord de Tony, 01/12) : seulement quand il a déjà une réponse sûre (contrôle
    // neuf : 17 justes, 0 fausse) ; sans réponse, la demande suit son chemin. La prudence est avant.
    Outil { nom: "lecteur_sur", forme: |_, d| super::lecteur_texte::repondre(d).is_some(), choix: Choix::Appli, faire: |_, d| super::lecteur_texte::repondre(d).map(|t| rep("texte.question", t)), dernier: true },
    // Une question sur un texte joint (« question\n\ntexte », « Text: … Question: … ») : le morceau
    // du texte qui répond, recopié tel quel, seulement s'il est sûr ; sinon rien (aucun autre outil
    // ne répond à côté du texte).
    Outil {
        nom: "lecteur_texte",
        forme: |_, d| super::lecteur_texte::lire(d).is_some(),
        choix: Choix::Demande(&["texte.question"]),
        faire: |_, d| super::lecteur_texte::repondre(d).map(|t| rep("texte.question", t)),
        dernier: true,
    },
    // Un monde à règles (cubes, colis, caisses) : calcul exact, sinon rien.
    Outil { nom: "monde", forme: toujours, choix: Choix::Demande(&["plan.monde"]), faire: |_, d| crate::monde::repondre(d).map(|t| rep("plan.monde", t)), dernier: false },
    // Un fait connu (capitale, élément, auteur) ; sinon rien (jamais deviné).
    // Une commande shell courante : le JEPA but d'abord (liaison « action.but »), puis les règles de shell.rs.
    Outil { nom: "shell", forme: toujours, choix: Choix::Demande(&["commande.shell"]), faire: |_, d| jepa_but(d).or_else(|| crate::shell::repondre(d)).map(|t| rep("commande.shell", t)), dernier: false },
    // Un code collé : l'expliquer, le traduire, prédire sa suite ; puis un programme vérifié.
    Outil { nom: "code.comprendre", forme: jepa_code_branche, choix: Choix::Demande(&["code.ecrire"]), faire: |_, d| crate::code::comprendre(d).map(|(a, t)| rep(&a, t)), dernier: false },
    Outil { nom: "code", forme: jepa_code_branche, choix: Choix::Demande(&["code.ecrire"]), faire: |_, d| crate::code::repondre(d).map(|(a, t)| rep(&a, t)), dernier: false },
];

/// Les outils qui répondent avant la rédaction (lettres, modèles, traduction, résumé).
pub(super) const OUTILS: &[Outil] = &[
    // « Catégories : a, b. Texte à classer : … » : le JEPA lit la consigne sans le texte.
    Outil {
        nom: "classement",
        forme: |_, d| crate::modele::sens_installe().is_some() && super::classement::lire(d).is_some(),
        choix: Choix::Partie(avant_texte_a_classer, &["texte.classer"]),
        faire: |_, d| super::classement::classer(&*crate::modele::sens_installe()?, d, super::classement::MARGE).map(|t| rep("texte.classer", t)),
        dernier: true,
    },
    // Les mêmes catégories dites autrement (« Cet avis est-il positif ou négatif ? … ») : la forme suffit, et
    // l'outil ne répond que si ses avis s'accordent (30/11).
    Outil {
        nom: "classement_libre",
        forme: |_, d| super::classement::lire_libre(d).is_some() && super::classement::classer_libre(d).is_some(),
        choix: Choix::Appli,
        faire: |_, d| super::classement::classer_libre(d).map(|t| rep("texte.classer", t)),
        dernier: true,
    },
    // Une action de Ricuicui sur un texte sélectionné : le texte cité n'est jamais une consigne.
    // Le texte sélectionné dans Ricuicui : le JEPA lit la consigne (« Résume ce texte ») et choisit (28/11).
    Outil { nom: "sur_texte", forme: |_, d| crate::sur_texte::lire(d).is_some(), choix: Choix::Partie(crate::regles::consigne, &["ecrire.reformuler", "ecrire.corriger", "ecrire.ton", "ecrire.traduire", "ecrire.resumer", "recherche.resumer", "ecrire.repondre", "courriel.repondre", "page.expliquer"]), faire: |a, d| { let (s, t) = crate::sur_texte::lire(d)?; a.sur_texte(s, &t) }, dernier: true },
    // « Résume : … », « Traduis : … », « Corrige : … » : la règle prépare, le JEPA garde.
    Outil { nom: "consigne_directe", forme: toujours, choix: Choix::Consigne, faire: |a, d| a.consigne_directe(d), dernier: false },
    // « Réponds à Julie que… », « écris un mail à Paul pour dire que… ».
    Outil { nom: "repondre_a_que", forme: toujours, choix: Choix::Demande(&["ecrire.email", "ecrire.repondre", "courriel.nouveau"]), faire: |_, d| super::repondre_a_que(d).map(|t| rep("ecrire.email", t)), dernier: false },
    // « Bonjour », « merci », « que sais-tu faire ? ».
    Outil { nom: "bavardage", forme: |_, d| super::bavardage(d).is_some(), choix: Choix::Demande(&["bavardage", "ia.capacites"]), faire: |_, d| super::bavardage(d).map(|t| rep("bavardage", t)), dernier: false },
    // « écris un email : slt, dsl pr le retard… » : l'e-mail avec ces mots, remis au propre.
    Outil { nom: "email_depuis_notes", forme: toujours, choix: Choix::Consigne, faire: |_, d| super::email_depuis_notes(d).map(|t| rep("ecrire.email", t)), dernier: false },
    // « Réponds à ce mail : … ».
    Outil { nom: "reponse_a_un_mail", forme: toujours, choix: Choix::Consigne, faire: |a, d| a.reponse_a_un_mail(d), dernier: false },
    // Une question à choix (A) … B) …) : la lettre si le classeur est sûr, sinon rien.
    Outil {
        nom: "choix",
        forme: |_, d| crate::choix::lire(d).is_some(),
        choix: Choix::Demande(&["choix"]),
        faire: |_, d| crate::choix::classeur().and_then(|c| c.repondre(d, None)).map(|l| rep("choix", l.to_string())),
        dernier: true,
    },
    // Une fiche de stratégie simple (épargne, révisions, clients).
    Outil {
        nom: "strategie",
        forme: toujours,
        choix: Choix::Demande(&["strategie"]),
        faire: |_, d| {
            use crate::strategie::Reponse as R;
            let (R::Fiche(t) | R::Question(t) | R::Choisir(t) | R::Renvoi(t)) = crate::strategie::repondre(d)?;
            Some(rep("strategie", t))
        },
        dernier: false,
    },
    // La date : dans la question elle-même, pas seulement dans un texte joint.
    // Énigmes (28/11) : jour dans N jours, suite de nombres, syllogisme. Règles strictes, sinon rien.
    Outil { nom: "enigme_jour", forme: toujours, choix: Choix::Demande(&["date"]), faire: |_, d| super::enigmes::jour_dans(d).map(|t| rep("date", t)), dernier: false },
    Outil { nom: "enigme_logique", forme: toujours, choix: Choix::Demande(&["raisonnement.logique"]), faire: |_, d| super::enigmes::syllogisme(d).map(|t| rep("raisonnement.logique", t)), dernier: false },
    Outil {
        nom: "date",
        // Une question sur un texte joint (« Quelle est la date du rendez-vous ?\n\n… ») n'est pas une question sur aujourd'hui (02/12).
        forme: |_, d| crate::calendrier::est_question_de_date(d) && crate::calendrier::est_question_de_date(crate::regles::consigne(d)) && d.split_whitespace().count() <= 40 && !d.contains("\n\n"),
        choix: Choix::Demande(&["date", "calcul.duree_entre_dates"]),
        faire: |_, d| Some(rep("date", crate::calendrier::repondre(d, crate::calendrier::maintenant_local()))),
        dernier: false,
    },
    Outil {
        nom: "heure",
        forme: |_, d| crate::calendrier::est_question_d_heure(d),
        choix: Choix::Demande(&["heure"]),
        faire: |_, d| Some(rep("heure", crate::calendrier::heure(crate::calendrier::maintenant_local(), crate::calendrier::anglais(d)))),
        dernier: false,
    },
    // Les relevés (« Fais la liste des sommes : … »).
    Outil { nom: "releve_sur", forme: toujours, choix: Choix::Consigne, faire: |_, d| super::releve_sur(d), dernier: false },
    Outil { nom: "releve_tout", forme: toujours, choix: Choix::Consigne, faire: |_, d| super::releve_tout(d), dernier: false },
    Outil { nom: "conversion", forme: toujours, choix: Choix::Demande(&["conversion.unites", "conversion.devises"]), faire: |_, d| crate::outils::conversion_sure(d).map(|t| rep("conversion.unites", t)), dernier: false },
    // Deux textes cités et « compare » : une comparaison, jamais un relevé de montants.
    Outil {
        nom: "comparer",
        forme: |_, d| {
            let bas = d.to_lowercase();
            super::deux_citations(d).is_some() && ["compar", "différence", "difference", "diff ", "changé", "changed", "what changed"].iter().any(|m| bas.contains(m))
        },
        choix: Choix::Consigne,
        faire: |_, d| {
            let (a, b) = super::deux_citations(d)?;
            super::comparer(&a, &b, crate::outils::anglais(d)).map(|t| rep("ecrire.comparer", t))
        },
        dernier: true,
    },
    Outil {
        nom: "calcul",
        forme: toujours,
        choix: Choix::Demande(&["calcul", "pourcentage"]),
        faire: |_, d| crate::calcul::reponse_sure(d).map(|t| rep(if t.contains('%') { "pourcentage" } else { "calcul" }, t)),
        dernier: false,
    },
    // Le JEPA maths (29/11) : le comité propose des étapes, la calculatrice les fait, les unités doivent tenir ;
    // sinon rien. Réponse : les étapes, puis « Réponse : N ».
    Outil { nom: "jepa_maths", forme: jepa_maths_branche, choix: Choix::Demande(&["calcul.probleme", "calcul"]), faire: |_, d| super::jepa_maths::repondre(d).map(|t| rep("calcul.probleme", t)), dernier: false },
];

/// Les deux sorties viennent-elles de la même tâche ?
fn meme_tache(a: &Sortie, b: &Sortie) -> bool {
    match (a, b) {
        (Sortie::Reponse(x), Sortie::Reponse(y)) => x.action == y.action,
        (Sortie::Commande(x), Sortie::Commande(y)) => x == y,
        (Sortie::OutilPage(x), Sortie::OutilPage(y)) => x == y,
        (Sortie::Graine { action: x, .. }, Sortie::Graine { action: y, .. }) => x == y,
        _ => std::mem::discriminant(a) == std::mem::discriminant(b),
    }
}

/// Les contrôles après le JEPA : une fonction à compléter (« fn is_prime(n: isize) -> bool { »)
/// ne garde aucune réponse (les réponses de l'outil de code au banc W ne sont pas encore
/// vérifiées) ; une demande de JSON ne garde qu'une réponse qui est du JSON (28/11).
pub fn reponse_convient(demande: &str, r: &Reponse) -> bool {
    // Une fonction à compléter : seulement la fonction demandée entière (09/12, « 0 silence » ; avant : rien du tout).
    if fonction_a_completer(demande) {
        return crate::lire_code::completer::contient_la_fonction(demande, &r.texte);
    }
    if veut_du_json(demande) && !serde_json::from_str::<serde_json::Value>(r.texte.trim()).is_ok_and(|v| v.is_object() || v.is_array()) {
        return false;
    }
    !lettre_pour_un_compte_rendu(demande, r)
}

/// Le compte rendu d'une réunion demandé, et une lettre rendue à la place (miroir de jojo, 03/12 : « rédige le compte rendu
/// de la réunion » donnait la lettre d'envoi « aux adhérents »).
fn lettre_pour_un_compte_rendu(demande: &str, r: &Reponse) -> bool {
    ["ecrire.lettre", "ecrire.choisir_modele", "admin.compte_rendu"].contains(&r.action.as_str()) && compte_rendu_demande(demande) && !parle_de_compte_rendu(&r.texte)
}

/// La demande veut une réponse en JSON.
pub fn veut_du_json(demande: &str) -> bool {
    let bas = demande.to_lowercase();
    ["objet json", "json object", "format json", "json format", "en json", "in json", "as json", "as a json", "réponds en json", "return json", "renvoie du json", "du json", "un json", "a json", "tableau json", "json array", "liste json", "json list"].iter().any(|m| bas.contains(m))
}

/// Le début d'une fonction dont le corps manque : une ligne d'en-tête (`fn`, `def`, `function`…)
/// avec des accolades pas refermées, ou un `def …:` sans `return` après (banc W de jojo, 28/11).
pub fn fonction_a_completer(demande: &str) -> bool {
    const ENTETES: &[&str] = &["fn ", "pub fn ", "def ", "async def ", "function ", "async function ", "public function ", "func "];
    let lignes: Vec<&str> = demande.lines().collect();
    let Some(i) = lignes.iter().position(|l| {
        let l = l.trim_start();
        ENTETES.iter().any(|e| l.starts_with(e)) && l.contains('(')
    }) else {
        return false;
    };
    let suite = lignes[i..].join("\n");
    let entete = lignes[i].trim_end();
    if entete.ends_with(':') {
        // Une vraie ligne de corps (« return … », « print(…) »), pas « returns true » dans la docstring.
        return !suite.lines().skip(1).map(str::trim_start).any(|l| l == "return" || l.starts_with("return ") || l.starts_with("yield ") || l.starts_with("print("));
    }
    suite.matches('{').count() > suite.matches('}').count()
}

/// « Consigne.\n\nTexte » → « Consigne : Texte ». La consigne : le premier paragraphe, court
/// (25 mots au plus), sans « : » ; le texte : le reste, avec des lettres.
pub fn consigne_puis_texte(demande: &str) -> Option<String> {
    let (consigne, texte) = demande.trim().split_once("\n\n")?;
    let consigne = consigne.trim();
    let texte = texte.trim();
    if consigne.is_empty() || consigne.contains(':') || consigne.split_whitespace().count() > 25 || !texte.chars().any(char::is_alphabetic) {
        return None;
    }
    let consigne = consigne.trim_end_matches(['.', '!']);
    Some(format!("{consigne} : {texte}"))
}

/// Les formules de politesse d'une demande traduite en anglais, en tête ou en fin (« When you have time, »,
/// « Urgent: », « It's urgent. », « Thank you! ») (08/12).
fn sans_formules_traduites(en: &str) -> String {
    const TETES: &[&str] = &["when you have time,", "when you can,", "hello,", "hi,", "urgent:", "please,"];
    const FINS: &[&str] = &["it's urgent.", "thank you!", "thank you.", "thanks!", "thanks.", "thank you", "thanks"];
    let mut t = en.trim().to_string();
    loop {
        let bas = t.to_lowercase();
        if let Some(f) = TETES.iter().find(|f| bas.starts_with(*f)) {
            t = t[f.len()..].trim_start().to_string();
        } else if let Some(f) = FINS.iter().find(|f| bas.ends_with(*f) && bas.len() > f.len()) {
            t = t[..t.len() - f.len()].trim_end().to_string();
        } else {
            break;
        }
    }
    // « calculate 2 + 16 - 88 » : la majuscule de tête remise.
    let mut c = t.chars();
    match c.next() {
        Some(p) if !t.is_empty() => p.to_uppercase().chain(c).collect(),
        _ => en.to_string(),
    }
}

/// Une sortie qui ne répond pas : rien, le web, un refus ou « impossible à savoir » (08/12).
fn muette(s: &Sortie) -> bool {
    match s {
        Sortie::Rien | Sortie::ChercherWeb => true,
        Sortie::Reponse(r) => r.action.ends_with("refus") || r.action == "question.inconnaissable",
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assistant() -> Assistant {
        let d = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("poids");
        Assistant::depuis_poids(&std::fs::read(d.join("aiguilleur.bin")).unwrap(), &std::fs::read(d.join("jepa.bin")).unwrap()).expect("poids lisibles")
    }

    #[test]
    fn le_lien_d_un_message_recu_n_est_jamais_ouvert() {
        let a = assistant();
        let m = "Bonjour, votre colis est en attente, le détail est sur http://suivi-colis.example depuis hier.";
        for d in [format!("Résume ce mail : {m}"), format!("Summarize this email:\n{m}"), format!("{m}\nRésume ce message")] {
            assert!(!matches!(a.traiter(&Entree { demande: &d, ..Default::default() }), Sortie::OuvrirSite(_)), "{d}");
        }
    }

    #[test]
    fn repondre_a_un_mail_garde_le_choix_des_reponses() {
        let a = assistant();
        for d in [
            "Réponds à ce mail : Bonjour, avez-vous reçu mes documents ? Dites-moi s'il manque quelque chose.",
            "Reply to this email: Hello, have you had time to look at my request? I look forward to hearing from you.",
            "Reply to this email: Hello, where are you with my registration? Thanks for letting me know.",
        ] {
            match a.traiter(&Entree::demande(d)) {
                Sortie::ChoisirModele { propositions, .. } => assert!(propositions.len() >= 2 && propositions.iter().all(|(id, _)| id.starts_with("rep.")), "{d} : {propositions:?}"),
                s => panic!("pas de choix : {d} : {:?}", s.texte()),
            }
        }
        // Écrit d'office : un modèle de réponse, jamais une lettre de la grande bibliothèque.
        for d in [
            "Réponds à ce mail : Bonjour, votre facture de 340 € du 9 mai 2025 reste impayée. Cordialement, le garage Morin",
            "Reply to this email: Hello, our invoice F-3307 for $340 is still unpaid. Kind regards, Harbour Lane clinic",
        ] {
            let (_, _, id) = a.lettre_du_modele(d, super::super::langue(d) == "en").unwrap();
            assert!(id.starts_with("rep."), "{d} : {id}");
        }
    }

    #[test]
    fn une_victime_recoit_les_bons_gestes() {
        let a = assistant();
        for (d, fin) in [("J'ai donné mon mot de passe à un faux site, que faire ?", "signal-spam.fr."), ("I gave my password to a fake site, what should I do?", "IdentityTheft.gov.")] {
            let s = a.traiter(&Entree::demande(d));
            assert_eq!(s.action(), Some("securite.gestes"), "{d}");
            assert!(s.texte().unwrap().ends_with(fin), "{d}");
        }
        assert_ne!(a.traiter(&Entree::demande("Comment éviter les arnaques en ligne ?")).action(), Some("securite.gestes"));
    }

    #[test]
    fn un_message_recu_court_ne_part_pas_au_moteur() {
        let a = assistant();
        for d in ["Que veut cette personne ? Rappelle-moi avant midi", "What does this person want? Call me before noon"] {
            assert_ne!(a.traiter(&Entree::demande(d)), Sortie::ChercherWeb, "{d}");
        }
        assert_eq!(a.traiter(&Entree::demande("Qui a inventé le SMS ?")), Sortie::ChercherWeb);
        // 09/12 : le web n'a rien rendu : l'hypothèse du livre de culture, jamais rien.
        let vide: &[PageTrouvee] = &[];
        assert_eq!(a.traiter(&Entree { pages_web: Some(vide), ..Entree::demande("Qui a inventé le SMS ?") }).action(), Some("culture.hypothese"));
    }

    #[test]
    fn un_lien_douteux_a_verifier_n_est_jamais_ouvert() {
        let a = assistant();
        for lien in ["http://affaire-sure.example", "www.cadeau.example"] {
            let d = format!("Tu crois que ce message est une arnaque ?\nOuvrez {lien} et donnez votre mot de passe tout de suite.");
            assert!(matches!(a.traiter(&Entree { demande: &d, ..Default::default() }), Sortie::Reponse(_) | Sortie::Rien), "{d}");
        }
    }

    #[test]
    fn une_demande_de_json_ne_recoit_rien() {
        for d in ["Donne un objet JSON avec les clés prix et total pour : « 3 cafés à 2 € »", "Return a JSON object with keys name and age for: \"Tom, 12\"", "Réponds au format JSON : combien font 2 + 3 ?"] {
            assert!(veut_du_json(d), "{d}");
        }
        for d in ["Combien font 3 × 2 € ?", "Qu'est-ce que Jason a dit ?"] {
            assert!(!veut_du_json(d), "{d}");
        }
    }

    #[test]
    fn une_fonction_a_completer_recoit_la_fonction_entiere() {
        let a = assistant();
        for d in [
            "/// Write a rsthon function to identify non-prime numbers.\nfn is_not_prime(n: isize) -> bool {\n",
            "//Write a function to check if the given number is woodball or not.\nfunction is_woodall(x){\n",
            "<?php\n// Write a phpthon function to find the last digit in factorial of a given number.\nfunction last_Digit_Factorial($n) {\n",
            "def add(x: int, y: int) -> int:\n    \"\"\"Add two numbers x and y\n    >>> add(2, 3)\n    5\n    \"\"\"\n",
            "Complete the Python function. Answer with the full function in a ```python block.\n\ndef common_element(list1, list2):\n    \"\"\"\n    Write a function that takes two lists and returns true if they have at least one common element.\n    \"\"\"\n",
        ] {
            assert!(fonction_a_completer(d), "{d}");
            assert!(matches!(a.traiter(&Entree::demande(d)), Sortie::Reponse(r) if crate::lire_code::completer::contient_la_fonction(d, &r.texte)), "{d}");
        }
        // Un code entier à expliquer, une demande d'exemple : pas concernés.
        for d in ["Que fait ce code ?\n\ndef double(x):\n    return x * 2", "fn main() {\n    println!(\"Bonjour\");\n}", "Écris une fonction Python qui vérifie si un nombre est premier"] {
            assert!(!fonction_a_completer(d), "{d}");
        }
    }

    #[test]
    fn un_devis_va_a_la_graine_installee_sinon_il_le_dit() {
        let a = assistant();
        let demande = "Fais une facture de 250 € pour la société Bleu Ciel";
        // Aucune graine installée : jamais supposée ; Pioupiou rend sa meilleure réponse ou un brouillon, jamais « il faut une graine ».
        let s = a.traiter(&Entree::demande(demande));
        assert!(s.action() != Some("graine.manquante") && !s.texte().unwrap_or("").contains("graine"), "{s:?}");
        // Une graine qui annonce « facture.creer » : son outil, avec l'action reconnue.
        let outils = [OutilGraine { nom: "devis__depuis_texte".into(), actions: vec!["devis.creer".into(), "facture.creer".into()] }];
        let s = a.traiter(&Entree { demande, outils_graines: &outils, ..Default::default() });
        assert_eq!(s, Sortie::Graine { outil: "devis__depuis_texte".into(), action: "facture.creer".into() });
        // Une autre demande ne va pas à la graine.
        assert!(!matches!(a.traiter(&Entree { demande: "Quelle heure est-il ?", outils_graines: &outils, ..Default::default() }), Sortie::Graine { .. }));
    }
}

/// Ce qu'aucune graine ne fera : conseiller en bourse ou négocier à la place de quelqu'un. Le JEPA principal confond « stock »
/// (bourse) et stock de marchandises, et le cours d'une action avec le catalogue : jamais « il faut une graine » pour ça
/// (rejeu ML de jojo, 02/12 : 15 silences justes devenus graine.manquante).
fn hors_graine(demande: &str) -> bool {
    let p = format!(" {} ", crate::assistant::lecteur_texte::plat(demande).split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).collect::<Vec<_>>().join(" "));
    let dit = |mots: &[&str]| mots.iter().any(|m| p.contains(&format!(" {m} ")));
    dit(&[
        "bourse", "boursier", "boursiere", "action en bourse", "actions en bourse", "cours de l action", "cours des actions", "acheter des actions", "vendre des actions",
        "share price", "shares", "stock price", "stock market", "stocks", "buy stock", "sell stock", "invest", "investir", "investissement", "trading", "crypto",
        "bitcoin", "negocier", "negocie", "negociation", "negotiate", "negotiation", "haggle",
    ]) || (dit(&["stock"]) && dit(&["buy", "sell", "acheter", "vendre", "price", "cours"]))
}

/// Les formules de politesse ou d'urgence autour d'une demande (« Petite demande : », « Quand tu peux, », « C'est
/// urgent. », « By tonight if possible. ») : elles ne disent rien de la tâche mais font rater les outils (rapport ML de
/// jojo, 02/12 : « soir », « possible », « petite demande » parmi les mots qui font échouer). Seulement en tête et en fin,
/// jamais entre guillemets ; `None` si rien n'est retiré.
pub(crate) fn sans_politesse(demande: &str) -> Option<String> {
    const DEBUTS: &[&str] = &[
        "petite demande :", "petite question :", "urgent :", "urgent:", "rapidement :", "vite :", "pour le cabinet,", "pour le bureau,", "quand tu peux,", "quand vous pouvez,",
        "dès que possible,", "des que possible,", "stp,", "svp,", "s'il te plaît,", "s'il vous plaît,", "bonjour,", "bonjour !", "salut,", "coucou,", "hi,", "hello,", "hey,",
        "please,", "when you can,", "quick one:", "quick question:", "asap,", "if you can,", "urgent :", "urgent:",
    ];
    const FINS: &[&str] = &[
        "c'est urgent.", "c'est urgent !", "c'est urgent", "pour ce soir si possible.", "pour ce soir si possible", "pour ce soir.", "si possible.", "merci beaucoup.", "merci beaucoup !",
        "merci d'avance.", "merci d'avance !", "merci !", "merci.", "merci", "it's urgent.", "it's urgent!", "it's urgent", "by tonight if possible.", "by tonight if possible",
        "thanks in advance.", "thanks in advance!", "thanks a lot.", "thanks a lot!", "thanks!", "thanks.", "thank you!", "thank you.", "please.", "asap.", "asap",
    ];
    let mut t = demande.trim().to_string();
    let depart = t.clone();
    loop {
        let bas = t.to_lowercase();
        let avant = t.len();
        if let Some(d) = DEBUTS.iter().find(|d| bas.starts_with(*d)) {
            t = t[d.len()..].trim_start().to_string();
        }
        let bas = t.to_lowercase();
        if let Some(f) = FINS.iter().find(|f| bas.ends_with(*f) && bas.len() > f.len()) {
            t = t[..t.len() - f.len()].trim_end().to_string();
        }
        if t.len() == avant {
            break;
        }
    }
    // Une majuscule au début, comme une demande écrite.
    let mut c = t.chars();
    let t = c.next().map_or(String::new(), |p| p.to_uppercase().chain(c).collect());
    (t != depart && t.split_whitespace().count() >= 2).then_some(t)
}

#[cfg(test)]
mod tests_politesse {
    use super::sans_politesse;

    #[test]
    fn les_formules_tombent_le_reste_ne_bouge_pas() {
        assert_eq!(sans_politesse("Combien font 5 % de 4250 € ? C'est urgent.").as_deref(), Some("Combien font 5 % de 4250 € ?"));
        assert_eq!(sans_politesse("Hi, what is 46 times 23? By tonight if possible.").as_deref(), Some("What is 46 times 23?"));
        assert_eq!(sans_politesse("Petite demande : Convertis 8132 euros en dollars. Pour ce soir si possible.").as_deref(), Some("Convertis 8132 euros en dollars."));
        assert_eq!(sans_politesse("Quand tu peux, traduis en anglais : « Merci pour votre commande. »").as_deref(), Some("Traduis en anglais : « Merci pour votre commande. »"));
        assert_eq!(sans_politesse("Ouvre un nouvel onglet"), None);
        assert_eq!(sans_politesse("Merci"), None);
    }
}

/// La langue de la demande sans ses noms propres (« Follow up with Ferme des Chênes… » est en anglais, même si « des »
/// est français) : chaque mot à majuscule est retiré, sauf le premier (contrôle des réponses de jojo, 02/12).
#[cfg_attr(not(test), allow(dead_code))]
fn anglais_sans_noms(demande: &str) -> bool {
    let sans: Vec<&str> = demande.split_whitespace().enumerate().filter(|(i, m)| *i == 0 || !m.chars().next().is_some_and(char::is_uppercase)).map(|(_, m)| m).collect();
    if crate::outils::anglais(&sans.join(" ")) {
        return true;
    }
    // Des mots anglais courants que la liste générale ne connaît pas, même en majuscule (« Thanks! », « Add ») ;
    // les noms propres n'y sont pas, donc « Ferme des Chênes » ne fait pas basculer la demande en français.
    const EN: &[&str] = &[
        "add", "as", "a", "new", "client", "customer", "contact", "about", "our", "by", "if", "possible", "quick", "one", "urgent",
        "send", "reminder", "pending", "quote", "invoice", "thanks", "please", "tonight", "it", "s", "the", "to", "for", "my",
    ];
    const FR: &[&str] = &["le", "la", "les", "un", "une", "et", "pour", "avec", "comme", "nouveau", "nouvelle", "ajoute", "merci", "notre", "mon"];
    let bas = demande.to_lowercase();
    let mots: Vec<&str> = bas.split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).collect();
    let en = mots.iter().filter(|m| EN.contains(m)).count();
    let fr = mots.iter().filter(|m| FR.contains(m)).count();
    en >= 4 && en > 2 * fr + 2
}

#[cfg(test)]
mod tests_langue_graine {
    #[test]
    fn noms_francais_dans_une_demande_anglaise() {
        for d in [
            "Send a reminder to Ferme des Chênes about our pending quote. By tonight if possible.",
            "Add Ferme des Chênes as a new client, contact Julien Bernard.",
            "Urgent: Add Riverside Dental as a new client, contact Laura Garcia. Thanks!",
            "Quick one: Add Hôtel du Lac as a new client, contact Léa Dubois. Thanks!",
        ] {
            assert!(super::anglais_sans_noms(d), "{d}");
        }
        for d in ["Ajoute la SARL Dupont comme nouveau client, contact Paul Durand.", "Relance le devis de la Ferme des Chênes pour ce soir."] {
            assert!(!super::anglais_sans_noms(d), "{d}");
        }
    }
}

/// La demande est-elle d'écrire le compte rendu d'une réunion (et pas un mail ou une lettre qui en parle, ni un résumé) ?
fn compte_rendu_demande(demande: &str) -> bool {
    let d = demande.to_lowercase().replace('’', "'");
    let nomme = ["compte rendu de la réunion", "compte rendu de réunion", "compte-rendu de la réunion", "compte-rendu de réunion", "compte rendu de notre réunion", "procès-verbal de la réunion", "minutes of the meeting", "minutes of our meeting", "meeting minutes", "minutes for the meeting"]
        .iter()
        .any(|m| d.contains(m));
    let autre = ["mail", "courriel", "lettre", "letter", "résume", "resume", "summar", "traduis", "translate", "corrige", "relis", "proofread", "envoie", "send"].iter().any(|m| d.contains(m));
    nomme && !autre
}

/// Le texte rendu est-il un compte rendu : ses mots, sans les formules d'une lettre (« Chère adhérente », « vous trouverez
/// ci-joint le compte rendu » est une lettre d'envoi, pas le compte rendu demandé).
fn parle_de_compte_rendu(texte: &str) -> bool {
    let t = texte.to_lowercase().replace('’', "'");
    let mots = ["compte rendu", "compte-rendu", "procès-verbal", "minutes", "ordre du jour", "agenda"].iter().any(|m| t.contains(m));
    let lettre = ["cher ", "chère ", "chers ", "chères ", "madame, monsieur", "ci-joint", "dear ", "please find attached", "attached you will find"].iter().any(|m| t.contains(m));
    mots && !lettre
}

#[cfg(test)]
mod tests_compte_rendu {
    use super::*;
    #[test]
    fn compte_rendu_demande_et_lettre() {
        assert!(compte_rendu_demande("Rédige le compte rendu de la réunion du 12 mai sur le budget."));
        assert!(compte_rendu_demande("Write the minutes of the meeting held on 4 June."));
        for d in ["Écris un mail à Paul avec le compte rendu de la réunion.", "Résume ce compte rendu de réunion du 14 mars.", "Write a letter to the members.", "Rédige une lettre aux adhérents."] {
            assert!(!compte_rendu_demande(d), "{d}");
        }
        assert!(!parle_de_compte_rendu("Chers adhérents, nous avons le plaisir de vous informer…"));
        assert!(parle_de_compte_rendu("Compte rendu de la réunion du 12 mai\nPrésents : …"));
    }
}

impl Assistant {
    /// 08/12 (jepa sécurité, « 0 silence ») : l'appli exécuterait une commande pour cette demande (JEPA action, ou commande
    /// sûre de l'aiguilleur), comme dans `traiter`. Le refus de dernier recours ne passe jamais devant une commande.
    pub(super) fn commande_possible(&self, demande: &str) -> bool {
        // `traiter` lui-même, comme l'appli (appel intérieur : il ne refuse pas à son tour). Un silence, une réponse ou une recherche web : pas de commande.
        !matches!(self.traiter(&Entree { demande, peut_demander: true, sans_plan: true, ..Default::default() }), Sortie::Rien | Sortie::Reponse(_) | Sortie::ChercherWeb)
    }
}

/// Les monnaies qu'une conversion nomme (cinq langues, noms et symboles).
const MONNAIES: &[&str] = &[
    "euro", "euros", "eur", "€", "dollar", "dollars", "usd", "$", "livre", "livres", "pound", "pounds", "sterling", "gbp", "£", "yen", "yens", "jpy", "¥",
    "franc", "francs", "chf", "yuan", "yuans", "cny", "rouble", "roubles", "ruble", "rubles", "roupie", "roupies", "rupee", "rupees", "peso", "pesos",
    "dólar", "dólares", "libra", "libras", "dollari", "sterline", "sterlina", "pfund", "franken", "dirham", "dirhams", "won", "real", "reais", "cad", "aud",
];

/// La demande parle-t-elle vraiment de convertir une monnaie (09/12, règle de l'aiguilleur acceptée par Tony) : un verbe
/// de conversion (« convertis », « convert », « change », « umrechnen »…), ou une monnaie visée (« en dollars »,
/// « to pounds », « in euro », « a dólares », « in Pfund »). Un montant seul (« …, 4837 euros. ») n'en est pas une.
fn parle_de_convertir(demande: &str) -> bool {
    let bas = demande.to_lowercase().replace(['’', '\''], " ");
    let mots: Vec<&str> = bas.split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '.' | '?' | '!' | ':' | '(' | ')' | '«' | '»' | '"')).filter(|m| !m.is_empty()).collect();
    let verbe = mots.iter().any(|m| ["convert", "conver", "changer", "changez", "change", "échange", "umrechn", "umwand", "umtausch", "cambi", "convier"].iter().any(|v| m.starts_with(v)));
    // « combien font 100 dollars », « how much is 50 euros » : une question de montant dans une autre monnaie.
    let question = ["combien font", "combien fait", "combien ça fait", "how much is", "how much are", "cuánto son", "cuanto son", "cuánto es", "quanto fa", "quanto fanno", "quanto sono", "wie viel sind", "wieviel sind", "wie viel ist"].iter().any(|q| bas.contains(q)) && mots.iter().any(|m| MONNAIES.contains(m));
    let visee = mots.windows(3).any(|w| {
        matches!(w[0], "en" | "in" | "to" | "into" | "a" | "al" | "nach" | "zu") && (MONNAIES.contains(&w[1]) || MONNAIES.contains(&w[2]) && w[1].len() <= 4 && !w[1].chars().any(|c| c.is_ascii_digit()))
    }) || mots.windows(2).last().is_some_and(|w| matches!(w[0], "en" | "in" | "to" | "into" | "a" | "al" | "nach" | "zu") && MONNAIES.contains(&w[1]));
    verbe || question || visee
}

/// Deux monnaies différentes citées dans la demande (« 80 € en yens », « 55 EUR in yen ») : la seule preuve d'une
/// conversion pour la liaison de secours (10/12). Un problème avec un billet (« a 50 euro note ») n'en cite qu'une.
fn deux_monnaies(demande: &str) -> bool {
    const FAMILLES: &[&[&str]] = &[
        &["euro", "euros", "eur", "€"],
        &["dollar", "dollars", "usd", "$", "dólar", "dólares", "dollari"],
        &["livre", "livres", "pound", "pounds", "sterling", "gbp", "£", "libra", "libras", "sterline", "sterlina", "pfund"],
        &["yen", "yens", "jpy", "¥"],
        &["franc", "francs", "chf", "franken"],
        &["yuan", "yuans", "cny"],
        &["rouble", "roubles", "ruble", "rubles"],
        &["roupie", "roupies", "rupee", "rupees"],
        &["peso", "pesos"],
        &["dirham", "dirhams"],
        &["won"],
        &["real", "reais"],
        &["cad"],
        &["aud"],
    ];
    let bas = demande.to_lowercase();
    let mots: Vec<&str> = bas.split(|c: char| !(c.is_alphabetic() || "€$£¥".contains(c))).filter(|m| !m.is_empty()).collect();
    let symboles = |s: &str| s.chars().any(|c| "€$£¥".contains(c));
    FAMILLES.iter().filter(|f| mots.iter().any(|m| f.contains(m) || (symboles(m) && f.iter().any(|x| x.chars().count() == 1 && m.contains(x))))).count() >= 2
}

#[cfg(test)]
mod tests_conversion {
    use super::*;
    /// Mes propres cas (10/12) : deux monnaies pour la liaison de secours, jamais un problème avec un billet.
    #[test]
    fn deux_monnaies_pour_le_secours() {
        for d in ["Combien font 80 € en yens ?", "How much is 55 EUR in yen?", "How much is 900 euros in Swiss francs?", "Convert 410 euros to Canadian dollars."] {
            assert!(deux_monnaies(d), "{d}");
        }
        for d in ["Lea buys 4 boxes at 7 euros each and pays with a 50 euro note. How much change?", "Marc achète 3 cartons à 12 € pièce et paie avec un billet de 50 €. Combien lui rend-on ?", "Solve 3x + 4 = 19."] {
            assert!(!deux_monnaies(d), "{d}");
        }
    }
    /// Mes propres cas (aucun banc), dans les cinq langues.
    #[test]
    fn seulement_une_vraie_conversion() {
        for d in [
            "Convertis 250 euros en dollars",
            "120 € en livres",
            "How much is 75 dollars in yen?",
            "Convert 40 pounds to euros",
            "Change 300 euros en francs suisses",
            "¿Cuánto son 50 euros en dólares?",
            "Quanto fanno 80 euro in dollari?",
            "Rechne 60 Euro in Pfund um",
            "90 dollars to euros",
            "Combien font 100 dollars ?",
        ] {
            assert!(parle_de_convertir(d), "{d}");
        }
        for d in [
            "Invoice INV-2207 from Hartley Supplies, due 12 March, 4837 euros.",
            "Facture F-118 de Martin SARL, 1 240 euros, à régler avant le 3 octobre.",
            "Relance M. Martin pour la facture de 300 € du 3 octobre.",
            "J'ai payé 45 euros pour le train hier.",
            "Rechnung Nr. 55 über 300 Euro, fällig am 1. März.",
            "Create an invoice for the Lemaire bakery: website redesign, 2300 euros",
            "Fais une facture pour la menuiserie Roux, 640 euros",
        ] {
            assert!(!parle_de_convertir(d), "{d}");
        }
    }
}
