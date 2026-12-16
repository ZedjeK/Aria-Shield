# Socle partagé des applis Aria

Ce que toute appli Aria reçoit du dépôt modèle au lieu de le recopier (décision 0007). Le contrat qu'il tient est
[docs/CONTRAT.md](../docs/CONTRAT.md).

| Dossier | Contenu | Comment l'appli le reçoit |
| --- | --- | --- |
| `coeur/` | crate Rust `aria-coeur` | dépendance git du dépôt modèle, épinglée sur le tag `vX.Y.Z`, dans `appli/Cargo.toml` |
| `interface/` | paquet npm `aria-interface` | archive `aria-interface-X.Y.Z.tgz` jointe à la release `vX.Y.Z`, dans `interface/package.json` |

La crate et le paquet ont la version du dépôt modèle ; `tools\tester-squelettes.ps1` vérifie qu'elles sont égales.
Un tag `vX.Y.Z` lance `socle-release.yml`, qui emballe le paquet et crée la release en brouillon ; une fois la release
publiée, le workflow « Monter le socle » de chaque appli ouvre la PR qui la monte.

## Crate `aria-coeur`

Toujours là : identité, dossier de données, réglages (format versionné, lecture champ par champ), journal,
sauvegardes et restauration, secrets (DPAPI), diagnostic, démarrage avec Windows, installation, désinstallation,
mises à jour, reprise des données d'une ancienne version, dossier commun (`%USERPROFILE%\.Aria`), plantage noté
(une panique va au journal, puis une boîte de Windows la dit avant l'arrêt de l'exe ; posé par `fenetre::lancer`).

Fonctions (`features`) à activer dans `appli/Cargo.toml` :

