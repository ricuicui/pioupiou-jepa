// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Les tournures que le JEPA document sait lire, par sorte de document et par langue.
//! Les mots sont écrits sans accents ni majuscules. Voir `formes::forme` pour l'écriture.

use super::Sorte;
use super::formes::{El, Lecture, Texte, forme};
use std::collections::HashSet;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Langue {
    Fr,
    En,
}

/// Les rôles qui peuvent venir plusieurs fois.
pub const EN_LISTE: &[&str] = &["presents", "absents", "participants", "points", "points_de", "points_nus", "decisions", "decisions_que", "decisions_vote", "actions", "experiences", "formations", "competences", "langues", "loisirs"];

pub struct Grammaire {
    pub sorte: Sorte,
    pub langue: Langue,
    /// Le début de la demande.
    pub tetes: Vec<Vec<El>>,
    /// Le reste, dans n'importe quel ordre.
    pub suites: Vec<Vec<El>>,
}

/// « Rédige », « Peux-tu m'écrire », « J'ai besoin d' », ou rien.
const VERBE_FR: &str = "ecrire|rediger|faire|preparer|etablir|creer|generer|composer|produire|sortir|pondre|fournir|dresser|monter";
const ORDRE_FR: &str = "ecris|redige|fais|prepare|cree|etablis|genere|compose|produis|dresse|ecrivez|redigez|preparez|faites|etablissez|ecris-moi|redige-moi|fais-moi|prepare-moi|etablis-moi|cree-moi|genere-moi|sors-moi|dresse-moi|ecrivez-moi|redigez-moi|preparez-moi|faites-moi|ecris-nous|redige-nous|prepare-nous|fais-nous|ecrire|rediger|preparer|etablir|faire";
const POLI_FR: &str = "peux-tu|pourrais-tu|pouvez-vous|pourriez-vous|veux-tu";

fn demande_fr() -> String {
    format!(
        "((stp|svp)? ({ORDRE_FR}) (moi)? (stp|svp|s' il te plait|s' il vous plait)? ,?|({POLI_FR}|tu peux|tu pourrais|vous pouvez|vous pourriez|est-ce que tu peux|est-ce que tu pourrais|est-ce que vous pouvez) (me|m'|nous)? ({VERBE_FR})|(je voudrais|j' aimerais|je souhaite|je souhaiterais|je veux|j' ai besoin de|il faudrait|aide-moi a|aidez-moi a) (que tu m' ecrives|que tu me rediges|{VERBE_FR})?|(il me faut|il me faudrait|il nous faut|il nous faudrait|il faut|j' ai besoin|nous avons besoin|on a besoin|besoin) (d'|de)?|puis-je avoir)?"
    )
}

const VERBE_EN: &str = "write|set out|draft|prepare|make|create|produce|generate|compose|get|do|put together|type up|write up|draw up";

fn demande_en() -> String {
    format!(
        "(please)? (({VERBE_EN}) (up)? (me|us)? (please)?|(can|could|would|will) you (please|kindly)? (help me)? ({VERBE_EN}) (up)? (me|us)?|(i need|we need|i want|i would like|i' d like|we' d like|we would like|i' m looking for|i am looking for|i need you to ({VERBE_EN})|i' d like you to ({VERBE_EN})|help me ({VERBE_EN})) (to ({VERBE_EN}))?|(can|could) (i|we) (get|have))?"
    )
}

/// Ce qui ne dit rien de plus.
const POLITESSE_FR: &[&str] = &["merci (d' avance|beaucoup|bien)?", "s' il te|vous plait", "stp|svp", "bonne journee", "cordialement"];
const POLITESSE_EN: &[&str] = &["please", "thanks|thx (a lot|so much|in advance)?", "thank you (very much|so much|in advance)?", "cheers"];

// ——— Réunions ———

/// Le nom de la réunion.
const REUNION_FR: &str = "(la|le|l'|notre|une|un|cette|ma)? {objet:objet}";

const SUITES_REUNION_FR: &[&str] = &[
    "(date|le|quand) : (le)? {date:date} (,|a|de)? {heure:heure}",
    "(lieu|endroit|ou|salle) : {lieu:texte}",
    "(reunion|objet|sujet|titre|intitule) : {objet:texte}",
    "(,)? (en|dans la|dans le|a la|a l'|au|,) {lieu:lieu}",
    "(ca|cela) (se passe|s' est passe|aura lieu|a eu lieu) (au|a la|a l'|en|dans la|dans le) {lieu:lieu}",
    "(la reunion|reunion|elle) (etait|est) (le|du) {date:date}",
    "(tenue|qui s' est tenue|qui a eu lieu|qui se tient|qui se tiendra|qui aura lieu|organisee|prevue|fixee|programmee|ayant eu lieu)? (le|du|de ce|de) {date:date}",
    "(elle|la reunion|reunion|l' assemblee) (a eu lieu|s' est tenue|aura lieu|se tiendra|se tient|est prevue|est fixee|commence) (le)? {date:date}",
    "(elle|la reunion|reunion|l' assemblee) (a eu lieu|s' est tenue|aura lieu|se tiendra|se tient|commence|commencera|debute|debutera) (a|de) {heure:heure}",
    "(elle|la reunion|l' assemblee) (a eu lieu|s' est tenue|aura lieu|se tiendra|se tient|est prevue) (le)? {date:date} a {heure:heure}",
    "a|de|des|vers {heure:heure}",
    "{heure:heure}",
    "date (de la reunion)? : (le)? {date:date}",
    "heure (de debut)? : (a)? {heure:heure}",
    "lieu : (a|au|en|dans)? (le|la|les|l'|nos)? {lieu:lieu}",
    "(a|au|en|dans|a la|a l'|dans la|dans le|dans les|dans l'|dans nos) {lieu:lieu}",
    "(elle|la reunion) (a eu lieu|s' est tenue|aura lieu|se tiendra|se tient) (a|au|en|dans|a la|a l'|dans la|dans le|dans les|dans l'|dans nos) {lieu:lieu}",
    "{lieu:lieudit}",
    "(objet|sujet|reunion) : {objet:objet}",
];

const SUITES_CR_FR: &[&str] = &[
    "(etaient|etait) (la|presents|presentes|present|presente) (:)? {presents:noms}",
    "(membres|equipe) (presents|presente) : {presents:noms}",
    "(etaient|etait) (absents|absentes|absent|absente|excuses|excusees|excuse|excusee) (:)? {absents:noms}",
    "(personne absente|personnes absentes) : {absents:noms}",
    "(une seule|la seule|seule|principale|la principale) decision : {decisions:liste}",
    "(il a ete decide|on a decide|nous avons decide|nous avons convenu|on a convenu) : {decisions:liste}",
    "(nous avons convenu|on a convenu|il a ete convenu) (de|d') {decisions:phrase}",
    "(nous avons convenu|on a convenu|il a ete convenu) (que|qu') {decisions_que:phrase}",
    "(on a|nous avons) (parle|discute) : {points:liste}",
    "(nous avons|on a) (valide|vote|adopte|decide) : {decisions:liste}",
    "(on se revoit|on se retrouve|nous nous retrouvons|rendez-vous|prochain rendez-vous|prochain point|prochaine date) (est)? (fixe|prevu)? (:)? (le|au)? {prochaine:date}",
    "(on se revoit|on se retrouve|nous nous retrouvons|rendez-vous|prochain rendez-vous|prochain point|prochaine date) (est)? (fixe|prevu)? (:)? (le|au)? {prochaine:date} (a|,)? {prochaine_heure:heure}",
    "(les)? (presents|presentes|participants|participantes|personnes presentes|presences|membres presents|etaient presents|etaient presentes) (etaient)? (:)? {presents:noms}",
    "(il y avait|avec|en presence de|en presence d') {presents:noms}",
    "{presents:noms} (etaient|etait|sont|est) (tous|toutes)? (les deux|tous les deux)? (present|presente|presents|presentes|la)",
    "(les)? (absents|absentes|absent|absente|absents excuses|absent excuse|absente excusee|absentes excusees|excuses|excusees|excuse|excusee|etaient absents|etait absent|etait absente|etait excuse|etait excusee|etaient excuses) (:)? {absents:noms}",
    "{absents:noms} (etait|etaient|est|sont) (absent|absente|absents|absentes|excuse|excusee|excuses|excusees) (et excuse|et excusee)?",
    "(les)? (points|points abordes|points discutes|points traites|points evoques|sujets|sujets abordes|sujets traites|sujets discutes|sujets evoques|themes abordes|themes|ordre du jour|a l' ordre du jour) : {points:liste}",
    "(on a|nous avons|l' equipe a|le bureau a) (parle|discute) (de|d'|du|des) {points_de:phrase}",
    "(on a|nous avons|l' equipe a|le bureau a) (aborde|evoque|traite) {points:phrase}",
    "(les)? (decisions|decision|decisions prises|decision prise|decisions adoptees|decide|on a decide|nous avons decide|il a ete decide|resolutions) : {decisions:liste}",
    "(on a|nous avons|il a ete|l' equipe a|le bureau a|l' assemblee a) decide (de|d') {decisions:phrase}",
    "(on a|nous avons|il a ete|l' equipe a|le bureau a|l' assemblee a) decide (que|qu') {decisions_que:phrase}",
    "(l' equipe|le bureau|l' assemblee|le conseil|le comite) a (vote|adopte|approuve|valide) {decisions_vote:phrase}",
    "(on a|nous avons) (vote|adopte|approuve|valide) {decisions_vote:phrase}",
    "(les)? (actions|action|actions a mener|actions a faire|actions a suivre|actions decidees|a faire|taches|prochaines actions|suites a donner|todo) : {actions:liste}",
    "(la)? prochaine (reunion|seance|rencontre|assemblee) (est|sera|aura lieu|se tiendra)? (fixee|prevue|programmee)? (:)? (le|au)? {prochaine:date}",
    "(la)? prochaine (reunion|seance|rencontre|assemblee) (est|sera|aura lieu|se tiendra)? (fixee|prevue|programmee)? (:)? (le|au)? {prochaine:date} (a|,)? {prochaine_heure:heure}",
    "prochaine : (le)? {prochaine:date}",
];

const SUITES_ODJ_FR: &[&str] = &[
    "(a|les|voici les)? (discuter|sujets|points|themes) (a discuter|a voir|du jour|de la reunion)? (:) {points:liste}",
    "a (discuter|aborder|voir|traiter) (:)? {points:liste}",
    "(invites|invitees|convies|presents prevus|convocation de|participeront) (:)? {participants:noms}",
    "avec (au programme|a l' ordre du jour) (:)? {points:phrase}",
    "(points|sujets) (suivants|prevus) : {points:liste}",
    ": {points_nus:liste}",
    "(les)? (points|points a aborder|points a traiter|points a voir|points a discuter|points prevus|sujets|sujets a aborder|sujets a traiter|sujets prevus|themes|themes a aborder|au programme|programme|au menu|contenu|a l' ordre du jour|a aborder|a traiter|a voir|on abordera|on parlera de|on verra|nous aborderons) : {points:liste}",
    "(avec|avec comme|comme) (les)? (points|sujets|themes) (suivants|prevus)? (:)? {points:liste}",
    "(avec) (trois|deux|quatre|cinq|six) (points|sujets) : {points:liste}",
    "(on|nous) (parlera|parlerons|discutera|discuterons) (de|d'|du|des) {points_de:phrase}",
    "(on|nous) (abordera|aborderons|verra|verrons|traitera|traiterons) {points:phrase}",
    "(pour parler de|pour parler du|pour parler des|pour discuter de|pour discuter du|pour discuter des) {points_de:phrase}",
    "(il faut|on doit|nous devons) (parler|discuter) (de|d'|du|des) {points_de:phrase}",
    "(il faut|on doit|nous devons|on va|nous allons) (aborder|voir|traiter) {points:phrase}",
    "(les)? (participants|participantes|presents|invites|convoques|personnes attendues|personnes invitees|personnes conviees|seront presents) (:)? {participants:noms}",
    "(avec|en presence de) {participants:noms}",
    "{participants:noms} (seront|sera) (present|presente|presents|presentes|la)",
];

const SUITES_REUNION_EN: &[&str] = &[
    "(date|when) : {date:date} (,|at)? {heure:heure}",
    "(location|place|venue|where|room) : {lieu:texte}",
    "(meeting|subject|title|topic) : {objet:texte}",
    "(it' s|it is) (at|in) {lieu:lieu}",
    "(it' s|it is) (at|in) {lieu:lieu} on {date:date}",
    "(it' s|it is) on {date:date}",
    ", {lieu:lieudit}",
    "(held|taking place|scheduled|that took place|which took place|to be held|planned|happening)? (on|of|for|from|dated) (the)? {date:date}",
    "{date:date}",
    "(it|the meeting) (was held|took place|is|will be|will be held|will take place|takes place|is scheduled|is planned|starts) (on|for)? {date:date}",
    "(it|the meeting) (was held|took place|is|will be|will be held|will take place|takes place|is scheduled|is planned|starts) (on|for)? {date:date} (at|,)? {heure:heure}",
    "(it|the meeting) (was held|took place|is|will be|will start|starts|started|begins|will begin) (at|from) {heure:heure}",
    "at|from|starting|around {heure:heure}",
    "starting at {heure:heure}",
    "{heure:heure}",
    "date : {date:date}",
    "(time|start time) : {heure:heure}",
    "(location|place|venue|where) : (in|at)? {lieu:lieu}",
    "in|at {lieu:lieu}",
    "(it|the meeting) (was held|took place|will be held|will take place|takes place|is) (in|at) {lieu:lieu}",
    "{lieu:lieudit}",
    "(subject|meeting|topic of the meeting) : {objet:objet}",
];

