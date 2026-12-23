//! Les commandes de l'appli que l'interface peut appeler, en plus de celles du socle. Chacune doit aussi figurer
//! dans build.rs et dans capabilities\principale.json, sinon l'interface ne peut pas l'appeler.
//!
//! Les erreurs remontent en texte français : l'interface les montre telles quelles. Jamais de secret dedans.

use std::path::PathBuf;

use aria_coeur::Reglages;
use aria_coeur::fenetre::{Etat, droits, fichiers, icone};
use aria_coeur::journal;
use aria_coeur::secrets::{Coffre, Dpapi};
use serde::Serialize;
use serde_json::{Value, json};
use tauri::{AppHandle, Manager, State};

use crate::bascule::{self, Systeme};
use crate::blocage;
use crate::profils::{self, conf, saisie};
use crate::protection::demande::Blocage;
use crate::reprise::{self, Protection};
use crate::resolveur::dossier;
use crate::suivi::{self, Suivi};
use crate::tor::{self, Tor};
use crate::verifications::{self, navigateurs};
use crate::{ancienne, protection};

/// Le nombre de fichiers `.conf` au plus pour un import.
const FICHIERS_MAX: usize = 40;

/// Reste-t-il de la 0.12 quelque chose à retirer hors du dossier de données ? Lecture seule.
#[tauri::command]
pub fn etat_ancienne_version() -> bool {
    ancienne::presente()
}

/// Retire ce que la 0.12 a laissé hors du dossier de données : sa tâche de démarrage, sa copie et son dossier système
/// (processus élevé, accord de Windows), puis ses clés de notification. Rend une ligne par retrait.
// Sur un fil à part : la fenêtre ne fige pas pendant que Windows demande l'accord.
#[tauri::command(async)]
pub fn retirer_ancienne_version(app: AppHandle, etat: State<'_, Etat>) -> Result<Vec<String>, String> {
    let mut faits: Vec<String> = Vec::new();
    if ancienne::copie_installee() || ancienne::dossier_systeme_present() {
        let reponse = droits::demander_eleve(&app, ancienne::OPERATION, Value::Null)?;
        faits = serde_json::from_value(reponse)
            .map_err(|_| "réponse illisible du processus élevé : relance l'appli".to_owned())?;
    }
    if ancienne::retirer_notifications()
        .map_err(|e| format!("les clés de notification de la 0.12 restent : {e}"))?
    {
        faits.push("clés de notification de la 0.12 retirées".to_owned());
    }
    for fait in &faits {
        journal::consigner(&etat.dossier, "ancienne version", fait);
    }
    Ok(faits)
}

/// Les champs refusés (aucun quand le profil est enregistré) et le carnet tel qu'il est.
#[derive(Serialize)]
pub struct Enregistrement {
    erreurs: saisie::Erreurs,
    profils: Vec<profils::Vue>,
}

/// Le sort d'un fichier importé.
#[derive(Serialize)]
pub struct Importe {
    fichier: String,
    reussi: bool,
    /// La raison du refus, vide quand le profil est ajouté.
    message: String,
    notes: Vec<String>,
}

#[derive(Serialize)]
pub struct Import {
    fichiers: Vec<Importe>,
    profils: Vec<profils::Vue>,
}

fn coffre(etat: &Etat) -> Coffre<'static, Dpapi> {
    Coffre::du_dossier(&etat.dossier, &Dpapi)
}

fn carnet(etat: &Etat) -> Vec<profils::Vue> {
    profils::lister(&etat.dossier, &coffre(etat))
}

// Les commandes des profils tournent toutes sur le fil de la fenêtre : elles se suivent, et aucune n'écrit par-dessus
// une autre ni par-dessus les Paramètres.

/// Les profils VPN, sans aucune clé.
#[tauri::command]
pub fn lire_profils(etat: State<'_, Etat>) -> Vec<profils::Vue> {
    carnet(&etat)
}

/// Ajoute un profil (`id` absent) ou le remplace.
#[tauri::command]
pub fn enregistrer_profil(
    etat: State<'_, Etat>,
    id: Option<String>,
    saisie: saisie::Saisie,
) -> Result<Enregistrement, String> {
    let erreurs = profils::enregistrer(&etat.dossier, &coffre(&etat), id.as_deref(), &saisie)?;
    if erreurs.is_empty() {
        let geste = if id.is_some() { "modifié" } else { "ajouté" };
        journal::consigner(&etat.dossier, "vpn", &format!("profil {geste}"));
    }
    Ok(Enregistrement {
        erreurs,
        profils: carnet(&etat),
    })
}