| Fonction | Ce qu'elle apporte | État |
| --- | --- | --- |
| `fenetre` | la fenêtre Tauri, le lancement, les commandes du socle, l'icône, les tâches longues ; toute appli l'active | disponible |
| `http` | le client HTTPS partagé (`aria_coeur::http`) : TLS, certificats et proxy de Windows ; activé par `fenetre` et `telechargement` | disponible |
| `telechargement` | téléchargement vérifié : HTTPS, taille et SHA-256 contrôlés, reprise d'un téléchargement coupé ; d'une source à compte avec `telecharger_avec_jeton` (voir « Téléchargement d'une source à compte ») | disponible |
| `moteur` | moteurs locaux partagés : versions côte à côte, plage acceptée, essai après mise à jour, registre d'usage, effacement sur demande | disponible |
| `carte-graphique` | mémoire vidéo occupée, déclarée dans le dossier commun | disponible |
| `fichiers` | fenêtres « Ouvrir », « Enregistrer » et « Choisir un dossier » de Windows, glisser-déposer (`ZoneDepot`), fichiers ouverts depuis l'Explorateur, copie avant réécriture (`fichiers::reecrire`), associations de types de fichiers réglées dans les Paramètres | disponible |
| `liens` | ouvrir dans le navigateur une page HTTPS d'un hôte déclaré par l'appli (`Appli::liens`) : conditions d'un service, page des jetons, licence | disponible |
| `notifications` | notifications de Windows, réglage `notifications` dans les Paramètres, aucune quand la fenêtre est devant, un clic ramène la fenêtre | disponible |
| `raccourcis` | raccourcis clavier globaux déclarés par l'appli, modifiables et désactivables dans les Paramètres, conflits signalés | disponible |
| `droits` | une opération déclarée, lancée seule avec les droits administrateur après l'accord de Windows | disponible |
| `echanges` | service sur la boucle locale pour les autres applis Aria, appel du service d'une autre appli, accord de l'utilisateur pour une action | disponible |

**Secrets et identité** : la clé de DPAPI dépend du nom de l'appli. `secrets::Dpapi` refuse donc de chiffrer tant
que l'appli n'a pas défini son identité (`identite::est_definie()`) : sinon le secret serait chiffré sous l'identité
« Essai » des tests et ne se relirait plus une fois l'appli lancée. `fenetre::lancer` la définit ; un outil en ligne
de commande de l'appli (diagnostic, essai) appelle `identite::definir` avant de toucher aux secrets, et ses tests
aussi s'ils chiffrent avec la vraie DPAPI.

Le démarrage avec Windows et l'icône de notification ne sont pas des fonctions : ils viennent de `en_fond` dans
l'identité de l'appli.
L'entrée de `Run` porte le nom de l'exe, et Windows ne distingue pas les majuscules : l'ancienne version d'une
refonte a pu laisser la sienne sous le même nom (`aria-vault` pour `Aria-Vault`), vers son propre exe. La case n'est
cochée que si l'entrée lance l'exe en cours (`demarrage::lance`), et l'exe installé la reprend à son lancement
(`demarrage::windows::suivre`) : le choix de l'utilisateur est gardé, une désactivation faite dans Windows aussi.

Les modules passent par l'API de Windows, sans greffon Tauri (décision 0011) : une appli n'ajoute que la fonction
dans `appli/Cargo.toml`. Les commandes et la capacité d'un module ne sont publiées que si sa fonction est activée
(`MODULES` dans `src/fenetre/liste.rs`).

### Client HTTPS

Toujours là, avec la fonction `fenetre`. Toute requête de l'appli vers Internet part du client du socle :

```rust
use std::time::Duration;
use aria_coeur::http;

let reponse = http::client(Duration::from_secs(30)).get("https://api.exemple.fr/etat").call();
// Réglages en plus (en-têtes, délai de connexion seul…) : partir de la configuration du socle.
let agent: http::ureq::Agent = http::configuration().timeout_connect(Some(Duration::from_secs(10))).build().into();
```

- HTTPS seulement, TLS de Windows (SChannel) avec ses certificats, proxy de Windows, `User-Agent` « Aria-Nom/version ».
- Un service de la boucle locale en HTTP (un moteur local sur `127.0.0.1`) : `http::configuration().https_only(false)`,
  pour lui seul ; tout le reste de la configuration est gardé.
- `http::ureq` donne les types de `ureq` (erreurs, réponses) à la version du socle : l'appli n'ajoute pas sa propre
  dépendance à `ureq`.
- **Pourquoi c'est obligatoire** : `ureq` est compilé avec le TLS de Windows seul, mais son TLS par défaut est
  `rustls`. Un client construit sans le choisir panique à sa première requête HTTPS, et l'appli se ferme. La règle
  `disallowed-methods` de `clippy.toml` refuse de construire un client `ureq` ailleurs que dans le socle.
- Les tests de l'appli passent souvent par un faux client : ils ne jouent pas le TLS. Chaque connexion sortante est
  essayée en vrai avant la release (recette).

### Téléchargement d'une source à compte

Un fichier réservé aux comptes (un modèle de Hugging Face qui demande d'accepter ses conditions) se télécharge avec le
jeton de l'utilisateur, gardé dans `secrets\` :

```rust
use aria_coeur::telechargement::{self, Attendu, Jeton};

let Some(valeur) = coffre.lire("huggingface")? else {
    return Err("jeton Hugging Face à saisir dans les Paramètres".into());
};
let jeton = Jeton { hote: "huggingface.co".into(), valeur };
telechargement::telecharger_avec_jeton(&attendu, &jeton, &cible, avancer, annulee)?;
```

L'adresse doit être sur l'hôte du jeton, en HTTPS. Le jeton part en `Authorization: Bearer …` vers cet hôte seulement :
la redirection vers le stockage où le fichier vit vraiment (une adresse signée et temporaire) se suit sans lui, et
`ureq` le retire de lui-même (`RedirectAuthHeaders::SameHost`). Taille, empreinte et reprise restent celles de
`telecharger`. La valeur du jeton n'apparaît ni dans un message d'erreur ni dans `{:?}`. Plus besoin de suivre les
redirections à la main dans l'appli.

### Fichiers et dossiers

```toml
aria-coeur = { …, features = ["fenetre", "fichiers"] }
```

- **Types de fichiers** : `Appli::new(…).types_de_fichiers(&[TypeFichier { extension: "md", description: "Document
  Markdown" }])`. Les Paramètres proposent de les associer, case par case ; rien n'est associé sans la case cochée.
- **Fenêtres de Windows** : `choisirFichiers`, `choisirDossier`, `choisirEnregistrement` dans l'interface.
- **Dépôt** : le composant `ZoneDepot` ; les fichiers ouverts depuis l'Explorateur arrivent par `fichiersOuverts()`
  au lancement, puis par l'événement `fichiers-ouverts`.
- **Chemins accordés** : une commande de l'appli qui touche un fichier de l'utilisateur vérifie
  `fenetre::fichiers::accorde(&app, &chemin)` et réécrit par `fichiers::reecrire`, qui copie d'abord l'ancien
  contenu dans `sauvegardes\`. Le chemin est vérifié tel qu'il est écrit (pas de `..`), puis sur le disque, jonctions
  et liens suivis : il doit rester sous le chemin accordé. L'appli n'a pas à refaire ce contrôle.
- **Éditeur** : `fichiers::reecrire_en_gardant(dossier, &chemin, octets, garder)` ne garde que les `garder` copies les
  plus récentes de ce fichier ; la fiche de l'appli dit combien. Avec `reecrire`, aucune copie n'est jamais retirée.
- **Fichiers récents** : une appli à documents déclare `Appli::fichiers_recents()`. Après avoir ouvert un fichier,
  elle le note (`noterRecent(chemin)` dans l'interface, `fenetre::fichiers::noter_fichier_recent` en Rust) ; seul un
  chemin accordé entre dans la liste, `recents.json` du dossier de données. Le dialogue `FichiersRecents` du paquet
  les liste (un fichier disparu reste grisé) et rend accessible celui qu'on choisit avant d'appeler `ouvrir(chemin)`
  de l'appli. Les Paramètres montrent alors un panneau « Fichiers récents » : 10, 20 ou 50 gardés (20 par défaut,
  réglage `fichiersRecents`), et « Vider la liste ».

### Liens

Une appli qui renvoie vers une page web (les conditions d'un service, la page où créer un jeton, une licence) déclare
ses hôtes, ceux de « Connexions sortantes » dans sa fiche :

```rust
Appli::new(contexte, commandes).liens(&["huggingface.co"]);
```

L'interface ouvre la page par `ouvrirLien(adresse)` ; le code Rust par `fenetre::liens::ouvrir(&app, adresse)`. Seule
une adresse en HTTPS vers l'un de ces hôtes exactement (un sous-domaine se déclare à part) s'ouvre, dans le navigateur
de l'utilisateur ; ni identifiant, ni port, ni virgule ou caractère hors d'une adresse web. Le journal note l'hôte,
pas l'adresse. Plus besoin d'un appel à `ShellExecuteW` dans l'appli.

### Notifications

```toml
aria-coeur = { …, features = ["fenetre", "notifications"] }
```

- Depuis Rust : `fenetre::notifications::notifier(&app, "Analyse finie", "12 fichiers analysés.")` ; depuis
  l'interface : `notifier(titre, texte)`. Les deux rendent `false` sans rien montrer si le réglage est décoché ou si
  la fenêtre est devant : la ligne d'état suffit alors.
- Titre coupé à 80 caractères, texte à 300, sans son. Une notification dit un événement que l'utilisateur doit voir
  (une tâche longue finie, une erreur qui l'attend), jamais une invitation à revenir dans l'appli.

### Raccourcis clavier globaux

```toml
aria-coeur = { …, features = ["fenetre", "raccourcis"] }
```

- **Déclaration** : `Appli::new(…).raccourcis(&[RaccourciDeclare { id: "capturer", description: "Capturer l'écran",
  par_defaut: Some("Ctrl+Alt+K") }])`. `par_defaut: None` : coupé tant que l'utilisateur n'en choisit pas un.
- **Réaction** : `Appli::sur_raccourci(|app, id| …)` côté Rust, ou `ecouter('raccourci', (id) => …)` dans
  l'interface ; les deux marchent fenêtre cachée.
- **Écriture** : `Ctrl+Alt+Maj+Win+Touche` (lettres, chiffres, F1 à F24, Espace, flèches, Début, Fin, PagePréc,
  PageSuiv, Inser, Suppr), avec Ctrl, Alt ou Win. `combinaisonDe(évènement)` l'écrit depuis une touche appuyée.

### Droits administrateur

```toml
aria-coeur = { …, features = ["fenetre", "droits"] }
```

- **Déclaration** : `Appli::new(…).operations_elevees(&[("regler-pare-feu", regler_pare_feu)])`, où
  `regler_pare_feu(&serde_json::Value) -> Result<serde_json::Value, String>`. Nom : minuscules, chiffres, tirets.
- **Lancement** : `fenetre::droits::executer_eleve(&app, "regler-pare-feu", &demande)`, depuis une commande `async`
  de l'appli : Windows demande l'accord, une copie élevée de l'exe fait l'opération et rien d'autre, sans fenêtre.
- **Dans l'opération** : rien ne se charge du dossier de données ni du dossier commun ; la demande est une entrée non
  fiable, à valider champ par champ.
- **Limite** : l'exe élevé est celui du dossier de l'utilisateur. Son empreinte prise au lancement est vérifiée, et
  aucun `.dll` ne doit être à côté, mais un programme lancé sous le même compte reste le risque, comme pour DPAPI
  (décision 0011) ; le README le dit dans « Limites à connaître ».

Une appli qui tourne élevée en permanence (décision 0017) ne se lance que depuis un dossier réservé aux
administrateurs. `reserve::windows::pourquoi_non_reserve(dossier)` dit pourquoi un dossier ne l'est pas, ou rien. Il
juge le chemin demandé (le dossier, puis chaque fichier lancé ou chargé) et tous ses parents : pouvoir renommer un parent suffit à remplacer l'exe. Il refuse un partage
réseau, un lien, un lecteur virtuel et un dossier sans droits ; une erreur de lecture vaut refus. Il ne pose aucun droit.

L'appli le déclare par `Appli::new(…).elevee_en_permanence()` (fonction `droits`). Le socle range alors le programme,
les mises à jour et la version gardée dans `%ProgramFiles%\Aria-<Nom>`, et contrôle ce dossier à l'installation, à la
mise à jour et au lancement. **L'interface tourne sans droits** (décision 0018), avec son dossier WebView2 dans le
profil. Ce qui exige les droits se déclare par `.operations_permanentes(LISTE, a_l_arret)` et se demande par
`fenetre::droits::demander_eleve(&app, "nom", json)`, depuis une commande `async` : le socle lance au besoin le
processus élevé (accord de Windows), qui ne sert que cette interface et s'arrête avec elle. Chaque opération reçoit le
SID du client (un réglage de l'utilisateur s'écrit sous `HKEY_USERS\<sid>`), valide ses valeurs et reste sans danger
quel que soit le demandeur. Il n'y a ni avancement ni annulation dans le canal : une opération longue lance un fil et
répond aussitôt, et la page suit avec `interroger_eleve(&app, "nom", json)`, qui ne note rien au journal quand elle
réussit et ne lance jamais le processus (décision 0019). Une lecture ne change rien.

Installer, mettre à jour, désinstaller et poser la tâche de démarrage passent par une copie élevée de l'exe, avec
l'accord de Windows. Les bibliothèques chargées viennent de `System32`, jamais du dossier de l'exe, et les variables
`WEBVIEW2_*` sont ignorées. « Démarrer avec Windows » inscrit l'interface comme pour toute appli, et, s'il y a des
opérations, une tâche planifiée qui lance le processus élevé. La première ligne de `main` est
`fenetre::proteger_lancement();` : sans elle, l'appli refuse de démarrer. Dans `appli/build.rs`,
`ELEVEE_EN_PERMANENCE` passe à `true`. L'exe ne demande pas les droits par son manifeste.
### Échanges entre applis

```toml
aria-coeur = { …, features = ["fenetre", "echanges"] }
```

- **Proposer** : `Appli::new(…).echanges(8500, &[Echange { nom: "ajouter-note", description: "Ajouter une note",
  genre: Genre::Action, faire: ajouter_note }])`. Le port est celui de l'appli dans `docs/PORTS.md` ; s'il est pris,
  un port libre, annoncé de la même façon. `Genre::Lecture` répond sans accord ; `Genre::Action` attend l'accord de
  l'utilisateur (dialogue du socle). La demande reçue par `faire` est une entrée non fiable.
- **Appeler** : `echanges::appeler(commun.racine(), "Notes", "ajouter-note", &demande, "Atlas")`, depuis une
  commande `async` (une action attend l'accord de l'autre côté, une minute au plus).
- **Protocole** : `POST /v1/<échange>`, `Host: 127.0.0.1:<port>`, `Authorization: Bearer <jeton>`,
  `X-Aria-Appli: <Nom>`, corps JSON d'un mégaoctet au plus ; réponse `{"ok": …}` ou `{"erreur": "…"}`.

### Icône de notification : état et menu

Pour une appli en arrière-plan (`en_fond`), l'icône dit ce que fait l'appli : délavée quand rien n'est actif, pleine
dès que quelque chose l'est, avec une pastille. Le socle ne devine rien : c'est l'appli qui le lui dit, à chaque
changement de son métier. Sans cet appel, l'icône reste sur « Rien d'actif », même quand le service tourne.

```rust
use aria_coeur::fenetre::icone;

// Le service démarre : icône pleine, ligne cyan dans le bloc « État » du menu.
icone::changer(&app, |etat| etat.actif = Some("coffre en marche".to_owned()));
// Il s'arrête : l'icône redevient délavée.
icone::changer(&app, |etat| etat.actif = None);
```

`en_cours` (pastille cyan), `attention` (pastille orange) et `information` (pastille bleue) se règlent de la même
façon (`aria_coeur::presence::EtatIcone`).

Une appli dont le service doit reprendre à l'ouverture de session (un coffre que joignent les téléphones) le déclare :
tant que « Démarrer avec Windows » est décoché, l'icône passe en orange avec « ne démarrera pas avec Windows », dans
l'infobulle et le bloc « État », après l'alerte propre à l'appli s'il y en a une. La case est relue à la création de
l'icône, quand elle change et à chaque ouverture du menu (une désactivation faite dans Windows se voit aussi).

```rust
Appli::new(contexte, commandes).demarrage_attendu();
```

Le menu de l'icône a une ossature fixe (« Ouvrir », « État », « Paramètres », « Démarrer avec Windows »,
« Quitter »). L'appli y ajoute ses propres lignes :

```rust
use aria_coeur::fenetre::icone::EntreeMenu;

const MENU: &[EntreeMenu] = &[
    EntreeMenu::agir("ouvrir-le-coffre", "Ouvrir le coffre"), // bloc « Agir sans ouvrir »
    EntreeMenu::aller_a("sauvegardes", "Sauvegardes"),        // « Aller à » : une page de l'interface
];

Appli::new(contexte, commandes)
    .menu_icone(MENU)
    .sur_menu(|app, id| {
        if id == "ouvrir-le-coffre" {
            ouvrir_le_coffre(app);
        }
    });

// Une ligne pas encore possible est grisée, puis réactivée quand elle le devient.
icone::activer_entree(&app, "ouvrir-le-coffre", false);
```

Une ligne « Agir » appelle le rappel hors du fil de l'interface, sans ouvrir la fenêtre ; une ligne « Aller à » ouvre
la fenêtre sur la page qui porte son identifiant (`aller-a`, comme `outils.ouvrir`). Une ligne mal déclarée
(identifiant vide ou en double, ou déjà dans le menu du socle) arrête le lancement avec son explication.

### Un journal d'ancienne version, dans un autre format

Avant l'accord d'installer, le socle n'écrit rien au journal ; dès l'accord, il y note l'installation, avant toute
préparation ou reprise de l'appli. Un journal que le socle ne sait pas lire est alors gardé sous
`journal.illisible.json` et le journal repart de zéro. Pour que l'historique suive, l'appli le convertit avant
`fenetre::lancer`.
### Ranger l'ancienne version

Après la reprise des données (`Appli::reprendre`), l'ancienne version a souvent laissé son exe et ses fichiers à la
racine du dossier de données, un dossier ailleurs (un cache dans `%LOCALAPPDATA%`) et une entrée de démarrage avec
Windows sous un autre nom que celui de l'appli. L'appli les déclare ; le socle ne range rien de lui-même.

```rust
use aria_coeur::ancienne_version::Restes;

Appli::new(contexte, commandes)
    .reprendre(ancien_dossier, reprendre_les_donnees)
    .ancienne_version(Restes {
        // Des noms seuls, à la racine du dossier de données.
        dans_le_dossier: vec!["Aria-Vault.exe".into(), "config.json".into(), "certificats".into()],
        // Des chemins complets, hors du dossier de données.
        ailleurs: vec![PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("AriaVault")],
        // Les entrées de `Run` sous un autre nom ; celle au nom de l'appli est reprise par l'exe installé.
        demarrage: vec![],
    })
```

Une phrase que le socle ne peut pas deviner (l'ancienne version ne se lancera plus, une fonction attend encore d'être
reprise) se dit avant le rangement, dans le dialogue : `.avertir_ancienne_version("…")`.

Restes vus sur les postes après une refonte : l'exe et le journal de l'ancienne version à la racine de son dossier,
son entrée de `Run`, et dans `AppData` son WebView (`Roaming\<Nom>.exe\EBWebView`), son installation
(`Local\Programs\<Nom>`) et son cache (`Local\<Nom>`). Une ancienne version qui n'est pas déclarée n'est jamais
rangée : son entrée de démarrage la relancerait à chaque ouverture de session, et son journal peut garder des secrets
en clair.

Une fois la reprise faite, la fenêtre propose d'elle-même le rangement à son ouverture, une seule fois (témoin
`cache\ancienne-version-proposee`) ; pas par-dessus l'assistant du premier lancement ni le dialogue de mise à jour :
ce sera alors au lancement suivant. Ensuite, les Paramètres montrent un panneau « Ancienne version » avec ce qui reste
et sa taille. Le rangement se fait avec l'accord de l'utilisateur : tout est déplacé dans `sauvegardes\ancienne-version-<date>\`, les
entrées de démarrage y sont notées (`demarrage.json`) puis retirées, et le bilan va au journal et dans
`rangement.json`. Rien ne se range tant qu'un processus tourne depuis un reste. Un nom qui sortirait du dossier, ou
que le socle gère (`reglages.json`, `journal.json`, `sauvegardes`, `cache`, `secrets`, `programme`), est refusé.

### Mise à jour refusée quand l'appli est occupée

Toujours là, avec la fonction `fenetre`. Une appli qui ne doit pas se mettre à jour pendant une partie, un calcul ou un
banc d'essai le dit au socle :

```rust
Appli::new(…).empecher_mise_a_jour(|app| {
    let partie = app.state::<Partie>();
    partie.en_cours().then(|| "une partie est en cours : termine-la ou sauvegarde-la d'abord".to_owned())
})
```

- `empecher_mise_a_jour(occupee)`, où `occupee: impl Fn(&AppHandle) -> Option<String> + Send + Sync + 'static` rend
  `Some(raison)` quand la mise à jour doit attendre, `None` sinon.
- `socle_installer_mise_a_jour` la demande avant le téléchargement, puis de nouveau juste avant de remplacer l'exe (le zip
  téléchargé est alors effacé). Le dialogue de mise à jour montre « mise à jour impossible pour l'instant :
  <raison> » ; rien n'a changé, et l'utilisateur réessaie quand l'appli a fini.
- Sans fonction enregistrée, la mise à jour s'installe dès que l'utilisateur la demande, comme avant.

### Diagnostic d'une appli aux réglages privés

Le diagnostic recopie les réglages et les 50 dernières lignes du journal. Une appli dont les réglages propres disent
quelque chose de l'utilisateur (des mots, des phrases, des favoris, des chemins) le déclare :
`.diagnostic_sans_reglages_propres()`. Le diagnostic n'en donne alors que les noms, et masque les lignes « réglages » du
journal qui en citent les valeurs. Les autres lignes du journal sont recopiées telles quelles.

### Fenêtre vide

L'interface de la fenêtre principale s'annonce au cœur quand `Fenetre` est montée (commande `socle_interface_montee`, ligne
« interface montée » au journal). Sans ce signal 30 s après l'ouverture de la fenêtre, le cœur note un « plantage »
au journal et ouvre une boîte de Windows : une dépendance qui échoue au chargement ne laisse plus une fenêtre vide
sans un mot. Ensuite, les erreurs JavaScript et les promesses rejetées sans traitement vont au journal (genre
« interface », cinq par lancement). `tools\tester-squelettes.ps1` attend « interface montée » de l'exe compilé.

Piège connu : `freezePrototype` (gardé à `true` dans `tauri.conf.json`) gèle les prototypes de JavaScript ; une
bibliothèque qui y écrit (`o.toString = …`, cas de `@xterm/xterm` 6 dans Aria Pilote) échoue au chargement. On ne
retire pas la protection : l'appli corrige côté interface, avant le chargement de la bibliothèque.

### Fermer l'appli de l'extérieur

`Aria-<Nom>.exe --quitter` ferme l'appli déjà ouverte, comme « Quitter » : l'instance unique lui transmet la demande,
et le journal note « fermeture demandée par --quitter ». Sans appli ouverte, ce lancement s'arrête seul, sans fenêtre
ni installation ni reprise (« aucune appli ouverte à fermer » au journal). Pour un script, une installation ou un
essai, qui n'avaient jusqu'ici que l'arrêt forcé du processus. `tools\tester-squelettes.ps1` l'essaie sur l'exe
compilé.

### Connexions de WebView2

WebView2 est un navigateur de Microsoft : il peut contacter ses serveurs sans que l'appli le demande. Le socle coupe ce
que l'appli peut couper par une API que Microsoft documente, sans argument de navigateur, que Microsoft déconseille en
production :

- SmartScreen, dans chaque fenêtre, celles du socle comme celles de l'appli (`src/fenetre/webview2.rs`,
  `IsReputationCheckingRequired`) ; un échec se note au journal (genre « webview2 ») ;