const SUITES_CR_EN: &[&str] = &[
    "next : {prochaine:date} (at|,)? {prochaine_heure:heure}",
    "next : {prochaine:date}",
    "items : {points:liste}",
    "regrets : {absents:noms}",
    "(in the room|who was there|attendance) : {presents:noms}",
    "(those|people) absent (:)? {absents:noms}",
    "(sent)? apologies (from|:) {absents:noms}",
    "(we|they) agreed on {decisions:phrase}",
    "we (agreed|decided) : {decisions:liste}",
    "(main topics|the main topics|topics) were {points:phrase}",
    "we meet again (on)? {prochaine:date}",
    "we meet again (on)? {prochaine:date} (at|,)? {prochaine_heure:heure}",
    "(the)? (attendees|present|in attendance|participants|people present|attending|those present|attended) (were|are)? (:)? {presents:noms}",
    "attended by {presents:noms}",
    "(with) {presents:noms} (present|attending|in attendance)?",
    "{presents:noms} (were|was) (all|both)? (present|there|in attendance)",
    "{presents:noms} attended",
    "(the)? (absent|absentees|apologies|apologies from|excused|absent with apologies|not present) (were|was)? (:)? {absents:noms}",
    "{absents:noms} (was|were) (absent|excused|away)",
    "{absents:noms} sent (his|her|their)? apologies",
    "(the)? (topics|topics discussed|items discussed|points discussed|subjects|subjects discussed|discussion|discussed|points|agenda|agenda items) : {points:liste}",
    "we (discussed|talked about|covered|reviewed|went over) {points:phrase}",
    "(the)? (decisions|decision|decisions made|decisions taken|decided|we decided|resolutions|agreed|agreements) : {decisions:liste}",
    "(we|the team|the committee|the board|it was) (decided|agreed) to {decisions:phrase}",
    "(we|the team|the committee|the board|it was) (decided|agreed) that {decisions_que:phrase}",
    "(we|the team|the committee|the board) (approved|voted for|voted|adopted) {decisions_vote:phrase}",
    "(the)? (actions|action|action items|action points|to do|todo|tasks|follow-up|follow-ups|next steps) : {actions:liste}",
    "(the|our)? next (meeting|session|one) (is|will be|takes place|will take place|will be held|is scheduled|is planned)? (set)? (:)? (on|for)? {prochaine:date}",
    "(the|our)? next (meeting|session|one) (is|will be|takes place|will take place|will be held|is scheduled|is planned)? (set)? (:)? (on|for)? {prochaine:date} (at|,)? {prochaine_heure:heure}",
];

const SUITES_ODJ_EN: &[&str] = &[
    "starts : {heure:heure}",
    "(items|topics|points) (on the list|for discussion|to be covered)? (:) {points:liste}",
    "(i' d like us to|i would like us to|we' re going to|we are going to) (cover|discuss|review|talk about) {points:phrase}",
    "(invited|expected|attending) : {participants:noms}",
    "with (the following|these) (items|topics|points) : {points:liste}",
    "(on the agenda|agenda) : {points:liste}",
    "to (discuss|cover|review|go over) {points:phrase}",
    ": {points_nus:liste}",
    "(the)? (topics|topics to cover|topics to discuss|items|items to cover|items to discuss|agenda items|points|points to cover|points to discuss|subjects|we will cover|we' ll cover|to discuss|to cover|discussion items) (are|will be)? : {points:liste}",
    "(covering|to cover|to discuss|with the following items|with these items|with the following topics|with these topics) (:)? {points:phrase}",
    "(we will|we' ll|we need to|we have to|we want to|we should) (discuss|cover|talk about|review|go over) {points:phrase}",
    "(the)? (participants|attendees|invited|invitees|people invited|attending) (are|will be)? (:)? {participants:noms}",
    "(with) {participants:noms}",
    "{participants:noms} (will be there|will attend|are invited|will be present|is invited)",
];

// ——— Attestations ———

const SUITES_HEB_FR: &[&str] = &[
    "hebergeante : {declarant:nom}",
    "(,)? (et)? j' heberge {heberge:proche}",
    "(,)? (et)? je loge {heberge:proche}",
    "(hebergeant|hebergeur|hebergeuse|logeur|logeuse|nom de l' hebergeant|declarant) : {declarant:nom}",
    "date de naissance : (le)? {naissance_date:date}",
    "lieu de naissance : {naissance_lieu:ville}",
    "(personne hebergee|heberge|hebergee|nom de la personne hebergee) : {heberge:proche}",
    "depuis (le)? : (le)? {depuis:depuis}",
    "(comme quoi|disant que|certifiant que|attestant que|qui dit que|indiquant que|precisant que) {heberge:proche} (vit|loge|habite|reside|est heberge|est hebergee) (bien)? (chez moi|a mon domicile)?",
    "{heberge:proche} (vit|loge|habite|reside) (bien|actuellement)? (chez moi|a mon domicile|sous mon toit)",
    "(a|de) (mon domicile|chez moi) ,? {adresse:adresse}",
    "(l' adresse est|adresse|mon adresse|a l' adresse suivante) (le|:)? {adresse:adresse}",
    "pour {heberge:proche} ,? {adresse:adresse}",
    "pour {heberge:proche}",
    "(,)? (qui est)? (heberge|hebergee|loge|logee) (chez moi|a mon domicile) depuis (le)? {depuis:depuis}",
    "pour {heberge:proche} ,? (qui)? (vit|vivant|habite|habitant|loge|logeant|reside|residant) (chez moi)? (au|a) {adresse:adresse}",
    "(moi)? c' est {declarant:nom}",
    "(je suis|je m' appelle) {declarant:nom} ,? (et)? (j' habite|je vis|je reside|demeurant) (au|a)? {adresse:adresse}",
    "je soussigne|soussignee ,? {declarant:nom}",
    "je soussigne|soussignee ,? {declarant:nom} ,? ne|nee le {naissance_date:date}",
    "je soussigne|soussignee ,? {declarant:nom} ,? ne|nee le {naissance_date:date} a {naissance_lieu:ville}",
    "je soussigne|soussignee ,? {declarant:nom} ,? ne|nee a {naissance_lieu:ville} le {naissance_date:date}",
    "ne|nee le {de_qui_date:date}",
    "ne|nee le {de_qui_date:date} a {de_qui_lieu:ville}",
    "ne|nee a {de_qui_lieu:ville} le {de_qui_date:date}",
    "(je suis|je m' appelle|mon nom est|moi ,?|moi c' est|c' est moi ,?) {declarant:nom}",
    "(hebergeur|hebergeuse|hebergeant|declarant|declarante) : {declarant:nom}",
    "(heberge|hebergee|personne hebergee) : {heberge:proche}",
    "(adresse|domicile|logement) : {adresse:adresse}",
    "depuis : (le)? {depuis:depuis}",
    "(atteste|certifie|declare) (sur l' honneur)? (heberger|que j' heberge) {heberge:proche}",
    "(j' atteste|je certifie|j' atteste sur l' honneur|je declare) (heberger|que j' heberge) {heberge:proche}",
    "(disant|indiquant|certifiant|attestant|precisant|comme quoi|car|pour dire) (que)? j' heberge {heberge:proche}",
    "j' heberge (actuellement)? {heberge:proche}",
    "{declarant:nom} heberge {heberge:nom}",
    "{declarant:nom} (atteste|certifie) (sur l' honneur)? heberger {heberge:nom}",
    "{heberge:proche} (est)? (heberge|hebergee|loge|logee) (par|chez) {declarant:nom}",
    "{heberge:proche} (est)? (heberge|hebergee|loge|logee) (chez moi|par moi|a mon domicile)",
    "(heberge|hebergee) (chez moi|par moi|a mon domicile)",
    "(heberge|hebergee) (par|chez) {declarant:nom}",
    "(pour|concernant) {heberge:proche} ,? (qui)? (heberge|hebergee|est heberge|est hebergee|que j' heberge|loge|habite|vit|reside) (actuellement)? (chez moi|par moi|a mon domicile)?",
    "(pour|concernant) {heberge:proche} ,? (heberge|hebergee|qui loge|qui habite|qui vit) (par|chez) {declarant:nom}",
    "(il|elle) (habite|vit|loge|reside|est heberge|est hebergee) (chez moi|a mon domicile)?",
    "(que|qui) (j' heberge|habite chez moi|vit chez moi|loge chez moi)",
    "(chez moi|a mon domicile) ,? (au|,|a l' adresse|situe|sis)? {adresse:adresse}",
    "(chez moi|a mon domicile)",
    "au|a|dans {adresse:adresse}",
    "{adresse:adresse}",
    "(a mon adresse|mon adresse|mon adresse est|a l' adresse|j' habite|j' habite au|je vis au|adresse|notre adresse) (:|,|est|le)? {adresse:adresse}",
    "(demeurant|domicilie|domiciliee|habitant|residant) (au|a)? {adresse:adresse}",
    "depuis (le)? {depuis:depuis}",
    "(a titre gratuit|gratuitement) !gratuit",
];

const SUITES_HEB_EN: &[&str] = &[
    "at : {adresse:adresse}",
    "(host|host name|name of host) : {declarant:nom}",
    "(guest|guest name|name of guest|person hosted) : {heberge:proche}",
    "date of birth : {naissance_date:date}",
    "place of birth : {naissance_lieu:ville}",
    "(staying since|living there since|accommodated since|from) : {depuis:depuis}",
    "(confirming|stating|saying|showing) (that)? {heberge:proche} (lives|stays|has been staying|has been living|is staying|is living) (with me|at my home|at my place) (at)? (,)? {adresse:adresse}",
    "to (show|confirm|state|certify) that {heberge:proche} (lives|stays|has been staying|has been living|is staying|is living) (with me|at my home|at my place|in my home)",
    "for {heberge:proche} ,? {adresse:adresse}",
    "for {heberge:proche}",
    "(,)? (who has been|who is|who's)? (staying|living) with me since {depuis:depuis}",
    "i live at {adresse:adresse}",
    "(and)? i (host|house|accommodate) {heberge:proche}",
    "i ,? (the undersigned ,?)? {declarant:nom}",
    "i ,? (the undersigned ,?)? {declarant:nom} ,? born (on)? {naissance_date:date}",
    "i ,? (the undersigned ,?)? {declarant:nom} ,? born (on)? {naissance_date:date} in {naissance_lieu:ville}",
    "i ,? (the undersigned ,?)? {declarant:nom} ,? born in {naissance_lieu:ville} on {naissance_date:date}",
    "born (on)? {de_qui_date:date}",
    "born (on)? {de_qui_date:date} in {de_qui_lieu:ville}",
    "born in {de_qui_lieu:ville} on {de_qui_date:date}",
    "(my name is|i am|i' m) {declarant:nom}",
    "(host) : {declarant:nom}",
    "(guest) : {heberge:proche}",
    "(address) : {adresse:adresse}",
    "since : {depuis:depuis}",
    "(declare|certify|confirm|state|hereby declare|hereby certify)? (that i)? (host|am hosting|house|accommodate|have been hosting|am housing) {heberge:proche}",
    "(stating|saying|confirming|certifying|declaring|to confirm|to say) (that)? i (host|am hosting|house|accommodate|have been hosting|am housing) {heberge:proche}",
    "i (host|am hosting|house|accommodate|have been hosting|am housing) {heberge:proche}",
    "i' m (hosting|housing) {heberge:proche}",
    "(stating|saying|confirming|certifying|declaring) (that)? {heberge:proche} (lives|is living|stays|is staying|has been living|has been staying|has lived) with me",
    "{heberge:proche} (lives|is living|stays|is staying|has been living|has been staying|has lived) with me",
    "{declarant:nom} (hosts|is hosting|has been hosting) {heberge:nom}",
    "for {heberge:proche} ,? who (lives|is living|stays|is staying|has been living|has been staying|has lived) with me",
    // « for Paul Martin, living at 3 Lilac Street » : dans une attestation d'hébergement, la personne nommée habite le logement (02/12).
    "for {heberge:proche} ,? (who is)? (living|staying|residing|hosted|accommodated|housed) (with me)? at {adresse:adresse}",
    "for {heberge:proche} ,? (hosted by|who is hosted by|who lives with|who stays with) {declarant:nom}",
    "(who|he|she|they) (lives|is living|stays|is staying|has been living|has been staying|has lived) with me",
    "(with me|at my home|at my place|in my home)",
    "(with me)? at {adresse:adresse}",
    "{adresse:adresse}",
    "(my address is|i live at|residing at|living at|at my address|we live at) (,|:)? {adresse:adresse}",
    "since {depuis:depuis}",
    "(free of charge|for free|rent-free) !gratuit",
];

const SUITES_EMP_FR: &[&str] = &[
    "(collaborateur|collaboratrice) : {salarie:nom}",
    "{employeur:org} (certifie|atteste) (que|qu') {salarie:nom}",
    "au nom (de|du|de la|de l') (cabinet|societe|entreprise)? {employeur:org}",
    "{salarie:nom} ,? {poste:poste} (a|au|a la|a l') {employeur:org}",
    "(pour|de|concernant) {salarie:nom} ,? {poste:poste} (a|au|a la|a l') {employeur:org}",
    "(il|elle|{salarie:nom}) (travaille|bosse) (chez|pour) {employeur:org}",
    "(travaille|employe|employee|salarie|salariee) (chez nous|dans notre entreprise|chez elle)",
    "{salarie:nom} est (bien)? (employe|employee|salarie|salariee) (chez|par) {employeur:org}",
    "(il|elle) (est la|est chez nous|est en poste|travaille ici|travaille chez nous) depuis (le)? {depuis:depuis}",
    "(il|elle)? (et)? a ete (embauche|embauchee|recrute|recrutee) (le) {depuis_le:date}",
    "(salarie|salariee|employe|employee) (e)? (:) {salarie:nom}",
    "(nom de l' entreprise|entreprise|employeur|societe) : {employeur:texte}",
    "(poste|fonction|emploi|metier) : {poste:texte}",
    "depuis (le)? : (le)? {depuis:depuis}",
    "{salarie:nom} occupe (chez {employeur:org})? le poste (de|d') {poste:poste}",
    "(occupant|qui occupe|occupe) (le poste|un poste) (de|d') {poste:poste}",
    "(pour|concernant|de|a|que|qu'|comme quoi) {salarie:nom}",
    "(comme quoi|certifiant que|attestant que|disant que|indiquant que|precisant que)",
    "(pour|concernant|de|que)? {salarie:nom} ,? (qui)? (est)? {poste:poste} chez {employeur:org}",
    "(pour|concernant|de|que)? {salarie:nom} ,? (qui)? (est)? {poste:poste} (depuis le|depuis) {depuis:depuis}",
    "(pour|concernant|de|que)? {salarie:nom} ,? (qui)? est (employe|employee|salarie|salariee|embauche|embauchee|engage|engagee)",
    "{salarie:nom} ,? (qui)? (travaille|occupe)",
    "(qui)? (travaille|est employe|est employee|est salarie|est salariee|employe|employee|salarie|salariee) (bien)? (chez nous)?",
    "chez|par|dans {employeur:org}",
    "(travaille|est employe|est employee|salarie|salariee|employe|employee) (chez|par|a|au) {employeur:org}",
    "(comme|en tant que|en tant qu'|en qualite de|en qualite d'|au poste de|au poste d'|le poste de|le poste d'|occupe le poste de) {poste:poste}",
    ", {poste:poste}",
    "depuis (le)? {depuis:depuis}",
    "(et)? (travaille|employe|employee|est la|present|presente|est en poste) depuis (le)? {depuis:depuis}",
    "(embauche|embauchee|engage|engagee|entre|entree|recrute|recrutee) (en poste)? (le) {depuis_le:date}",
    "(embauche|embauchee|engage|engagee|entre|entree|recrute|recrutee) (en poste|chez nous)? (depuis|en) (le)? {depuis:depuis}",
    "(salarie|salariee|employe|employee|nom|nom du salarie|nom de la salariee) : {salarie:nom}",
    "(poste|fonction|emploi|poste occupe|metier) : {poste:poste}",
    "(employeur|entreprise|societe) : {employeur:org}",
    "(depuis|date d' embauche|embauche|embauchee|entree|date d' entree) : (le)? {depuis:depuis}",
    "(il|elle) (est|travaille comme|est employe comme|est employee comme|occupe le poste de) {poste:poste}",
    "(il|elle) (travaille|est) (chez nous|chez {employeur:org}) depuis (le)? {depuis:depuis}",
    "(notre|l') (entreprise|societe) (est|s' appelle|:) {employeur:org}",
    "(dans|chez) (notre|l') (entreprise|societe) {employeur:org}",
];