/// Importe des fichiers `.conf` que l'utilisateur a choisis ; chacun devient un profil.
#[tauri::command]
pub fn importer_profils(
    app: AppHandle,
    etat: State<'_, Etat>,
    chemins: Vec<PathBuf>,
) -> Result<Import, String> {
    if chemins.len() > FICHIERS_MAX {
        return Err(format!("{FICHIERS_MAX} fichiers au plus à la fois"));
    }
    let importes: Vec<Importe> = chemins
        .iter()
        .map(|chemin| {
            let nom = conf::nom_du_fichier(chemin);
            let resultat = if fichiers::accorde(&app, chemin) {
                conf::lire_fichier(chemin)
                    .map_err(str::to_owned)
                    .and_then(|texte| profils::importer(&etat.dossier, &coffre(&etat), &nom, &texte))
            } else {
                Err("fichier non choisi par toi".to_owned())
            };
            let reussi = resultat.is_ok();
            let (message, notes) = match resultat {
                Ok(notes) => (String::new(), notes),
                Err(message) => (message, Vec::new()),
            };
            Importe {
                fichier: nom,
                reussi,
                message,
                notes,
            }
        })
        .collect();
    let ajoutes = importes.iter().filter(|i| i.reussi).count();
    let bilan = format!(
        "import : {ajoutes} ajouté(s), {} refusé(s)",
        importes.len() - ajoutes
    );
    journal::consigner(&etat.dossier, "vpn", &bilan);
    Ok(Import {
        fichiers: importes,
        profils: carnet(&etat),
    })
}

/// Retire un profil et ses clés.
#[tauri::command]
pub fn supprimer_profil(etat: State<'_, Etat>, id: String) -> Result<Vec<profils::Vue>, String> {
    profils::supprimer(&etat.dossier, &coffre(&etat), &id)?;
    journal::consigner(&etat.dossier, "vpn", "profil supprimé");
    Ok(carnet(&etat))
}

/// Choisit le profil que la protection utilisera.
#[tauri::command]
pub fn choisir_profil(etat: State<'_, Etat>, id: String) -> Result<Vec<profils::Vue>, String> {
    profils::choisir(&etat.dossier, &id)?;
    journal::consigner(&etat.dossier, "vpn", "profil actif changé");
    Ok(carnet(&etat))
}

// La protection vit dans le processus élevé. Ces commandes tournent sur un fil à part : la fenêtre ne fige pas
// pendant l'accord de Windows ou l'attente du serveur. Aucune n'écrit dans les réglages.

fn blocage_voulu(etat: &Etat) -> Blocage {
    let lus = reprise::lire(&etat.dossier);
    Blocage {
        actif: lus.blocage_pubs,
        liste: lus.liste_blocage,
        exceptions: lus.exceptions,
    }
}

/// Retient ce que l'utilisateur a demandé : une protection qui tombe ensuite se signale.
fn attendre(app: &AppHandle, oui: bool) {
    if let Some(suivi) = app.try_state::<Suivi>() {
        suivi.attendre(oui);
    }
}

fn en_json(valeur: impl Serialize) -> Result<Value, String> {
    serde_json::to_value(valeur).map_err(|_| "demande illisible".to_owned())
}

fn demander(app: &AppHandle, operation: &str, demande: Value) -> Result<Value, String> {
    droits::demander_eleve(app, operation, demande)
}

/// Le profil `id`, ou l'actif, tel que le processus élevé le reçoit.
fn profil_demande(etat: &Etat, id: Option<&str>) -> Result<Value, String> {
    en_json(profils::pour_le_tunnel(&etat.dossier, &coffre(etat), id)?)
}

/// Le verrou est-il à poser ? Seulement si l'appli revient d'elle-même au démarrage et remonte la protection : sinon le
/// PC redémarrerait sans Internet, avec personne pour le rouvrir.
fn verrou_a_poser(lus: &reprise::ReglagesShield, demarre_avec_windows: bool) -> bool {
    lus.verrou_demarrage && lus.reprise && demarre_avec_windows
}

/// Démarre le résolveur, bascule le DNS, ouvre le tunnel du profil actif et pose le kill switch.
#[tauri::command(async)]
pub fn proteger(app: AppHandle) -> Result<(), String> {
    let etat = app.state::<Etat>();
    let demande = json!({
        "profil": profil_demande(&etat, None)?,
        "blocage": en_json(blocage_voulu(&etat))?,
        "verrou": verrou_a_poser(&reprise::lire(&etat.dossier), aria_coeur::demarrage::windows::est_inscrit()),
    });
    demander(&app, protection::ACTIVER, demande)?;
    attendre(&app, true);
    Ok(())
}

