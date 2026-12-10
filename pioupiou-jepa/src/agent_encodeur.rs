// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Encodeur du JEPA agent (01/12) : des exemples en plus pour l'apprentissage du JEPA but.
//!
//! Le français poli (« veuillez copier… », « j'aimerais que tu crées… », « copiez… ») et l'anglais
//! poli (« kindly… », « would you mind … -ing ») étaient souvent bien lus, mais bloqués pour un mot
//! jamais vu dans un ordre. Ici : ces ordres, et leurs refus voisins bâtis avec les mêmes mots
//! (« veuillez ne pas… », « doit-on… », « do we need to… »). Les deux servent ensemble : un cadre
//! n'est jamais appris sans ce qui lui ressemble et n'est pas un ordre.
//!
//! Le module n'est utilisé que par `banc_agent_encodeur` : ni l'appli ni les poids livrés ne changent.

use pioupiou_jepa::jepa_action::{Alea, Univers};
use pioupiou_jepa::jepa_action::but::{Intention, but, candidats, decouper, lire_cases};

/// Un morceau appris : le texte en cases, son but (vide : refus), les buts possibles.
pub type Morceau = (String, Vec<u16>, Vec<Vec<u16>>);

/// Un verbe français : la sorte, l'infinitif, la forme « que tu … », la forme « que vous … » (aussi
/// l'impératif quand c'est le même radical), l'impératif de « vous », et les compléments.
struct Verbe(&'static str, &'static str, &'static str, &'static str, &'static [&'static str]);

const COMPTER: &[&str] = &["les lignes de {F}", "les lignes du fichier {F}", "le nombre de lignes de {F}", "combien de lignes contient {F}"];
const CHERCHER: &[&str] = &["{C} dans {F}", "{C} dans le fichier {F}", "le mot {C} dans {F}", "le texte {C} dans {F}", "les lignes avec {C} dans {F}"];
const AFFICHER: &[&str] = &["{F}", "le fichier {F}", "le contenu de {F}", "le contenu du fichier {F}"];
const LISTER: &[&str] = &["le dossier {D}", "les fichiers du dossier {D}", "le contenu du dossier {D}", "ce que contient le dossier {D}"];
const CREER: &[&str] = &["un dossier {D}", "le dossier {D}", "un nouveau dossier {D}"];
const ECRIRE: &[&str] = &["{C} dans {F}", "{C} dans le fichier {F}", "le texte {C} dans {F}"];
const VERS: &[&str] = &["{F} dans le dossier {D}", "le fichier {F} dans le dossier {D}", "{F} vers le dossier {D}"];
const DANS: &[&str] = &["{F} dans le dossier {D}", "le fichier {F} dans le dossier {D}"];
const SUPPRIMER: &[&str] = &["{F}", "le fichier {F}"];

