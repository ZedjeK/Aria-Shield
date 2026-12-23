<p align="center">
  <img src="docs/logo.png" width="160"
    alt="Logo d'Aria Shield : le A néon de la famille Aria dans sa cartouche, avec un bouclier orange mi-parti">
</p>

<h1 align="center">Aria Shield</h1>

<p align="center">
  <strong>Naviguer discrètement en un clic : un résolveur DNS à toi, un VPN avec kill switch et Tor Browser, dans une
  seule appli.</strong>
</p>

<p align="center">
  <a href="https://github.com/ZedjeK/Aria-Shield/releases/latest">
    <img src="https://img.shields.io/github/v/release/ZedjeK/Aria-Shield?label=version&color=f28c28" alt="Dernière version">
  </a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-0078d4" alt="Windows 10 ou 11, 64 bits">
  <img src="https://img.shields.io/badge/t%C3%A9l%C3%A9m%C3%A9trie-aucune-2ea44f" alt="Aucune télémétrie">
  <a href="LICENSE">
    <img src="https://img.shields.io/github/license/ZedjeK/Aria-Shield?label=licence&color=5b7cfa" alt="Licence MIT">
  </a>
</p>

<p align="center">
  <a href="https://github.com/ZedjeK/Aria-Shield/releases/latest"><strong>Télécharger la dernière version</strong></a>
  · <a href="#installation">Installation</a>
  · <a href="#limites-à-connaître">Limites à connaître</a>
</p>

<p align="center">
  <img src="docs/capture.png" width="900"
    alt="Aria Shield, Accueil en mode Discret : tunnel ouvert, kill switch armé (données de démonstration)">
</p>

## Ce qu'il fait

Aria Shield réunit sur ton PC un résolveur DNS à toi et un VPN WireGuard avec kill switch, les active en un clic,
vérifie qu'ils tiennent, et laisse Windows comme avant quand tu les coupes.

- **Ton DNS chez toi** : Unbound résout en récursion complète, avec DNSSEC, sans aucun DNS tiers.
- **Tout le trafic dans le tunnel** : avec la configuration de ton fournisseur VPN, et un kill switch qui bloque tout
  ce qui voudrait sortir à côté.
- **Plusieurs profils** (20 au plus) : importe les fichiers `.conf`, teste un serveur, change de pays sans couper la
  protection.
- **Mode Fantôme** : Tor Browser installé, vérifié par sa signature et lancé sans droits, avec une recherche de
  nouvelle version à chaque lancement.