/// Retire tout et rend à Windows son DNS.
#[tauri::command(async)]
pub fn deproteger(app: AppHandle) -> Result<(), String> {
    attendre(&app, false);
    demander(&app, protection::ARRETER, Value::Null).map(drop)
}

/// Passe la protection ouverte sur le profil `id` ; au refus, le profil d'avant reste.
#[tauri::command(async)]
pub fn basculer_profil(app: AppHandle, etat: State<'_, Etat>, id: String) -> Result<(), String> {
    demander(&app, protection::BASCULER, profil_demande(&etat, Some(&id))?).map(drop)
}

/// Essaie le serveur du profil `id` pendant dix secondes, sans route ni kill switch.
#[tauri::command(async)]
pub fn tester_profil(app: AppHandle, etat: State<'_, Etat>, id: String) -> Result<(), String> {
    demander(&app, protection::TESTER, profil_demande(&etat, Some(&id))?).map(drop)
}

#[tauri::command(async)]
pub fn demarrer_resolveur(app: AppHandle, etat: State<'_, Etat>) -> Result<(), String> {
    demander(
        &app,
        protection::DEMARRER_RESOLVEUR,
        en_json(blocage_voulu(&etat))?,
    )?;
    attendre(&app, true);
    Ok(())
}

#[tauri::command(async)]
pub fn arreter_resolveur(app: AppHandle) -> Result<(), String> {
    attendre(&app, false);
    demander(&app, protection::ARRETER_RESOLVEUR, Value::Null).map(drop)
}

/// Applique les réglages enregistrés du blocage ; `forcer` retélécharge la liste.
#[tauri::command(async)]
pub fn appliquer_blocage(app: AppHandle, etat: State<'_, Etat>, forcer: bool) -> Result<(), String> {
    let demande = json!({ "blocage": en_json(blocage_voulu(&etat))?, "forcer": forcer });
    demander(&app, protection::REGLER_BLOCAGE, demande).map(drop)
}

/// Coupe le blocage `minutes` minutes ; zéro le reprend.
#[tauri::command(async)]
pub fn suspendre_blocage(app: AppHandle, minutes: u32) -> Result<(), String> {
    demander(&app, protection::SUSPENDRE_BLOCAGE, json!({ "minutes": minutes })).map(drop)
}

#[tauri::command(async)]
pub fn tester_resolveur(app: AppHandle) -> Result<Value, String> {
    demander(&app, protection::TESTER_RESOLVEUR, Value::Null)
}

/// Ce que le processus élevé dit de la protection ; `eleve` est faux quand il n'est pas lancé : rien n'est posé.
#[tauri::command(async)]
pub fn etat_protection(app: AppHandle) -> Value {
    let etat = match droits::interroger_eleve(&app, protection::LIRE_ETAT, Value::Null) {
        Ok(mut etat) => {
            etat["eleve"] = json!(true);
            etat
        }
        Err(_) => json!({ "actif": false, "resolveur": false, "eleve": false }),
    };
    suivi::noter(&app, &etat);
    etat
}

/// Une carte réseau et vers qui va son DNS.
#[derive(Serialize)]
pub struct CarteReseau {
    nom: String,
    serveurs: Vec<String>,
    /// Elle n'interroge que le résolveur local.
    aria: bool,
}

#[tauri::command(async)]
pub fn cartes_reseau() -> Result<Vec<CarteReseau>, String> {
    Ok(bascule::windows::Windows
        .cartes()?
        .into_iter()
        .map(|c| CarteReseau {
            aria: c.sur_la_boucle(true),
            nom: c.nom,
            serveurs: c.serveurs,
        })
        .collect())
}

#[tauri::command(async)]
pub fn mesurer_ip() -> verifications::Adresses {
    verifications::mesurer()
}

#[tauri::command(async)]
pub fn lire_navigateurs() -> Vec<navigateurs::Navigateur> {
    navigateurs::detecter()
}

// Les réglages s'écrivent sur le fil de la fenêtre, comme ceux des profils : une écriture à la fois.

/// Les réglages propres de l'appli : blocage, reprise au lancement.
#[tauri::command]
pub fn lire_reglages_shield(etat: State<'_, Etat>) -> reprise::ReglagesShield {
    reprise::lire(&etat.dossier)
}

