# Essais réseau : prouver que rien ne fuit

Ces essais coupent le réseau, changent le DNS et créent des cartes : `tester.ps1` et la CI les sautent
(`#[ignore]`). Ils se jouent dans Windows Sandbox, jamais sur ton PC : chacun vérifie le nom du compte
(`WDAGUtilityAccount`) et refuse de démarrer ailleurs.

## Préparer

1. Compile l'exe des tests, puis copie-le dans un dossier de `.work\` avec ton script d'essai et les deux fichiers que
   `.\build.ps1` pose à côté de l'exe, `unbound.exe` et `wireguard.dll` :

   ```powershell
   cargo test -p aria-appli --no-run --locked
   ```

   La commande affiche le chemin de l'exe (`target\debug\deps\aria_appli-….exe`).
2. Écris un `.wsb` qui monte ce dossier en lecture seule, un dossier de résultats en écriture, et lance ton script par
   `<LogonCommand>`. Garde le réseau (`<Networking>Enable</Networking>`) : sans lui, une sortie bloquée ne prouve rien.
3. Dans le script, copie les fichiers dans un dossier de `C:\Program Files`, puis indique où ils sont :

   ```powershell
   $env:ARIA_PILOTE = 'C:\Program Files\Aria-Essai-Shield\wireguard.dll'
   $env:ARIA_UNBOUND = 'C:\Program Files\Aria-Essai-Shield\unbound.exe'
   $env:ARIA_PRET = 'C:\Users\Public\pret.txt'
   ```

   Écris aussi l'adresse IPv4 de la carte réseau du bac dans `C:\Users\Public\physique.txt` : la sonde part de là, hors
   du tunnel.

4. Un essai se lance seul, par son nom complet :

   ```powershell
   & $exe --ignored --exact protection::essais::la_protection_s_ouvre_bascule_revient_et_se_retire --nocapture
   ```

## Scénarios

Avant tout, joue `coupe_circuit::essais::sonde_reseau` **sans protection** : elle
écrit son résultat dans `C:\Users\Public\sonde.txt`, et doit dire `ouvert`. Une sonde qui échoue déjà
ne prouve pas que le kill switch bloque.

| Scénario | Essais | Ce qui doit se voir |
| --- | --- | --- |
| Protection de bout en bout | `protection::essais::la_protection_s_ouvre_bascule_revient_et_se_retire` | changement de serveur sans trou, puis aucune carte « Aria » |
| Kill switch, sans tunnel qui réponde | `coupe_circuit::essais::tient_le_kill_switch_jusqu_a_sa_mort` | la sonde, lancée sans droits, échoue ; `pktmon` ne voit aucune trame vers une destination inattendue |
| Plantage d'Aria | tue le processus de l'essai précédent | le réseau et les cartes reviennent |
| Verrou au démarrage | `coupe_circuit::verrou::tests::pose_le_verrou_et_le_laisse` | le processus est fini et rien ne sort |
| Retour à la normale | l'exe de l'appli avec `--deverrouiller` | le message le dit, le réseau revient |
| Exe livrable, mode Discret | `protection::essais::tient_deux_serveurs_locaux` tient deux serveurs WireGuard ; l'appli s'y connecte (`127.0.0.1:51821` et `:51822`) | une connexion directe échoue, y compris pendant le changement de serveur |

La sonde se lance **sans droits** (`runas /trustlevel:0x20000`) : le kill switch laisse exprès sortir l'exe élevé
d'Aria, qui doit joindre le serveur VPN.

## Ce que le bac ne prouve pas

- **« Windows passe par Aria »** : dans le bac, Windows n'interroge pas un résolveur posé sur `127.0.0.1`. Le blocage s'y
  juge en interrogeant `127.0.0.1` directement ; le reste se vérifie sur un vrai PC.
- **Le redémarrage avec le verrou** : le bac s'efface à l'extinction.
- **Un vrai serveur VPN** : aucune sortie réelle n'est observée de l'autre côté du tunnel.

Ces trois points restent dans la recette de la [fiche](FICHE.md), marqués « toi ».
