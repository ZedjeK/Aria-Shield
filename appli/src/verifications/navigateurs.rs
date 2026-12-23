//! Le « DNS sécurisé » des navigateurs, lu sans rien changer : forcé, il contourne le résolveur d'Aria.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

/// Un fichier de réglages de navigateur au-delà de cette taille n'est pas lu.
const TAILLE_MAX: u64 = 16 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Navigateur {
    pub nom: String,
    pub mode: String,
    /// Vrai quand le navigateur ignore le DNS de Windows.
    pub contourne: bool,
    /// Réglage imposé par une stratégie.
    pub impose: bool,
}

fn navigateur(nom: &str, (mode, contourne): (&str, bool), impose: bool) -> Navigateur {
    Navigateur {
        nom: nom.to_owned(),
        mode: mode.to_owned(),
        contourne,
        impose,
    }
}

fn lire(chemin: &Path) -> Option<String> {
    let mut texte = String::new();
    File::open(chemin)
        .ok()?
        .take(TAILLE_MAX)
        .read_to_string(&mut texte)
        .ok()?;
    Some(texte)
}

fn decrire_chromium(mode: &str) -> (&'static str, bool) {
    match mode {
        "secure" => ("DNS sécurisé forcé : contourne Aria", true),
        "off" => ("DNS sécurisé désactivé : suit Windows", false),
        _ => ("Automatique : suit Windows", false),
    }
}

/// Le mode choisi dans `Local State` ; « automatique » sans réglage.
fn mode_chromium(texte: &str) -> String {
    serde_json::from_str::<Value>(texte)
        .ok()
        .and_then(|v| v.get("dns_over_https")?.get("mode")?.as_str().map(str::to_owned))
        .unwrap_or_else(|| "automatic".to_owned())
}

/// La valeur d'une ligne `user_pref("cle", N);`.
fn preference(texte: &str, cle: &str) -> Option<u32> {
    let debut = format!("user_pref(\"{cle}\",");
    texte.lines().find_map(|l| {
        l.trim()
            .strip_prefix(&debut)?
            .trim()
            .strip_suffix(");")?
            .trim()
            .parse()
            .ok()
    })
}

/// Le réglage de Firefox : le choix de l'utilisateur prime sur le déploiement automatique.
fn mode_firefox(texte: &str) -> u32 {
    preference(texte, "network.trr.mode")
        .or_else(|| preference(texte, "doh-rollout.mode"))
        .unwrap_or(0)
}

fn decrire_firefox(mode: u32) -> (&'static str, bool) {
    match mode {
        2 => ("DNS via HTTPS en priorité : contourne Aria", true),
        3 => ("DNS via HTTPS uniquement : contourne Aria", true),
        5 => ("DNS via HTTPS désactivé : suit Windows", false),
        _ => ("Par défaut : suit Windows", false),
    }
}

/// Une valeur de stratégie, d'abord pour le PC, puis pour le compte.
fn strategie<T: winreg::types::FromRegValue>(cle: &str, valeur: &str) -> Option<T> {
    [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER]
        .into_iter()
        .find_map(|racine| {
            RegKey::predef(racine)
                .open_subkey(format!(r"SOFTWARE\Policies\{cle}"))
                .ok()?
                .get_value(valeur)
                .ok()
        })
}

fn dossier(variable: &str) -> Option<PathBuf> {
    std::env::var_os(variable).map(PathBuf::from)
}

fn chromiums() -> Vec<Navigateur> {
    let liste = [
        (
            "Google Chrome",
            "LOCALAPPDATA",
            r"Google\Chrome\User Data",
            Some(r"Google\Chrome"),
        ),
        (
            "Microsoft Edge",
            "LOCALAPPDATA",
            r"Microsoft\Edge\User Data",
            Some(r"Microsoft\Edge"),
        ),
        (
            "Brave",
            "LOCALAPPDATA",
            r"BraveSoftware\Brave-Browser\User Data",
            Some(r"BraveSoftware\Brave"),
        ),
        ("Vivaldi", "LOCALAPPDATA", r"Vivaldi\User Data", None),
        ("Opera", "APPDATA", r"Opera Software\Opera Stable", None),
        ("Opera GX", "APPDATA", r"Opera Software\Opera GX Stable", None),
    ];
    liste
        .into_iter()
        .filter_map(|(nom, variable, chemin, cle)| {
            let texte = lire(&dossier(variable)?.join(chemin).join("Local State"))?;
            let impose: Option<String> = cle.and_then(|c| strategie(c, "DnsOverHttpsMode"));
            let mode = impose.clone().unwrap_or_else(|| mode_chromium(&texte));
            Some(navigateur(nom, decrire_chromium(&mode), impose.is_some()))
        })
        .collect()
}

fn firefox() -> Option<Navigateur> {
    let profils = dossier("APPDATA")?.join(r"Mozilla\Firefox\Profiles");
    let modes: Vec<u32> = std::fs::read_dir(profils)
        .ok()?
        .filter_map(|p| lire(&p.ok()?.path().join("prefs.js")))
        .map(|texte| mode_firefox(&texte))
        .collect();
    if modes.is_empty() {
        return None;
    }
    let impose: Option<u32> = strategie(r"Mozilla\Firefox\DNSOverHTTPS", "Enabled");
    let description = match impose {
        Some(0) => ("DNS via HTTPS désactivé par stratégie : suit Windows", false),
        Some(_) => ("DNS via HTTPS imposé par stratégie : contourne Aria", true),
        // Le pire des profils l'emporte : un seul suffit à contourner.
        None => decrire_firefox(modes.into_iter().find(|m| matches!(m, 2 | 3)).unwrap_or(0)),
    };
    Some(navigateur("Firefox", description, impose.is_some()))
}

/// Les navigateurs trouvés sur ce compte.
#[must_use]
pub fn detecter() -> Vec<Navigateur> {
    let mut trouves = chromiums();
    trouves.extend(firefox());
    trouves
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_mode_de_chromium_se_lit_dans_local_state() {
        assert_eq!(mode_chromium(r#"{"dns_over_https":{"mode":"secure"}}"#), "secure");
        assert_eq!(mode_chromium("{}"), "automatic");
        assert_eq!(mode_chromium("illisible"), "automatic");
        assert!(decrire_chromium("secure").1 && !decrire_chromium("off").1);
    }

    #[test]
    fn firefox_prefere_le_choix_de_l_utilisateur() {
        let rollout = "user_pref(\"doh-rollout.mode\", 2);\n";
        assert_eq!(mode_firefox(rollout), 2);
        let choix = format!("{rollout}user_pref(\"network.trr.mode\", 5);\n");
        assert_eq!(mode_firefox(&choix), 5);
        assert_eq!(mode_firefox("user_pref(\"autre\", 3);"), 0);
        assert!(decrire_firefox(3).1 && !decrire_firefox(0).1);
    }
}