/// Enregistre le blocage ; les exceptions sont mises en forme, les fausses refusées.
#[tauri::command]
pub fn enregistrer_blocage(
    etat: State<'_, Etat>,
    actif: bool,
    liste: blocage::Liste,
    exceptions: Vec<String>,
) -> Result<reprise::ReglagesShield, String> {
    if exceptions.len() > blocage::EXCEPTIONS_MAX {
        return Err(format!("{} exceptions au plus", blocage::EXCEPTIONS_MAX));
    }
    if exceptions.iter().any(|e| blocage::domaine(e).is_none()) {
        return Err("ce n'est pas un nom de domaine (exemple : suivi.exemple.fr)".to_owned());
    }
    reprise::modifier(&etat.dossier, |r| {
        r.blocage_pubs = actif;
        r.liste_blocage = liste;
        r.exceptions = blocage::exceptions(&exceptions).into_iter().collect();
    })
}

/// Note la protection en place, pour la reprendre au prochain lancement.
#[tauri::command]
pub fn retenir_protection(etat: State<'_, Etat>, derniere: Protection) -> Result<(), String> {
    reprise::modifier(&etat.dossier, |r| r.derniere = derniere).map(drop)
}

/// Enregistre le réglage du verrou au démarrage. Le poser demande que rien ne laisse le PC coupé au redémarrage :
/// démarrage avec Windows, reprise de la protection, et un profil actif dont le serveur est une adresse.
#[tauri::command]
pub fn enregistrer_verrou(etat: State<'_, Etat>, oui: bool) -> Result<reprise::ReglagesShield, String> {
    if oui {
        if !aria_coeur::demarrage::windows::est_inscrit() {
            return Err(
                "coche d'abord « Démarrer avec Windows » : le verrou tient dès le démarrage".to_owned(),
            );
        }
        if !reprise::lire(&etat.dossier).reprise {
            return Err(
                "coche d'abord la reprise de la protection : sans elle, Internet resterait coupé".to_owned(),
            );
        }
        let profil = profils::pour_le_tunnel(&etat.dossier, &coffre(&etat), None)?;
        if profil.serveur.parse::<std::net::SocketAddr>().is_err() {
            return Err("le serveur de ton profil actif doit être une adresse IP, pas un nom".to_owned());
        }
    }
    reprise::modifier(&etat.dossier, |r| r.verrou_demarrage = oui)
}

/// Pose ou retire le verrou selon le réglage enregistré.
#[tauri::command(async)]
pub fn appliquer_verrou(app: AppHandle, etat: State<'_, Etat>) -> Result<(), String> {
    let oui = verrou_a_poser(
        &reprise::lire(&etat.dossier),
        aria_coeur::demarrage::windows::est_inscrit(),
    );
    demander(&app, protection::REGLER_VERROU, Value::Bool(oui)).map(drop)
}

/// Ce que la désinstallation dit quand le DNS d'origine n'est pas revenu : la photo part avec le programme, il ne reste
/// que ce message pour savoir quoi faire.
fn dns_a_remettre(raison: &str) -> String {
    format!(
        "{raison}. Avant de fermer l'appli, réessaie « Désinstaller » ; sinon, remets le DNS de tes cartes réseau sur \
         « Automatique » dans les paramètres réseau de Windows, sans quoi Internet peut rester coupé"
    )
}

/// À la désinstallation, avant que le programme et son dossier `resolveur` ne partent : coupe la protection, retire le
/// verrou et rend à Windows son DNS, y compris après un arrêt brutal. Un résolveur jamais démarré n'a rien laissé :
/// Windows ne demande alors aucun accord.
pub fn retirer_la_protection(app: &AppHandle) -> Result<String, String> {
    if !dossier::deja_servi() {
        return Ok("rien à retirer".to_owned());
    }
    attendre(app, false);
    demander(app, protection::ARRETER, Value::Null)
        .map(|_| "coupée, DNS d'origine en place".to_owned())
        .map_err(|e| dns_a_remettre(&e))
}

/// Une ligne « Agir » du menu de l'icône, faite sans ouvrir la fenêtre. Un échec se dit par une notification.
pub fn geste_du_menu(app: &AppHandle, id: &str) {
    let resultat = match id {
        suivi::MENU_ACTIVER => proteger(app.clone()),
        suivi::MENU_DESACTIVER => deproteger(app.clone()),
        suivi::MENU_PAUSE => suspendre_blocage(app.clone(), 10),
        _ => return,
    };
    if let Err(e) = resultat {
        let _ = aria_coeur::fenetre::notifications::notifier(app, "Aria Shield", &e);
    }
}

// Tor Browser vit dans le dossier de données et tourne sans droits. Un seul remplacement à la fois.

/// Le verrou des installations de Tor Browser, posé sur l'appli.
#[derive(Default)]
pub struct TorOccupe(pub std::sync::Mutex<()>);