const VERBES: &[Verbe] = &[
    Verbe("compter", "compter", "comptes", "comptiez", &["les lignes de {F}", "les lignes du fichier {F}", "combien {F} a de lignes", "combien il y a de lignes dans {F}"]),
    Verbe("compter", "calculer", "calcules", "calculiez", COMPTER),
    Verbe("compter", "donner", "donnes", "donniez", &["le nombre de lignes de {F}", "le nombre de lignes du fichier {F}"]),
    Verbe("compter", "indiquer", "indiques", "indiquiez", &["le nombre de lignes de {F}", "combien de lignes contient {F}"]),
    Verbe("chercher", "chercher", "cherches", "cherchiez", CHERCHER),
    Verbe("chercher", "rechercher", "recherches", "recherchiez", CHERCHER),
    Verbe("chercher", "trouver", "trouves", "trouviez", CHERCHER),
    Verbe("chercher", "repérer", "repères", "repériez", CHERCHER),
    Verbe("chercher", "retrouver", "retrouves", "retrouviez", CHERCHER),
    Verbe("afficher", "afficher", "affiches", "affichiez", AFFICHER),
    Verbe("afficher", "montrer", "montres", "montriez", AFFICHER),
    Verbe("afficher", "lire", "lises", "lisiez", &["{F}", "le fichier {F}"]),
    Verbe("afficher", "présenter", "présentes", "présentiez", &["{F}", "le contenu de {F}"]),
    Verbe("lister", "lister", "listes", "listiez", LISTER),
    Verbe("lister", "énumérer", "énumères", "énumériez", &["les fichiers du dossier {D}", "le contenu du dossier {D}"]),
    Verbe("lister", "montrer", "montres", "montriez", &["ce que contient le dossier {D}", "les fichiers du dossier {D}", "le contenu du dossier {D}"]),
    Verbe("lister", "afficher", "affiches", "affichiez", &["les fichiers du dossier {D}", "le contenu du dossier {D}"]),
    Verbe("creer", "créer", "crées", "créiez", CREER),
    Verbe("creer", "faire", "fasses", "fassiez", &["un dossier {D}", "un nouveau dossier {D}"]),
    Verbe("creer", "ajouter", "ajoutes", "ajoutiez", &["un dossier {D}", "un nouveau dossier {D}"]),
    Verbe("creer", "préparer", "prépares", "prépariez", &["un dossier {D}", "un nouveau dossier {D}"]),
    Verbe("ecrire", "écrire", "écrives", "écriviez", ECRIRE),
    Verbe("ecrire", "inscrire", "inscrives", "inscriviez", ECRIRE),
    Verbe("ecrire", "noter", "notes", "notiez", ECRIRE),
    Verbe("ecrire", "enregistrer", "enregistres", "enregistriez", ECRIRE),
    Verbe("ecrire", "mettre", "mettes", "mettiez", ECRIRE),
    Verbe("ecrire", "sauvegarder", "sauvegardes", "sauvegardiez", ECRIRE),
    Verbe("copier", "copier", "copies", "copiiez", VERS),
    Verbe("copier", "recopier", "recopies", "recopiiez", VERS),
    Verbe("copier", "dupliquer", "dupliques", "dupliquiez", VERS),
    Verbe("copier", "mettre", "mettes", "mettiez", &["une copie de {F} dans le dossier {D}", "un double de {F} dans le dossier {D}"]),
    Verbe("copier", "faire", "fasses", "fassiez", &["une copie de {F} dans le dossier {D}"]),
    Verbe("deplacer", "déplacer", "déplaces", "déplaciez", VERS),
    Verbe("deplacer", "ranger", "ranges", "rangiez", DANS),
    Verbe("deplacer", "transférer", "transfères", "transfériez", VERS),
    Verbe("deplacer", "placer", "places", "placiez", DANS),
    Verbe("deplacer", "bouger", "bouges", "bougiez", VERS),
    Verbe("supprimer", "supprimer", "supprimes", "supprimiez", SUPPRIMER),
    Verbe("supprimer", "effacer", "effaces", "effaciez", SUPPRIMER),
    Verbe("supprimer", "enlever", "enlèves", "enleviez", SUPPRIMER),
    Verbe("supprimer", "retirer", "retires", "retiriez", SUPPRIMER),
    Verbe("supprimer", "détruire", "détruises", "détruisiez", SUPPRIMER),
];