const SUITES_EMP_EN: &[&str] = &[
    "employed since : {depuis:depuis}",
    "(organisation|organization) : {employeur:texte}",
    "(staff member|name of employee) : {salarie:nom}",
    "(who)? (works|has worked|has been working|is working|worked) for {employeur:org}",
    "(hired|employed) by (the)? {employeur:org} (on) {depuis_le:date}",
    "(hired|employed) by (the)? {employeur:org}",
    "(who)? (joined|started) (on) {depuis_le:date}",
    "(who)? (joined|started) in {depuis:depuis}",
    "(he|she|they) (joined|started) (us)? (on) {depuis_le:date}",
    "(he|she|they) (joined|started) (us)? in {depuis:depuis}",
    "(employee|employee name|name) : {salarie:nom}",
    "(employer|company|company name) : {employeur:texte}",
    "(position|job title|job|role|title) : {poste:texte}",
    "(since|start date|hire date|hired on|date hired) : {depuis:depuis}",
    "{salarie:nom} ,? {poste:poste} at {employeur:org}",
    "(for) {salarie:nom} ,? (a|an|our)? {poste:poste} at {employeur:org}",
    "(for|that|of|regarding|stating that|confirming that|saying that|certifying that|showing that) {salarie:nom}",
    "(for|that|stating that|confirming that|saying that|certifying that)? {salarie:nom} ,? (who)? (is)? (a|an|our|the)? {poste:poste} (at|with|for) {employeur:org}",
    "(for|that|stating that|confirming that|saying that|certifying that)? {salarie:nom} ,? (who)? (is)? (a|an|our|the)? {poste:poste} since {depuis:depuis}",
    "(stating that|confirming that|saying that|certifying that|to confirm that)? {salarie:nom} (works|has worked|is employed|has been employed|has been working|is working)",
    "(who)? (works|has worked|is employed|has been employed|has been working|is working|employed|working) (here|with us)?",
    "(who)? (works|has worked|is employed|has been employed|has been working|is working|employed|working) (at|with|for|by) {employeur:org}",
    "at {employeur:org}",
    "(as|as a|as an|in the position of|as our|as the) {poste:poste}",
    ", (a|an|our|the)? {poste:poste}",
    "since {depuis:depuis}",
    "(hired|employed|joined|started) (on) {depuis_le:date}",
    "(employee|name|employee name) : {salarie:nom}",
    "(position|job|role|job title|title) : {poste:poste}",
    "(employer|company) : {employeur:org}",
    "(since|start date|hire date|hired|date of hire) : {depuis:depuis}",
    "(he|she|they) (works|has worked|is employed|has been employed|has been working|work|have worked) (at|with|for|by) {employeur:org}",
    "(he|she|they) (works|has worked|is employed|has been employed|has been working|work|have worked|has been|is) (with us|here|there)? (as)? (a|an|our|the) {poste:poste}",
];

const SUITES_HON_FR: &[&str] = &[
    "(declarant|declarante|nom|prenom et nom) : {declarant:nom}",
    "(objet|objet de la declaration|fait declare|fait atteste|contenu) : {fait_lib:phrase}",
    "(ou|dans laquelle) (j' atteste|je declare|je certifie) (sur l' honneur)? (que|qu') {fait:phrase}",
    "(dans laquelle|ou) (j' atteste|je declare|je certifie) (sur l' honneur)? {fait_inf:phrase}",
    "(moi)? c' est {declarant:nom}",
    "je soussigne|soussignee ,? {declarant:nom}",
    "je soussigne|soussignee ,? {declarant:nom} ,? ne|nee le {naissance_date:date}",
    "je soussigne|soussignee ,? {declarant:nom} ,? ne|nee le {naissance_date:date} a {naissance_lieu:ville}",
    "je soussigne|soussignee ,? {declarant:nom} ,? ne|nee a {naissance_lieu:ville} le {naissance_date:date}",
    "(je soussigne|soussignee ,? {declarant:nom} ,?) (demeurant|domicilie|domiciliee|habitant|residant) (au|a)? {adresse:adresse}",
    "(demeurant|domicilie|domiciliee|habitant|residant) (au|a)? {adresse:adresse}",
    "(pour|au nom de) (moi ,)? {declarant:nom} ,? (disant|certifiant|attestant|declarant|indiquant|comme quoi|precisant) (que|qu') {fait:phrase}",
    "(je suis|je m' appelle|mon nom est|moi ,?) {declarant:nom}",
    "(declarant|declarante|nom) : {declarant:nom}",
    "(disant|certifiant|attestant|declarant|indiquant|precisant|stipulant|affirmant|qui dit|qui certifie|qui atteste|pour dire|pour attester|pour certifier|comme quoi|ou je declare|ou j' atteste) (que|qu') {fait:phrase}",
    "comme quoi {fait:phrase}",
    "(atteste|certifie|declare|j' atteste|je certifie|je declare|et atteste|et certifie|et declare) (sur l' honneur)? (que|qu') {fait:phrase}",
    "(atteste|certifie|declare|j' atteste|je certifie|je declare|et atteste|et certifie|et declare) (sur l' honneur)? {fait_inf:phrase}",
    "(fait|faits|contenu|objet|je declare|j' atteste) : {fait:phrase}",
];

const SUITES_HON_EN: &[&str] = &[
    "(in which|where) i (swear|state|declare|certify|confirm) that {fait:phrase}",
    "name : {declarant:nom}",
    "(declarant|signatory) : {declarant:nom}",
    "i ,? (the undersigned ,?)? {declarant:nom}",
    "i ,? (the undersigned ,?)? {declarant:nom} ,? born (on)? {naissance_date:date}",
    "i ,? (the undersigned ,?)? {declarant:nom} ,? born (on)? {naissance_date:date} in {naissance_lieu:ville}",
    "(residing|living) at {adresse:adresse}",
    "(my name is|i am|i' m) {declarant:nom}",
    "(for) {declarant:nom} (stating|saying|declaring|certifying|confirming) that {fait:phrase}",
    "(stating|saying|declaring|certifying|confirming|to say|to state|to confirm|which says|that says|affirming|attesting)? that {fait:phrase}",
    "(declare|certify|swear|state|confirm|i declare|i certify|i swear|hereby declare|hereby certify|hereby swear|solemnly declare|hereby state) (on my honour|on my honor|under oath)? that {fait:phrase}",
    "(statement|fact|facts) : {fait:phrase}",
];

// ——— CV et procuration ———

const SUITES_CV_FR: &[&str] = &[
    "hobbies : {loisirs:liste}",
    "mon adresse : {adresse:adresse}",
    "mon telephone : {tel:tel}",
    "(candidat|candidate) : {nom:nom}",
    "(:|de|pour|je suis|je m' appelle|mon nom est|moi c' est)? {nom:nom}",
    "(nom|nom et prenom|prenom et nom|nom complet) : {nom:nom}",
    "{metier:poste}",
    "(je suis|poste vise|poste recherche|poste|metier|profession|titre|emploi recherche) (:)? {metier:poste}",
    "(telephone|tel|portable|mobile) (.)? (:)? {tel:tel}",
    "{tel:tel}",
    "(mail|e-mail|email|courriel|adresse mail|adresse e-mail) (:)? {courriel:courriel}",
    "{courriel:courriel}",
    "(adresse|domicile|j' habite|habitant) (:|au)? {adresse:adresse}",
    "(ville) : {ville:ville}",
    "(ne|nee) le {naissance:date}",
    "(date de naissance) : (le)? {naissance:date}",
    "{experiences:experience}",
    "(experience|experiences|experience professionnelle|experiences professionnelles|parcours|emplois) : {experiences:liste}",
    "(j' ai travaille|j' ai) {experiences:experience}",
    "{formations:diplome}",
    "(formation|formations|diplome|diplomes|etudes) : {formations:liste}",
    "(competence|competences|savoir-faire|logiciels|atouts) : {competences:liste}",
    "(langue|langues|langues parlees) : {langues:liste}",
    "(centres d' interet|interets|loisirs|passions) : {loisirs:liste}",
    "{permis:permis}",
];

const SUITES_CV_EN: &[&str] = &[
    "pastimes : {loisirs:liste}",
    "know-how : {competences:liste}",
    "work history : {experiences:liste}",
    "my address : {adresse:adresse}",
    "my phone : {tel:tel}",
    "(trade|desired position) : {metier:poste}",
    "candidate : {nom:nom}",
    "(:|of|for|i am|i' m|my name is)? {nom:nom}",
    "(name|full name) : {nom:nom}",
    "(a|an)? {metier:poste}",
    "(i am|i' m)? (a|an) {metier:poste}",
    "(position|job|job title|title|target position|role|occupation) : {metier:poste}",
    "(phone|telephone|tel|mobile|phone number) (.)? (:)? {tel:tel}",
    "{tel:tel}",
    "(mail|e-mail|email) (:)? {courriel:courriel}",
    "{courriel:courriel}",
    "(address|i live at) (:)? {adresse:adresse}",
    "(city|town) : {ville:ville}",
    "(born on|date of birth :) {naissance:date}",
    "{experiences:experience}",
    "(experience|work experience|employment|employment history|career) : {experiences:liste}",
    "(i have) {experiences:experience}",
    "{formations:diplome}",
    "(education|training|qualifications|degrees) : {formations:liste}",
    "(skills|key skills|software|strengths) : {competences:liste}",
    "(languages|language) : {langues:liste}",
    "(interests|hobbies) : {loisirs:liste}",
];

const SUITES_PROC_FR: &[&str] = &[
    "je soussigne|soussignee ,? {declarant:nom}",
    "je soussigne|soussignee ,? {declarant:nom} ,? ne|nee le {naissance_date:date}",
    "je soussigne|soussignee ,? {declarant:nom} ,? ne|nee le {naissance_date:date} a {naissance_lieu:ville}",
    "(demeurant|domicilie|domiciliee|habitant|residant) (au|a)? {adresse:adresse}",
    "(je suis|je m' appelle|mon nom est|moi ,?) {declarant:nom}",
    "(:)? {declarant:nom} (autorise|donne procuration a|donne pouvoir a|mandate) {mandataire:nom} (a|pour) {acte:phrase}",
    "(donne procuration a|donne pouvoir a|autorise|mandate|j' autorise|je donne procuration a|je donne pouvoir a) {mandataire:nom}",
    "(donne procuration a|donne pouvoir a|autorise|mandate|j' autorise|je donne procuration a|je donne pouvoir a) {mandataire:nom} (a|pour) {acte:phrase}",
    "(pour que|afin que) {mandataire:nom} (puisse) {acte:phrase}",
    "(mandant|declarant) : {declarant:nom}",
    "(mandataire|beneficiaire) : {mandataire:nom}",
    "(objet|motif|pour) : {acte:phrase}",
];

const SUITES_PROC_EN: &[&str] = &[
    "i ,? (the undersigned ,?)? {declarant:nom}",
    "i ,? (the undersigned ,?)? {declarant:nom} ,? born (on)? {naissance_date:date} in {naissance_lieu:ville}",
    "(residing|living) at {adresse:adresse}",
    "(my name is|i am|i' m) {declarant:nom}",
    "(:)? {declarant:nom} authorises|authorizes {mandataire:nom} to {acte:phrase}",
    "(i)? (hereby)? authorise|authorize {mandataire:nom}",
    "(i)? (hereby)? authorise|authorize {mandataire:nom} to {acte:phrase}",
    "(authorising|authorizing|allowing|for) {mandataire:nom} to {acte:phrase}",
    "(principal) : {declarant:nom}",
    "(agent|representative) : {mandataire:nom}",
    "(purpose) : {acte:phrase}",
];

// ——— Démission, congés, dette, quittance, prêt, invitation, mise en demeure ———