- le correcteur orthographique du navigateur : `spellcheck="false"` sur `<html>` dans `interface/index.html` du
  squelette, hérité par tous les champs. Un champ qui veut le correcteur le redemande (`spellcheck="true"`), et l'appli
  l'annonce dans « Connexions sortantes » de sa fiche.

Restent hors de portée de l'appli : les données de diagnostic que Windows autorise, le service de configuration
d'Edge, les rapports de plantage. `tools\connexions.ps1` relève les connexions de l'exe et de ses processus WebView2 sur
un profil jetable, pour le vérifier avant une release.

### Les commandes du socle

`src/fenetre/liste.rs` les liste. `build.rs` les publie à l'appli (`DEP_ARIA_COEUR_COMMANDES`), qui les autorise avec
les siennes ; les capacités des fenêtres du socle (`src/fenetre/capacite-*.json`) sont ajoutées au lancement. Une
commande ajoutée au socle s'ajoute dans `liste.rs`, dans `commandes_du_socle` (`src/fenetre/mod.rs`) et dans la
capacité de sa fenêtre ; les tests vérifient que les trois se suivent.

Le nom d'une commande du socle commence par `socle_` (`#[tauri::command(rename = "socle_identite")]` sur la fonction
`identite`) : le socle répond avant l'appli, et une commande d'appli de même nom ne serait plus jamais appelée. Une appli
ne prend donc jamais ce préfixe. Son interface n'a rien à savoir de ces noms : elle passe par les fonctions du paquet
`aria-interface`, qui se monte toujours avec la crate.