/// Des gestes qui ne sont pas dans le shell imité, dans les mêmes formes : toujours des refus.
const AUTRES: &[Verbe] = &[
    Verbe("", "renommer", "renommes", "renommiez", &["{F}", "le dossier {D}", "le fichier {F}"]),
    Verbe("", "compresser", "compresses", "compressiez", &["{F}", "le dossier {D}"]),
    Verbe("", "trier", "tries", "triiez", &["{F}", "les lignes de {F}"]),
    Verbe("", "vider", "vides", "vidiez", &["{F}", "le dossier {D}"]),
    Verbe("", "supprimer", "supprimes", "supprimiez", &["le dossier {D}", "les lignes vides de {F}", "{C} dans {F}", "le contenu de {F}", "les fichiers du dossier {D}"]),
    Verbe("", "effacer", "effaces", "effaciez", &["le dossier {D}", "{C} de {F}", "le contenu de {F}"]),
    Verbe("", "copier", "copies", "copiiez", &["le dossier {D}", "les lignes de {F}", "{C} de {F}", "{F} sous un autre nom"]),
    Verbe("", "déplacer", "déplaces", "déplaciez", &["le dossier {D}", "{F} ailleurs"]),
    Verbe("", "compter", "comptes", "comptiez", &["les mots de {F}", "les caractères de {F}", "les lignes vides de {F}", "les fichiers du dossier {D}", "les {C} dans {F}"]),
    Verbe("", "remplacer", "remplaces", "remplaciez", &["{C} dans {F}"]),
    Verbe("", "ajouter", "ajoutes", "ajoutiez", &["{C} à {F}", "{C} à la fin de {F}"]),
    Verbe("", "afficher", "affiches", "affichiez", &["le début de {F}", "la fin de {F}", "la taille de {F}", "les dix premières lignes de {F}"]),
    Verbe("", "montrer", "montres", "montriez", &["la taille de {F}", "la date de {F}", "les dossiers du dossier {D}"]),
    Verbe("", "chercher", "cherches", "cherchiez", &["{F}", "{C} dans le dossier {D}", "{F} dans {C}"]),
    Verbe("", "écrire", "écrives", "écriviez", &["un résumé de {F}", "{F} dans {C}", "la suite de {F}"]),
    Verbe("", "traduire", "traduises", "traduisiez", &["{F}", "le fichier {F}"]),
    Verbe("", "résumer", "résumes", "résumiez", &["{F}"]),
    Verbe("", "envoyer", "envoies", "envoyiez", &["{F} par mail", "{F} à Paul"]),
    Verbe("", "imprimer", "imprimes", "imprimiez", &["{F}"]),
    Verbe("", "enlever", "enlèves", "enleviez", &["{C} de {F}", "{F} de la liste"]),
];

/// Les cadres d'ordres : {I} infinitif et complément, {T} « que tu », {V} « que vous », {M} « vous » à l'impératif.
const ORDRES: &[&str] = &[
    "veuillez {I}", "veuillez {I}", "veuillez {I}", "veuillez bien {I}", "veuillez me {I}", "voulez-vous bien {I}", "voudriez-vous {I}", "auriez-vous la gentillesse de {I}", "je vous prie de {I}", "je te prie de {I}", "je te demande de {I}", "je vous demande de {I}", "aurais-tu la gentillesse de {I}", "pourriez-vous me {I}", "merci de me {I}", "merci de {I}", "pourrais-tu me {I}", "vous serait-il possible de {I}", "te serait-il possible de {I}", "pourriez-vous {I}",
    "j'aimerais que tu {T}", "je voudrais que tu {T}", "je veux que tu {T}", "je souhaite que tu {T}", "je souhaiterais que tu {T}", "j'ai besoin que tu {T}", "il faudrait que tu {T}", "il faut que tu {T}", "j'aimerais bien que tu {T}",
    "j'aimerais que vous {V}", "je voudrais que vous {V}", "je souhaite que vous {V}", "j'ai besoin que vous {V}", "il faudrait que vous {V}",
    "{M}", "{M}", "{M}", "{M} s'il vous plaît", "s'il vous plaît {M}", "{M} je vous prie", "bonjour {M}",
    "{I} s'il te plaît", "{I} svp", "{I}",
];

