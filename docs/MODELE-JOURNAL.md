# Journal du dépôt modèle

Fichier du dépôt modèle seulement : `init.ps1` le retire de l'appli créée.

Une section par version du modèle, la plus récente en haut. Chaque section dit ce qui a changé et, surtout, **ce qu'il
faut reporter dans les applis déjà créées** : `.\tools\verifier-socle.ps1` signale les fichiers du socle en retard,
mais pas les fichiers à marqueurs (workflows, README, fiche, squelette) ni les gestes à faire à la main.

## v2.13.2

Deux protections pour les données de l'utilisateur, trouvées à la relecture du socle : la reprise des données d'une
ancienne version ne se joue plus deux fois, et le rangement de l'ancienne version ne vide plus un dossier à moitié. La
PR « Monter le socle » suffit, sans rien à reporter dans l'appli.

- **Reprise des données** : elle passe après le verrou d'instance unique, donc un second double-clic pendant la copie ne
  la rejoue plus ; une copie qui échoue est retirée, la reprise est retentée au lancement suivant, et l'échec est dit
  dans une boîte de dialogue (pas pour un lancement silencieux à l'ouverture de session).
- **Rangement de l'ancienne version** : un renommage refusé (fichier ouvert, destination prise) ne supprime plus rien,
  le reste est dit « non rangé » et reste entier ; d'un disque à l'autre, un reste qui contient un lien n'est pas
  déplacé, et rien n'est supprimé avant que la copie soit complète.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #313 | Reprise des données : après l'instance unique, sans copie partielle, et dite en cas d'échec |
| #312 | Ancienne version : un rangement refusé ne supprime plus rien |

### À reporter dans les applis

Rien : la PR « Monter le socle » suffit.

## v2.13.1

Une désinstallation ne peut plus effacer des données qu'on avait renoncé à supprimer, et une appli élevée s'installe
enfin sur un Windows qui donne « Modification » aux comptes connectés sur `C:\`. La PR « Monter le socle » suffit pour
le code ; le contrôle du zip de `publier.ps1` se reporte à part.

- **Données** : cocher « Supprimer aussi mes données », répondre « Plus tard », puis désinstaller sans la case : les
  données restent, comme la fenêtre le dit. Avant, elles étaient effacées à la fermeture.
- **Installation d'une appli élevée** : le droit de supprimer la racine du disque ne compte plus, elle ne se supprime
  ni ne se renomme ; les autres droits y restent refusés.
- **Textes d'une appli élevée** : l'installation, les Paramètres et la désinstallation disent le vrai dossier.
- **Publication** : le contrôle du zip accepte les chemins que l'appli déclare dans `tools/zip-en-plus.txt`.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #291 | Installation : le droit de supprimer la racine du disque n'empêche plus d'installer. Pour Aria Cockpit |
| #293 | Appli élevée : l'installation et les Paramètres disent le vrai dossier. Pour Aria Cockpit |
| #295 | Désinstallation : un effacement des données abandonné n'a plus lieu |
| #298 | Publication : le contrôle du zip accepte les chemins que l'appli déclare. Pour Aria Studio |

### À reporter dans les applis

**Socle commun** : reprends les fichiers que `.\tools\verifier-socle.ps1` signale en retard (`tools/publier.ps1`,
`CONTRIBUTING.md`, `docs/CONTRAT.md`).

**Gestes à la main** : une appli dont le zip livre exprès un fichier hors de `fichiers.txt`, ou dans un sous-dossier,
crée `tools/zip-en-plus.txt` : un chemin par ligne, écrit depuis le dossier du zip.

## v2.13.0

Une version se prépare désormais en une commande, et son brouillon est contrôlé avant publication. Une version d'essai
installée garde son numéro, et deux retouches touchent l'installation et le thème. La PR « Monter le socle » suffit pour
le code ; les fichiers communs et le README se reportent à part.

- **Préparer une version** : `tools/preparer-version.ps1` monte le numéro, les verrous, les licences, les notes et le
  CHANGELOG, sans rien committer ; `-Montrer` fait l'essai à blanc.
- **Contrôler le brouillon** : `tools/publier.ps1 -Publier` compare le zip à `fichiers.txt` et contrôle le manifeste de
  l'exe ; avec `-Secrets`, l'exe est lancé dans un profil jetable.
- **Installation** : une version d'essai `X.Y.Z-essai.N` est reconnue ; une version sans numéro lisible n'est plus
  appelée « precedente » et son dossier de mise de côté est dit.
- **Thème** : les zones de texte sont habillées comme les autres champs, et une liste ne dépasse plus de son conteneur.
- **Smart App Control** : là où il est actif, un exe non signé est refusé ; le README et la recette le disent.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #278 | Installation : l'ancienne version est nommée et située correctement. Pour Aria Studio |
| #279 | Thème : les zones de texte sont habillées, une liste ne déborde plus. Pour Aria Studio |
| #284 | `tools/preparer-version.ps1` (socle commun) et contrôles de `tools/publier.ps1` avant publication |
| #285 | README du modèle : l'encadré dit ce que le modèle fournit aujourd'hui |
| #287 | Installation : une version d'essai installée garde son numéro. Pour Aria Atrium |
| #288 | README et recette : le contrôle intelligent des applications bloque un exe non signé |

### À reporter dans les applis

**Socle commun** : reprends les fichiers que `.\tools\verifier-socle.ps1` signale en retard, et ajoute
`tools/preparer-version.ps1`, qui est nouveau.

**Fichiers à marqueurs, à reporter à la main** : dans le `README.md`, « Si ça ne marche pas », la ligne « Le contrôle
intelligent des applications bloque l'exe ».

**Recette** : dans Windows Sandbox, coupe le contrôle intelligent des applications dans le bac seulement ; l'essai ne
dit alors rien d'un PC où il est actif.

## v2.12.1

Une page qui suit une opération longue d'une appli élevée ne vide plus le journal. La PR « Monter le socle » suffit.

- **Processus élevé** : `droits::interroger_eleve` relit un état sans ligne au journal quand il réussit, et sans jamais
  faire apparaître une demande de Windows (décision 0019).
- **Guide** : un journal d'ancien format se convertit avant `fenetre::lancer`.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #274 | Cœur : `droits::interroger_eleve`, décision 0019 ; les décisions 0018 et 0019 rejoignent le socle commun. Pour Aria Cockpit |
| #276 | Guide : ce qu'il advient d'un journal d'ancien format à l'installation. Pour Aria Studio |

### À reporter dans les applis

**Socle commun** : reprends les fichiers que `.\tools\verifier-socle.ps1` signale en retard.

**Code de l'appli**, élevée en permanence seulement : ce qui relit un état en boucle passe par
`droits::interroger_eleve`, après un premier `demander_eleve`.
## v2.12.0

Une appli élevée en permanence s'ouvre enfin sur un poste avec le contrôle de compte : son interface tourne sans les
droits, et un processus élevé à part fait ce qui les exige (décision 0018). Les retours d'Aria Studio, Cockpit et Atrium
sur l'installation, la publication et les fenêtres sont réglés. Pour une appli sans droits permanents, la PR « Monter
le socle » suffit.

- **Appli élevée** : interface sans droits, processus élevé à liste fermée ; installation, mise à jour, désinstallation
  et tâche de démarrage par une copie élevée.
- **Installation** : « Annuler » ne touche plus au journal et la préparation de l'appli attend l'accord.
- **Publication** : la touche Entrée ne confirme plus ni le tag ni la publication.
- **Fenêtres** : le focus reste dans le dialogue ouvert, et un message long reste dans son cadre.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #248 | `tools/essai-profil.ps1` (socle commun) : lignes du journal comptées juste sous PowerShell 5.1, profil supprimé même tenu par WebView2 |
| #253 | Interface : un dialogue garde le focus et le rend à sa fermeture |
| #255 | Décision 0018 : dans une appli élevée, l'interface tourne sans droits |
| #257 | Fenêtre : un message long reste dans son cadre. Pour Aria Atrium |
| #261 | Cœur : le canal entre l'interface et le processus élevé (tube nommé, liste fermée d'opérations) |
| #266 | `tools/publier.ps1` : la confirmation demande de taper le numéro de version. Pour Aria Cockpit |
| #267 | Cœur : rien au journal ni de l'appli avant l'accord d'installer ; un journal illisible est gardé sous `journal.illisible.json`. Pour Aria Studio |
| #268 | Cœur : le processus élevé (`Appli::operations_permanentes`, `droits::demander_eleve`) |
| #269, #270 | Cœur : installation, mise à jour et désinstallation d'une appli élevée par une copie élevée |
| #271 | Cœur, squelette et contrat : l'interface d'une appli élevée tourne sans les droits ; le manifeste administrateur disparaît. Pour Aria Cockpit |

### À reporter dans les applis

**Socle commun** : reprends les fichiers que `.\tools\verifier-socle.ps1` signale en retard.

**À la main**, fichiers du squelette, toutes les applis : retire `appli/administrateur.manifest` et, dans
`appli/build.rs`, le bloc qui l'applique.

**Code de l'appli**, élevée en permanence seulement :

- déclare ce qui exige les droits par `.operations_permanentes(liste, a_l_arret)` et demande-le par
  `fenetre::droits::demander_eleve` : les commandes de l'interface ne les ont plus (`socle/LISEZ-MOI.md`) ;
- chaque opération valide ses valeurs et reste sans danger quel que soit le demandeur ; un réglage de l'utilisateur
  s'écrit sous `HKEY_USERS\<sid du client>` ;
- le canal n'a ni avancement ni annulation : une opération longue attend une version suivante.

**Recette**, élevée en permanence : sur un poste avec le contrôle de compte, installer, ouvrir, faire une opération
élevée, cocher « Démarrer avec Windows », désinstaller. La CI ne peut pas le jouer.
## v2.11.0

Une appli élevée en permanence fonctionne de bout en bout, WebView2 parle moins à Microsoft, et les retours d'Aria
Studio et d'Aria MD sur les outils et le contrat sont réglés.

- **Appli élevée** : manifeste administrateur dans le squelette, lancement protégé, désinstallation du dossier entier.
- **WebView2** : SmartScreen et correcteur orthographique coupés.
- **Publication** : une release publiée n'est plus annoncée en échec, et les cases « Avant le tag » sont rappelées.
- **Essais** : un profil jetable sans les clés du compte, et un relevé des connexions.
- **Journal** : le contrat dit qu'une appli n'y écrit rien de privé.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #189 | Cœur et squelette : appli élevée en permanence (`fenetre::proteger_lancement`, manifeste, bibliothèques chargées depuis `System32`, désinstallation). Pour Aria Cockpit |
| #226 | Cœur, interface et outil : SmartScreen et correcteur coupés, `tools/connexions.ps1` (socle commun). Pour Aria MD |
| #237 | `tools/publier.ps1` : une publication normale n'est plus annoncée en échec alors qu'elle a réussi (le tag de la dernière release était mal lu), relectures plus espacées, et `-Oui` pour une console non interactive. Pour Aria Studio |
| #238 | Contrat, « Diagnostic » : les lignes de journal d'une appli sont recopiées telles quelles, elle n'y écrit rien de privé |
| #239 | `tools/essai-profil.ps1` (socle commun) : lance l'exe dans un profil jetable sans reprendre les clés du compte. Venu d'Aria Studio |
| #243 | `tools/connexions.ps1` : relevé par `netstat`, plus serré, annoncé comme un échantillonnage. Pour Aria MD |
| #244 | `tools/publier.ps1` rappelle les cases « Avant le tag » de la recette avant de demander la confirmation. Pour Aria MD |

### À reporter dans les applis

**Socle commun** : reprends les fichiers que `.\tools\verifier-socle.ps1` signale en retard.

**À la main**, fichiers du squelette :

- toutes les applis : `spellcheck="false"` sur `<html>` dans `interface/index.html`, et l'option
  `/DEPENDENTLOADFLAG:0x800` de `appli/build.rs` ;
- une appli élevée en permanence : `appli/administrateur.manifest`, `ELEVEE_EN_PERMANENCE` dans `appli/build.rs`,
  `fenetre::proteger_lancement();` en première ligne de `main` et `.elevee_en_permanence()` ;
- relis ce que tes propres lignes de journal disent de l'utilisateur.

## v2.10.0

Deux protections dont Aria Studio a besoin pour passer sur la fenêtre du socle, et qu'une autre appli peut reprendre.
Rien ne change pour qui ne les demande pas : une appli passe de la v2.9.0 à la v2.10.0 par la PR « Monter le socle »,
sans toucher à son code.

- **Diagnostic** : une appli peut déclarer ses réglages privés ; il n'en donne alors que les noms.
- **Désinstallation** : les dossiers gardés peuvent dépendre des réglages, et l'appli peut refuser d'effacer en disant
  pourquoi. Un dossier gardé se reconnaît quelle que soit la casse, accents compris.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #221 | Cœur : `Appli::diagnostic_sans_reglages_propres()` masque les valeurs des réglages propres, y compris dans les lignes « réglages » du journal. Pour Aria Studio |
| #222 | Cœur et interface : `Appli::garder_selon(fonction)` calcule les dossiers que l'effacement garde, relus à l'ouverture du dialogue, à la désinstallation et au moment d'effacer ; une erreur refuse l'effacement. Contrat. Pour Aria Studio |

### À reporter dans les applis

**Socle commun** : `.\tools\verifier-socle.ps1` signale en retard `docs/CONTRAT.md`, à reprendre tel quel du modèle.

**Code de l'appli**, seulement pour une appli concernée :

- des réglages propres qui disent quelque chose de l'utilisateur (mots, phrases, favoris, chemins) :
  `.diagnostic_sans_reglages_propres()`. Les autres lignes du journal restent recopiées telles quelles : n'y écris pas
  une valeur privée ;
- des dossiers à garder qui dépendent des réglages : `.garder_selon(…)`, avec une erreur dès que l'appli ne peut pas les
  distinguer sans risque.

## v2.9.0

Une protection pour toutes les applis : une commande ajoutée au socle ne peut plus prendre, sans rien dire, la place
d'une commande d'appli de même nom, comme la v2.7.0 l'a fait chez Aria MD. S'y ajoutent les retours d'Aria Cockpit,
d'Aria Etabli et d'Aria MD, et ce dont Aria Studio a besoin pour passer sur le socle. Une appli passe de la v2.8.x à la
v2.9.0 par la PR « Monter le socle », sans rien changer à son code si elle appelle le socle par les fonctions du paquet
`aria-interface` (voir plus bas).

- **Cœur** : commandes du socle préfixées, réglages de l'appli qui ne s'écrasent plus, ancienne version mise de côté
  entière à l'installation, recherche de mise à jour ratée notée au journal.
- **Interface** : une page s'ouvre toujours en haut ; « Vérifier maintenant » dans les Paramètres.
- **En option** : page d'ouverture au choix, assistant propre à l'appli, pastille qui montre une part remplie.

La v2.8.1 n'est jamais sortie : sa correction est ici.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #206 | Interface : une page s'ouvre toujours en haut, même quand la précédente avait défilé (#205). Demandé par Aria Cockpit |
| #210 | Tests du modèle : celui du journal et des plantages ne dépend plus des autres, il échouait parfois sur la CI (#179) |
| #211 | Cœur : une recherche de mise à jour qui échoue au lancement se note au journal avec sa cause, sans rien montrer (#208). Contrat et recette. Constat d'Aria MD |
| #212 | Socle commun : `tools\vitrine.ps1` lit juste les accents de GitHub dans une console qui n'est pas en UTF-8 (#209). Constat d'Aria Etabli |
| #213 | Réglages : la fenêtre n'écrit que ce qu'elle a changé ; ce que l'appli enregistre de son côté dans `reglages.json` ne s'écrase plus. Pour Aria Studio |
| #214 | Installation : une version que le socle n'a pas installée (un `programme\` sans `fichiers.txt`) part entière dans `programme.precedent\`, sans rien supprimer ; une installation ratée la remet en place. Pour Aria Studio |
| #215 | Interface : `accueil` de `Fenetre` choisit la page d'ouverture ; `ouvrirAssistant` remplace l'assistant du socle par celui de l'appli. Pour Aria Studio |
| #216 | Paramètres : « Vérifier maintenant » cherche une nouvelle version à la demande, et le bandeau revient même rangé par « Plus tard ». Interface : `remplissage` sur une pastille, de 0 à 1, teinte son fond en bleu. Pour Aria Studio |
| #219 | Cœur et interface : toutes les commandes du socle portent le préfixe `socle_`, et un test l'impose (#218). Les fonctions Rust et celles du paquet `aria-interface` gardent leur nom. Constat d'Aria MD et d'Aria Studio |

### À reporter dans les applis

**Socle commun** : `.\tools\verifier-socle.ps1` signale en retard `docs/CONTRAT.md`, `docs/RECETTE.md` et
`tools/vitrine.ps1`, à reprendre tels quels du modèle.

**Code de l'appli** :

- une appli qui appelle une commande du socle par son nom (`invoke('lire_reglages')`), ou l'autorise dans ses capacités
  (`allow-lire-reglages`), passe par la fonction d'`aria-interface`, ou ajoute le préfixe (`socle_lire_reglages`,
  `allow-socle-lire-reglages`). Aucune appli connue n'est dans ce cas ;
- une appli ne nomme jamais ses propres commandes `socle_…` ;
- **Aria MD** n'a plus besoin de renommer `ouvrir_lien` ; les noms déjà changés peuvent le rester.

**Contournement à retirer**, une fois le socle monté : **Aria Cockpit**, le repère caché qui remonte la page.

**Recette** : ouvrir l'appli hors ligne, et lire au journal « recherche impossible ».

## v2.8.0

Ce que les applis ont vu à l'usage (Aria Atrium, Aria Cockpit, Aria Etabli, Aria MD et Aria Vault), surtout à
l'affichage : pastilles sous les boutons de la fenêtre, chemins longs, dialogue hors de l'écran, fenêtre basse,
sous-onglets. Rien ne casse : une appli passe de la v2.7.x à la v2.8.0 par la PR « Monter le socle » et reçoit ces
corrections sans rien faire. Les contournements qu'elle avait posés peuvent partir (voir plus bas).

- **Interface** : la barre du haut, les dialogues, le Journal, le menu latéral, les pages pleine hauteur, les
  sous-onglets et la ZoneDepot tiennent dans la fenêtre, jusqu'à 900 × 600 ; le banc de rendu le vérifie.
- **En option** : page `serree`, `Panneau titreCache`, `Appli::avertir_ancienne_version`.
- **Release** : elle se construit à partir d'un état propre, sans restaurer aucun cache de dépendances ; elle peut
  prendre quelques minutes de plus. Les tests de CI gardent le leur.
- **Applis élevées en permanence** (décision 0017) : la suite du code, qui ne sert pas encore. Il manque le manifeste
  administrateur : n'appelle pas `Appli::elevee_en_permanence()` avant la version qui l'apportera.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #181 | Cœur, décision 0017 : `Appli::elevee_en_permanence()` (fonction `droits`). Programme, mises à jour, version gardée et dossier de WebView2 dans `%ProgramFiles%\Aria-<Nom>`, droits de ce dossier contrôlés, variables `WEBVIEW2_*` ignorées, jonctions créées sans droits non suivies. Contrat mis à jour. Pour toutes les applis : l'effacement des données appelle `ping` et `cmd` par leur chemin entier |
| #182 | CI : `release.yml` prend ses outils d'un bloc à part (`_socle/outils-release.txt`), sans cache ; `socle-release.yml` n'en restaure plus non plus ; `tools\tester.ps1` vérifie les deux, et que tests et release installent les mêmes outils |
| #183 | Cœur, décision 0017 : « Démarrer avec Windows » d'une appli élevée en permanence pose une tâche planifiée aux privilèges les plus élevés, que la désinstallation retire. Les autres applis gardent leur entrée de `Run` |
| #190 | Gabarit de PR : le mot-clé qui ferme une issue s'écrit sans accents graves, sinon GitHub ne la ferme pas. Constat d'Aria Etabli |
| #191 | Dépendances : serde 1.0.230 et pin-project-lite 0.2.19 ; les versions d'avant ont été retirées de crates.io. Constat d'Aria Cockpit |
| #192 | Interface : quand la place manque, les pastilles de la barre du haut se resserrent (sans le détail, puis le point seul, le reste dans l'infobulle) au lieu de passer sous Réduire, Agrandir et Fermer ; le chemin garde sa place (#148). Changer de page efface la ligne d'état. Constat d'Aria Atrium, d'Aria Cockpit et d'Aria Vault |
| #193 | Interface : un chemin long passe à la ligne (Journal, Paramètres, « Premiers pas ») ; un dialogue reste dans la fenêtre et passe devant le bandeau de mise à jour (#142). Cœur : les chemins des sauvegardes s'affichent sans le préfixe de Windows (`donnees::chemin_lisible`). Constat d'Aria Atrium, d'Aria Cockpit et d'Aria MD |
| #194 | Interface : `Panneau etire` (220 px) et `ZoneDepot etire` (280 px) gardent une hauteur plancher, la page défile en dessous ; le contenu de l'appli dans le menu latéral garde 140 px, et le menu se resserre dans une fenêtre basse ; le contenu d'une `ZoneDepot` s'espace comme celui de la page. Constat d'Aria MD, d'Aria Atrium et d'Aria Etabli |
| #200 | Interface : le nom d'un sous-onglet tient sur une ligne, les onglets en trop passent à la rangée suivante, plus de barres épaisses autour du fond (#199). Constat d'Aria Atrium |
| #201 | Interface : `serree` sur une page réduit ses marges ; `titreCache` sur un `Panneau` ne laisse son titre qu'aux lecteurs d'écran. Cœur : `Appli::avertir_ancienne_version`, une phrase de l'appli dans le dialogue « Ranger l'ancienne version ». Demandé par Aria MD et Aria Atrium |
| #204 | Interface : sur une page qui défile, le message de la ligne d'état reste en vue en bas de la zone, une erreur dans un cadre rouge (#203). Demandé par Aria Cockpit |

### À reporter dans les applis

**Socle commun** : `.\tools\verifier-socle.ps1` signale en retard `docs/CONTRAT.md` et
`.github/pull_request_template.md`, à reprendre tels quels du modèle.

**Workflow `release.yml`** (fichier à marqueurs, que `verifier-socle.ps1` ne compare pas et que la PR « Monter le
socle » ne touche pas) : à faire à la main dans chaque appli sur `rust-tauri`, par une PR :

- dans l'étape `actions/setup-node`, sous `with:`, ajouter `package-manager-cache: false` ;
- retirer l'étape `Swatinem/rust-cache` avec son bloc `with:`.

`tests.yml` ne change pas.

**Contournements à retirer**, une fois le socle monté :

- **Aria Atrium** : les règles `.onglets` et `.onglet span` de la page Réglages, et l'ajustement voisin du volet droit ;
- **Aria Etabli** : le bloc `.pile` de `Inspecter.svelte` ;
- **Aria MD** : les règles qui visent `main .page` et le titre du Panneau de l'éditeur, remplacées par `serree` et
  `titreCache` ;
- **Aria Cockpit** : ce que l'appli a posé pour montrer le message sur une page longue ;
- **Aria Vault** : la limite à deux pastilles (PR ZedjeK/Aria-Vault#65), si elle veut en montrer plus.

**Code de l'appli** :

- une page `pleineHauteur` dont un bloc, entre la page et un `Panneau etire`, porte `min-height: 0` n'a pas la hauteur
  plancher : retirer cette règle, ou donner au bloc sa propre hauteur minimale ;
- une appli issue d'une refonte dont l'ancienne version ne se lancera plus une fois rangée le dit :
  `.avertir_ancienne_version("…")` dans son `main.rs` ;
- une appli qui appelle `fenetre::demarrage_auto::est_actif()` lui passe son dossier : `est_actif(&etat.dossier)`.

**Recette** : regarder chaque page à 900 × 600, taille en pixels logiques (1125 × 750 pixels sur un écran à 125 %),
pendant une tâche longue si l'appli en a.

## v2.7.0

Les retours des refontes d'Aria MD, d'Aria Vault et d'Aria Pilote, et la vitrine GitHub des applis. Rien ne casse :
une appli passe de la v2.6.x à la v2.7.0 par la PR « Monter le socle » et garde son comportement. Trois changements lui
arrivent d'eux-mêmes : la cartouche du menu latéral passe à 64 px, un chemin accordé se vérifie aussi sur le disque, et
`Aria-<Nom>.exe --quitter` ferme l'appli ouverte. Le reste attend qu'une appli s'en serve.

- **Release** : le tag et la publication passent par `tools\publier.ps1`, qui refait les contrôles ; la PR « Monter
  le socle » ne se perd plus quand GitHub refuse de l'ouvrir ; les versions d'essai s'empaquettent ; la vitrine (README,
  capture, sujets du dépôt) se tient d'après la fiche et se signale avant le tag.
- **Interface** : page unique, page pleine hauteur, menu déroulant, réglages de l'appli dans les Paramètres, fichiers
  récents.
- **Cœur** : alerte quand un service ne redémarrera pas avec Windows, rangement de l'ancienne version proposé à
  l'ouverture, module `liens`, téléchargement avec un jeton, et la première brique de la décision 0017 (une appli
  élevée en permanence s'installe dans `%ProgramFiles%`).

### Ce qui change

| PR | Sujet |
| --- | --- |
| #151 | Socle commun : `tools\publier.ps1`. `-Version X.Y.Z` contrôle la branche par défaut (propre, identique à GitHub), la version, les notes, l'absence du tag et le check `tests` du commit, pose le tag annoté sur ce SHA, suit les runs du tag et affiche le brouillon ; `-Publier` vérifie les fichiers joints (empreinte recalculée, attestation de provenance), publie, puis relit `releases/latest`. Une version d'essai part en préversion, `-Prerelease` y envoie aussi une version normale ; `-WhatIf` fait les contrôles seuls. Dans le dépôt modèle, la version est celle du socle et les notes la section de ce journal |
| #152 | « Monter le socle » : quand GitHub refuse d'ouvrir la PR (Actions sans le droit de créer des PR), une issue dit pourquoi et comment faire, le job échoue avec la cause, et chaque passage suivant réessaie d'ouvrir la PR depuis la branche déjà poussée ; une PR fermée à la main n'est jamais rouverte. `tools\proteger-depot.ps1` signale ce réglage, sans le changer. Constat d'Aria MD |
| #153 | Recette : section « Avant le tag », l'exe de la version essayé par l'auteur (essai à blanc ou version d'essai) avant de poser `vX.Y.Z`. Constat d'Aria MD |
| #154 | Correctif : `tools\empaqueter.ps1` accepte `X.Y.Z-essai.N` ; une release d'essai ne pouvait pas sortir (#122) |
| #155 | Cœur : le bilan de désinstallation dit « aucune entrée » quand le démarrage avec Windows n'était pas inscrit, au lieu de « retiré ». Constat d'Aria MD |
| #157 | Cœur : `Aria-<Nom>.exe --quitter` ferme l'appli ouverte comme « Quitter », par l'instance unique, et le note au journal ; sans appli ouverte, ce lancement s'arrête seul, sans fenêtre. `tester-squelettes.ps1` l'essaie sur l'exe compilé. Contrat, « Instance unique ». Proposé par Aria Vault |
| #158 | Cœur : `Appli::demarrage_attendu()`, pour un service qui doit reprendre à l'ouverture de session ; tant que « Démarrer avec Windows » est décoché, l'icône passe en orange, « ne démarrera pas avec Windows », après l'alerte propre à l'appli (`EtatIcone::avec_attention`). Proposé par Aria Vault |
| #159 | Cœur et interface : la fenêtre propose d'elle-même, une fois, de ranger l'ancienne version déclarée (témoin `cache\ancienne-version-proposee`, commande `ancienne_version_proposee`), pas par-dessus l'assistant ni la mise à jour. Recette : une refonte déclare `Appli::ancienne_version` avec les restes relevés sur un poste. Restes typiques dans « Ranger l'ancienne version ». Proposé par Aria Vault |
| #161 | Décision 0017 : une appli dont la fiche dit « droits administrateur en permanence » est élevée dès son lancement, s'installe dans `%ProgramFiles%\Aria-<Nom>` et démarre avec Windows par une tâche planifiée. Contrat, fiche et guide ; le code du socle vient par étapes |
| #162 | Registre : Aria Etabli passe sur `rust-tauri` ; son port 8350 est libéré (`docs/PORTS.md`, `docs/APPLIS.md`) |
| #163 | README : « Compiler soi-même » finit par ce qui est vrai (l'exe compilé n'est pas celui de la page des versions ; tag, `BUILDINFO.txt`, empreinte et attestation). Contrat (principe 4), CONTRIBUTING et gabarit de PR : le README décrit la version publiée, ce qui n'est pas sorti porte « À partir de la version qui suivra la X.Y.Z ». Recette, « Avant le tag » : capture à jour, données floutées. Retour de la vitrine d'Aria MD et d'Aria Vault |
| #164 | Socle commun : `tools\vitrine.ps1`, la vitrine GitHub d'après la fiche (description = promesse, site = dernière version, sujets du socle et de la fiche, sujets d'une ancienne stack retirés, image de partage signalée) ; fiche : « Topics GitHub » et « Capture du README » ; en-tête du README (badges, téléchargement, ancres, capture) |
| #165 | Interface : cartouche du menu latéral à 64 px pour toutes les applis (« ARIA » à 30 px, le nom à 14 px) ; `retour` de `Fenetre` cache la seule page de travail du menu, avec un bouton « Retour à … » dans le Journal et les Paramètres. Demandé par l'auteur |
| #166 | Sécurité : `fichiers::accorde` vérifie aussi le chemin sur le disque, jonctions et liens suivis ; une jonction posée dans un dossier choisi ne mène plus ailleurs. Remonté par Aria MD |
| #167 | `tools\verifier-release.ps1` : la vitrine « à regarder », sans bloquer (mention « À partir de la version qui suivra », lignes de plus de 120 caractères, sections du squelette, capture absente ou plus ancienne que la version précédente) |
| #168 | Interface : `MenuDeroulant`, un bouton qui ouvre une courte liste de choix, au clavier comme un menu de Windows, dans la couche du dessus. Proposé par Aria MD |
| #170 | Interface : snippet `parametres` de `Fenetre`, les panneaux de réglages propres à l'appli dans la page Paramètres, rangés sous `reglages.appli` (`ReglagesAppli`). Demandé par Aria MD |
| #171 | Module `fichiers` : `Appli::fichiers_recents()`, les derniers fichiers ouverts dans `recents.json`, réglage `fichiersRecents` (20 par défaut, 10, 20 ou 50 dans les Paramètres), dialogue `FichiersRecents` qui les rouvre. Seul un chemin accordé entre dans la liste. Demandé par l'auteur pour Aria MD |
| #172 | Module en option `liens` : `Appli::liens(&[hôtes])` et `ouvrirLien`, une page HTTPS d'un hôte déclaré dans le navigateur de l'utilisateur, l'adresse vérifiée en entier. Proposé par Aria Pilote |
| #173 | `telechargement::telecharger_avec_jeton` : le jeton d'une source à compte vers son seul hôte, jamais vers une redirection ailleurs ; sa valeur n'apparaît dans aucun message. Proposé par Aria Pilote |
| #174 | Cœur, module `reserve` (fonction `droits`) : dit pourquoi un dossier n'est pas réservé aux administrateurs (propriétaire, droits d'écriture, parent qu'on peut renommer, lien, jonction, partage réseau). Première brique du code de la décision 0017 ; rien ne l'appelle encore |
| #176 | Interface : page `pleineHauteur` (elle ne défile plus), `Panneau etire` et `ZoneDepot etire` qui prennent la hauteur qui reste ; l'intérieur d'un panneau étiré par une grille remplit sa hauteur, plus de bande du liseré (#147). Demandé par Aria MD |
| #177 | Socle commun : `tools\nettoyer.ps1`, la place des compilations (dossiers `target` de Cargo, `.work\sortie`, `.work\release`, `dist`), pour un dépôt ou tous les `Aria-*` d'un dossier, après accord ; jamais à travers une jonction. Proposé par Aria Vault |

### À reporter dans les applis

**Socle commun** : `tools/publier.ps1` est ajouté à `tools/socle.txt` ; `.\tools\verifier-socle.ps1` le signale absent
dans chaque appli, à reprendre tel quel du modèle. De même `tools/vitrine.ps1`, `tools/nettoyer.ps1` et
`docs/decisions/0017-appli-elevee-dossier-reserve.md` (nouveaux), puis `tools/proteger-depot.ps1`,
`tools/verifier-release.ps1`, `docs/RECETTE.md`, `docs/CONTRAT.md`, `CONTRIBUTING.md` et
`.github/pull_request_template.md`, que le même script signale en retard.

**README et fiche** (fichiers à marqueurs, que `verifier-socle.ps1` ne compare pas) : reprendre du squelette l'en-tête
de vitrine (badges, lien de téléchargement, capture une fois `docs/capture.png` faite), la fin de « Compiler
soi-même », et la ligne `recents.json` pour une appli qui garde des fichiers récents ; garder les lignes sous 120
caractères. Dans la fiche, ajouter « Topics GitHub » et « Capture du README ».

**Geste à faire dans chaque appli**, une fois la fiche à jour : `.\tools\vitrine.ps1 -Montrer`, puis
`.\tools\vitrine.ps1` ; poser l'image de partage à la main si le script la signale.

**Selon l'appli** : `retour="Retour à …"` pour une appli à une seule page ; `parametres` pour ses propres réglages ;
`Appli::fichiers_recents()` pour une appli à documents (Aria MD peut retirer son `appli/src/recents.rs`) ; la fonction
`liens` et `Appli::liens` pour une appli qui ouvre des pages web (son propre appel à `ShellExecuteW` disparaît, et ses
hôtes vont dans « Connexions sortantes ») ; `telecharger_avec_jeton` pour un téléchargement à compte (Aria Pilote peut
retirer le suivi des redirections à la main de `appli/src/huggingface.rs`) ; `pleineHauteur` et `etire` pour une page qui
remplit la fenêtre (Aria MD peut retirer ses règles qui visent `.page`, `.zone` et `.dedans`).

**Appli qui sert en arrière-plan et doit reprendre à l'ouverture de session** (un coffre, un service local) :
`.demarrage_attendu()` dans son `main.rs`, à décider avec sa fiche.

**Appli issue d'une refonte** : si elle ne déclare pas encore `Appli::ancienne_version`, relever sur un poste où
l'ancienne version a tourné ce qu'elle a laissé (exe, journal, entrée de `Run`, dossiers dans `AppData`) et le déclarer
(voir `socle/LISEZ-MOI.md`, « Ranger l'ancienne version »).

**Workflow « Monter le socle »** (fichier à marqueurs, que `verifier-socle.ps1` ne compare pas) : reprendre
`.github/workflows/monter-socle.yml` du modèle et retirer le bloc `MODELE:debut` … `MODELE:fin` (le `if:` qui écarte
le dépôt modèle, et son commentaire). À faire à la main dans chaque appli : la PR de montée ne touche pas ses
workflows.

**Geste à faire dans chaque appli**, une fois : `.\tools\proteger-depot.ps1` dit si Actions peut ouvrir des PR.
Sinon, au choix, autoriser ce droit (la commande est affichée) ou ouvrir à la main la PR que l'issue décrira. Une branche
`deps/socle-vX.Y.Z` restée sans PR (Aria MD et Aria JDR ont `deps/socle-v2.5.0`) se supprime à la main une fois la
montée faite :

```powershell
git push origin --delete deps/socle-v2.5.0
```

## v2.6.0

Ce que la refonte d'Aria Pilote a demandé au socle : une liste de travail dans le menu latéral, une page pleine, des
dossiers gardés à l'effacement des données, un fond par défaut choisi par l'appli ; le fond animé qui tournait encore
fenêtre réduite ; une fenêtre vide qui se dit enfin ; PSScriptAnalyzer dans les tests locaux. Rien ne casse : une appli
passe de la v2.5.x à la v2.6.0 par la PR « Monter le socle » et garde son comportement, avec en plus la pause du fond
fenêtre réduite et la détection de la fenêtre vide, qui n'attendent rien d'elle.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #138 | Interface et cœur : snippet facultatif `menu(page, outils)` de `Fenetre`, un contenu propre à l'appli dans le menu latéral, sous ses familles, avec son propre défilement ; le menu passe alors à 256 px et la famille du socle (Journal, Paramètres) descend en bas, sans titre. `Appli::fond_par_defaut(minimum, maximum)` pour le nombre d'éléments du fond au premier lancement. Contrat, « Menu latéral » et « Fond animé ». Demandé par Aria Pilote |
| #141 | Cœur et interface : `Appli::garder_a_l_effacement(&[(nom, pourquoi)])`, des dossiers du dossier de données que « Supprimer aussi mes données » garde (une ancienne version reprise sur place, des modèles lourds) ; le dialogue de désinstallation les nomme, la copie de fin n'efface plus alors que `cache\` en dernier. Une page de `Famille` peut se déclarer `pleine` et prendre toute la largeur. Contrat, « Désinstallation » et « Taille ». Demandé par Aria Pilote |
| #144 | Correctif : le fond animé tournait encore fenêtre réduite (WebView2 laisse `document.hidden` à faux). Le cœur annonce la fenêtre réduite, rangée ou ramenée (événement `visibilite`, commande `fenetre_affichee`) et le fond se met en pause ; il ne dessine plus que 30 images par seconde (`IMAGES_PAR_SECONDE`). Mesuré sur un exe du squelette : réduite, de 35 à 40 % d'un cœur à moins de 1 % ; affichée, charge divisée par deux à quatre. Constat d'Aria Pilote (#143) |
| #145 | Fenêtre vide détectée : l'interface s'annonce au cœur (`interface_montee`, « interface montée » au journal) ; sans ce signal 30 s après l'ouverture, ligne « plantage » et boîte de Windows ; les erreurs JavaScript vont au journal (`erreur_interface`, cinq par lancement). `tester-squelettes.ps1` attend ce signal de l'exe compilé. Le `tester.ps1` de la stack lance PSScriptAnalyzer à la version de `tests.yml`. Recette : le piège `freezePrototype`. Proposé par Aria Pilote |

### À reporter dans les applis

**Socle** : la PR « Monter le socle » passe `aria-coeur` et `aria-interface` à la v2.6.0. Pas de changement de format
de `reglages.json`.

**Socle commun** (`.\tools\verifier-socle.ps1` les signale ; à recopier tels quels) : modifiés `docs/CONTRAT.md` et
`docs/RECETTE.md`.

**Fichiers de la stack, à reporter à la main** (hors du socle commun) : `tools\tester.ps1`, le contrôle
PSScriptAnalyzer (#145).

**Code de l'appli** : rien d'obligatoire. Une appli qui animait son propre fond hors de `FondAnime` écoute l'événement
`visibilite` (`ecouter`, `fenetreAffichee`) et retire tout contournement de la fenêtre réduite ; une appli qui charge
une bibliothèque qui écrit sur un prototype le vérifie sur l'exe (`freezePrototype`). Au besoin : `menu` de `Fenetre`,
page `pleine`, `Appli::garder_a_l_effacement` (et le README dit ce qui reste après « Supprimer aussi mes données »),
`Appli::fond_par_defaut`.

**Recette** : les nouvelles lignes de `docs/RECETTE.md` (fenêtre jamais vide, « interface montée » au journal).

## v2.5.0

Ce que la refonte d'Aria Vault a appris au socle : un client HTTPS partagé, un plantage qui se dit, des secrets qui
attendent l'identité, une reprise sur place, un démarrage avec Windows qui suit l'exe, le rangement de l'ancienne
version, les lignes de l'appli dans le menu de l'icône ; et la cartouche de famille autour du A (décision 0016). Rien
ne casse : une appli passe de la v2.4.x à la v2.5.0 par la PR « Monter le socle » et garde son comportement, sauf le
logo, qui se refait par `tools\icone.ps1` (voir « À reporter »).

### Ce qui change

| PR | Sujet |
| --- | --- |
| #123 | Cœur : `reprise::une_fois` reprend sur place, quand l'ancien dossier est le dossier de données lui-même. La copie laisse de côté `sauvegardes\`, `cache\` et `programme\`, et ne recopie jamais le dossier où elle s'écrit : avant, elle se recopiait sans fin. Contrat, « Reprise des données » |
| #124 | Cœur : une panique est notée au journal (genre « plantage », message et endroit), puis une boîte de Windows la dit avant l'arrêt de l'exe (`panic = "abort"`) : plus de fermeture sans un mot. Contrat, « Plantage » |
| #125 | Cœur : module `http` (fonction `http`, activée par `fenetre` et `telechargement`) : `http::client(delai)` et `http::configuration()`, HTTPS seul, par SChannel, avec les certificats et le proxy de Windows. `clippy.toml` refuse les clients `ureq` construits à la main (`disallowed-methods`) : le fournisseur TLS par défaut d'`ureq` paniquait au premier appel HTTPS |
| #126 | Interface : `outils.ouvrir(page)`, pour qu'une page en ouvre une autre (`pageExiste`, testé) |
| #127 | Cœur : `secrets` refuse de chiffrer tant que l'identité n'est pas définie (`identite::est_definie`) : un secret chiffré sous le nom d'essai ne se relisait plus. Contrat, « Secrets » |
| #128 | Recette (« Connexions sortantes » essayées en vrai) et CONTRIBUTING (« Dépanner l'exe ») |
| #129 | Stack : `tools\tester.ps1` lance `cargo check` sans les dépendances de test (une fonction manquante ne se cache plus derrière elles) ; `vite.config.ts` sort `aria-interface` du pré-empaquetage de Vite, qui plantait avec le paquet installé depuis l'archive |
| #130 | Cœur : la case « Démarrer avec Windows » n'est cochée que si l'entrée de `Run` lance l'exe en cours (`demarrage::lance`) ; l'exe installé reprend à son lancement une entrée qui lance un autre exe (`demarrage::windows::suivre`), comme celle de l'ancienne version d'une refonte. Contrat, « Démarrage avec Windows » |
| #131 | Recette : pour la première version sur le socle, la mise à jour de l'ancienne version accepte la release, et l'ancien exe ne démarre plus avec Windows |
| #132 | Cœur et interface : les lignes propres à l'appli dans le menu de l'icône (`Appli::menu_icone`, `EntreeMenu::agir`, `EntreeMenu::aller_a`, `Appli::sur_menu`, `icone::activer_entree` pour griser une ligne). `socle/LISEZ-MOI.md` dit aussi comment l'appli règle l'état de l'icône (`icone::changer`) |
| #133 | Logo : la cartouche de famille (décision 0016). `docs/logo.svg` devient le A commun, dans le socle commun ; `docs/symbole.svg` est le seul dessin de l'appli ; `tools\icone.ps1` assemble la cartouche, la mini-cartouche (icône Windows, menu latéral) et l'aperçu GitHub, puis les rend. `init.ps1 -Symbole` (`-ElementOrange` reste accepté) |
| #134 | Dépendances : `serde_json` 1.0.157 (RUSTSEC-2026-0649) |
| #135 | Squelette : une ligne de menu de l'icône et le motif du fond branchés en exemple ; recette : l'icône suit le métier, le fond est celui de la fiche |
| #136 | Cœur et interface : ranger ce que l'ancienne version a laissé (`ancienne_version`, `Appli::ancienne_version`), depuis un panneau des Paramètres, avec accord, dans `sauvegardes\ancienne-version-<date>\`, sans rien supprimer. Contrat, « Reprise des données » |

### À reporter dans les applis

**Socle** : la PR « Monter le socle » passe `aria-coeur` et `aria-interface` à la v2.5.0. Pas de changement de format
de `reglages.json`.

**Socle commun** (`.\tools\verifier-socle.ps1` les signale ; à recopier tels quels) : nouveau
`docs/decisions/0016-cartouche-de-famille.md` ; `docs/logo.svg` (le A de la famille, qui remplace celui de l'appli) ;
modifiés `CONTRIBUTING.md`, `docs/CONTRAT.md`, `docs/RECETTE.md`, `docs/decisions/LISEZ-MOI.md` et
`tools/socle.txt`.

**Fichiers de la stack, à reporter à la main** (hors du socle commun) :
- `clippy.toml` : la liste `disallowed-methods` (#125) ;
- `tools\tester.ps1` : le contrôle `cargo check --workspace --locked` (#129) ;
- `interface\vite.config.ts` : `optimizeDeps: { exclude: ['aria-interface'] }` (#129) ;
- `tools\icone.ps1` : le nouveau script entier (#133).

**Logo** : dessiner le symbole de l'appli dans `docs/symbole.svg` (l'ancien élément orange peut servir de départ),
reprendre `docs/logo.svg` du modèle, lancer `.\tools\icone.ps1`, puis déposer `docs/apercu-github.png` dans les
réglages du dépôt (Social preview, à la main). La ligne de la fiche devient « Symbole de la cartouche ».

**Code de l'appli** :
- un client HTTP construit avec `ureq` passe par `aria_coeur::http::client` (clippy le refuse sinon) ;
- un outil en ligne de commande ou un test qui touche aux secrets appelle d'abord `identite::definir` ;
- une appli en arrière-plan règle l'état de son icône par `icone::changer` à chaque changement de son métier, et
  déclare ses lignes de menu par `Appli::menu_icone` si elle en a ;
- une appli issue d'une refonte déclare les restes de son ancienne version par `Appli::ancienne_version`.

**Recette** : les nouvelles lignes de `docs/RECETTE.md` (connexions sortantes, première version sur le socle, icône
de notification, fond de la fiche).

## v2.4.0

Le motif du fond animé fourni par l'appli et une mise à jour refusée quand l'appli est occupée (demandés par Aria
JDR), une page large et la limite des copies d'un fichier souvent réécrit (demandés par Aria MD), et la règle de
sobriété du contrat. Rien ne casse : une appli passe de la v2.3.x à la v2.4.0 par la PR « Monter le socle », et garde
son comportement tant qu'elle n'utilise pas ces nouveautés.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #112 | Interface : prop facultative `motif` de `Fenetre` (et de `FondAnime`), de type `MotifFond` : une fonction qui dessine un élément à un instant donné (contexte du canvas, position, taille, avancée de 0 à 1, couleur, ratio de l'écran, zone, et `HasardElement` : ligne, retard, angle de départ, sens, trois valeurs libres). Types `MotifFond`, `ElementFond` et `HasardElement` exportés. Les règles du fond restent dans `fond.ts`, qui gagne `tirerElement`, `placer` et `dessinerPassage`, testés. Un motif qui lève une erreur arrête le fond au lieu d'échouer à chaque image |
| #112 | Cœur : `Appli::empecher_mise_a_jour(occupee)`, où `occupee: impl Fn(&AppHandle) -> Option<String> + Send + Sync + 'static` rend la raison quand l'appli est occupée ; `installer_mise_a_jour` la demande avant le téléchargement et juste avant d'installer, et rend « mise à jour impossible pour l'instant : <raison> », que le dialogue affiche tel quel |
| #112 | Contrat (« Fond animé », « Mises à jour »), guide, recette et `socle/LISEZ-MOI.md` |
| #114 | Contrat : section « Sobriété » (rien ne travaille pour l'affichage fenêtre cachée, événements plutôt que boucle, écritures groupées, réglage de performance mesuré) ; décision 0015 ; recette, case « Fenêtre cachée » dans « Budget » |
| #115, #116 | Dépendances npm mineures du socle et du squelette |
| #117 | CI : codeql-action 4.39.5 et install-action 2.90.11, aussi dans `_socle/outils.txt` de la stack |
| #118 | Interface : une page peut se déclarer `large` dans sa famille et va jusqu'à 1760 px (`pageLarge`, testé ; le banc de rendu mesure la largeur des pages). Contrat, « Taille ». Demandé par Aria MD |
| #119 | Cœur : `fichiers::reecrire_en_gardant` et `sauvegardes::elaguer`, pour une appli qui ne garde que les copies les plus récentes d'un fichier qu'elle réécrit souvent. Sans ces appels, rien n'est supprimé. Contrat, « Fichiers et dossiers ». Demandé par Aria MD |

### À reporter dans les applis

**Socle** : la PR « Monter le socle » passe `aria-coeur` et `aria-interface` à la v2.4.0. Pas de changement de format
de `reglages.json`.

**Socle commun** (`.\tools\verifier-socle.ps1` les signale ; à recopier tels quels) : nouveau
`docs/decisions/0015-sobriete.md` ; modifiés `docs/CONTRAT.md`, `docs/GUIDE.md`, `docs/RECETTE.md`,
`docs/decisions/LISEZ-MOI.md` et `tools/socle.txt`.

**Fichiers à marqueurs, à reporter à la main** (Dependabot le propose aussi) : `taiki-e/install-action` en v2.90.11
dans `.github/workflows/tests.yml` et `release.yml`.

**Code de l'appli** : rien d'obligatoire. Une appli avec une page de travail large la déclare `large` dans sa famille ;
une appli qui réécrit souvent un même fichier peut passer de `fichiers::reecrire` à `reecrire_en_gardant`, et sa fiche
dit alors combien de copies elle garde. Une appli vérifie aussi qu'elle respecte « Sobriété ». Une appli dont la fiche décrit un motif le passe à `Fenetre` (`motif`), et
retire sa propre copie du fond animé si elle en avait une. Une appli qui ne doit pas se mettre à jour pendant un
travail en cours appelle `Appli::empecher_mise_a_jour` dans son `main.rs`, et le dit dans sa fiche.

**Recette** : la nouvelle ligne de la section « Mise à jour » de `docs/RECETTE.md`, pour une appli qui refuse la mise à
jour quand elle est occupée.

## v2.3.0

Les versions d'essai (`X.Y.Z-essai.N`), publiées en préversion : le socle lit leur version et leur propose la version
publiée qu'elles préparent, et la chaîne de release les accepte (décision 0014). La recette sait aussi mesurer le budget
de la fiche. Rien ne casse : une appli passe de la
v2.2.x à la v2.3.0 par la PR « Monter le socle », et n'a rien d'autre à faire si elle ne publie pas de version d'essai.
Cette version reprend aussi la v2.2.1 (fenêtre déplaçable par toute la bande du haut, mise en page tenue de 900 × 600),
qui n'a jamais été publiée à part : une appli en v2.2.0 reçoit les deux d'un coup.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #103, #104 | Reprise de la v2.2.1 (voir sa section plus bas) : bande du haut qui déplace la fenêtre, mise en page de 900 × 600 au plein écran, banc de rendu `npm run rendu` |
| #108 | Socle : `mises_a_jour::{SUFFIXE_ESSAI, Actuelle, lire_actuelle}` ; `analyser` prend une `impl Into<Actuelle>` (un `Version` passe encore tel quel) ; `identite::est_essai()` ; la fenêtre cherche sa mise à jour par `lire_actuelle` : une version d'essai ne la cherchait jamais, faute de pouvoir lire sa propre version |
| #108 | Chaîne de release : `version.ps1` de la stack rust-tauri et `verifier-release.ps1` acceptent `X.Y.Z-essai.N` et le tag `vX.Y.Z-essai.N` ; `release.yml` crée la release d'une version d'essai en préversion (`--prerelease`) |
| #108 | `tools\tester.ps1` : tags d'essai acceptés ou refusés, `version.ps1` de la stack sur quatre versions ; décision 0014, contrat, recette, guide |
| #109 | Recette : nouvelle section « Budget », deux cases à cocher sur la prerelease. Mémoire au repos : l'appli sur l'Accueil, sans tâche ni action pendant deux minutes, processus WebView2 compris, relevée dans le Gestionnaire des tâches. Délai d'ouverture : du double clic sur l'exe à la fenêtre utilisable, sur trois lancements, le plus lent retenu. La taille de l'exe vient toujours de `BUILDINFO.txt` |

### À reporter dans les applis

**Socle** : la PR « Monter le socle » passe `aria-coeur` et `aria-interface` à la v2.3.0. `aria-interface` porte les
corrections de la v2.2.1 (bande du haut, mise en page). Pas de changement de format de `reglages.json`.

**Socle commun** (`.\tools\verifier-socle.ps1` les signale ; à recopier tels quels) : nouveau
`docs/decisions/0014-versions-d-essai.md` ; modifiés `docs/CONTRAT.md`, `docs/GUIDE.md`, `docs/RECETTE.md`,
`docs/decisions/LISEZ-MOI.md`, `docs/releases/LISEZ-MOI.md`, `tools/verifier-release.ps1`, `tools/socle.txt`. Une appli
encore en v2.2.0 reprend aussi ceux de la v2.2.1 (`docs/CONTRAT.md`, `docs/GUIDE.md`, `docs/RECETTE.md`, voir plus bas).

**Fichiers à marqueurs, à reporter à la main** :

| Fichier | Ce qui change |
| --- | --- |
| `.github/workflows/release.yml` | étape « Release en brouillon » : `$options = @('--draft', '--verify-tag')`, plus `--prerelease` quand le tag finit par `-essai.N` |
| `tools/version.ps1` | copié de `stacks/rust-tauri/tools/version.ps1` : le motif de version devient `X.Y.Z` ou `X.Y.Z-essai.N` |

**Recette** : la section « Budget » de `docs/RECETTE.md` : les deux valeurs relevées se comparent à la ligne « Budget »
de la fiche de l'appli, et un budget dépassé se dit dans les notes de la version (`docs/CONTRAT.md`, Cap). Et la nouvelle
ligne de la section « Mise à jour », pour une appli qui publie des versions d'essai. Une appli encore en v2.2.0 fait aussi
la section « Fenêtre », et vérifie à 900 × 600 ses pages qui posent leurs propres cases ou rangées de boutons (règle
Taille du contrat).

**Gestes à la main** : aucun pour une appli qui ne publie pas de version d'essai. Une appli qui avait porté ces fonctions
chez elle (version d'essai, lecture de sa version, préversion) reprend les fichiers du socle commun tels quels, retire
ses copies de `Actuelle` et de `lire_actuelle` au profit de celles du socle, et garde dans sa fiche, comme écarts, ce que
le contrat écarte encore pour ses versions d'essai.

## v2.2.1

La fenêtre se déplace par toute la bande du haut, et sa mise en page tient de la plus petite taille (900 × 600) au
plein écran. Rien ne casse : une appli passe de la v2.2.0 à la v2.2.1 par la PR « Monter le socle ».

### Ce qui change

| PR | Sujet |
| --- | --- |
| #103 | Bande du haut : la barre de titre entière (chemin et pastilles compris) et le bloc du logo du menu latéral déplacent la fenêtre ; seuls réduire, agrandir et fermer restent à part. Fenêtre étroite : le chemin et chaque pastille tiennent sur une ligne (sous 1060 px, le détail d'une pastille passe dans son infobulle), le texte d'une case reste à côté d'elle, les boutons des raccourcis restent alignés, la phrase du bandeau se replie au lieu d'être coupée. Banc de rendu `npm run rendu` dans `socle/interface` : cinq tailles, de 900 × 600 à 2560 × 1440, contrôlées à chaque PR du modèle |

### À reporter dans les applis

**Socle** : la PR « Monter le socle » passe `aria-coeur` et `aria-interface` à la v2.2.1. `aria-coeur` ne change pas
de contenu ; `aria-interface` porte les corrections. Pas de changement de format de `reglages.json`.

**Socle commun** (`.\tools\verifier-socle.ps1` les signale ; à recopier tels quels) : modifiés `docs/CONTRAT.md`
(Fenêtre, nouvelle règle Taille), `docs/GUIDE.md` (nouvelle section « La fenêtre ») et `docs/RECETTE.md` (nouvelle
section « Fenêtre »).

**Code de l'appli** : une page de l'appli qui pose ses propres cases ou rangées de boutons suit la règle Taille du
contrat ; la vérifier à 900 × 600.

**Recette** : la section « Fenêtre » de `docs/RECETTE.md`.

## v2.2.0

Les cinq modules en option du contrat, par l'API de Windows et sans greffon Tauri (décision 0011), et l'annulation
des tâches longues rendue testable. Rien ne casse : une appli passe de la v2.1.0 à la v2.2.0 par la PR « Monter le
socle », et n'active un module que si elle le veut.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #95 | Module « Fichiers et dossiers » (`fichiers`) : fenêtres « Ouvrir », « Enregistrer » et « Choisir un dossier » de Windows, glisser-déposer (`ZoneDepot`), fichiers ouverts depuis l'Explorateur, chemins accordés, copie avant réécriture (`fichiers::reecrire`), associations de types de fichiers dans `HKCU`, retirées à la désinstallation ; décision 0011 |
| #96 | Module « Notifications » (`notifications`) : notifications de Windows, réglage `notifications`, aucune quand la fenêtre est devant, un clic ramène la fenêtre, inscription retirée à la désinstallation |
| #97 | Module « Raccourcis clavier globaux » (`raccourcis`) : déclarés par l'appli, modifiables et coupables dans les Paramètres (réglage `raccourcis`), conflits signalés, jamais forcés |
| #98 | Module « Droits administrateur » (`droits`) : une opération déclarée, lancée seule par une copie élevée de l'exe après l'accord de Windows ; empreinte de l'exe et absence de `.dll` vérifiées |
| #99 | Module « Échanges entre applis » (`echanges`) : service sur `127.0.0.1`, port fixe ou libre annoncé dans `.Aria\echanges\`, jeton, `POST` seulement, accord de l'utilisateur pour une action ; `echanges::appeler` |
| #100 | Tâches longues : annulation testée dans le socle ; essai de 10 s dans le squelette (exemple à retirer d'une appli réelle) |
| #101 | Décisions 0012 (sauvegarde hors du PC par un export chiffré) et 0013 (fin de vie par une version d'adieu) |

### À reporter dans les applis

**Socle** : la PR « Monter le socle » passe `aria-coeur` et `aria-interface` à la v2.2.0. `reglages.json` gagne
`notifications` et `raccourcis`, lus avec leur valeur par défaut : pas de changement de format. Un module s'active par
sa fonction dans `appli/Cargo.toml` (`features = ["fenetre", "fichiers", …]`) ; son mode d'emploi est dans
`socle/LISEZ-MOI.md`, et la fiche de l'appli le déclare.

**Socle commun** (`.\tools\verifier-socle.ps1` les signale ; à recopier tels quels) : nouveaux
`docs/decisions/0011-modules-par-windows.md`, `0012-sauvegarde-hors-du-pc.md`, `0013-fin-de-vie-d-une-appli.md` ;
modifiés `docs/CONTRAT.md` (modules en option), `docs/GUIDE.md` (fichiers, notifications, raccourcis, droits,
échanges), `docs/RECETTE.md` (modules en option, tâche longue), `docs/decisions/LISEZ-MOI.md`, `tools/socle.txt`.

**Fichiers à marqueurs, à reporter à la main** :

| Fichier | Ce qui change |
| --- | --- |
| `docs/FICHE.md` | « Droits administrateur » nomme les opérations élevées ; « Écritures hors du dossier de données » cite les associations, l'inscription aux notifications et l'annonce des échanges |

**Recette** : la section « Modules en option » de `docs/RECETTE.md`, pour chaque module activé.

## v2.1.0

Deux retours de la recette de la v2.0.0 et une protection de la chaîne d'outils. Rien ne casse : une appli passe de
la v2.0.0 à la v2.1.0 par la PR « Monter le socle ».

### Ce qui change

| PR | Sujet |
| --- | --- |
| #91 | Dependabot ne monte plus `aria-coeur` ni `aria-interface` seul (le workflow « Monter le socle » les monte ensemble) ; `build.ps1` et `tools\tester.ps1` refusent un Rust installé pour l'hôte GNU et disent comment passer à MSVC (décision 0010) |
| #92 | Réglages : le journal dit quels champs ont changé (`fond.vitesse : normale → rapide`, secrets masqués) ; avant de restaurer une sauvegarde, le Journal montre ce qui changerait (commande `comparer_sauvegarde`) |
| #93 | Désinstallation : case « Supprimer aussi mes données », décochée d'office ; cochée, tout le dossier de données est effacé une fois l'appli fermée, jamais le dossier commun `.Aria` |

### À reporter dans les applis

**Socle** : la PR « Monter le socle » passe `aria-coeur` et `aria-interface` à la v2.1.0 ; rien d'autre à faire dans
le code de l'appli.

**Socle commun** (`.\tools\verifier-socle.ps1` les signale ; à recopier tels quels) : modifiés `docs/CONTRAT.md`
(Désinstallation), `docs/GUIDE.md` (Désinstaller) et `docs/RECETTE.md` (réglages changés, restauration, effacement des
données).

**Fichiers du squelette, à reporter à la main** :

| Fichier | Ce qui change |
| --- | --- |
| `.github/dependabot.yml` | `ignore: - dependency-name: "aria-coeur"` dans le bloc `cargo`, `ignore: - dependency-name: "aria-interface"` dans le bloc `npm` |
| `build.ps1`, `tools/tester.ps1` | contrôle de l'hôte Rust (MSVC) au début, sous Windows |

**Recette** : les trois nouvelles lignes de `docs/RECETTE.md` (« Restauration et désinstallation »).

## v2.0.0

Socle partagé au lieu de copié, installation pour toutes les applis, modèles et moteurs partagés : décisions 0007
à 0010. La v1 est gelée : plus aucune appli n'est créée avec elle.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #76 | Décisions d'architecture : 0007 à 0010, la v2 du modèle |
| #77 | Contrat v2 et recette commune (`docs/RECETTE.md`) |
| #78 | Socle Rust partagé : crate `aria-coeur` dans `socle/coeur`, fenêtre Tauri comprise ; le squelette ne garde que son identité et ses commandes |
| #79 | Interface partagée : paquet `aria-interface` dans `socle/interface` (thème, composants, fenêtre, dialogues, Journal, Paramètres, installation, menu de l'icône) |
| #81 | Publication du socle : release du dépôt modèle avec l'archive `aria-interface-X.Y.Z.tgz` (`socle-release.yml`), PR hebdomadaire « Monter le socle » dans chaque appli (`monter-socle.yml`), CodeQL du modèle sur le Rust et le TypeScript du socle |
| #83 | Corrections de l'audit : raccourci du Bureau jamais remplacé s'il pointe ailleurs (I1), réglages au format versionné, lus champ par champ et sauvegardés avant réécriture (I2), tailles plafonnées des mises à jour (M4), copies et mesures hors du fil de la fenêtre (M5), noms réservés de Windows refusés pour les secrets (M6), notes, init.ps1 et modèle de PR (M3, M8 à M12) |
| #84 | Installation pour toutes (décision 0008) : plus de lancement sans installation ni de `--portable`, « Annuler » ferme l'appli, l'aperçu du zip demande de décompresser d'abord ; `init.ps1` perd l'option `-Installation` et les squelettes la clé `nonFournis` |
| #85 | Parcours communs du socle : assistant de premier lancement, bouton « Restaurer » des sauvegardes, tâches longues (progression, annulation, pastille), reprise des données d'une ancienne version, focus visible sur les boutons et les onglets, contraste de la palette vérifié |
| #86 | Modules du dossier commun (décision 0009) : `telechargement` (téléchargement vérifié), `moteur` (moteurs partagés, plage de versions, essai après mise à jour, registre d'usage), `carte-graphique` ; `socle/LISEZ-MOI.md` |
| #87 | Guide commun des applis (`docs/GUIDE.md`, au socle) et fiche projet v2 (socle, modules, moteurs et modèles, données reprises) |

### À reporter dans les applis

**Socle commun** (`.\tools\verifier-socle.ps1` les signale ; à recopier tels quels) :

- nouveaux : `docs/decisions/0007-socle-partage.md`, `0008-installation-pour-toutes.md`,
  `0009-modeles-et-moteurs-partages.md`, `0010-windows-x64-seul.md` ;
- nouveaux : `docs/RECETTE.md`, `docs/GUIDE.md` ;
- modifiés : `docs/CONTRAT.md` (v2), `docs/decisions/0002-exe-portable.md`, `docs/decisions/LISEZ-MOI.md`,
  `tools/socle.txt`, `.github/pull_request_template.md`.

## v1.1.0 (proposée, pas encore taguée)

### Ce qui change

| PR | Sujet |
| --- | --- |
| #58 | Contrat public : `docs/CONTRAT.md`, au socle |
| #59 | Une promesse longue ne casse plus rustfmt dans l'appli créée |
| #60 | Désinstallation : bouton « Désinstaller » dans les Paramètres |
| #61 | Sans dépendance : WebView2 détecté, runtime Visual C++ vérifié |
| #62 | CI : analyse des scripts PowerShell par PSScriptAnalyzer |
| #63 | Dépendances Rust : cargo deny, liste des licences par cargo-about |
| #64 | Dépendances : cookie 0.18.3 (faille) |
| #65 | Dépendances : time remplace chrono dans le cœur |
| #66 | CI : Node.js épinglé par `.node-version` |
| #68 | Release : signature Authenticode par SignPath, préparée et coupée |
| #69 | Diagnostic : bouton « Exporter le diagnostic » |
| #70 | Fiche : cap de la prochaine version et budgets ; taille de l'exe dans `BUILDINFO.txt` |
| #71 | Décisions d'architecture : `docs/decisions/` |
| #72 | `CONTRIBUTING.md` |
| #73 | Ce journal |
| #74 | État de la flotte : `tools/etat-flotte.ps1` et `docs/APPLIS.md`, réservés au modèle |

Pas encore faits, faute des clés minisign : signature des mises à jour, canal d'essai, recette et chaîne de release
complète.

### À reporter dans les applis

**Socle commun** (`.\tools\verifier-socle.ps1` les signale ; à recopier tels quels) :

- nouveaux : `docs/CONTRAT.md`, `CONTRIBUTING.md`, `PSScriptAnalyzerSettings.psd1`, `docs/decisions/` (sept fichiers) ;
- modifiés : `tools/socle.txt`, `tools/verifier-release.ps1` (empreinte de `Cargo.lock` dans `LICENCES-TIERS.txt`),
  `docs/releases/LISEZ-MOI.md`.

**Fichiers à marqueurs, à reporter à la main** (en remplaçant `{{NOM}}` par le nom de l'appli) :

| Fichier | Ce qui change |
| --- | --- |
| `.github/workflows/tests.yml` | étape « Analyse des scripts PowerShell » |
| `.github/workflows/tests.yml`, `release.yml` (bloc des outils) | `setup-node` par `node-version-file: .node-version` ; `taiki-e/install-action` (cargo-deny 0.20.2, cargo-about 0.9.3) |
| `.github/workflows/release.yml` | trois étapes de signature SignPath (coupées), `timeout-minutes: 60`, `actions: read`, gestes d'activation en tête |
| `.github/ISSUE_TEMPLATE/bug.yml` | champ « Diagnostic » à la place de « Extrait du journal » |
| `tools/empaqueter.ps1` | taille de l'exe dans `BUILDINFO.txt` |
| `README.md` | Windows 11 ou 10 22H2, « Si ça ne marche pas », « Désinstaller », signalement par le diagnostic, cargo-deny, `.node-version`, lien vers la politique de signature |
| `docs/FICHE.md` | quatre lignes : objectif de la prochaine version, non-objectifs, plateformes, budget |
| `docs/POLITIQUE-SIGNATURE.md` | nouveau |
| `LICENCES-TIERS.txt` | les blocs « Tauri » et « Autres crates » deviennent la partie générée (lignes repères) |

**Squelette rust-tauri** (à reporter fichier par fichier, ou par une migration de l'appli) : `.node-version`,
`deny.toml`, `about.toml`, `about.hbs`, `tools/licences-rust.ps1`, `tools/tester.ps1` (runtime Visual C++,
cargo deny), `coeur` (désinstallation, diagnostic, `time` au lieu de `chrono`, `#[rustfmt::skip]` sur `PROMESSE`),
`appli` (désinstallation, WebView2, diagnostic), interface (Paramètres, Journal, dialogue de désinstallation),
`Cargo.lock` (cookie 0.18.3, time).

**Gestes à la main** :

- compléter les quatre nouvelles lignes de `docs/FICHE.md` : `verifier-release.ps1` les exige avant une version ;
- avant la prochaine version : `.\tools\licences-rust.ps1` (cargo-about 0.9.3) ;
- rien pour la signature SignPath tant que l'appli n'est pas acceptée par la fondation ; avant de l'activer :
  ZedjeK/Aria-Modele#67 (signature dans un job séparé).

## v1.0.0

Première version publiée du modèle : stack `rust-tauri` seule, contrat des applis tenu par le squelette (dossier de
données, journal, secrets DPAPI, icône de notification, démarrage automatique, installation par l'exe, mises à jour
vérifiées), interface sur le modèle d'Aria Studio et d'Aria Cockpit.
