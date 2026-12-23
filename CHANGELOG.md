# Journal des versions

Un bloc par version, le plus récent en haut. Les notes complètes d'une version
sont dans `docs/releases/`.

## Non publié

## 1.0.0

### Modifié

- L'appli repart sur le socle commun des applis Aria (Rust, Tauri et Svelte), à la place de Go et Wails.
- Les réglages de la 0.12 sont repris à la première ouverture ; ses restes se retirent avec ton accord.
- Profils VPN : les clés sont chiffrées une par une ; le reste d'un profil (serveur, adresses, clé publique) se lit
  maintenant en clair dans les réglages de l'appli, et le diagnostic exporté ne le recopie pas.
- Nouveau logo : la cartouche de la famille Aria, avec un bouclier mi-parti.
- L'interface tourne sans droits ; seul un processus à part, qui ne fait que des opérations nommées, les a.
- Le résolveur Unbound et le pilote WireGuard sont livrés à côté de l'exe, et vérifiés avant chaque usage.
- Les fichiers du résolveur (configuration, journal d'Unbound, liste de blocage, photo du DNS) passent dans
  `%ProgramFiles%\Aria-Shield\resolveur` : un `C:\ProgramData` ouvert à tous les utilisateurs ne bloque plus le
  résolveur, et la désinstallation retire aussi ce dossier. « Retirer la 0.12 » range l'ancien dossier
  `%ProgramData%\AriaShield`.
- Le journal d'Unbound, qui nomme les sites bloqués, est effacé quand le résolveur s'arrête.
- Le DNS de Windows se règle par ses propres API, sans PowerShell, et suit les changements de cartes réseau.
- Après un plantage ou une coupure de courant, l'Accueil dit que le DNS de Windows est resté sur Aria et propose de le
  remettre, même si c'est la 0.12 qui s'est arrêtée.
- La mise à jour attend que la protection soit désactivée.
- La désinstallation coupe la protection, retire le verrou et rend à Windows son DNS avant de retirer l'appli.
- Tor Browser 16.0.4 est livré avec l'appli, à la place de la 15.0.24.
- Tor Browser : une nouvelle version est cherchée à chaque lancement, et proposée.
- Tor Browser : une version plus ancienne que celle installée est refusée, même bien signée.
- Le verrou au démarrage ne se pose que si l'appli démarre avec Windows ; venu de la 0.12, il est à cocher de nouveau.
- Tant que le verrou au démarrage coupe Internet, l'Accueil le dit et explique comment retrouver la connexion.
- Le menu de l'icône ne propose plus de changer de serveur VPN : il ouvre la page VPN, où ça se fait en un clic.

## 0.12.1 (2026-12-15)

### Corrigé

- Les propriétés de l'exe (version du fichier et du produit) indiquaient 0.11.0 ; elles suivent maintenant la version publiée.

### Sécurité

- Dépendances mises à jour : `golang.org/x/sys` 0.51, Svelte 5.60, Vite 8.4, le plugin Svelte pour Vite 7.3, et les polices IBM Plex Mono 5.3 et Space Grotesk 5.3.
- Actions de la compilation montées : `actions/setup-go` 7.1 et `actions/setup-node` 7.2 (toujours épinglées par SHA complet).

## 0.12.0 (2026-11-15)

### Ajouté

- Verrou au démarrage (désactivé par défaut) : en mode Discret, des règles de pare-feu persistantes bloquent tout hors du tunnel, du démarrage du PC jusqu'à la remontée du tunnel et après un plantage d'Aria. Commande de secours `Aria-Shield.exe --deverrouiller`.
- Fond animé « couloirs » dans la zone principale : un double sas en flux continu qui suit l'état de la protection, avec ses réglages (actif, vitesse, nombre de points) dans « réglages ».
- Compteur de requêtes bloquées et classement des domaines qui bloquent le plus (page Résolveur DNS).
- Fiche projet `docs/FICHE.md`, `SECURITY.md` et ce journal des versions.
- Outils `tools\` communs aux applis Aria : tests, version, vérification d'une release, protection du dépôt.

- Icône de la zone de notification selon le contrat : pastille orange (à regarder), cyan (mode Discret) ou bleue (nouvelle version publiée) ; menu avec « Aller à », « Voir la mise à jour » et la case « Démarrer avec Windows ».

### Modifié

- Habillage de l'interface selon le contrat des applis Aria : panneaux à coins coupés et liseré cyan (accentué sur le panneau du bouton orange), boutons en biais, sous-onglets en encoche avec leur encadré « À savoir » (Résolveur DNS, VPN, Tests, Réglages), cartes à onglet pour les choix exclusifs (mode, liste de blocage, vitesse du fond).

### Corrigé

- L'icône des notifications n'est plus déposée dans `%TEMP%` : Aria fait de `.Aria-Shield\cache` son dossier temporaire.

### Sécurité

- Dépendances mises à jour : `golang.org/x/sys` 0.50 et `vite` 8.3.8.
- La compilation sépare la job qui lit (tests, exe) de celle qui peut écrire (release) ; un tag doit être sur la branche principale.

## 0.11.0 (2026-11-11)

### Ajouté

- Icône de la zone de notification qui suit l'état de la protection, avec un menu pour agir sans ouvrir la fenêtre.
- Suspension du blocage des pubs pendant dix minutes, et choix de la liste (OISD small ou big).
- Avertissement quand une autre version d'Aria est lancée alors qu'une tourne déjà, et signalement d'une nouvelle version publiée.
- Journal `aria.log`.

### Corrigé

- Accueil : en fenêtre étroite, le détail de chaque moteur passe sous son nom.

## 0.10.0 (2026-11-11)

### Ajouté

- Blocage des pubs et des traceurs par le résolveur, en option, avec exceptions.

## 0.9.0 (2026-11-11)

### Ajouté

- Fermer la fenêtre range Aria dans la zone de notification ; démarrage avec Windows ; réactivation de la dernière protection ; notifications Windows.
- Plusieurs profils VPN (jusqu'à 20), import des `.conf`, bascule à chaud.

### Sécurité

- Tor Browser est installé et mis à jour sans droits administrateur ; les dossiers système sont demandés à Windows.

Les versions antérieures sont décrites sur la page des releases.