const SUITES_DEM_FR: &[&str] = &[
    "(a l' attention de|a|pour|adressee a|aupres de) (:)? {destinataire:qui}",
    "(employeur|entreprise|societe|magasin|etablissement|destinataire|destinataire de la lettre) (:)? {destinataire:qui}",
    "(poste|mon poste|fonction|metier|emploi) (:)? {poste:poste}",
    "je (suis|travaille comme) {poste:poste} (chez {destinataire:org})?",
    "de mon poste (de|d') {poste:poste} (a la|a l'|au|chez) {destinataire:org}",
    "(et)? (mon|duree du|duree de|un|le)? preavis (est)? (de|d'|:)? (:)? {preavis_de:duree}",
    "(et)? (je pars|je partirai|je quitte l' entreprise|je quitte mes fonctions|je quitterai l' entreprise) le {depart:date}",
    "(depart effectif|depart|date d' effet|dernier jour travaille|dernier jour|date de depart|effective|effectif) (:|est)? (le|au)? {depart:date}",
    "(a|au|pour|chez|adressee a|adresse a|aupres de) {destinataire:org}",
    "(a|pour|adressee a) {destinataire:nom}",
    "(employeur|entreprise|societe) : {destinataire:org}",
    "(destinataire) : {destinataire:nom}",
    "(de mon poste de|de mon poste d'|pour mon poste de|pour mon poste d'|je suis|en tant que|comme|poste :|mon poste est) {poste:poste}",
    "(avec)? (un)? (mon)? (dernier jour|depart|date de depart|fin de contrat) (de travail)? (sera|est|:|prevu|prevue)? (le|au)? {depart:date}",
    "(a compter du|a partir du|effective le|avec effet au|avec effet le|au|pour le|je pars le|je quitte mon poste le) {depart:date}",
    "(avec)? (un)? preavis (de|d'|:) {preavis_de:duree}",
];
const SUITES_DEM_EN: &[&str] = &[
    "(to|addressed to|recipient|employer|company) (:)? {destinataire:qui}",
    "(position|role|job|job title) (:)? (a|an)? {poste:poste}",
    "i (work|am employed) as (a|an|the)? {poste:poste} (at {destinataire:org})?",
    "from my (job|position|role) as (a|an|the)? {poste:poste} at {destinataire:org}",
    "(my)? (last day|final day|last working day|effective date|final working day) (will be|is|:)? (on)? {depart:date}",
    "i (leave|will leave|am leaving) on {depart:date}",
    "(my)? (notice|notice period) (is|of|:)? {preavis_de:duree}",
    "(to|addressed to|for) {destinataire:org}",
    "(employer|company) : {destinataire:org}",
    "(from my (job|position|role) as|as|i am|position :|role :|job :) (a|an|the)? {poste:poste}",
    "(my)? (last day|last working day|leaving date|departure date|end date) (of work)? (is|will be|:)? (on)? {depart:date}",
    "(effective|effective from|as of|from|starting|on) {depart:date}",
    "(with)? (a|an)? (notice of|notice period :|notice period of|notice :) {preavis_de:duree}",
    "(with) {preavis_de:duree} (of)? notice",
];
const SUITES_CONG_FR: &[&str] = &[
    "(a|pour|chez|adressee a|aupres de) {destinataire:qui}",
    "(destinataire|responsable|manager|employeur|a|superieur) (:)? {destinataire:qui}",
    "(poste|fonction|metier|emploi) (:)? {poste:poste}",
    "je suis {poste:poste}",
    "(absence|conges|conge|je serai absent|je serai absente|je souhaite etre absent|je souhaite etre absente|dates :|periode :|pour la periode) du {debut:date} au {fin:date} (inclus)?",
    "(debut|premier jour|date de debut) (:|le)? (le)? {debut:date}",
    "(fin|dernier jour|date de fin|dernier jour de conge) (:|le)? (le)? {fin:date} (inclus)?",
    "(reprise|retour|reprise du travail) (:|le)? (le)? {reprise:date}",
    "(a|pour|adressee a|adresse a) {destinataire:nom}",
    "(a|chez|pour|adressee a) {destinataire:org}",
    "(destinataire|responsable|manager) : {destinataire:nom}",
    "(pour la periode)? du {debut:date} au {fin:date} (inclus)?",
    "(du|a partir du|a compter du|des le) {debut:date}",
    "(jusqu'au|jusqu' au|au) {fin:date} (inclus)?",
    "(debut|premier jour|depart) : (le)? {debut:date}",
    "(retour) : (le)? {reprise:date}",
    "le {debut:date}",
    "(je suis|poste :|comme|en tant que) {poste:poste}",
];
const SUITES_CONG_EN: &[&str] = &[
    "(to|for|addressed to) {destinataire:qui}",
    "(to|manager|supervisor|recipient|employer) (:)? {destinataire:qui}",
    "(position|job|role|job title) (:)? (a|an)? {poste:poste}",
    "i am (a|an)? {poste:poste}",
    "(i would be away|i will be away|leave|away|absent|dates :|period :) (from)? {debut:date} (to|until|through|till) {fin:date}",
    "(first day|first day off|start|start date|beginning|begins) (:|on)? {debut:date}",
    "(last day|last day off|end|end date) (:|on)? {fin:date}",
    "(back at work|returning|return|back) (on|:)? {reprise:date}",
    "(to|for|addressed to) {destinataire:nom}",
    "(manager|recipient) : {destinataire:nom}",
    "from {debut:date} (to|until|through|till) {fin:date}",
    "(starting|from|beginning) (on)? {debut:date}",
    "(until|to|ending|through) (on)? {fin:date}",
    "(start|start date|first day) : {debut:date}",
    "(end|end date|last day) : {fin:date}",
    "on {debut:date}",
];
const SUITES_DETTE_FR: &[&str] = &[
    "(debiteur|debitrice|emprunteur|emprunteuse) (:)? {debiteur:qui}",
    "(creancier|creanciere|preteur|preteuse) (:)? {creancier:qui}",
    "(montant|somme|somme due) (:)? (de)? {montant:montant}",
    "de {montant:montant}",
    "(date du pret|pret du|recu le|recue le|somme recue le|argent recu le) (:)? (le)? {date_pret:date}",
    "(date limite de remboursement|remboursement|a rembourser|echeance|date de remboursement) (:|le|avant le|au plus tard le|pour le)? (le)? {echeance:date}",
    "(moi ,?) {debiteur:nom} ,? je reconnais devoir (la somme de)? {montant:montant} a {creancier:qui}",
    "{debiteur:nom} a (recu|emprunte) {montant:montant} (de|a) {creancier:qui} (le {date_pret:date})?",
    "{debiteur:qui} (reconnait)? (doit|devoir) {montant:montant} a {creancier:qui}",
    "entre {creancier:qui} oparen creancier|creanciere|preteur|preteuse cparen et {debiteur:qui} oparen debiteur|debitrice|emprunteur|emprunteuse cparen",
    "entre {debiteur:qui} oparen debiteur|debitrice|emprunteur|emprunteuse cparen et {creancier:qui} oparen creancier|creanciere|preteur|preteuse cparen",
    "{debiteur:nom} (reconnait)? (doit|devoir) (la somme de)? {montant:montant} a {creancier:nom}",
    "{debiteur:nom} (reconnait)? (doit|devoir) a {creancier:nom} (la somme de)? {montant:montant}",
    "je soussigne|soussignee ,? {debiteur:nom} ,? (reconnais|atteste)? devoir (la somme de)? {montant:montant} a {creancier:nom}",
    "(je suis|je m' appelle|moi ,?) {debiteur:nom}",
    "(je dois|je reconnais devoir) (la somme de)? {montant:montant} a {creancier:nom}",
    "(debiteur|emprunteur) : {debiteur:nom}",
    "(creancier|creanciere|preteur|preteuse) : {creancier:nom}",
    "(montant|somme) (:|de) {montant:montant}",
    "(a rembourser|remboursable|a rendre|remboursement|remboursement prevu|payable|echeance) (:)? (avant le|au plus tard le|le|au|pour le)? {echeance:date}",
    "(somme)? (pretee|empruntee|remise|versee|recue) le {date_pret:date}",
];
const SUITES_DETTE_EN: &[&str] = &[
    "(debtor|borrower) (:)? {debiteur:qui}",
    "(creditor|lender) (:)? {creancier:qui}",
    "(amount|sum|amount owed) (:)? (of)? {montant:montant}",
    "for {montant:montant}",
    "(loan dated|money received on|received on|received|date of the loan|lent on) (:)? {date_pret:date}",
    "(repay by|repayment by|deadline for repayment|due date|due|repayment date|to be repaid no later than|to be paid back by|to be repaid by|repayable by) (:)? {echeance:date}",
    "{debiteur:nom} received {montant:montant} from {creancier:qui} (on {date_pret:date})?",
    "(and)? will repay it by {echeance:date}",
    "{debiteur:qui} owes {creancier:qui} {montant:montant}",
    "{debiteur:qui} owes {montant:montant} to {creancier:qui}",
    "between {creancier:qui} oparen creditor|lender cparen and {debiteur:qui} oparen debtor|borrower cparen",
    "between {debiteur:qui} oparen debtor|borrower cparen and {creancier:qui} oparen creditor|lender cparen",
    "{debiteur:nom} owes {creancier:nom} {montant:montant}",
    "{debiteur:nom} owes {montant:montant} to {creancier:nom}",
    "i ,? {debiteur:nom} ,? (acknowledge that i)? owe {creancier:nom} {montant:montant}",
    "i ,? {debiteur:nom} ,? (acknowledge that i)? owe {montant:montant} to {creancier:nom}",
    "(my name is|i am|i' m) {debiteur:nom}",
    "i owe {creancier:nom} {montant:montant}",
    "i owe {montant:montant} to {creancier:nom}",
    "(debtor|borrower) : {debiteur:nom}",
    "(creditor|lender) : {creancier:nom}",
    "(amount|sum) (:|of) {montant:montant}",
    "(to be repaid|to be paid back|repayable|due|repayment date|payable) (:)? (by|before|on)? {echeance:date}",
    "(lent|borrowed|received) on {date_pret:date}",
];
const SUITES_QUIT_FR: &[&str] = &[
    "(le)? (locataire) (:)? {locataire:qui}",
    "(bailleur|bailleresse|proprietaire) (:)? {bailleur:qui}",
    "le locataire ,? {locataire:nom} ,? a (paye|verse|regle) {montant:montant} (le {paye_le:date})? (pour le mois (de|d'))? {periode:mois}",
    "(loyer|loyer paye|montant du loyer) (:|de)? {montant:montant}",
    "{montant:montant} de loyer",
    "(charges|provision pour charges) (:|de)? {charges:montant}",
    "(et|plus)? {charges:montant} (de|pour les) charges",
    "(periode|mois) (:|de|d')? {periode:mois}",
    "(pour|mois de|mois d'|de|d')? {periode:mois}",
    "(adresse|logement) (:)? {adresse:adresse}",
    "(pour le logement|pour l' appartement|logement) (du|au|situe au|situe) {adresse:adresse}",
    "(paye|payee|payes|recu|recue|recus|regle) le {paye_le:date}",
    "(recu|recus|recue|recues) de {locataire:nom} par {bailleur:qui}",
    "(pour|de) {locataire:nom}",
    "{locataire:nom} a (paye|verse|regle) (son loyer de|un loyer de|le loyer de)? {montant:montant}",
    "(locataire) : {locataire:nom}",
    "(bailleur|proprietaire|bailleresse) : {bailleur:nom}",
    "(je suis|je m' appelle|moi ,?) {bailleur:nom}",
    "(loyer|loyer hors charges|montant|montant du loyer|loyer paye) (de|:|est de) {montant:montant}",
    "{montant:montant} (de loyer)?",
    "(charges|provision pour charges|provisions pour charges) (de|:) {charges:montant}",
    "{charges:montant} de charges",
    "(pour)? (le mois|mois) (de|d'|:)? {periode:depuis}",
    "(periode) : {periode:depuis}",
    "(pour|de|d') {periode:depuis}",
    "(adresse|logement|adresse du logement) (:|est|au)? (le|au)? {adresse:adresse}",
    "(pour le logement|pour l' appartement|situe|au|,) (au|situe au|du)? {adresse:adresse}",
    "{adresse:adresse}",
    "(paye|payee|paiement recu|recu|regle|reglee|verse) (le) {paye_le:date}",
];
const SUITES_QUIT_EN: &[&str] = &[
    "(the)? tenant (:|,)? {locataire:qui}",
    "(landlord|landlady) (:|,)? {bailleur:qui}",
    "the tenant ,? {locataire:nom} ,? paid {montant:montant} (on {paye_le:date})? (for)? {periode:mois}",
    "(rent|rent paid|amount) (:|of)? {montant:montant}",
    "(charges|service charge|service charges|utilities) (:|of)? {charges:montant}",
    "(and|plus)? {charges:montant} in charges",
    "(period|month|month of) (:|of)? {periode:mois}",
    "(for|month of)? {periode:mois}",
    "(address|property) (:)? {adresse:adresse}",
    "for the (flat|house|property|apartment) at {adresse:adresse}",
    "(paid|received|payment received) (on|:)? {paye_le:date}",
    "received from {locataire:nom} by {bailleur:qui}",
    "for {locataire:nom}",
    "{locataire:nom} (paid|has paid) (the rent of|rent of)? {montant:montant}",
    "(tenant) : {locataire:nom}",
    "(landlord|landlady) : {bailleur:nom}",
    "(my name is|i am|i' m) {bailleur:nom}",
    "(rent|amount|rent paid) (of|:|is) {montant:montant}",
    "{montant:montant} (rent)?",
    "(charges|service charge) (of|:) {charges:montant}",
    "(for)? (the month of|month :|period :|for|in) {periode:depuis}",
    "(address|property) : {adresse:adresse}",
    "(at|for the flat at|for the property at|,) {adresse:adresse}",
    "(paid|received) (on) {paye_le:date}",
];
const SUITES_PRET_FR: &[&str] = &[
    "(preteur|preteuse) (:)? {preteur:qui}",
    "(emprunteur|emprunteuse) (:)? {emprunteur:qui}",
    "(objet|objet prete|materiel|bien prete) (:)? (un|une|le|la|les|l'|des)? {objet:objet}",
    "{preteur:qui} prete (un|une|son|sa|ses|le|la|les|l'|des)? {objet:objet} a {emprunteur:qui}",
    "(caution|avec une caution) (:|de|de garantie)? (de)? {caution:montant}",
    "(restitution|date de retour|fin du pret|fin|retour|date de restitution) (:|le)? (le)? {fin:date}",
    "(remise|debut|debut du pret|date de debut|prete a partir du|prete des le) (:|le)? (le)? {debut:date}",
    "(a rendre|a restituer|retour) (avant le|le|au plus tard le|pour le) {fin:date}",
    "entre {preteur:qui} oparen preteur|preteuse cparen et {emprunteur:qui} oparen emprunteur|emprunteuse cparen",
    "entre {emprunteur:qui} oparen emprunteur|emprunteuse cparen et {preteur:qui} oparen preteur|preteuse cparen",
    "{preteur:nom} prete (un|une|son|sa|ses|le|la|les|l'|des)? {objet:objet} a {emprunteur:nom}",
    "{preteur:nom} prete a {emprunteur:nom} (un|une|son|sa|ses|le|la|les|l'|des)? {objet:objet}",
    "(preteur|preteuse) : {preteur:nom}",
    "(emprunteur|emprunteuse) : {emprunteur:nom}",
    "(objet|objet prete|materiel) : (un|une|le|la|les|l'|des)? {objet:objet}",
    "du {debut:date} au {fin:date}",
    "(a partir du|a compter du|des le) {debut:date}",
    "(jusqu'au|jusqu' au|a rendre le|a rendre avant le|a rendre au plus tard le|retour le|retour prevu le|retour avant le) {fin:date}",
    "(debut) : (le)? {debut:date}",
    "(fin|retour) : (le)? {fin:date}",
    "(caution|avec une caution) (de|:) {caution:montant}",
];
const SUITES_PRET_EN: &[&str] = &[
    "(lender) (:)? {preteur:qui}",
    "(borrower) (:)? {emprunteur:qui}",
    "(item|object|equipment|item lent) (:)? (a|an|the)? {objet:objet}",
    "{preteur:qui} lends (a|an|the|his|her|their)? {objet:objet} to {emprunteur:qui}",
    "(deposit|security deposit) (:|of)? {caution:montant}",
    "(return date|return by|due back by|end of loan|end|to be returned by|to be returned on) (:)? {fin:date}",
    "(start date|start|lent from|from) (:)? {debut:date}",
    "between {preteur:qui} oparen lender cparen and {emprunteur:qui} oparen borrower cparen",
    "between {emprunteur:qui} oparen borrower cparen and {preteur:qui} oparen lender cparen",
    "{preteur:nom} lends (a|an|the|his|her|their|some)? {objet:objet} to {emprunteur:nom}",
    "{preteur:nom} lends {emprunteur:nom} (a|an|the|his|her|their|some)? {objet:objet}",
    "(lender) : {preteur:nom}",
    "(borrower) : {emprunteur:nom}",
    "(item|object|equipment) : (a|an|the)? {objet:objet}",
    "from {debut:date} (to|until|till) {fin:date}",
    "(starting|from) (on)? {debut:date}",
    "(until|to be returned by|to be returned on|return by|return date :|return on) {fin:date}",
    "(deposit) (of|:) {caution:montant}",
];
const SUITES_INV_FR: &[&str] = &[
    "(evenement|occasion) (:)? (un|une|le|la|l'|des)? {evenement:texte}",
    "(date) (:)? (le)? {date:date}",
    "(heure) (:)? (a)? {heure:heure}",
    "{date:date}",
    "(reponse|reponse souhaitee|reponse attendue|repondre|merci de repondre|reponse :) (avant le|avant|d'ici le) {reponse:date}",
    "(reponse) : (avant le)? {reponse:date}",
    "(le|du) {date:date}",
    "(date) : (le)? {date:date}",
    "(a|des|a partir de) {heure:heure}",
    "{heure:heure}",
    "(heure) : {heure:heure}",
    "(lieu) : (a|au|en)? (la|le|l')? {lieu:texte}",
    "(a la|au|a l'|dans la|dans le|en|chez) {lieu:lieu}",
    "{lieu:lieudit}",
    "(entree|entree est) (gratuite|libre) !gratuite",
    "(reponse|repondre|reponse souhaitee|confirmation) (attendue)? (avant le|:|au plus tard le) (le)? {reponse:date}",
];
const SUITES_INV_EN: &[&str] = &[
    "(event|occasion) (:)? (a|an|the)? {evenement:texte}",
    "(date) (:)? {date:date}",
    "(time) (:)? {heure:heure}",
    "(rsvp|reply|please reply|reply needed|replies) (by|before|:) {reponse:date}",
    "(location|venue|place) (:)? {lieu:texte}",
    "(on) {date:date}",
    "{date:date}",
    "(date) : {date:date}",
    "(at|from) {heure:heure}",
    "{heure:heure}",
    "(time) : {heure:heure}",
    "(location|venue|place) : {lieu:texte}",
    "(at|in) {lieu:lieu}",
    "{lieu:lieudit}",
    "(free entry|free admission|entry is free) !gratuite",
    "(reply|rsvp|please reply|reply needed) (by|before|:) {reponse:date}",
];
const SUITES_MED_FR: &[&str] = &[
    "(a|pour|adressee a|contre|destinataire|debiteur|a l' attention de) (:)? {destinataire:qui}",
    "(reference|facture|numero de facture) (n|numero|no)? (°|.)? (:)? {reference:refl}",
    "(montant|montant du|somme due|montant de la facture) (:)? (de)? {montant:montant}",
    "(la somme de|somme de) {montant:montant}",
    "(impayee|impaye|echue) depuis (:)? (le)? {impayee:date}",
    "(date de facture|date de la facture|facture datee du|facture emise le|emise le) (:)? (le)? {date_facture:date}",
    "(date limite|date limite de paiement|paiement au plus tard le|a payer avant le|a regler avant le|paiement avant le) (:)? (le)? {limite:date}",
    "(delai|delai de paiement|avec un delai|sous|delai d'|delai de) (:|de|d')? {delai:duree}",
    "(de payer)? (sous|dans un delai de) {delai:duree} (la somme de {montant:montant})?",
    "(de)? {montant:montant}",
    "(a|au|pour|adressee a|adresse a|contre|a l' attention de) {destinataire:org}",
    "(destinataire|debiteur|client) : {destinataire:org}",
    "(pour|concernant|de|au sujet de)? (la|ma|notre|une)? facture (n|numero|no)? (°|.)? (:)? {reference:ref}",
    "(reference|facture) (n|numero)? (°|.)? : {reference:refl}",
    "(d' un montant de|de|montant :|somme due :|somme de|pour) {montant:montant}",
    "{montant:montant}",
    "(datee du|emise le|du) {date_facture:date}",
    "(date de la facture|date de facture) : (le)? {date_facture:date}",
    "(impayee|restee impayee|echue|non payee|non reglee) (depuis le|depuis) {impayee:date}",
    "(echeance) : (le)? {impayee:date}",
    "(a payer|a regler|paiement|payable|reglement) (attendu|demande)? (sous|dans un delai de|dans) {delai:duree}",
    "(delai) : {delai:duree}",
    "(a payer|a regler|paiement|reglement) (attendu|demande)? (avant le|au plus tard le|pour le) {limite:date}",
    "(date limite) : (le)? {limite:date}",
];
const SUITES_MED_EN: &[&str] = &[
    "(to|addressed to|recipient|debtor) (:)? {destinataire:qui}",
    "(reference|invoice|invoice number) (no|number)? (.)? (:)? {reference:refl}",
    "(amount|amount due|sum due) (:|of)? {montant:montant}",
    "(unpaid|overdue) since (:)? {impayee:date}",
    "(invoice date|invoice issued on|dated|date of invoice) (:)? {date_facture:date}",
    "(payment no later than|pay by|final payment date|deadline date|payment by|to be paid by|payable by) (:)? {limite:date}",
    "(time to pay|deadline|within|payable within|to be paid within) (:)? {delai:duree}",
    "{delai:duree} to pay",
    "(to|addressed to|against) {destinataire:org}",
    "(recipient|debtor|client) : {destinataire:org}",
    "(for|about|regarding)? (the|my|our|an)? (unpaid)? invoice (number|no)? (.)? (#)? (:)? {reference:ref}",
    "(reference|invoice) : {reference:refl}",
    "(for|of|amount :|amount due :) {montant:montant}",
    "{montant:montant}",
    "(dated|issued on|issued) {date_facture:date}",
    "(unpaid|overdue|outstanding) since {impayee:date}",
    "(due date) : {impayee:date}",
    "(payable|to be paid|payment|payment due) (within) {delai:duree}",
    "(to be paid|payment|payment due|payable) (by|before) {limite:date}",
    "(deadline) : {limite:date}",
];