fn tor_de(etat: &Etat) -> Tor {
    Tor::new(etat.dossier.racine())
}

/// Fait `geste` si aucune installation de Tor Browser n'est déjà en cours.
fn remplacer_tor<T>(app: &AppHandle, geste: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    let occupe = app
        .try_state::<TorOccupe>()
        .ok_or_else(|| "l'appli n'est pas prête".to_owned())?;
    let _verrou = occupe
        .0
        .try_lock()
        .map_err(|_| "une installation de Tor Browser est déjà en cours".to_owned())?;
    geste()
}

#[tauri::command(async)]
pub fn etat_tor(etat: State<'_, Etat>) -> tor::Etat {
    tor_de(&etat).etat()
}

/// Installe le Tor Browser livré avec l'appli.
#[tauri::command(async)]
pub fn installer_tor(app: AppHandle, etat: State<'_, Etat>) -> Result<(), String> {
    let programme = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(std::path::Path::to_path_buf))
        .ok_or_else(|| "dossier de l'appli introuvable".to_owned())?;
    let fait = remplacer_tor(&app, || tor_de(&etat).installer_livree(&programme));
    let bilan = fait
        .as_ref()
        .map_or_else(|e| format!("pas installé : {e}"), |()| "installé".to_owned());
    journal::consigner(&etat.dossier, "tor", &bilan);
    fait
}

/// La version plus récente que celle installée (ou livrée), s'il y en a une.
#[derive(Serialize)]
pub struct TorDisponible {
    version: String,
}

/// Cherche une version plus récente de Tor Browser. Au lancement, seulement si la recherche de mises à jour est
/// activée dans les Paramètres.
#[tauri::command(async)]
pub fn verifier_tor(
    app: AppHandle,
    etat: State<'_, Etat>,
    au_lancement: bool,
) -> Result<Option<TorDisponible>, String> {
    if au_lancement && !Reglages::charger(&etat.dossier).chercher_mises_a_jour {
        return Ok(None);
    }
    let vue = tor_de(&etat).etat();
    let actuelle = vue.installee.unwrap_or(vue.livree);
    let parution = tor::derniere();
    if let Err(e) = &parution {
        journal::consigner(&etat.dossier, "tor", &format!("recherche impossible : {e}"));
    }
    let parution = parution?;
    let nouvelle = tor::plus_recente(&parution.version, &actuelle).then_some(parution.version);
    // La pastille bleue de l'icône : une information, pas une alerte.
    let information = nouvelle.as_ref().map(|v| format!("Tor Browser {v} disponible"));
    icone::changer(&app, |montre| montre.information = information);
    Ok(nouvelle.map(|version| TorDisponible { version }))
}

/// Télécharge la dernière version, vérifie sa signature et l'installe, en gardant le profil.
#[tauri::command(async)]
pub fn mettre_a_jour_tor(app: AppHandle, etat: State<'_, Etat>) -> Result<(), String> {
    let fait = remplacer_tor(&app, || {
        let parution = tor::derniere()?;
        tor_de(&etat)
            .mettre_a_jour(&parution, &etat.dossier.cache().join("tor"))
            .map(|()| parution.version)
    });
    if fait.is_ok() {
        icone::changer(&app, |montre| montre.information = None);
    }
    let bilan = fait.as_ref().map_or_else(
        |e| format!("pas mis à jour : {e}"),
        |v| format!("mis à jour en {v}"),
    );
    journal::consigner(&etat.dossier, "tor", &bilan);
    fait.map(drop)
}

#[tauri::command(async)]
pub fn lancer_tor(etat: State<'_, Etat>) -> Result<(), String> {
    tor_de(&etat).lancer()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_verrou_demande_que_l_appli_revienne_au_demarrage() {
        let lus = reprise::ReglagesShield {
            verrou_demarrage: true,
            ..Default::default()
        };
        assert!(verrou_a_poser(&lus, true));
        assert!(!verrou_a_poser(&lus, false));
        let sans_reprise = reprise::ReglagesShield {
            reprise: false,
            ..lus
        };
        assert!(!verrou_a_poser(&sans_reprise, true));
        assert!(!verrou_a_poser(&reprise::ReglagesShield::default(), true));
    }

    #[test]
    fn un_dns_pas_rendu_dit_la_carte_et_quoi_faire() {
        let texte = dns_a_remettre("le DNS d'origine n'est pas revenu sur : Wi-Fi");
        assert!(texte.starts_with("le DNS d'origine n'est pas revenu sur : Wi-Fi. "));
        assert!(texte.contains("« Automatique »") && !texte.contains("  "));
    }
}