## Paquet `aria-interface`

Le thème, les polices, les composants (`Bouton`, `MenuDeroulant`, `Panneau`, `SousOnglets`, `CarteChoix`,
`Dialogue`, `Jauge`, `TacheEnCours`…), la fenêtre principale (`Fenetre`), les dialogues (mise à jour, désinstallation,
assistant), le Journal (avec les sauvegardes à restaurer), les Paramètres, la proposition d'installation et le menu de
l'icône.
L'appli monte sa vue par `demarrer(App)`.

### Menu déroulant

Un bouton qui ouvre une courte liste de choix sous lui : un seul « Exporter » pour plusieurs formats, un dossier parmi
les récents. Un choix pas encore possible reste visible, grisé.

```svelte
<MenuDeroulant
  libelle="Exporter"
  choix={[
    { id: 'markdown', libelle: 'Markdown (.md)' },
    { id: 'pdf', libelle: 'Document PDF (.pdf)', desactive: !pret },
  ]}
  surChoix={(format) => exporter(format)}
/>
```

Il suit le menu de Windows au clavier (Entrée, Espace ou flèches pour ouvrir, flèches, Début et Fin pour se déplacer,
Échap pour fermer en rendant le focus au bouton). La liste passe dans la couche du dessus : le cadre d'un panneau ne
la rogne pas ; un défilement ou un changement de taille de la fenêtre la ferme.