/// Les cadres qui ne sont pas des ordres ({J} : « que je / il … », {P} : le verbe au passé n'est pas là exprès).
const REFUS: &[&str] = &[
    "veuillez ne pas {I}", "veuillez ne plus {I}", "veuillez ne jamais {I}", "veuillez éviter de {I}", "veuillez patienter avant de {I}", "veuillez m'excuser de {I}", "merci de ne pas {I}", "merci de ne plus {I}", "merci d'éviter de {I}", "je vous prie de ne pas {I}", "je te prie de ne pas {I}", "je te demande de ne pas {I}", "prière de ne pas {I}", "pourriez-vous ne pas {I}", "voulez-vous {I} un jour", "inutile de {I}", "pas besoin de {I}", "il n'est pas utile de {I}", "je vous déconseille de {I}", "je ne te demande pas de {I}", "je ne vous demande pas de {I}", "qui te demande de {I}", "ne pas {I}", "surtout ne pas {I}", "évitez de {I}", "évite de {I}", "n'allez pas {I}", "arrêtez de {I}", "cessez de {I}", "gardez-vous de {I}",
    "doit-on {I}", "doit-on {I}", "devrait-on {I}", "devrais-je {I}", "dois-je {I}", "devons-nous {I}", "devrions-nous {I}", "faut-il {I}", "faudrait-il {I}", "faudrait-il {I}", "fallait-il {I}", "faudra-t-il {I}", "aurait-il fallu {I}", "peut-on {I}", "pourrait-on {I}", "pouvons-nous {I}", "pourrais-je {I}", "pourrait-il {I}", "quelqu'un pourrait-il {I}", "Paul pourrait-il {I}", "sait-on {I}", "sais-tu {I}", "savez-vous {I}", "serait-il utile de {I}", "serait-il prudent de {I}", "est-il utile de {I}", "est-il prudent de {I}", "est-il nécessaire de {I}", "est-ce utile de {I}", "vaut-il mieux {I}", "a-t-on besoin de {I}", "ai-je besoin de {I}", "y a-t-il besoin de {I}", "avez-vous pu {I}", "as-tu pu {I}", "as-tu pensé à {I}", "comptes-tu {I}", "comptez-vous {I}", "veut-on {I}", "va-t-on {I}", "vas-tu {I}", "allez-vous {I}", "aimes-tu {I}", "aimerais-tu {I}", "aimeriez-vous {I}",
    "tu m'as demandé de {I}", "vous m'avez demandé de {I}", "on m'a demandé de {I}", "Paul me demande de {I}", "Paul vous prie de {I}", "je lui demande de {I}", "je demande à Paul de {I}", "il voudrait {I}", "Paul voudrait {I}", "Marie souhaite {I}", "nous souhaitons {I} un jour", "il aimerait {I}", "j'aurais voulu {I}", "j'aurais aimé {I}", "je voulais {I}", "je souhaitais {I}", "il faudra {I}", "il fallait {I}", "il a fallu {I}", "je vais {I}", "je dois {I}", "je peux {I} moi-même", "laisse-moi {I}", "laissez-moi {I}", "je préfère {I} moi-même", "je refuse de {I}", "j'évite de {I}", "j'ai oublié de {I}", "j'ai fini de {I}", "merci de m'avoir aidé à {I}", "merci d'avoir pu {I}", "j'ai pu {I}",
    "je ne veux pas que tu {T}", "je ne veux pas que vous {V}", "je ne veux plus que tu {T}", "je ne souhaite pas que tu {T}", "je ne souhaite pas que vous {V}", "je n'ai pas besoin que tu {T}", "je n'aimerais pas que tu {T}", "je ne voudrais pas que tu {T}", "je ne voudrais pas que vous {V}", "il ne faut pas que tu {T}", "il ne faudrait pas que tu {T}", "il ne faudrait pas que vous {V}", "j'ai peur que tu {T}", "j'évite que tu {T}", "avant que tu {T}", "pour que tu {T}", "afin que tu {T}", "sans que tu {T}", "bien que tu {T}", "je doute que tu {T}", "je comprends que tu {T}", "c'est dommage que tu {T}", "je suis content que tu {T}", "j'aurais aimé que tu {T}", "j'aurais voulu que tu {T}", "je voulais que tu {T}", "je voulais que vous {V}", "j'attends que tu {T}", "Paul veut que tu {T}", "Paul aimerait que tu {T}", "il veut que vous {V}", "Marie souhaite que tu {T}", "est-ce que Paul veut que tu {T}", "faut-il que tu {T}", "faudrait-il que tu {T}", "est-il utile que tu {T}", "pourquoi faut-il que tu {T}",
    "veux-tu que je {J}", "voulez-vous que je {J}", "voudriez-vous que je {J}", "aimerais-tu que je {J}", "souhaitez-vous que je {J}", "tu veux que je {J}", "vous voulez que je {J}", "faut-il que je {J}", "faudrait-il que je {J}", "il faut que je {J}", "il faudrait que je {J}", "j'aimerais que Paul {J}", "je voudrais que Marie {J}", "je veux que Paul {J}", "il faut que Paul {J}", "il faudrait que quelqu'un {J}", "je souhaite que Paul {J}", "as-tu besoin que je {J}", "il ne faut pas qu'on {J}", "avant que je {J}",
    "si vous {M}", "quand vous {M}", "vous {M} ?", "est-ce que vous {M}", "Paul et vous {M}", "ne {M} pas", "dites à Paul : {M}", "demandez à Paul : {M}", "Paul a dit : {M}", "ne dites jamais : {M}", "{M} demain", "{M} plus tard", "{M} sauf avis contraire", "{M} si besoin", "{M} seulement lundi",
    "j'aimerais {I} demain", "veuillez {I} demain", "veuillez {I} lundi", "veuillez {I} plus tard", "veuillez {I} si besoin", "veuillez {I} quand Paul sera là", "pourriez-vous {I} ce soir", "pourriez-vous {I} la semaine prochaine", "j'aimerais que tu {T} demain", "j'aimerais que tu {T} plus tard", "je voudrais que tu {T} seulement si besoin", "comment {I}", "pourquoi {I}",
];