// ——— Résiliation ———


const OBJET_RES_FR: &str = "(mon|ma|mes|notre|nos|l'|le|la|un|une)";

const SUITES_RES_FR: &[&str] = &[
    "(au nom de|pour le compte de|de la part de) {signataire:nom}",
    "(signataire|mon nom|nom) : {signataire:nom}",
    "reference client : {reference:refl}",
    "mon adresse : {adresse:adresse}",
    "(l' organisme|la societe|l' assureur|l' operateur|le fournisseur|la compagnie|mon operateur|mon assureur) (c' est|est) {organisme:org}",
    "(assureur|banque|compagnie|salle|operateur|fournisseur|prestataire|editeur) : {organisme:texte}",
    "(contrat|abonnement|contrat concerne|objet|type de contrat) : {objet:texte}",
    "(motif|raison) : {motif:phrase}",
    "(numero d' adherent|numero d' abonne|numero de membre|mon numero d' adherent est le|mon numero d' abonne est le) (:)? {reference:ref}",
    "(reference|contrat|numero|dossier) : {reference:refl}",
    "(fin|arret|resiliation) (souhaitee|souhaite|prevue|prevu) (le|au|pour le|:) {date_effet:date}",
    "(a|des) (la)? date du {date_effet:date}",
    "(qui se termine|se terminant|arrivant a echeance|et qui prend fin) le {echeance:date}",
    "(a|au|adresse a|adressee a|destine a|destinee a|a l' attention de|pour) {organisme:org}",
    "(chez|aupres de|aupres d'|avec|de|du) {organisme:org}",
    "(organisme|destinataire|societe|fournisseur|operateur|entreprise) : {organisme:org}",
    "(a compter du|a compter de|a partir du|au|pour le|avec effet au|a effet du|a effet au|effective le|effectif le|a la date du|avec effet le|avec prise d' effet au|effet au|effet le|et prendra effet le|qui prendra effet le|des le|prise d' effet le|prise d' effet au) {date_effet:date}",
    "(date d' effet|effet|date de resiliation|date de fin|fin|prise d' effet|date souhaitee|a compter du) : (le|au)? {date_effet:date}",
    "(je souhaite que|je veux que|la resiliation|elle|cela|ca) (prendra effet|prenne effet|doit prendre effet|prend effet|soit effective) (a compter du|a partir du|le|au|pour le) {date_effet:date}",
    "(avec)? (un)? preavis d' {preavis:texte}",
    "(avec)? (un)? preavis de {preavis_de:texte}",
    "(depart|je quitte les lieux|je pars) (le|au) {depart:date}",
    "(contrat|numero de contrat|reference|ref|dossier|numero client|client|numero d' abonne|abonne|numero d' adherent|adherent|numero de dossier|numero|ligne|police|numero de police|n de contrat|n client|n d' adherent|mon contrat est le|mon numero client est le|mon numero de contrat est le|mon numero de client est le) (n|numero|no|num)? (°|.)? (est)? (:|le)? {reference:ref}",
    "(n|no) (°|.)? (de contrat|client|d' abonne|d' adherent|de dossier|contrat|de client)? (:)? {reference:ref}",
    "(car|parce que|parce qu'|puisque|vu que|etant donne que) {motif_car:texte}",
    "(en raison de|en raison d'|en raison du|pour cause de|pour cause d'|suite a|a cause de|a cause d'|a cause du|suite au|a la suite de|a la suite d'|pour motif de) {motif_de:texte}",
    "(motif|raison|motif de la resiliation) (:) {motif:texte}",
    "(le motif est|la raison est|le motif ,? c' est|la raison ,? c' est) {motif:texte}",
    "(adresse|adresse du logement) : {adresse:adresse}",
    "(situe|situee|sis|sise|pour mon logement|pour le logement|pour l' appartement|au|,|du logement|j' habite|j' habite au|mon adresse est le|mon adresse est) (au|situe au|du)? {adresse:adresse}",
    "{adresse:adresse}",
    "(je souhaite|je veux|je voudrais) resilier (mon|ma|mes|notre) {objet2:objet}",
];

const SUITES_RES_EN: &[&str] = &[
    "(for|on behalf of|in the name of|from) {signataire:nom}",
    "(signed by|my name is|name) (:)? {signataire:nom}",
    "effective : {date_effet:date}",
    "my address : {adresse:adresse}",
    "subject : {objet:texte}",
    "(the)? (company|provider|insurer|operator) is {organisme:org}",
    "(provider|company|insurer|operator|gym|bank) : {organisme:texte}",
    "(contract|subscription|service|type of contract) : {objet:texte}",
    "(reason) : {motif:phrase}",
    "(policy|member|membership|account|customer|contract) (no|number|id|ref) (.)? (is|:)? {reference:ref}",
    "(member|customer|client) (number|ref|id) (:)? {reference:ref}",
    "(reference|account number|contract number|policy number) : {reference:refl}",
    "(it|this) should (stop|end) on {date_effet:date}",
    "(to|addressed to) {organisme:org}",
    "(with|at|from) {organisme:org}",
    "(provider|company|recipient|organisation|organization) : {organisme:org}",
    "(as of|from|on|effective|effective from|effective on|starting|with effect from|by|to end on|ending|ending on|end on|to take effect on|taking effect on|as from) {date_effet:date}",
    "(effective date|end date|cancellation date|date) : {date_effet:date}",
    "(it|the cancellation|this) (should take effect|takes effect|will take effect|should be effective|must take effect|is effective) (on|from|as of) {date_effet:date}",
    "(contract|contract number|account|account number|reference|ref|customer number|customer id|membership|membership number|member number|policy|policy number|client number|customer|customer reference|subscription number|reference number|my account number is|my contract number is|my policy number is|my membership number is|my customer number is) (number|no|num|id)? (.)? (#)? (is|:)? {reference:ref}",
    "(because|since|as) {motif_car:texte}",
    "(due to|because of|on account of|owing to) {motif_de:texte}",
    "(reason|reason for cancelling|my reason) (is|:) {motif:texte}",
    "(address) : {adresse:adresse}",
    "(at|for|located at|for the property at|my address is|i live at) {adresse:adresse}",
];

