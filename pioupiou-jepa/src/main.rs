// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Pioupiou JEPA 1.8 en ligne de commande, sur ce Mac ou ce PC (processeur seul, rien en ligne).
//!
//!   cargo run --release -- "Écris un courriel à M. Martin pour décaler notre rendez-vous à jeudi."
//!   cargo run --release -- --verifier      (vérifie chaque fichier de poids et le chargement)
//!
//! Poids : le GGUF à côté des sources (`../pioupiou-jepa-1.8*.gguf`) ou `PIOUPIOU_GGUF`.

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None | Some("-h" | "--aide" | "--help") => {
            eprintln!("{}\n\nUsage : pioupiou-jepa \"votre demande\"   ou   pioupiou-jepa --verifier", pioupiou_jepa::NOM_MODELE);
            ExitCode::from(2)
        }
        Some("--verifier") => match pioupiou_jepa::verifier_poids() {
            Ok(r) => {
                print!("{r}");
                ExitCode::SUCCESS
            }
            Err(r) => {
                eprint!("{r}");
                ExitCode::FAILURE
            }
        },
        Some(_) => {
            let demande = args.join(" ");
            pioupiou_jepa::PHRASES_ENTIERES.store(true, std::sync::atomic::Ordering::Relaxed);
            let d = pioupiou_jepa::dossier_poids();
            let lire = |r: &str| std::fs::read(d.join(r)).map_err(|e| format!("{r} : {e}"));
            let charge = (|| -> Result<_, String> {
                let (aig, jepa, sens) = (lire("poids/aiguilleur.bin")?, lire("poids/jepa.bin")?, lire("poids-preentraines/leger/encodeur.bin")?);
                let _ = pioupiou_jepa::modele::installer_sens(&sens);
                pioupiou_jepa::figes::assistant_avec_sens(&aig, &jepa, Some(pioupiou_jepa::figes::APPRIS), Some(&sens))
            })();
            match charge {
                Ok(a) => {
                    match a.repondre(&demande) {
                        Some(r) => println!("{}", r.texte),
                        None => println!("(pas de réponse)"),
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("✖ chargement de Pioupiou : {e}");
                    ExitCode::FAILURE
                }
            }
        }
    }
}