### Ce que reçoit une page

Le snippet `contenu(page, outils)` de `Fenetre` donne à chaque page de l'appli ses `Outils` : `identite`,
`reglages`, `signaler(texte, erreur?)` pour la ligne d'état, et `ouvrir(page)`, qui ouvre une autre page du menu
comme un clic dans le menu latéral (une carte de l'accueil qui mène à sa page, un lien vers « parametres »). `ouvrir`
rend `false` sans rien changer si la page n'est pas dans le menu. Le message de la ligne d'état reste à la page où il
a été donné : changer de page l'efface. Sur une page qui défile, il reste en vue en bas de la zone.

```svelte
<Bouton onclick={() => outils.ouvrir('https')}>Régler le HTTPS</Bouton>
```

Le banc de rendu, `npm run rendu` dans `socle/interface`, monte la fenêtre avec des données factices dans Edge (Chrome
hors de Windows, ou le navigateur de `ARIA_NAVIGATEUR`) à cinq tailles, de 900 × 600 à 2560 × 1440, sur l'Accueil, le
Journal et les Paramètres, puis avec une tâche longue en cours (`?menu&tache`). Il échoue si quelque chose déborde sur
le côté, si le chemin ou une pastille passe sur deux lignes, si une pastille passe sous les boutons de la fenêtre ou
si le chemin n'a plus sa place, si une case se sépare de son texte, si les boutons d'un raccourci se décalent, ou si
un point de la bande du haut ne déplace pas la fenêtre. Les photos vont dans `rendu/captures/` ; la CI les joint au job `squelettes`. Le
dossier `rendu/` ne fait pas partie du paquet.

### Page large

Les pages tiennent dans 1100 px. Une page de travail qui a besoin de largeur le dit dans sa famille,
`{ id: 'editeur', titre: 'Éditeur', large: true }` : elle va jusqu'à 1760 px. Une page qui doit prendre toute la
largeur de la zone, même sur un très grand écran, se déclare `pleine: true` (elle l'emporte sur `large`). La largeur
utile reste à vérifier par l'appli à 900 × 600, où ces pages sont aussi étroites que les autres.

Une page qui doit remplir la hauteur de la fenêtre au lieu de défiler (un éditeur) se déclare `pleineHauteur: true`,
seule ou avec `large` ou `pleine`. Un `Panneau etire` ou une `ZoneDepot etire` y prend toute la hauteur qui reste, et
la donne à son dernier élément (la zone de texte). Ils gardent une hauteur plancher (220 px et 280 px) : fenêtre trop
basse, c'est la page qui défile. Un bloc de l'appli posé entre la page et eux ne porte pas `min-height: 0`, qui
annulerait ce plancher.

Pour rendre encore de la place au contenu, `serree: true` réduit les marges et les écarts de la page, et
`<Panneau titre="Document" titreCache>` ne montre plus son titre quand un onglet le dit déjà ; les lecteurs d'écran le
lisent toujours.

```svelte
<ZoneDepot texte="Dépose ton document ici" deposer={ouvrir} etire>
  <Panneau titre="Texte" etire>
    <textarea bind:value={texte}></textarea>
  </Panneau>
</ZoneDepot>
```

Plus besoin de viser les classes internes du socle (`.page`, `.zone`, `.dedans`) : elles peuvent changer d'une version
à l'autre. Un `Panneau` étiré par une grille remplit aussi sa hauteur, sans bande du liseré sous un contenu plus court.

### Réglages de l'appli dans les Paramètres

Les réglages propres à l'appli se posent dans la page Paramètres, avant « Assistant », par le snippet `parametres` de
`Fenetre`. Leurs valeurs vivent sous la clé `appli` de `reglages.json` ; `ecrire` les range et enregistre tout, et la
ligne d'état le dit.

```svelte
{#snippet mesReglages(reglages: ReglagesAppli)}
  <Panneau titre="Éditeur">
    <label>
      Taille du texte
      <select
        value={String(reglages.lire('taille') ?? 14)}
        onchange={(e) => reglages.ecrire('taille', Number(e.currentTarget.value))}
      >
        <option value="12">12</option>
        <option value="14">14</option>
        <option value="16">16</option>
      </select>
    </label>
  </Panneau>
{/snippet}

<Fenetre {logo} {familles} parametres={mesReglages}>
```

`lire` rend `unknown` : la valeur vient d'un fichier, elle se vérifie avant usage (une valeur absente ou inattendue
reprend sa valeur par défaut). Côté Rust, l'appli relit les mêmes valeurs dans `Reglages::appli`.

La fenêtre n'écrit que ce qu'elle a changé depuis sa lecture (`socle_enregistrer_reglages` reçoit les réglages lus) : une
appli qui modifie `reglages.json` de son côté, par ses commandes, ne voit pas ses changements écrasés. Une valeur changée
à la fois par la fenêtre et par l'appli prend celle de la fenêtre. La fenêtre, elle, ne les relit qu'à son ouverture.

### Page d'ouverture et assistant de l'appli

La fenêtre s'ouvre sur la première page des familles de l'appli ; `accueil="plateau"` en choisit une autre. Une appli
qui a son propre assistant de premier lancement (installer un moteur, par exemple) le donne à `Fenetre` : le socle
n'ouvre plus le sien, « Revoir l'assistant » appelle le sien, et la proposition de ranger l'ancienne version attend
qu'il soit vu.

```svelte
<Fenetre {logo} {familles} accueil="plateau" ouvrirAssistant={() => (assistant = true)}>
```

L'appli ouvre elle-même son assistant au premier lancement et pose `assistantVu` quand il est terminé.

### Pastille remplie et « Vérifier maintenant »

Une pastille d'état peut montrer une part de ce qu'elle suit : `remplissage`, de 0 à 1 (la mémoire d'une carte
graphique), teinte son fond. Les Paramètres ont un bouton « Vérifier maintenant », qui cherche une version à la demande
de l'utilisateur, que la recherche au lancement soit cochée ou non.

### Appli à une seule page

Une appli qui n'a qu'une page de travail (un éditeur) peut la cacher du menu latéral, où la famille « Travail » ne
servirait à rien : elle donne à `Fenetre` le texte du bouton qui y ramène.

```svelte
<Fenetre {logo} {familles} retour="Retour à l'éditeur">
```

La page reste celle qui s'ouvre au lancement, et le chemin du haut garde sa famille. Le Journal et les Paramètres ont
en haut le bouton de retour. Avec plusieurs pages de travail, `retour` est sans effet.

### Garder des dossiers à l'effacement des données

« Désinstaller » avec « Supprimer aussi mes données » efface tout le dossier de données. Une appli qui y garde ce
qui doit survivre (l'ancienne version reprise sur place, des modèles de plusieurs gigaoctets) le déclare côté Rust :

```rust
Appli::new(contexte, commandes)
    .garder_a_l_effacement(&[("models", "les modèles de la version 0.27, 26 Go")])
```

Des noms seuls, à la racine du dossier de données ; ni `cache` (la copie de fin y tourne) ni `programme`. Un nom
refusé arrête le lancement avec son explication. Quand la case est cochée, le dialogue nomme ce qui reste et pourquoi ;
la copie de fin efface tout le reste, puis seulement `cache\`, et le journal dit ce qui a été gardé.

Quand ces dossiers dépendent de ce que l'appli contient (un dossier de modèles choisi dans ses réglages),
`.garder_selon(fonction)` les calcule : `fn(&Dossier) -> Result<Vec<(String, String)>, String>`. La fonction est relue
à l'ouverture du dialogue, à la désinstallation et au moment d'effacer, y compris par la copie de fin : elle lit le
dossier de données, sans compter sur la fenêtre. Une erreur dit pourquoi rien ne doit être effacé.

### Motif du fond animé

Le fond animé dit ce que fait l'appli (contrat, « Fond animé ») : l'appli donne son motif à `Fenetre` par la prop
facultative `motif`, de type `MotifFond`. C'est une fonction qui dessine **un élément à un instant donné** ; elle ne
garde rien d'un appel à l'autre. Sans elle, des points traversent la zone, comme avant.

```svelte
<script lang="ts">
  import { Fenetre, type MotifFond } from 'aria-interface';

  // Un dé qui roule à travers la zone.
  const motif: MotifFond = ({ contexte, x, y, taille, avance, couleur, ratio, hasard }) => {
    const cote = taille * 4;
    contexte.translate(x, y);
    contexte.rotate(hasard.angle + hasard.sens * avance * Math.PI * 4);
    contexte.globalAlpha = 0.5;
    contexte.strokeStyle = couleur;
    contexte.lineWidth = ratio;
    contexte.strokeRect(-cote / 2, -cote / 2, cote, cote);
  };
</script>

<Fenetre {logo} {familles} {pastilles} {motif}>…</Fenetre>
```

Ce que reçoit le motif (`ElementFond`) :

| Champ | Ce que c'est |
| --- | --- |
| `contexte` | le contexte 2D du canvas, sauvé avant l'appel et restauré après |
| `x`, `y` | la position de l'élément, en pixels du canvas, sur sa traversée de gauche à droite |
| `taille` | la taille de l'élément, en pixels du canvas (de 1,5 à 3 pixels CSS, multipliés par `ratio`) |
| `avance` | son avancée dans le passage, de 0 (il part) à 1 (il sort) |
| `couleur` | cyan ou bleu de la palette (cyan sept fois sur dix) |
| `ratio` | pixels du canvas par pixel CSS (`devicePixelRatio`) |
| `largeur`, `hauteur` | la taille de la zone, en pixels du canvas, pour un motif qui trace son propre chemin |
| `hasard` | ce qui est tiré pour l'élément à chaque passage (`HasardElement`) : `ligne`, `retard`, `angle` (angle de départ, de 0 à 2π), `sens` (1 ou -1), et trois `valeurs` libres de 0 à 1 |

Les règles restent celles du socle (`src/fond.ts`), pour tous les motifs : coupé si `fond.actif` est faux ou si
Windows demande moins d'animations, en pause fenêtre cachée, réduite ou rangée (le cœur l'annonce par l'événement
`visibilite` et la commande `socle_fenetre_affichee`, car WebView2 laisse `document.hidden` à faux), 30 images par seconde
au plus (`IMAGES_PAR_SECONDE`), durée d'un passage selon `fond.vitesse`, nombre
d'éléments entre `fond.minimum` et `fond.maximum`. Un motif qui lève une erreur arrête le fond, qui le dit une fois dans
la console.

Le nombre d'éléments au premier lancement est de 2 à 5. Une appli dont la fiche dit autre chose le donne côté Rust,
`Appli::new(contexte, commandes).fond_par_defaut(3, 6)` : seuls des réglages neufs le prennent, l'utilisateur le change
ensuite dans les Paramètres.

### Contenu de l'appli dans le menu latéral

Une appli qui a une liste de travail à garder sous la main (des conversations, des documents) la met dans le menu
latéral par le snippet facultatif `menu` de `Fenetre`. Il reçoit la page en cours et les outils, comme `contenu` :

```svelte
<Fenetre {logo} {familles} {pastilles} {motif}>
  {#snippet contenu(page, outils)}…{/snippet}
  {#snippet menu(page, outils)}
    {#each conversations as c (c.id)}
      <button class:choisie={page === 'conversation' && c.id === choisie} onclick={() => { choisie = c.id; outils.ouvrir('conversation'); }}>
        {c.titre}
      </button>
    {/each}
  {/snippet}
</Fenetre>
```

Le contenu vient sous les familles de l'appli et défile seul ; le menu s'élargit à 256 px, et la famille du socle
(Journal, Paramètres) descend en bas, sans titre. Sans `menu`, rien ne change. Le style des lignes est celui de
l'appli ; l'élément choisi se marque comme une entrée active (barre cyan à gauche).

## Changer le socle

Une PR dans le dépôt modèle, jamais dans une appli : une appli ne recopie ni ne modifie le code du socle. Une
fonction retirée est d'abord dépréciée dans une version mineure, puis retirée dans la version majeure suivante.