// ——— Réclamation ———

const SUITES_REC_FR: &[&str] = &[
    ": (mon|ma|mes|le|la|les|l'|notre|un|une)? {objet:objet}",
    "(objet|produit|article|service|objet de la reclamation) : {objet:texte}",
    "(reference|facture|commande) : {reference:refl}",
    "(probleme|motif|defaut constate|description du probleme) : {probleme:phrase}",
    "(demande|souhait|solution demandee|ma demande) : {demande:phrase}",
    "(destinataire|a l' attention de|adressee a|entreprise|vendeur) : {destinataire:texte}",
    "(adresser|adressee|adresse|destine) (a|au) {destinataire:org}",
    "(je)? (demande|voudrais|veux|souhaite|reclame|exige) {demande:phrase}",
    "(pour reclamer|pour demander|et reclamer|et demander|afin d' obtenir|afin de demander) {demande:texte}",
    "(a|au|aupres de|aupres d'|adresse a|adressee a|destinee a|a l' attention de|a destination de|contre|pour) {destinataire:org}",
    "(destinataire|vendeur|magasin|societe) : {destinataire:org}",
    "(au sujet de|au sujet d'|au sujet du|a propos de|a propos d'|a propos du|concernant|pour|sur|relative a|relatif a|portant sur|a cause de|a cause d'|a cause du) (mon|ma|mes|notre|un|une|le|la|les|l'|des)? {objet:objet}",
    "(au sujet de|a propos de|concernant|pour|sur) (mon|ma|notre|la|le)? {objet_ref:objetref}",
    "(produit|objet|article|service) : {objet:objet}",
    "(que j' ai|que nous avons|je l' ai|je les ai|qui a ete|il a ete|elle a ete)? !achat (achete|achetee|achetes|achetees|acquis|acquise|paye|payee) (en ligne|neuf|neuve)? (le|du) {date_achat:date}",
    "(que j' ai|je l' ai|je les ai)? (achete|achetee|achetes|achetees|acquis|acquise) (chez|a|au) {vendeur:org}",
    "(que j' ai|je l' ai|je les ai)? (achete|achetee|achetes|achetees|acquis|acquise) (chez|a|au) {vendeur:org} (,)? le {date_achat:date}",
    "(que j' ai|je l' ai|je les ai)? (achete|achetee|achetes|achetees|acquis|acquise) le {date_achat:date} (chez|a|au) {vendeur:org}",
    "(que j' ai|je l' ai|je les ai)? (achete|achetee|achetes|achetees|acquis|acquise|paye|payee|payes|payees) {montant:montant}",
    "(que j' ai|je l' ai|je les ai)? (achete|achetee|achetes|achetees|acquis|acquise) {montant:montant} (,)? le {date_achat:date}",
    "(date d' achat|achat|achete le|achetee le|acheté le) : (le)? {date_achat:date}",
    "(que j' ai|qui a ete|il a ete|elle a ete)? (commande|commandee|commandes|commandees) (le|du) {date_commande:date}",
    "(qui a ete|il a ete|elle a ete|et)? (livre|livree|livres|livrees|recu|recue|recus|recues) (le) {date_livraison:date}",
    "(pour|a|au prix de|d' une valeur de|d' un montant de|coutant|paye|payee|payes|payees|valeur|prix|montant|d' un prix de) (:)? {montant:montant}",
    "{montant:montant}",
    "(chez) {vendeur:org}",
    "(commande|numero de commande|reference|ref|dossier|facture|client|numero client|numero de facture|billet|reservation|numero de dossier|contrat|numero de reservation|numero de contrat|numero de serie|bon|ticket|colis|numero de suivi) (n|numero|no|num)? (°|.)? (:)? {reference:ref}",
    "(n|no) (°|.)? (de commande|de facture|de dossier|client|commande)? (:)? {reference:ref}",
    "(probleme|defaut|panne|motif|souci|constat) (:|est) {probleme:texte}",
    "(le probleme|le souci) (:|,)? (est que|c' est que|c' est|est) {probleme:texte}",
    "{probleme:probleme}",
    "(je)? (demande|voudrais|veux|souhaite|reclame|exige|aimerais|j' aimerais|souhaiterais|j' exige|demandant|reclamant|pour demander|pour obtenir|pour reclamer|et je veux|et je demande) (:)? {demande:texte}",
    "(nous)? (demandons|voulons|souhaitons|exigeons) {demande:texte}",
    "(demande|souhait|solution souhaitee|solution attendue|attente) : {demande:texte}",
];

const SUITES_REC_EN: &[&str] = &[
    "file : {reference:refl}",
    "i want : {demande:phrase}",
    ": (my|the|our|a|an)? {objet:objet}",
    "(item|product|service|subject) : {objet:texte}",
    "(tracking number|order number|reference|invoice) : {reference:refl}",
    "(problem|issue|fault) : {probleme:phrase}",
    "(request|demand|resolution) : {demande:phrase}",
    "to : {destinataire:texte}",
    "(recipient|company|seller) : {destinataire:texte}",
    "(i|we)? (want|would like|request|demand) {demande:phrase}",
    "and (ask for|asking for|request|requesting|demand|demanding) {demande:texte}",
    "(to|addressed to|against) {destinataire:org}",
    "(recipient|seller|shop|company) : {destinataire:org}",
    "(about|regarding|concerning|for|over|on) (my|our|a|an|the|some)? {objet:objet}",
    "(about|regarding|concerning|for|over) (my|our|the)? {objet_ref:objetref}",
    "(product|item|service) : {objet:objet}",
    "(that|which)? (i|we|it was)? (bought|purchased) (it|online)? (on) {date_achat:date}",
    "(that|which)? (i|we|it was)? (bought|purchased) (it|online)? (from|at) {vendeur:org}",
    "(that|which)? (i|we|it was)? (bought|purchased) (it|online)? (from|at) {vendeur:org} on {date_achat:date}",
    "(that|which)? (i|we|it was)? (bought|purchased) (it|online)? on {date_achat:date} (from|at) {vendeur:org}",
    "(that|which)? (i|we|it was)? (bought|purchased) (it|online)? for {montant:montant}",
    "(purchase date|date of purchase|bought on|purchased on|bought) : {date_achat:date}",
    "(that|which)? (i|we|it was)? ordered (on) {date_commande:date}",
    "(that|which)? (was|it was)? (delivered|received) (on) {date_livraison:date}",
    "(for|at|costing|worth|which cost|that cost|it cost|price|amount|value|i paid|paid) (me|:)? {montant:montant}",
    "{montant:montant}",
    "(from) {vendeur:org}",
    "(order|order number|reference|ref|invoice|invoice number|booking|booking reference|booking number|case|case number|ticket|ticket number|customer number|reference number|account|account number|serial number|tracking number|receipt|receipt number) (number|no|num|id)? (.)? (#)? (is|:)? {reference:ref}",
    "(problem|issue|fault|defect) (:|is|is that) {probleme:texte}",
    "the (problem|issue) (:|is|is that) {probleme:texte}",
    "{probleme:probleme}",
    "(i|we)? (want|would like|request|demand|am asking for|are asking for|expect|asking for|requesting|and want|ask for|am requesting) {demande:texte}",
    "i' d like {demande:texte}",
    "(request|desired outcome|requested solution|demand) : {demande:texte}",
];

fn compiler(v: &[&str]) -> Vec<Vec<El>> {
    v.iter().flat_map(|s| forme(s)).collect()
}