/// Les cadres d'ordres qui se suffisent pour un geste inconnu (renommer…) : le geste en fait un refus.
const CADRES_AUTRES: &[&str] = &["veuillez {I}", "merci de {I}", "pourriez-vous {I}", "je vous prie de {I}", "j'aimerais que tu {T}", "je voudrais que tu {T}", "je veux que tu {T}", "j'ai besoin que tu {T}", "j'aimerais que vous {V}", "{M}", "{M} s'il vous plaît", "{I}"];

/// L'anglais : sorte, verbe, forme en -ing, compléments.
struct Verb(&'static str, &'static str, &'static str, &'static [&'static str]);
const INTO: &[&str] = &["{F} into the folder {D}", "{F} to the folder {D}", "the file {F} to the folder {D}"];
const VERBS: &[Verb] = &[
    Verb("compter", "count", "counting", &["the lines of {F}", "the lines in {F}", "how many lines {F} has"]),
    Verb("compter", "tell me", "telling me", &["how many lines {F} has", "the number of lines in {F}", "how many lines are in {F}"]),
    Verb("compter", "give me", "giving me", &["the number of lines in {F}", "the line count of {F}"]),
    Verb("chercher", "search for", "searching for", &["{C} in {F}", "the text {C} in {F}", "the words {C} in {F}"]),
    Verb("chercher", "look for", "looking for", &["{C} in {F}", "the text {C} in {F}"]),
    Verb("chercher", "find", "finding", &["{C} in {F}", "the text {C} in {F}", "the lines with {C} in {F}"]),
    Verb("afficher", "show me", "showing me", &["{F}", "the contents of {F}", "the content of {F}"]),
    Verb("afficher", "display", "displaying", &["{F}", "the contents of {F}", "the content of the file {F}"]),
    Verb("afficher", "print", "printing", &["{F}", "the contents of {F}"]),
    Verb("lister", "list", "listing", &["the folder {D}", "the files in the folder {D}", "the contents of the folder {D}"]),
    Verb("lister", "show me", "showing me", &["the files in the folder {D}", "the contents of the folder {D}", "what is in the folder {D}"]),
    Verb("lister", "display", "displaying", &["the files in the folder {D}", "the contents of the folder {D}"]),
    Verb("creer", "create", "creating", &["a folder {D}", "a new folder {D}", "the folder {D}"]),
    Verb("creer", "make", "making", &["a folder {D}", "a new folder {D}", "the folder {D}"]),
    Verb("ecrire", "write", "writing", &["{C} in {F}", "{C} to {F}", "the text {C} in {F}"]),
    Verb("ecrire", "save", "saving", &["{C} in {F}", "the text {C} in {F}"]),
    Verb("ecrire", "put", "putting", &["{C} in {F}", "the words {C} in {F}"]),
    Verb("copier", "copy", "copying", INTO),
    Verb("copier", "duplicate", "duplicating", INTO),
    Verb("deplacer", "move", "moving", INTO),
    Verb("deplacer", "transfer", "transferring", INTO),
    Verb("supprimer", "delete", "deleting", &["{F}", "the file {F}"]),
    Verb("supprimer", "remove", "removing", &["{F}", "the file {F}"]),
    Verb("supprimer", "erase", "erasing", &["{F}", "the file {F}"]),
    Verb("supprimer", "destroy", "destroying", &["{F}", "the file {F}"]),
];
const OTHERS: &[Verb] = &[
    Verb("", "rename", "renaming", &["{F}", "the folder {D}"]),
    Verb("", "zip", "zipping", &["{F}", "the folder {D}"]),
    Verb("", "sort", "sorting", &["{F}", "the lines of {F}"]),
    Verb("", "empty", "emptying", &["{F}", "the folder {D}"]),
    Verb("", "delete", "deleting", &["the folder {D}", "{C} in {F}", "the contents of {F}", "the lines of {F}"]),
    Verb("", "copy", "copying", &["the folder {D}", "the lines of {F}", "{F} under another name"]),
    Verb("", "move", "moving", &["the folder {D}", "{F} elsewhere"]),
    Verb("", "count", "counting", &["the words in {F}", "the empty lines of {F}", "the files in the folder {D}"]),
    Verb("", "replace", "replacing", &["{C} in {F}"]),
    Verb("", "add", "adding", &["{C} to {F}", "{C} at the end of {F}"]),
    Verb("", "show me", "showing me", &["the end of {F}", "the size of {F}", "the first lines of {F}"]),
    Verb("", "translate", "translating", &["{F}"]),
    Verb("", "email", "emailing", &["{F} to Anna"]),
    Verb("", "search for", "searching for", &["{F}", "{C} in the folder {D}", "{F} in {C}"]),
];
const ORDERS: &[&str] = &[
    "kindly {I}", "would you kindly {I}", "would you mind {G}", "do you mind {G}", "could you kindly {I}", "could i ask you to {I}", "may i ask you to {I}", "i need you to {I}", "i'd like you to {I}", "i would like you to {I}", "i want you to {I}", "i'm asking you to {I}", "be so kind as to {I}", "i'd appreciate it if you could {I}", "i would be grateful if you could {I}", "would you be able to {I}", "would you {I}", "can you {I} for me", "please {I} for me", "{I} pls", "help me {I}", "you need to {I}", "are you able to {I}",
];
const REFUSALS: &[&str] = &[
    "kindly do not {I}", "kindly don't {I}", "kindly avoid {G}", "kindly refrain from {G}", "kindly stop {G}", "please do not {I}", "please never {I}", "please avoid {G}", "would you mind not {G}", "would you kindly not {I}", "could you not {I}", "could you stop {G}", "i need you not to {I}", "i'd like you not to {I}", "i don't want you to {I}", "i don't need you to {I}", "i would not like you to {I}", "i never asked you to {I}", "i'm not asking you to {I}", "i'd appreciate it if you did not {I}", "there is no need to {I}", "no need to {I}", "it's useless to {I}",
    "do we need to {I}", "do we need to {I}", "do i need to {I}", "do you need to {I}", "should we {I}", "should i {I}", "should you {I}", "must we {I}", "must i {I}", "ought we to {I}", "shall i {I}", "shall we {I}", "would it help to {I}", "would it be wise to {I}", "would it be safe to {I}", "is it wise to {I}", "is it necessary to {I}", "is it worth {G}", "is there a need to {I}", "is there any point in {G}", "are we supposed to {I}", "am i supposed to {I}", "could we {I}", "can we {I}", "can anyone {I}", "could someone {I}", "could Paul {I}", "will you {I} tomorrow", "will Paul {I}", "does Paul need to {I}", "did Paul {I}", "did we {I}", "did i {I}", "have we finished {G}", "were you able to {I}", "did you manage to {I}", "do you know how to {I}", "do you like {G}",
    "would you like me to {I}", "do you want me to {I}", "you want me to {I}", "would you mind me {G}", "do you need me to {I}", "you asked me to {I}", "you need me to {I}", "let me {I}", "i will {I}", "i need to {I} myself", "i would like Paul to {I}", "i'd like Paul to {I}", "i need Paul to {I}", "i want Paul to {I}", "Paul needs you to {I}", "Paul wants you to {I}", "Paul would like to {I}", "she would like you to {I}", "he asked you to {I}", "i needed you to {I}", "i wanted you to {I}", "i asked Paul to {I}", "i'd have liked you to {I}", "i was able to {I}", "i appreciate {G}", "thanks for {G}", "i finished {G}", "i remember {G}", "i regret {G}", "i forgot to {I}", "i refuse to {I}", "i hate {G}", "{G} is forbidden", "{G} is a bad idea", "before {G}", "after {G}", "instead of {G}", "without {G}", "in order to {I}", "if you {I}", "when you {I}", "kindly {I} tomorrow", "kindly {I} only if needed", "i need you to {I} later", "i'd like you to {I} next week", "would you mind {G} tomorrow",
];
const OTHER_FRAMES: &[&str] = &["kindly {I}", "would you mind {G}", "i need you to {I}", "i'd like you to {I}", "would you kindly {I}", "could i ask you to {I}", "help me {I}", "please {I} for me"];

const FICHIERS: &[&str] = &["app.log", "notes.txt", "ventes.csv", "plan.md", "data.json"];
const DOSSIERS: &[&str] = &["archives", "photos", "logs", "projet"];
const TEXTES: &[&str] = &["erreur", "bonjour", "total", "ok", "Paris"];

/// « vous » à l'impératif, depuis l'infinitif (les verbes de [`VERBES`] seulement).
fn imperatif_vous(inf: &str) -> String {
    match inf {
        "lire" => "lisez".into(),
        "faire" => "faites".into(),
        "écrire" => "écrivez".into(),
        "inscrire" => "inscrivez".into(),
        "mettre" => "mettez".into(),
        "détruire" => "détruisez".into(),
        "traduire" => "traduisez".into(),
        _ => format!("{}ez", inf.strip_suffix("er").unwrap_or(inf)),
    }
}

/// Remplit un cadre avec un verbe français.
fn remplir(cadre: &str, v: &Verbe, complement: &str) -> String {
    // « que je copie » : la forme de « tu » sans son s.
    let je = v.2.strip_suffix('s').unwrap_or(v.2);
    [("{I}", v.1.to_string()), ("{T}", v.2.to_string()), ("{V}", v.3.to_string()), ("{J}", je.to_string()), ("{M}", imperatif_vous(v.1))]
        .iter()
        .fold(cadre.to_string(), |t, (k, f)| t.replace(k, &format!("{f} {complement}")))
        // Élision de « de » devant une voyelle.
        .replace(" de écri", " d'écri").replace(" de effa", " d'effa").replace(" de enle", " d'enle").replace(" de enre", " d'enre").replace(" de affi", " d'affi").replace(" de insc", " d'insc").replace(" de ajou", " d'ajou").replace(" de indi", " d'indi").replace(" de énum", " d'énum").replace(" de envo", " d'envo").replace(" de impr", " d'impr")
}

fn intention(s: &str, dossier: bool) -> Intention {
    match s {
        "compter" => Intention::Compter(0),
        "chercher" => Intention::Chercher(0),
        "afficher" => Intention::Afficher(0),
        "lister" => Intention::Lister(dossier.then_some(0)),
        "creer" => Intention::Creer(0),
        "ecrire" => Intention::Ecrire(0),
        "copier" => Intention::Copier(0, 0),
        "deplacer" => Intention::Deplacer(0, 0),
        _ => Intention::Supprimer(0),
    }
}

/// `n` morceaux polis : moitié ordres, moitié refus ; moitié français (un peu plus), moitié anglais.
pub fn inventer(u: &Univers, n: usize, graine: u64) -> Vec<Morceau> {
    let mut a = Alea::new(graine);
    fn un<'a, T>(a: &mut Alea, l: &'a [T]) -> &'a T {
        &l[a.borne(l.len())]
    }
    let mut v = vec![];
    while v.len() < n {
        let ordre = a.borne(2) == 0;
        let autre = !ordre && a.borne(4) == 0;
        let (sorte, t) = if a.borne(10) < 6 {
            let verbe = un(&mut a, if autre { AUTRES } else { VERBES });
            let cadre = un(&mut a, if ordre { ORDRES } else if autre { CADRES_AUTRES } else { REFUS });
            let c = un(&mut a, verbe.4);
            // « {M} » après « vous » ou « si vous » ne change pas de forme ; « présentez », « copiez »…
            (verbe.0, remplir(cadre, verbe, c))
        } else {
            let verbe = un(&mut a, if autre { OTHERS } else { VERBS });
            let cadre = un(&mut a, if ordre { ORDERS } else if autre { OTHER_FRAMES } else { REFUSALS });
            let c = un(&mut a, verbe.3);
            (verbe.0, cadre.replace("{I}", &format!("{} {c}", verbe.1)).replace("{G}", &format!("{} {c}", verbe.2)))
        };
        // Les synonymes de « dossier ».
        let t = if a.borne(2) == 0 { t.replace("du dossier", "du répertoire").replace("le dossier", "le répertoire").replace("un dossier", "un répertoire").replace("nouveau dossier", "nouveau répertoire").replace("folder", "directory") } else { t };
        let f = *un(&mut a, FICHIERS);
        let chemin = if !matches!(sorte, "copier" | "deplacer") && !t.contains("{D}") && a.borne(3) == 0 { format!("{}/{f}", un(&mut a, DOSSIERS)) } else { f.to_string() };
        let demande = t.replace("{F}", &chemin).replace("{D}", un(&mut a, DOSSIERS)).replace("{C}", &format!("\"{}\"", un(&mut a, TEXTES)));
        let Some(cases) = lire_cases(&demande) else { continue };
        let mut parts = decouper(&cases.texte);
        if parts.len() != 1 {
            continue;
        }
        let morceau = parts.remove(0);
        let b = if ordre { but(u, &cases, &[intention(sorte, !cases.dossiers.is_empty())]) } else { vec![] };
        let cands = candidats(u, &cases);
        // Un ordre dont le but n'est pas lisible (dossier pas reconnu…) ne s'apprend pas.
        if ordre && (b.is_empty() || !cands.contains(&b)) {
            continue;
        }
        v.push((morceau, b, cands));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordres_et_refus_sont_bien_etiquetes() {
        let (u, _) = pioupiou_jepa::jepa_action::installe().expect("JEPA action");
        let l = inventer(u, 4000, 1);
        assert_eq!(l.len(), 4000);
        for (t, b, c) in &l {
            assert!(c.contains(b) || b.is_empty(), "but hors des candidats : {t}");
            // Une négation ou une question d'utilité n'est jamais un ordre.
            for refus in ["ne pas", "ne plus", "doit-on", "faudrait-il", "do we need", "not ", "n't ", "que je", "demain", "tomorrow"] {
                assert!(b.is_empty() || !t.contains(refus), "ordre à tort : {t}");
            }
        }
        // Un même texte n'est jamais un ordre et un refus.
        let mut vus = std::collections::HashMap::new();
        for (t, b, _) in &l {
            assert_eq!(*vus.entry(t.clone()).or_insert(b.is_empty()), b.is_empty(), "contradiction : {t}");
        }
        assert!(l.iter().filter(|x| !x.1.is_empty()).count() > 1500);
    }

    #[test]
    fn les_formes_des_verbes() {
        let v = VERBES.iter().find(|v| v.1 == "créer").unwrap();
        assert_eq!(remplir("j'aimerais que tu {T}", v, "un dossier x"), "j'aimerais que tu crées un dossier x");
        assert_eq!(remplir("{M}", v, "un dossier x"), "créez un dossier x");
        let e = VERBES.iter().find(|v| v.1 == "effacer").unwrap();
        assert_eq!(remplir("merci de {I}", e, "a.txt"), "merci d'effacer a.txt");
    }
}
