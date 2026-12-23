# Fiche projet : Aria Shield

Ce que cette appli a de propre. À relire avant toute modification, et à tenir à
jour quand l'appli change.

La fiche décrit l'appli telle qu'elle sera sur le socle (1.0.0, en cours). La 0.12.1, écrite en Go, reste décrite par
la fiche du tag `v0.12.1`.

| | |
| --- | --- |
| Nom | Aria Shield (dépôt et exe : `Aria-Shield`) |
| Promesse | Naviguer discrètement en un clic : un résolveur DNS à toi, un VPN avec kill switch et Tor Browser, dans une seule appli. |
| Topics GitHub | `vpn` `wireguard` `dns` `dnssec` `unbound` `tor` `kill-switch` `privacy` |
| Capture du README | la page « Accueil » en mode Discret, dans `docs/capture.png` ; données de démonstration : noms de profils inventés et adresses de documentation `203.0.113.x`, aucune vraie adresse |
| Symbole de la cartouche | un bouclier mi-parti (`docs/symbole.svg`) |
| Fond animé | motif « couloirs » : des paquets traversent la zone de gauche à droite vers deux sas, le résolveur puis le kill switch. Cyan et bleus : les connexions saines, qui passent. Rouges : ce qu'Aria arrête, au premier sas ou, après un ralentissement en quarantaine, au second. Le dessin suit l'état de la protection (deux sas, résolveur seul, aucun sas). Au hasard pour chaque paquet : couleur, vitesse, couloir et sas d'arrêt. Le même que celui de la 0.12. Par défaut de 5 à 12 au réglage, soit 11 à 26 paquets (un élément en vaut 2,2) |
| Stack | Rust, Tauri 2, Svelte 5 (TypeScript) ; pare-feu (WFP), WireGuardNT et cartes réseau par la crate `windows` |
| Socle | la version épinglée dans `appli/Cargo.toml` et `interface/package.json` |
| Modules en option | `droits` (avec `elevee_en_permanence`), `fichiers` (la fenêtre « Ouvrir » pour importer un `.conf`, aucun type de fichier associé) et `notifications` ; `fenetre` et `http` comme toute appli. Pas de `telechargement` : ni la liste de blocage ni Tor Browser ne publient à l'avance la taille et l'empreinte que ce module contrôle |
| Moteurs et modèles | Unbound 1.26.1, livré avec l'appli et lancé depuis `%ProgramFiles%\Aria-Shield` ; Tor Browser 16.0.4 au moins, livré avec l'appli puis mis à jour par elle, lancé sans droits. Aucun moteur du dossier commun, aucun modèle |
| Droits administrateur | en permanence : le DNS des cartes réseau, la carte WireGuard, les filtres du pare-feu et le port 53 les exigent. L'interface tourne sans droits ; le processus élevé ne fait que les opérations de la liste sous ce tableau |
| Démarrage automatique | oui, désactivé par défaut : l'interface par l'entrée `Run`, le processus élevé par une tâche planifiée |
| Installation | dans `%ProgramFiles%\Aria-Shield` (décision 0017), proposée au premier lancement ; la version précédente y est gardée |
| Port local (interface web) | aucun. Unbound écoute sur `127.0.0.1:53` et `[::1]:53`, jamais ailleurs |
| Données de l'utilisateur | `%USERPROFILE%\.Aria-Shield` : `reglages.json`, `journal.json`, `secrets\`, `sauvegardes\`, `cache\`, `TorBrowser\`. Secrètes : la clé privée et la clé partagée de chaque profil VPN, un fichier par secret (`vpn-<id>-cle`, `vpn-<id>-psk`). Le serveur d'un profil est lisible en clair dans `reglages.json`, et absent du diagnostic |
| Écritures hors du dossier de données | `%ProgramFiles%\Aria-Shield` (programme et Unbound) et son sous-dossier `resolveur`, réservé aux administrateurs (configuration, clé racine et journal d'Unbound, liste de blocage, photo du DNS d'origine), laissé par les mises à jour et retiré à la désinstallation ; démarrage automatique (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run` et tâche planifiée `Aria-Shield`) ; raccourci du Bureau, sur demande ; notifications (`HKCU\Software\Classes\AppUserModelId\Aria.Shield`) ; DNS des cartes réseau et valeur `DisableSmartNameResolution` (`HKLM\SOFTWARE\Policies\Microsoft\Windows NT\DNSClient`), rétablis à la désactivation ; carte réseau WireGuard « Aria » et son pilote, retirés à la fermeture ; filtres du pare-feu, le temps du mode Discret, et **persistants** avec le verrou au démarrage (désactivé par défaut), retirés à la désactivation, à « Quitter », par le bouton « Tout restaurer », par `Aria-Shield.exe --deverrouiller` et à la désinstallation |
| Données reprises d'une ancienne version | des versions 0.9 à 0.12, sur place dans `%USERPROFILE%\.Aria-Shield` : réglages, profils VPN (`vpn-profiles.bin`), Tor Browser. L'ancien dossier est d'abord copié dans `sauvegardes\`, sauf Tor Browser (`TorBrowser\`), laissé à sa place. Le DNS noté par une 0.12 arrêtée net (`dns-backup.json`) se rend par « Remettre mon DNS » ou « Tout restaurer », si son dossier est réservé aux administrateurs ; tant qu'il n'est pas rendu, le dossier système reste. Non repris : le verrou au démarrage, à cocher de nouveau après « Démarrer avec Windows ». Restes rangés avec accord : tâche `\Aria Shield\Démarrage`, `%ProgramFiles%\Aria Shield`, `%ProgramData%\AriaShield` (seulement si ses droits sont réservés aux administrateurs et qu'il ne garde aucune photo du DNS), clés de notification « Aria Shield », `aria.log`, `aria.log.1` et `webview\`. Le nombre de paquets du fond est converti (un élément pour 2,2). Rien d'avant la 0.9 |
| Connexions sortantes | `api.github.com` (nouvelle version, désactivable), puis `github.com` et son hôte de téléchargement (le zip, sur ton clic) ; `api.ipify.org` et `api6.ipify.org` (IP publique, à l'activation du mode Discret et sur la page « Tests ») ; `small.oisd.nl` et `big.oisd.nl` (liste de blocage, si activée : à l'activation puis chaque semaine) ; `aus1.torproject.org` (à chaque lancement, si la recherche de mises à jour est activée : nouvelle version de Tor Browser) ; `dist.torproject.org`, `archive.torproject.org` et `openpgpkey.torproject.org` (mise à jour de Tor Browser, sur ton clic) ; les serveurs racine et faisant autorité, port 53 (résolution d'Unbound, à travers le tunnel en mode Discret) ; le serveur WireGuard du profil choisi (UDP). Tor Browser, une fois lancé, utilise le réseau Tor |
| Composants tiers embarqués | Unbound 1.26.1 (NLnet Labs, `unbound.exe` à côté de l'exe), WireGuardNT 1.1 (WireGuard LLC, `wireguard.dll` à côté de l'exe), Tor Browser 16.0.4 (Tor Project, installeur à côté de l'exe), code dérivé de wireguard-windows (MIT) pour le kill switch et le pilote ; bibliothèques et polices du socle. Détail : `LICENCES-TIERS.txt` |
| Réussite de la v0.1 | pour la 1.0.0 : depuis une 0.12.1 installée, réglages et profils sont repris sans rien ressaisir ; un clic sur « Activer la protection » mène à la page « Tests » au vert (Windows passe par le résolveur, aucune fuite IPv4 ni IPv6, kill switch actif) ; sur une machine jetable, tunnel coupé de force, aucun paquet ne sort hors du tunnel |
| Prochaine version : objectif | 1.0.0 : Aria Shield sur le socle, avec les fonctions de la 0.12.1, une interface sans droits et les mises à jour intégrées |
| Non-objectifs | pas d'autre système que Windows ; aucun serveur ni fournisseur VPN fourni (tu apportes ta configuration WireGuard) ; pas d'autre protocole VPN que WireGuard ; aucun DNS tiers (résolution récursive) ; aucune télémétrie ; pas de reprise des versions d'avant la 0.9 |
| Plateformes | Windows 11 et Windows 10 22H2, 64 bits |
| Budget | zip de 150 Mo au plus, Tor Browser compris (exe de la 0.12.1 : 136 Mo ; paquet de la branche : 135 Mo) ; fenêtre ouverte et dessinée en 2 secondes au plus sur un vrai PC ; mémoire au repos : 120 Mo au plus, processus WebView2 compris ; processeur au repos : moins de 1 % d'un cœur. Mesuré dans Windows Sandbox sans carte graphique, 0.12.1 puis paquet 0.1.0 de la branche : mémoire 76 et 100 Mo ; processeur, fenêtre visible, 0,6 et 0,3 à 0,5 % d'un cœur ; fenêtre visible en 5 à 8 s, puis en 0,1 à 0,2 s ; contenu dessiné en 20 à 28 s, puis en 4 à 36 s selon le passage : trop variable pour juger, à mesurer sur un vrai PC |

## Opérations du processus élevé

Liste fermée, chaque valeur bornée : aucun chemin, aucune commande ni clé de registre libre.

| Opération | Ce qu'elle fait | Valeurs reçues |
| --- | --- | --- |
| `lire-etat` | rend l'état du tunnel, du résolveur, du verrou, du blocage et les compteurs ; ne change rien | aucune |
| `activer-resolveur`, `arreter-resolveur` | lance ou arrête Unbound, bascule ou rétablit le DNS des cartes ; l'arrêt est refusé pendant la protection | blocage : oui ou non, petite ou grande liste, 200 noms de domaine au plus |
| `activer-discret` | monte le tunnel puis le kill switch, démarre le résolveur, pose le verrou s'il est demandé ; tout retombe au premier échec | profil (clés, adresses, serveur et keepalive), blocage, verrou oui ou non ; chaque champ validé |
| `arreter-discret` | retire le verrou, le kill switch, le tunnel, rend le DNS et arrête le résolveur (« Tout restaurer ») | aucune |
| `basculer-profil` | change de serveur sous le kill switch ; au refus, revient au profil d'avant | un profil |
| `tester-profil` | joint le serveur pendant 10 s, sans route ni kill switch ; refusé pendant la protection | un profil |
| `regler-blocage` | applique la liste et les exceptions, retélécharge la liste sur demande | blocage, et « forcer » oui ou non |
| `suspendre-blocage` | coupe le blocage un moment (10 minutes par le bouton) | de 0 (reprendre) à 120 minutes |
| `tester-resolveur` | résolution, DNSSEC et passage de Windows par le résolveur | aucune |
| `regler-verrou` | pose ou retire le verrou au démarrage | oui ou non |
| `retirer-ancienne-version` | retire la tâche `\Aria Shield\Démarrage`, la copie de la 0.12 dans `%ProgramFiles%\Aria Shield` et ses fichiers connus de `%ProgramData%\AriaShield` (jamais un sous-dossier) ; refuse tant que son verrou au démarrage est posé ; laisse le dossier système si ses droits sont ouverts ou s'il garde une photo du DNS | aucune |

À la fermeture de l'interface, le processus élevé rétablit le DNS, coupe le tunnel, retire ses filtres et le verrou ; à
la fin de la session Windows, le verrou reste pour protéger le démarrage suivant. `--deverrouiller` le retire seul,
après l'accord de Windows.

## Recette propre à Aria Shield

En plus des cases de `docs/RECETTE.md`, commune à toutes les applis. « Bac » : jouée dans Windows Sandbox ;
« toi » : demande un vrai serveur VPN, un vrai redémarrage ou un compte standard. Le mode d'emploi des essais réseau
est dans [ESSAIS-RESEAU.md](ESSAIS-RESEAU.md).

- [x] (bac) Le résolveur démarre : DNS des cartes sur la boucle, un seul `unbound.exe`, nom marqueur résolu, DNSSEC
  cassé rejeté.
- [x] (bac) Le résolveur arrêté, puis l'appli quittée, puis l'interface tuée : le DNS d'origine revient à chaque fois.
- [x] (bac) Tout tué d'un coup, processus élevé compris : l'Accueil dit que le DNS est resté sur Aria, et « Remettre mon
  DNS » le rend.
- [x] (bac) Blocage actif : le nom témoin répond `0.0.0.0` ; une exception et une pause le lèvent.
- [x] (bac) Profil dont le serveur est muet : tout retombe, le réseau passe, aucune carte « Aria » ne reste.
- [x] (bac) Verrou posé puis `--deverrouiller` : le réseau revient.
- [x] (bac) Depuis une 0.12.1 installée : réglages, exceptions et profils repris, copie identique à l'original ; sa tâche, sa
  copie et son dossier système retirés sur demande.
- [x] (bac) Retour à la 0.12.1 : 1.0.0 désinstallée, copie remise en place, réglages et profils retrouvés.
- [x] (bac) Depuis une 0.12.1 dont le verrou est posé : « Retirer la 0.12 » refuse et dit quoi faire ; une fois le verrou
  levé par `--deverrouiller`, ses restes partent.
- [x] (bac) Depuis une 0.12.1 arrêtée net, DNS fixe : son dossier système reste tant que le DNS n'est pas rendu, « Remettre
  mon DNS » le rend, puis le dossier part.
- [x] (bac) Tor Browser de la 0.12.1 : laissé à sa place par la reprise, puis mis à jour par l'appli, profil gardé.
- [ ] (toi) Avec ta configuration VPN : activer, aucune fuite IPv4 ni IPv6, changer de serveur, désactiver.
- [ ] (toi) Verrou posé, redémarrage : rien ne sort avant la reprise, puis la protection remonte.
- [ ] (toi) Sur un compte sans droits administrateur : l'interface tourne sans droits, chaque action demande l'accord.
- [ ] (toi) Bibliothèques livrées : la carte du VPN se crée depuis l'appli installée (`wireguard.dll` chargée).

## Écarts assumés au contrat des applis Aria

Ce que cette appli fait autrement que le modèle, avec la raison. Un écart qui n'est plus justifié se corrige.

- **Licences** : WireGuardNT est distribué sous sa « Prebuilt Binaries License », hors de la liste de `deny.toml`.
  C'est le pilote officiel et signé de WireGuard, déjà utilisé par la 0.12 ; il est redistribué intact. `wireguard.dll` est livrée
  à côté de l'exe, dans `%ProgramFiles%\Aria-Shield`, déclarée par son empreinte SHA-256 ; le socle la vérifie avant
  de la charger (décision 0020), au lieu du chargement depuis la mémoire de la 0.12.
- **Téléchargements** : Tor Browser est vérifié par sa signature PGP (clé primaire épinglée), et non par une taille et un
  SHA-256, et une version plus ancienne que celle installée est refusée ; la liste OISD n'est ni signée ni épinglée. Elle est limitée à 20 Mo, et seuls des noms de domaine valides en
  sortent : une liste piégée ne peut que bloquer.
- **Fond animé** : le fond de la 0.12 (flux continu, sas fixes, compteurs) est dessiné entier dans le décor du
  motif (`motif.decor`) et garde son état d'une image à l'autre ; le socle ne choisit que quand il tourne. La
  vitesse et le nombre réglés dans les Paramètres sont lus par l'appli, et s'appliquent au retour sur une de ses
  pages.
- **Fichiers du résolveur** : `unbound.log`, la configuration, la liste de blocage et la photo du DNS vivent dans
  `%ProgramFiles%\Aria-Shield\resolveur`, pas dans le dossier de données, parce que le processus élevé n'écrit que
  dans des dossiers réservés aux administrateurs. Ce dossier est sous celui que le socle juge à chaque lancement
  (décision 0017 du modèle) : un `C:\ProgramData` ouvert à tous les utilisateurs ne bloque plus le résolveur (#70). La
  désinstallation coupe d'abord la protection, retire le verrou et rend le DNS d'origine, puis retire ce dossier avec le
  reste. Une carte qui refuse son DNS se dit dans le bilan, avec le geste à faire ; la désinstallation continue, le
  socle ne sait pas l'arrêter là.

Les lignes « à renseigner » se complètent avant la première ligne de code.