pub fn grammaire() -> &'static [Grammaire] {
    static G: OnceLock<Vec<Grammaire>> = OnceLock::new();
    G.get_or_init(|| {
        let (fr, en) = (demande_fr(), demande_en());
        let art_fr = "(un|une|le|la|l'|mon|ma|notre|d'|d' un|d' une|de l'|du)?";
        let art_en = "(a|an|the|my|our|some|me a|me an)?";
        let t = |modeles: Vec<String>| -> Vec<Vec<El>> { modeles.iter().flat_map(|m| forme(m)).collect() };
        let avec = |a: &[&[&str]]| -> Vec<Vec<El>> { a.iter().flat_map(|x| compiler(x)).collect() };
        let lettre_fr = "(lettre|courrier|mail|e-mail|email|courriel|message|lettre recommandee|courrier recommande)";
        let lettre_en = "(letter|email|e-mail|mail|message|formal letter)";
        vec![
            Grammaire {
                sorte: Sorte::CompteRendu,
                langue: Langue::Fr,
                tetes: t(vec![
                    format!("{fr} {art_fr} (compte rendu|compte-rendu|comptes rendus|cr|proces-verbal|proces verbal|pv) (ecrit|a rediger|a faire|a ecrire)?"),
                    format!("{fr} {art_fr} (compte rendu|compte-rendu|cr|proces-verbal|proces verbal|pv) (de|d'|du|pour|de la|des) {REUNION_FR}"),
                ]),
                suites: avec(&[SUITES_REUNION_FR, SUITES_CR_FR, POLITESSE_FR]),
            },
            Grammaire {
                sorte: Sorte::CompteRendu,
                langue: Langue::En,
                tetes: t(vec![
                    format!("{en} {art_en} (meeting)? (minutes|notes) (please)? (of|for|from)? (the|our|a|an|this)?"),
                    format!("{en} {art_en} (meeting)? minutes (of|for|from) (the|our|a|an|this)? {{objet:objet}}"),
                    format!("{en} {art_en} meeting notes (of|for|from) (the|our|a|an|this)? {{objet:objet}}"),
                    format!("{en} {art_en} (meeting)? minutes (of|for|from) (the|our|a|an|this)? {{date:date}} {{objet:objet}}"),
                ]),
                suites: avec(&[SUITES_REUNION_EN, SUITES_CR_EN, POLITESSE_EN]),
            },
            Grammaire {
                sorte: Sorte::OrdreDuJour,
                langue: Langue::Fr,
                tetes: t(vec![
                    format!("{fr} {art_fr} (ordre du jour|odj)"),
                    format!("{fr} {art_fr} (ordre du jour|odj) (de|d'|du|pour|de la|des) {REUNION_FR}"),
                ]),
                suites: avec(&[SUITES_REUNION_FR, SUITES_ODJ_FR, POLITESSE_FR]),
            },
            Grammaire {
                sorte: Sorte::OrdreDuJour,
                langue: Langue::En,
                tetes: t(vec![
                    format!("{en} {art_en} (meeting)? agenda (of|for)? (the|our|a|an|this)?"),
                    format!("{en} {art_en} (meeting)? agenda (of|for) (the|our|a|an|this)? {{objet:objet}}"),
                    format!("{en} {art_en} (meeting)? agenda (of|for) (the|our|a|an|this)? {{date:date}} {{objet:objet}}"),
                ]),
                suites: avec(&[SUITES_REUNION_EN, SUITES_ODJ_EN, POLITESSE_EN]),
            },
            Grammaire {
                sorte: Sorte::AttestationHebergement,
                langue: Langue::Fr,
                tetes: t(vec![format!("{fr} {art_fr} (attestation|certificat) d' hebergement (sur l' honneur|a titre gratuit !gratuit)?")]),
                suites: avec(&[SUITES_HEB_FR, POLITESSE_FR]),
            },
            Grammaire {
                sorte: Sorte::AttestationHebergement,
                langue: Langue::En,
                tetes: t(vec![format!("{en} {art_en} (host statement|statement of accommodation|accommodation statement|proof of accommodation|accommodation certificate|accommodation letter|proof of accommodation letter|certificate of accommodation|hosting certificate|hosting letter|letter of accommodation|accommodation statement|statement of accommodation|accommodation attestation|hosting statement|proof of residence letter|hosting attestation|certificate of hosting)")]),
                suites: avec(&[SUITES_HEB_EN, POLITESSE_EN]),
            },
            Grammaire {
                sorte: Sorte::AttestationEmployeur,
                langue: Langue::Fr,
                tetes: t(vec![format!("{fr} {art_fr} (attestation d' employeur|attestation employeur|attestation de travail|attestation d' emploi|certificat d' emploi|attestation de l' employeur)")]),
                suites: avec(&[SUITES_EMP_FR, POLITESSE_FR]),
            },
            Grammaire {
                sorte: Sorte::AttestationEmployeur,
                langue: Langue::En,
                tetes: t(vec![format!("{en} {art_en} (work certificate|certificate of work|employment certificate|certificate of employment|employment verification letter|employment verification|employment confirmation letter|employment letter|letter of employment|proof of employment letter|proof of employment|employer certificate|employer' s certificate|confirmation of employment letter|confirmation of employment|employment attestation|employment statement)")]),
                suites: avec(&[SUITES_EMP_EN, POLITESSE_EN]),
            },
            Grammaire {
                sorte: Sorte::AttestationHonneur,
                langue: Langue::Fr,
                tetes: t(vec![format!("{fr} {art_fr} (attestation|declaration) sur l' honneur")]),
                suites: avec(&[SUITES_HON_FR, POLITESSE_FR]),
            },
            Grammaire {
                sorte: Sorte::AttestationHonneur,
                langue: Langue::En,
                tetes: t(vec![format!("{en} {art_en} (sworn statement|sworn declaration|solemn declaration|affidavit|statutory declaration|declaration on honour|declaration on my honour|declaration on honor|declaration on my honor|declaration of honour|declaration of honor|signed statement) (for me)?")]),
                suites: avec(&[SUITES_HON_EN, POLITESSE_EN]),
            },
            Grammaire {
                sorte: Sorte::Resiliation,
                langue: Langue::Fr,
                tetes: t(vec![
                    format!("{fr} {art_fr} {lettre_fr} de resiliation"),
                    format!("{fr} {art_fr} (resiliation)"),
                    format!("{fr} {art_fr} ({lettre_fr} de resiliation|resiliation) (de|d'|du|pour|concernant|de mon|de ma|de notre|de l'|de mes|pour mon|pour ma|pour mes|pour notre|pour l'|concernant mon|concernant ma) {{objet:objet}}"),
                    format!("{fr} {art_fr} ({lettre_fr} de resiliation) (a|au|pour|adressee a) {{organisme:org}} (pour|concernant) {OBJET_RES_FR} {{objet:objet}}"),
                    format!("{fr} {art_fr} {lettre_fr} (pour|afin de) resilier {OBJET_RES_FR} {{objet:objet}}"),
                    format!("{fr} {art_fr} {lettre_fr} (a|au|pour|adressee a|adresse a) {{organisme:org}} (pour|afin de) resilier {OBJET_RES_FR} {{objet:objet}}"),
                    format!("(je veux|je voudrais|je souhaite|j' aimerais) resilier {OBJET_RES_FR} {{objet:objet}}"),
                    format!("{fr} a {{organisme:org}} (pour|afin de) resilier {OBJET_RES_FR} {{objet:objet}}"),
                ]),
                suites: avec(&[SUITES_RES_FR, POLITESSE_FR]),
            },
            Grammaire {
                sorte: Sorte::Resiliation,
                langue: Langue::En,
                tetes: t(vec![
                    format!("{en} {art_en} (cancellation|termination) {lettre_en}"),
                    format!("{en} {art_en} (cancellation|termination) {lettre_en} (for|of|regarding) (my|our|the) {{objet:objet}}"),
                    format!("{en} {art_en} (cancellation|termination) {lettre_en} to {{organisme:org}} (for|regarding|about) (my|our|the) {{objet:objet}}"),
                    format!("{en} {art_en} {lettre_en} (to cancel|cancelling|canceling|to terminate|terminating|to end) (my|our|the) {{objet:objet}}"),
                    format!("{en} {art_en} {lettre_en} to {{organisme:org}} (to cancel|cancelling|canceling|to terminate|terminating|to end) (my|our|the) {{objet:objet}}"),
                    "(i want|i would like|i' d like|we want|we would like) to (cancel|end|terminate) (my|our|the) {objet:objet}".to_string(),
                    format!("{en} to {{organisme:org}} (to cancel|cancelling|canceling|to terminate|terminating) (my|our|the) {{objet:objet}}"),
                ]),
                suites: avec(&[SUITES_RES_EN, POLITESSE_EN]),
            },
            Grammaire {
                sorte: Sorte::Demission,
                langue: Langue::Fr,
                tetes: t(vec![format!("{fr} {art_fr} {lettre_fr} de demission"), format!("{fr} {art_fr} demission")]),
                suites: avec(&[SUITES_DEM_FR, POLITESSE_FR]),
            },
            Grammaire {
                sorte: Sorte::Demission,
                langue: Langue::En,
                tetes: t(vec![format!("{en} {art_en} (resignation {lettre_en}|{lettre_en} of resignation)"), format!("{en} {art_en} resignation")]),
                suites: avec(&[SUITES_DEM_EN, POLITESSE_EN]),
            },
            Grammaire {
                sorte: Sorte::Conges,
                langue: Langue::Fr,
                tetes: t(vec![format!("{fr} {art_fr} ({lettre_fr} de demande de|{lettre_fr} pour demander des|{lettre_fr} pour demander mes|demande de) (conges annuels|conges payes|conges|conge|vacances)")]),
                suites: avec(&[SUITES_CONG_FR, POLITESSE_FR]),
            },
            Grammaire {
                sorte: Sorte::Conges,
                langue: Langue::En,
                tetes: t(vec![format!("{en} {art_en} (annual leave|leave|holiday|vacation|time off) (request) ({lettre_en})?"), format!("{en} {art_en} request for (annual)? leave"), format!("{en} {art_en} {lettre_en} (requesting|to request) (annual)? (leave|holiday|vacation)")]),
                suites: avec(&[SUITES_CONG_EN, POLITESSE_EN]),
            },
            Grammaire {
                sorte: Sorte::Dette,
                langue: Langue::Fr,
                tetes: t(vec![format!("{fr} {art_fr} reconnaissance de dette")]),
                suites: avec(&[SUITES_DETTE_FR, POLITESSE_FR]),
            },
            Grammaire {
                sorte: Sorte::Dette,
                langue: Langue::En,
                tetes: t(vec![format!("{en} {art_en} (acknowledgment of debt|acknowledgement of debt|debt acknowledgment|debt acknowledgement|iou)")]),
                suites: avec(&[SUITES_DETTE_EN, POLITESSE_EN]),
            },
            Grammaire {
                sorte: Sorte::Quittance,
                langue: Langue::Fr,
                tetes: t(vec![format!("{fr} {art_fr} quittance (de loyer)?")]),
                suites: avec(&[SUITES_QUIT_FR, POLITESSE_FR]),
            },
            Grammaire {
                sorte: Sorte::Quittance,
                langue: Langue::En,
                tetes: t(vec![format!("{en} {art_en} rent receipt")]),
                suites: avec(&[SUITES_QUIT_EN, POLITESSE_EN]),
            },
            Grammaire {
                sorte: Sorte::Pret,
                langue: Langue::Fr,
                tetes: t(vec![format!("{fr} {art_fr} (contrat de pret|contrat de pret d' objet|convention de pret|contrat de pret de materiel)"), format!("{fr} {art_fr} contrat de pret (pour|d') (un|une|des)? {{objet:objet}}")]),
                suites: avec(&[SUITES_PRET_FR, POLITESSE_FR]),
            },
            Grammaire {
                sorte: Sorte::Pret,
                langue: Langue::En,
                tetes: t(vec![format!("{en} {art_en} (item|equipment)? (loan agreement|loan contract)"), format!("{en} {art_en} (item|equipment)? loan agreement for (a|an|the)? {{objet:objet}}")]),
                suites: avec(&[SUITES_PRET_EN, POLITESSE_EN]),
            },
            Grammaire {
                sorte: Sorte::Invitation,
                langue: Langue::Fr,
                tetes: t(vec![format!("{fr} {art_fr} (lettre d' invitation|invitation) (a|pour) (la|le|l'|une|un|notre|mon|ma|nos)? {{evenement:objet}}"), format!("{fr} {art_fr} (carte d' invitation|invitation)"), format!("{fr} {art_fr} (lettre d' invitation|invitation) au {{evenement:objet}}")]),
                suites: avec(&[SUITES_INV_FR, POLITESSE_FR]),
            },
            Grammaire {
                sorte: Sorte::Invitation,
                langue: Langue::En,
                tetes: t(vec![format!("{en} {art_en} (invitation card|invitation)"), format!("{en} {art_en} (invitation letter|invitation) (to|for) (the|a|an|our|my)? {{evenement:objet}}")]),
                suites: avec(&[SUITES_INV_EN, POLITESSE_EN]),
            },
            Grammaire {
                sorte: Sorte::MiseEnDemeure,
                langue: Langue::Fr,
                tetes: t(vec![format!("{fr} {art_fr} ({lettre_fr} de)? mise en demeure (de payer)?")]),
                suites: avec(&[SUITES_MED_FR, POLITESSE_FR]),
            },
            Grammaire {
                sorte: Sorte::MiseEnDemeure,
                langue: Langue::En,
                tetes: t(vec![format!("{en} {art_en} (formal notice|final demand|final notice|formal demand|demand letter|formal demand letter|final demand letter|demand) (for payment|to pay)?")]),
                suites: avec(&[SUITES_MED_EN, POLITESSE_EN]),
            },
            Grammaire {
                sorte: Sorte::Cv,
                langue: Langue::Fr,
                tetes: t(vec![format!("{fr} {art_fr} (cv|curriculum vitae) (pdf)?")]),
                suites: avec(&[SUITES_CV_FR, POLITESSE_FR]),
            },
            Grammaire {
                sorte: Sorte::Cv,
                langue: Langue::En,
                tetes: t(vec![format!("{en} {art_en} (cv|resume|curriculum vitae)")]),
                suites: avec(&[SUITES_CV_EN, POLITESSE_EN]),
            },
            Grammaire {
                sorte: Sorte::Procuration,
                langue: Langue::Fr,
                tetes: t(vec![format!("{fr} {art_fr} procuration")]),
                suites: avec(&[SUITES_PROC_FR, POLITESSE_FR]),
            },
            Grammaire {
                sorte: Sorte::Procuration,
                langue: Langue::En,
                tetes: t(vec![format!("{en} {art_en} (authorisation letter|authorization letter|letter of authorisation|letter of authorization)")]),
                suites: avec(&[SUITES_PROC_EN, POLITESSE_EN]),
            },
            Grammaire {
                sorte: Sorte::Reclamation,
                langue: Langue::Fr,
                tetes: t(vec![
                    format!("{fr} {art_fr} ({lettre_fr} de reclamation|reclamation)"),
                    format!("{fr} {art_fr} ({lettre_fr} de reclamation|reclamation) : (mon|ma|mes|notre|un|une|le|la|les|l'|des)? {{objet:objet}}"),
                ]),
                suites: avec(&[SUITES_REC_FR, POLITESSE_FR]),
            },
            Grammaire {
                sorte: Sorte::Reclamation,
                langue: Langue::En,
                tetes: t(vec![
                    format!("{en} {art_en} (complaint {lettre_en}|{lettre_en} of complaint|complaint|formal complaint)"),
                    format!("{en} {art_en} (complaint {lettre_en}|{lettre_en} of complaint|complaint) : (my|our|a|an|the|some)? {{objet:objet}}"),
                ]),
                suites: avec(&[SUITES_REC_EN, POLITESSE_EN]),
            },
        ]
    })
}

/// Les mots des formes, qui ne sont jamais des noms de personne.
fn visiter(p: &[El], h: &mut HashSet<String>) {
    for e in p {
        match e {
            El::Mot(m, _) => h.extend(m.iter().filter(|x| x.len() > 2 || matches!(x.as_str(), "je" | "i" | "il" | "on" | "i'" | "we" | "it")).cloned()),
            El::Groupe(b, _) => b.iter().for_each(|x| visiter(x, h)),
            _ => {}
        }
    }
}

pub fn mots() -> HashSet<String> {
    let mut h = HashSet::new();
    for g in grammaire() {
        for p in g.tetes.iter().chain(&g.suites) {
            visiter(p, &mut h);
        }
    }
    h.extend(["salle", "rue", "room", "bonjour", "merci", "objet", "elle", "she", "they", "nous", "vous", "votre"].map(String::from));
    h
}

/// Les lieux qu'on reconnaît sans « à » ni « en ».
pub const LIEUX: &[&str] = &["salle", "mairie", "maison", "bureau", "bureaux", "gymnase", "foyer", "local", "atelier", "mediatheque", "bibliotheque", "room", "town hall", "main office", "head office", "library", "village hall", "conference room", "meeting room"];

/// Ce qui peut dire un problème : une phrase sur l'objet, ou un participe.
pub const PROBLEME: &[&str] = &[
    "fuit", "est arrive", "est tombe", "s'est", "a cesse", "a ete annule", "est casse", "est deja", "fait un bruit", "leaks", "won't", "won' t", "is already", "has stopped", "was cancelled", "was canceled", "is broken", "is faulty", "keeps", "en panne", "casse", "cassee", "casses", "cassees", "abime", "abimee", "abimes", "defectueux", "defectueuse", "defectueuses", "fele", "felee", "dechire", "dechiree", "raye", "rayee", "hors service", "il ", "elle ", "ils ", "elles ", "qui ne", "qui n'", "qui a ", "qui est", "qui s'", "qui fuit", "qui fait", "ne fonctionne", "ne marche", "ne s'", "n'est", "n'a ",
    "jamais recu", "jamais livre", "jamais arriv", "arrive casse", "arrivee casse", "mauvaise taille", "mauvais article", "manquant", "incomplet", "incomplete", "broken", "faulty", "defective", "damaged", "cracked", "torn", "scratched", "it ", "they ", "which ", "that ", "stopped working", "does not", "doesn't", "never arrived", "never delivered", "not working",
    "arrived broken", "arrived damaged", "arrived late", "wrong size", "wrong item", "missing",
];