- **Pubs et traceurs bloqués** (en option) : une liste [OISD](https://oisd.nl), petite ou grande, pour tout Windows ;
  tes exceptions, une pause de 10 minutes et un compteur.
- **Des tests qui prouvent** : passage de Windows par le résolveur, DNSSEC, fuite d'IP en IPv4 et IPv6, navigateurs
  dont le « DNS sécurisé » contourne Aria.

Il ne fait pas, par choix : ni fournisseur VPN fourni, ni autre protocole que WireGuard, ni DNS tiers, ni télémétrie.

## Avant de commencer

Windows 11, ou Windows 10 22H2, en 64 bits, avec WebView2 (déjà présent sous Windows 11 ; voir « Si ça ne marche
pas »). Il te faut un compte administrateur : régler le DNS, créer la carte du VPN et poser le pare-feu l'exigent.
L'interface tourne sans droits ; un processus à part les demande quand tu actives une protection. Unbound écoute sur
le port 53 de la boucle locale seulement : il ne doit pas être déjà pris.

## Installation

1. Télécharge `Aria-Shield-<version>.zip` depuis la page des versions.
2. Décompresse d'abord le zip en entier : clic droit, « Extraire tout ».
3. Lance `Aria-Shield.exe` depuis le dossier obtenu. L'appli propose de s'installer :
   - **Installer** la range dans `%ProgramFiles%\Aria-Shield`, avec l'accord de Windows, puis la relance. La case
     « Créer un raccourci sur le Bureau » est décochée d'office.
   - **Annuler** ferme l'appli sans rien installer.

Le dossier décompressé ne sert plus ensuite : tu peux le supprimer.

## Si ça ne marche pas

- **« WebView2 n'est pas installé »** : installe « Microsoft Edge WebView2 Runtime » depuis
  https://developer.microsoft.com/microsoft-edge/webview2/consumer/, puis relance.
- **« Windows a protégé votre ordinateur »** (SmartScreen) : l'exe n'est pas signé. « Informations complémentaires »,
  puis « Exécuter quand même ».
- **Le contrôle intelligent des applications bloque l'exe** : sur un PC où il est actif, Windows refuse un exe non
  signé, sans exception possible.
- **L'antivirus met l'exe en quarantaine** : vérifie que le zip vient de la page des versions de ce dépôt, que son
  empreinte (`Get-FileHash`) est celle du fichier `.sha256` et que `gh attestation verify` la confirme.
- **Windows demande l'accès réseau à « Unbound DNS Server » ou à « Aria Shield »** : le pare-feu le fait une fois
  pour un programme qui écoute un port, ici le résolveur local au premier démarrage, et le pilote WireGuard à la
  première activation du VPN. « Annuler » suffit : dans nos essais (Windows Sandbox), le résolveur et la protection
  fonctionnent après un refus.
- **Plus rien ne sort après un redémarrage** : le verrou au démarrage est posé et la protection n'est pas remontée.
  Ouvre Aria : l'Accueil le dit, et « Tout restaurer » rend la connexion. Si l'appli ne s'ouvre pas, lance
  `"%ProgramFiles%\Aria-Shield\Aria-Shield.exe" --deverrouiller` et accepte la demande de Windows.
  Si les sites ne s'ouvrent toujours pas, le DNS est aussi à remettre (ligne suivante).
- **Les sites ne s'ouvrent plus après un plantage ou une coupure de courant** : le DNS de Windows est resté sur
  `127.0.0.1`. Ouvre Aria : l'Accueil le dit et propose « Remettre mon DNS ». Si l'appli ne s'ouvre pas, dans un
  terminal en administrateur, avec le nom de ta carte réseau (`Get-NetAdapter` le donne) :
  `Set-DnsClientServerAddress -InterfaceAlias "Ethernet" -ResetServerAddresses`. La carte reprend un DNS automatique ;
  un DNS que tu avais fixé à la main est à ressaisir.

Pour signaler un problème : page « Journal », bouton « Exporter le diagnostic ». Le texte copié ne contient aucun
secret, et les réglages de l'appli (domaines, profils) n'y sont pas recopiés. Relis-le avant de le coller dans le
formulaire de bug du dépôt.

## Premiers pas

1. **VPN** : télécharge une configuration WireGuard chez ton fournisseur, puis « Importer un .conf », ou saisis ses
   valeurs à la main. « Tester la connexion » joint le serveur sans toucher à ton réseau.
2. **Accueil** : « Activer la protection ». Le tunnel, le kill switch, le résolveur et le DNS de Windows se mettent
   en place ensemble ; au premier échec, tout revient comme avant.
3. **Tests** : vérifie qu'aucune fuite ne passe et repère les navigateurs qui contournent le résolveur.

Sans VPN : page « Résolveur DNS », « Démarrer le résolveur ». Ton IP reste alors visible.

## Au quotidien

- **Changer de serveur** : page VPN, « Utiliser » sur un autre profil. Le kill switch reste posé pendant le
  changement ; si le nouveau serveur ne répond pas, le profil d'avant revient.
- **Tout remettre** : « Tout restaurer » sur l'Accueil.
- **En fond** : fermer la fenêtre range l'appli dans la zone de notification sans rien couper. Le menu de son icône
  active, désactive, suspend le blocage et ouvre une page. « Quitter » coupe la protection et rend ton DNS.
- **Au démarrage** : « Démarrer avec Windows » et « Réactiver ma dernière protection » (Paramètres) la remontent à
  l'ouverture de session.
- **Verrou au démarrage** (désactivé par défaut) : rien ne sort avant que la protection soit remontée. Il demande
  les deux réglages précédents et un profil dont le serveur est une adresse IP.

## Où sont tes données

Dans `%USERPROFILE%\.Aria-Shield` :

- `reglages.json` : tes réglages, et les profils VPN sans leurs clés (nom, serveur, adresses, clé publique) ;
- `secrets\` : les clés privées et partagées, chiffrées une par une pour ton compte Windows ;
- `journal.json` : les 500 dernières opérations ;
- `sauvegardes\` : une copie datée avant chaque modification, et la version précédente de l'appli ;
- `cache\` : données de l'interface, recréées au besoin.

Ailleurs :

- `%ProgramFiles%\Aria-Shield` : l'appli, Unbound et le pilote WireGuard ;
- `%ProgramFiles%\Aria-Shield\resolveur`, réservé aux administrateurs : configuration et clé racine d'Unbound,
  liste de blocage, photo de ton DNS d'origine, et le journal d'Unbound (les sites bloqués), effacé à l'arrêt.

La 0.12 rangeait ces fichiers dans `%ProgramData%\AriaShield`. Le bouton « Retirer la 0.12 » retire ce dossier,
sauf si ses droits sont ouverts à tous les utilisateurs ou s'il garde une photo d'un DNS qui n'a pas été rendu :
l'appli le laisse alors en place et te dit pourquoi.

## Désinstaller

Dans les Paramètres, panneau « Installation », bouton « Désinstaller ». L'appli coupe d'abord la protection et le
verrou, et rend à Windows son DNS ; si une carte réseau le refuse, le bilan le dit et explique quoi faire. Elle retire
son dossier de `%ProgramFiles%`, résolveur compris, son démarrage avec Windows et son raccourci. Tes données restent
dans `%USERPROFILE%\.Aria-Shield`, sauf si tu coches « Supprimer aussi mes données ».

Les règles de pare-feu que Windows a notées quand tu as répondu à sa demande d'accès réseau (« Aria Shield »,
« Unbound DNS Server ») restent. Elles ne visent que ces deux programmes : tu peux les supprimer dans le « Pare-feu
Windows Defender avec fonctions avancées de sécurité », « Règles de trafic entrant ».

## Mises à jour

Au lancement, l'appli regarde s'il existe une nouvelle version : une requête vers la page des versions de ce dépôt,
désactivable dans les Paramètres. Rien ne se télécharge ni ne s'installe sans ton clic ; le zip est vérifié (taille et
empreinte), et la version précédente gardée. La mise à jour attend que la protection soit désactivée.

## Sécurité

- **Droits** : l'interface tourne sans droits. Un processus à part les a et ne fait que des opérations nommées, dont il
  revalide chaque valeur ([fiche projet](docs/FICHE.md), « Opérations du processus élevé »).
- **Rien ne reste derrière toi** : quand tu désactives, quittes ou que l'appli plante, ton DNS d'origine revient, le
  kill switch disparaît et la carte du tunnel est retirée. Seule exception voulue : le verrou au démarrage.
- **Connexions sortantes** : `api.github.com` et `github.com` (mises à jour), `api.ipify.org` et `api6.ipify.org`
  (ton IP, à l'activation et sur la page Tests), `small.oisd.nl` ou `big.oisd.nl` (liste de blocage, si activée),
  `aus1.torproject.org` (nouvelle version de Tor Browser, à chaque lancement si la recherche de mises à jour est
  activée) puis `dist.torproject.org`, `archive.torproject.org` et `openpgpkey.torproject.org` (mise à jour, sur ton
  clic), les serveurs DNS racine et faisant autorité (Unbound), et le serveur de ton profil VPN.
- **Secrets** : chiffrés avec la protection des données de Windows (DPAPI) pour ton compte. Une autre appli lancée
  sous ton compte peut les déchiffrer : cette protection vise la copie du dossier sur un autre compte ou un autre PC.
- **Composants vérifiés** : Unbound et le pilote WireGuard sont contrôlés par leur empreinte avant chaque usage.

Signature du code : voir [docs/POLITIQUE-SIGNATURE.md](docs/POLITIQUE-SIGNATURE.md). Pour signaler une faille : voir
[SECURITY.md](SECURITY.md).

## Limites à connaître

- Le mode Fantôme rend anonyme ce que tu fais dans Tor Browser, pas le reste du PC.
- Le blocage agit sur les noms de domaine : les pubs servies par le site lui-même passent, et un navigateur dont le
  « DNS sécurisé » est activé contourne Aria (la page Tests le signale).
- Le kill switch ne couvre pas les machines virtuelles (WSL 2, Hyper-V, Docker, Windows Sandbox). Windows ne montre pas
  leur trafic au pare-feu : il peut sortir hors du tunnel, surtout quand celui-ci tombe. Arrête-les avant une activité
  sensible.
- La liste OISD n'est pas signée : c'est pour cela qu'Aria la filtre et la limite.
- Le verrou au démarrage n'a pas été essayé sur beaucoup de machines. Garde la commande `--deverrouiller` sous la
  main la première fois.
- Un VPN cache ton IP, il ne te rend pas anonyme vis-à-vis de ton fournisseur VPN.
- Sur un compte standard qui élève avec le mot de passe d'un autre compte, les données de la 0.12 sont dans le profil
  de ce dernier : la reprise ne les trouve pas.
- L'exe n'est pas signé : SmartScreen le signale. L'empreinte du zip prouve qu'il est intact, pas d'où il vient ; la
  provenance repose sur le compte GitHub de l'auteur et sur l'attestation jointe à chaque version.
- Windows sur ARM : par émulation, sans garantie. Projet personnel, sans audit de sécurité indépendant.

## Provenance des composants

| Composant | Source | Vérification |
| --- | --- | --- |
| Unbound 1.26.1 | NLnet Labs, zip portable, signature PGP vérifiée | empreinte de `unbound.exe` |
| WireGuardNT 1.1 | download.wireguard.com, signé « WireGuard LLC » | empreinte de `wireguard.dll` |
| Tor Browser 16.0.4 | dist.torproject.org ou son archive | signature PGP, revérifiée avant chaque exécution |

Les empreintes SHA-256 attendues :

```text
unbound.exe    8fd7f2d2ad66261ea09e345dd0ffcde7428c404f474fcf459ef6c3d05470fa24
wireguard.dll  b1b85e072c45d81358be29d94c599dc76652f912be8c0f0a41e2d5d89a6461d3
```

Le détail et les licences : [LICENCES-TIERS.txt](LICENCES-TIERS.txt).

## Compiler soi-même

Il faut Rust, installé par [rustup](https://rustup.rs), et Node.js 24 (la version
exacte, celle de la CI, est dans `.node-version`). Puis, dans
le dossier du dépôt :

```powershell
rustup toolchain install
.\tools\tester.ps1
.\build.ps1
```

`rustup toolchain install` prend la version de Rust écrite dans
`rust-toolchain.toml`.

Pour le contrôle des dépendances Rust que fait aussi la CI (licences, failles
connues), installe cargo-deny : `cargo install cargo-deny --version 0.20.2 --locked`.
Sans lui, `tester.ps1` saute ce contrôle et le dit.

`tester.ps1` lance les contrôles et les tests de l'interface et du Rust ;
`build.ps1` construit l'exe dans `.work\sortie\`.

L'exe que tu compiles n'est pas identique, octet pour octet, à celui de la page
des versions : la compilation n'est pas reproductible. Pour compiler une version
publiée, pars de son tag (`git switch --detach vX.Y.Z`) ; le fichier
`BUILDINFO.txt` de son zip dit de quel commit elle vient. Pour vérifier l'exe
publié lui-même, compare l'empreinte du zip à son fichier `.sha256` et lance
`gh attestation verify` (voir « Si ça ne marche pas »).

Les compilations de Rust prennent vite plusieurs gigaoctets : `.\tools\nettoyer.ps1` libère
cette place (il montre ce qu'il supprimerait et demande ton accord ; la compilation suivante
sera plus longue).

## Structure

```text
appli/        l'exe : commandes, processus élevé (protection, résolveur, DNS, kill switch), reprise des données
  capabilities/   ce que la fenêtre principale a le droit d'appeler, en plus de ce que le socle autorise
interface/    l'interface en Svelte et TypeScript (pages, dialogues, composants)
tools/        contrôles, version, zip de release
docs/         logo, fiche du projet, contrat, notes de version
build.ps1     construction de l'exe
```

Les règles communes à toutes les applis Aria (données, réseau, installation, mises
à jour, interface) sont dans [docs/CONTRAT.md](docs/CONTRAT.md), et le guide commun
(installer, mettre à jour, revenir en arrière, désinstaller) dans
[docs/GUIDE.md](docs/GUIDE.md). Le socle partagé
qui les tient (crate `aria-coeur` : dossier de données, réglages, journal, secrets,
installation, mises à jour, icône, désinstallation) vient du dépôt modèle, à la
version épinglée dans `appli/Cargo.toml`. Chaque semaine, le workflow « Monter le
socle » ouvre une PR quand une version plus récente est publiée.

## Licence

MIT : voir [LICENSE](LICENSE). Les composants embarqués gardent leur propre
licence : voir [LICENCES-TIERS.txt](LICENCES-TIERS.txt).