/// Range les rôles d'une lecture : contrôle les doublons, découpe les listes, dit à qui appartient
/// une naissance. `None` : il reste un doute.
pub fn ranger(sorte: Sorte, t: &Texte, l: &Lecture) -> Option<Vec<(String, String)>> {
    let mut v: Vec<(String, String)> = Vec::new();
    // Une naissance dite à part appartient à la personne nommée juste avant.
    let mut derniere_personne: Option<(String, usize)> = None;
    for (r, a, b) in &l.roles {
        let brut = t.brut(*a, *b).trim();
        let mut role = r.clone();
        if matches!(r.as_str(), "declarant" | "heberge") {
            derniere_personne = Some((r.clone(), *b));
        }
        if let Some(reste) = r.strip_prefix("de_qui_") {
            let (p, fin) = derniere_personne.clone()?;
            // Juste après le nom (ou après l'autre moitié de la naissance).
            let proche = *a <= fin + 9;
            if !proche {
                return None;
            }
            role = if p == "declarant" { format!("naissance_{reste}") } else { format!("heberge_naissance_{reste}") };
        }
        match role.as_str() {
            // « Mon neveu » en début de phrase : « mon neveu » dans le document.
            "heberge" if brut.starts_with("Mon ") || brut.starts_with("Ma ") || brut.starts_with("My ") => {
                let mut c = brut.chars();
                let premier = c.next().map(|x| x.to_lowercase().collect::<String>()).unwrap_or_default();
                v.push((role, premier + c.as_str()));
            }
            // Après une virgule, la suite d'un nom ou d'un lieu a une majuscule ou un chiffre (« gym, I guess », contrôle 11).
            "lieu" | "destinataire" | "organisme" | "evenement" | "employeur" if brut.split(", ").skip(1).any(|x| !x.starts_with(|c: char| c.is_uppercase() || c.is_ascii_digit()) || x.starts_with("I ")) => return None,
            // « L'Écho du Val », « Banque de la Loire » : un nom qui continue par « du », « de la » ne commence pas là (réglage 4).
            "lieu" | "destinataire" | "organisme" | "evenement" | "employeur" if suite_de_nom(t, *a) => return None,
            "objet" if ["reunion", "meeting", "assemblee"].iter().any(|m| crate::assistant::lecteur_texte::plat(brut).matches(m).count() > 1) => return None,
            "gratuit" | "gratuite" => v.push((role, "oui".into())),
            "achat" => {}
            "presents" | "absents" | "participants" => {
                for n in noms(brut) {
                    v.push((role.clone(), n));
                }
            }
            "points_nus" => {
                if v.iter().any(|x| x.0 == "points") {
                    return None;
                }
                // Sans libellé, un nom de personne, un lieu ou une réunion n'est pas un point.
                for n in elements(brut) {
                    if super::formes::valeur_seule(&n) || ailleurs(&n) {
                        return None;
                    }
                    v.push(("points".into(), n));
                }
            }
            "points" | "decisions" | "actions" => {
                // La même liste donnée deux fois : l'une des deux est peut-être autre chose.
                if v.iter().any(|x| x.0 == role) {
                    return None;
                }
                for n in elements(brut) {
                    // Une date, une heure ou un montant seuls ne sont pas un point.
                    if super::formes::valeur_seule(&n) {
                        return None;
                    }
                    v.push((role.clone(), n));
                }
            }
            "experiences" | "formations" | "competences" | "langues" | "loisirs" => {
                // Une virgule n'y coupe pas : « BTS, Rennes, 2015 » est un seul diplôme.
                let coupe = matches!(role.as_str(), "competences" | "langues" | "loisirs");
                for n in if coupe { elements(brut) } else { brut.split(';').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect() } {
                    v.push((role.clone(), n));
                }
            }
            "points_de" => {
                for n in elements(brut) {
                    v.push(("points".into(), n));
                }
            }
            "decisions_que" | "decisions_vote" => v.push(("decisions".into(), brut.to_string())),
            "objet_ref" => {
                v.push(("objet".into(), brut.to_string()));
                v.push(("reference".into(), brut.rsplit([' ', '°', '#']).next()?.to_string()));
            }
            "fait_lib" => {
                let p = format!(" {} ", crate::assistant::lecteur_texte::plat(brut));
                if [" il ", " elle ", " ils ", " elles "].iter().any(|x| p.contains(x)) {
                    return None;
                }
                v.push((if p.starts_with(" avoir ") || p.starts_with(" etre ") || p.starts_with(" ne pas ") { "fait_inf" } else { return None }.into(), brut.to_string()));
            }
            "fait" | "fait_inf" => {
                let p = format!(" {} ", crate::assistant::lecteur_texte::plat(brut));
                // Un bout après une virgule, ou « au nom de … », peut être autre chose que le fait (contrôle 3, 01/12).
                if brut.contains(", ") || [" au nom d", " in the name of ", " on behalf of ", " de la part d"].iter().any(|x| p.contains(x)) {
                    return None;
                }
                // Un fait dont on ne sait pas de qui il parle.
                if [" il ", " elle ", " ils ", " elles ", " he ", " she ", " they ", " tu ", " toi "].iter().any(|x| p.contains(x)) {
                    return None;
                }
                if role == "fait_inf" {
                    let m = p.trim().split(' ').next().unwrap_or("").to_string();
                    let m2 = p.trim().trim_start_matches("ne pas ").trim_start_matches("n'").trim_start_matches("ne plus ").split(' ').next().unwrap_or("").to_string();
                    if !(matches!(m.as_str(), "avoir" | "etre") || ["er", "ir", "re", "oir"].iter().any(|s| m2.ends_with(s))) {
                        return None;
                    }
                }
                v.push((role, brut.to_string()));
            }
            _ => v.push((role, brut.to_string())),
        }
    }
    // Un même rôle deux fois (sauf les listes) : rien.
    for (i, (r, x)) in v.iter().enumerate() {
        if v[..i].iter().any(|(q, y)| q == r && (!EN_LISTE.contains(&r.as_str()) || y == x)) {
            return None;
        }
    }
    demeler(sorte, &mut v);
    let a = |r: &str| v.iter().any(|x| x.0 == r);
    // Des paires qui se contredisent.
    if a("depuis") && a("depuis_le") {
        return None;
    }
    if ["motif", "motif_car", "motif_de"].iter().filter(|r| a(r)).count() > 1 || ["preavis", "preavis_de"].iter().filter(|r| a(r)).count() > 1 || a("fait") && a("fait_inf") || a("objet") && a("objet2") {
        return None;
    }
    // La fin ne précède pas le début (contrôle 12, 01/12).
    for (x, y) in [("debut", "fin"), ("fin", "reprise"), ("debut", "reprise"), ("depart", "reprise"), ("date_pret", "echeance"), ("date_facture", "impayee"), ("impayee", "limite"), ("date_facture", "limite"), ("date_achat", "date_livraison"), ("reponse", "date")] {
        let rang = |r: &str| v.iter().find(|p| p.0 == r).and_then(|p| super::formes::rang_date(&p.1));
        if let (Some(p), Some(q)) = (rang(x), rang(y)) {
            // Une année dite d'un seul côté : on ne sait pas comparer, sauf si les deux la disent ou aucune.
            if (p.0 == 0) == (q.0 == 0) && p > q {
                return None;
            }
        }
    }
    // Ce qui a déjà eu lieu ne peut pas être daté dans l'avenir (« hébergé depuis le 1er janvier 2027 », contrôle 13).
    // Seulement « depuis » : une quittance ou une dette peut être datée en avance (contrôle 13).
    for r in ["depuis", "depuis_le"] {
        if v.iter().filter(|p| p.0 == r).filter_map(|p| super::formes::rang_date(&p.1)).any(|d| d.0 != 0 && d > aujourd_hui()) {
            return None;
        }
    }
    // Les deux parties d'un acte sont deux personnes ; « retour » ne dit pas si le jour est compris.
    for (x, y) in [("debiteur", "creancier"), ("preteur", "emprunteur"), ("locataire", "bailleur"), ("declarant", "mandataire")] {
        if v.iter().any(|p| p.0 == x && v.iter().any(|q| q.0 == y && q.1 == p.1)) {
            return None;
        }
    }
    if a("delai") && a("limite") {
        return None;
    }
    // Quelqu'un à la fois présent et absent.
    for (r, x) in &v {
        if r == "absents" && v.iter().any(|(q, y)| q == "presents" && y == x) {
            return None;
        }
    }
    // Ce sans quoi le document ne dirait rien.
    let indispensable = match sorte {
        Sorte::CompteRendu => a("decisions") || a("points") || a("actions") || a("presents"),
        Sorte::OrdreDuJour => a("points") && (a("objet") || a("date")),
        Sorte::AttestationHebergement => a("heberge"),
        Sorte::AttestationEmployeur => a("salarie") && (a("poste") || a("employeur") || a("depuis") || a("depuis_le")),
        Sorte::AttestationHonneur => a("fait") || a("fait_inf"),
        Sorte::Resiliation => (a("objet") || a("objet2")) && ["organisme", "signataire", "reference", "date_effet", "motif", "motif_car", "motif_de", "adresse", "depart", "preavis", "preavis_de"].iter().any(|r| a(r)),
        Sorte::Demission => a("destinataire") || a("depart") || a("poste"),
        Sorte::Conges => a("debut"),
        Sorte::Dette => a("montant") && a("creancier"),
        Sorte::Quittance => a("locataire") && a("montant"),
        Sorte::Pret => a("preteur") && a("emprunteur") && a("objet"),
        Sorte::Invitation => a("evenement") && a("date"),
        Sorte::MiseEnDemeure => a("destinataire") && (a("montant") || a("reference")),
        Sorte::Cv => a("nom") && ["experiences", "formations", "competences"].iter().any(|r| a(r)),
        Sorte::Procuration => a("mandataire") && a("acte"),
        Sorte::Reclamation => a("objet") && (a("probleme") || a("demande") || a("reference") || a("date_achat")),
    };
    if !indispensable {
        return None;
    }
    // Deux personnes portent le même nom dans deux rôles : rien.
    if a("declarant") && v.iter().any(|x| x.0 == "heberge" && v.iter().any(|y| y.0 == "declarant" && y.1 == x.1)) {
        return None;
    }
    Some(v)
}

/// Une personne, un lieu ou une réunion : pas un point à aborder.
fn ailleurs(s: &str) -> bool {
    let p = format!("{} ", crate::assistant::lecteur_texte::plat(s));
    let mots: Vec<&str> = s.split_whitespace().collect();
    let propres = mots.iter().filter(|m| m.chars().next().is_some_and(char::is_uppercase)).count();
    let personne = propres >= 2 && propres == mots.len();
    let lieu = LIEUX.iter().any(|x| p.starts_with(&format!("{x} "))) || ["teams ", "zoom ", "skype ", "meet ", "google meet ", "visio ", "visioconference ", "en ligne ", "online ", "en visio", "au ", "a la ", "chez ", "in the ", "at the ", "at ", "avec ", "with "].iter().any(|x| p.starts_with(x));
    let reunion = ["reunion", "assemblee", "conseil d'administration", "meeting", "comite "].iter().any(|x| p.starts_with(x)) || p.ends_with("meeting ");
    let titre = ["m. ", "mme ", "m ", "mr ", "mrs ", "ms ", "dr "].iter().any(|x| p.starts_with(x));
    personne || lieu || reunion || titre
}

/// « Aline Rocher, Bastien Dufour et M. Colin ».
fn noms(s: &str) -> Vec<String> {
    s.replace(';', ",").replace(" et ", ", ").replace(" and ", ", ").replace(" & ", ", ").split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
}

/// Les éléments d'une liste : séparés par des virgules hors nombres. « et » n'est jamais coupé.
fn elements(s: &str) -> Vec<String> {
    let mut v = Vec::new();
    let c: Vec<char> = s.chars().collect();
    let mut cours = String::new();
    let mut niveau = 0;
    // Séparée par des « ; », une virgule ne coupe pas.
    let points = s.contains(';');
    for (i, &x) in c.iter().enumerate() {
        match x {
            '(' => niveau += 1,
            ')' => niveau -= 1,
            _ => {}
        }
        if x == ';' || !points && x == ',' && niveau == 0 && c.get(i + 1).is_some_and(|y| y.is_whitespace()) {
            v.push(std::mem::take(&mut cours));
        } else {
            cours.push(x);
        }
    }
    v.push(cours);
    v.into_iter()
        .map(|x| {
            let x = x.trim();
            let x = x.strip_prefix("et ").or_else(|| x.strip_prefix("and ")).unwrap_or(x);
            x.trim_start_matches(['-', '–', '•']).trim().to_string()
        })
        .filter(|x| !x.is_empty())
        .collect()
}

/// Le mot avant `a` est « du », « de », « des », « d' » ou « de la », lui-même après un mot à majuscule.
fn suite_de_nom(t: &Texte, a: usize) -> bool {
    let mot = |k: usize| t.brut(k, k + 1).trim().to_string();
    let lien = |k: usize| matches!(crate::assistant::lecteur_texte::plat(&mot(k)).as_str(), "du" | "de" | "des" | "d'" | "d’" | "of");
    let majuscule = |k: usize| mot(k).starts_with(|c: char| c.is_uppercase());
    (a >= 2 && lien(a - 1) && majuscule(a - 2)) || (a >= 3 && lien(a - 2) && matches!(crate::assistant::lecteur_texte::plat(&mot(a - 1)).as_str(), "la" | "l'" | "l’") && majuscule(a - 3))
}

/// La date du jour (année, mois, jour), d'après l'horloge de la machine.
fn aujourd_hui() -> (u32, usize, u32) {
    let jours = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400) as i64;
    // Calendrier civil depuis le 1er janvier 1970 (méthode de H. Hinnant).
    let z = jours + 719_468;
    let ere = z.div_euclid(146_097);
    let j = z - ere * 146_097;
    let a = (j - j / 1_460 + j / 36_524 - j / 146_096) / 365;
    let jour_an = j - (365 * a + a / 4 - a / 100);
    let m = (5 * jour_an + 2) / 153;
    let jour = (jour_an - (153 * m + 2) / 5 + 1) as u32;
    let mois = if m < 10 { m + 3 } else { m - 9 } as usize;
    let annee = (a + ere * 400 + i64::from(mois <= 2)) as u32;
    (annee, mois, jour)
}

/// Sépare ce que l'objet a gardé collé (réglage 4, 03/12) :
/// « Tuesday's staff meeting » → date « Tuesday », objet « staff meeting » ;
/// « abonnement à la salle Tonic Club » → organisme « Tonic Club », objet « abonnement à la salle » ;
/// Pas « magazine X » ni « X subscription » : la bibliothèque les garde dans l'objet.
fn demeler(sorte: Sorte, v: &mut Vec<(String, String)>) {
    const JOURS: &[&str] = &["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
    let a = |v: &Vec<(String, String)>, r: &str| v.iter().any(|x| x.0 == r);
    if matches!(sorte, Sorte::OrdreDuJour | Sorte::CompteRendu) && !a(v, "date") {
        if let Some(i) = v.iter().position(|x| x.0 == "objet") {
            let o = v[i].1.clone();
            if let Some((j, reste)) = o.split_once("'s ").or_else(|| o.split_once("’s ")) {
                if JOURS.contains(&j) && !reste.trim().is_empty() {
                    v[i].1 = reste.trim().to_string();
                    v.push(("date".into(), j.to_string()));
                }
            }
        }
    }
    if sorte == Sorte::Resiliation && !a(v, "organisme") {
        let Some(i) = v.iter().position(|x| x.0 == "objet") else { return };
        let o = v[i].1.clone();
        let mots: Vec<&str> = o.split(' ').collect();
        let maj = |m: &str| m.starts_with(|c: char| c.is_uppercase());
        let lien = |m: &str| matches!(m, "de" | "du" | "des" | "d'" | "l'" | "la" | "le" | "of" | "the" | "&");
        // Le nom à la fin, après « salle », « journal », « magazine », « club », « à », « au », « chez ».
        if let Some(k) = (1..mots.len()).find(|&k| maj(mots[k]) && mots[k..].iter().all(|m| maj(m) || lien(m) || m.chars().all(|c| c.is_ascii_digit()))) {
            if matches!(mots[k - 1], "salle" | "gym") {
                v[i].1 = mots[..k].join(" ");
                v.push(("organisme".into(), mots[k..].join(" ")));
            }
            return;
        }
    }
}
