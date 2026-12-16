// Banc de rendu du socle : compile l'appli d'essai (rendu/), la montre dans un navigateur à cinq tailles, de la plus
// petite fenêtre (900 × 600) au plein écran 2560 × 1440, sur l'Accueil, une page large (Atelier),
// l'Éditeur (pleine hauteur), le Journal et les Paramètres, et vérifie :
// - rien ne déborde sur le côté, dialogue « Restaurer » du Journal compris ;
// - les pages tiennent dans 1100 px, sauf la page large, qui les dépasse quand l'écran le permet ;
// - la barre de titre reste sur une ligne ;
// - le chemin et chaque pastille de la barre de titre restent sur une ligne ;
// - les pastilles ne passent pas sous les boutons de la fenêtre, et le chemin garde une place lisible ;
// - chaque case à cocher garde la première ligne de son texte à côté d'elle ;
// - les boutons d'une ligne de raccourci restent sur la même ligne ;
// - le fond de chaque sous-onglet remplit son bouton, et son nom tient sur une ligne ;
// - le message de la ligne d'état se voit là où l'on agit, sur une page qui défile ;
// - un message long passe à la ligne sans dépasser de son cadre ;
// - une page s'ouvre en haut, même quand la précédente avait défilé ;
// - toute la bande du haut (menu compris) attrape la fenêtre, sauf les trois boutons de droite, selon les règles de
//   data-tauri-drag-region de Tauri (drag.js).
// Les photos vont dans rendu/captures. Navigateur : Edge sous Windows (toujours installé), sinon Chrome ; la variable
// ARIA_NAVIGATEUR donne le chemin d'un autre exécutable. Code de sortie : 0 si tout passe, 1 sinon.
import { createReadStream, existsSync, mkdirSync, statSync } from 'node:fs';
import { createServer } from 'node:http';
import { extname, join, normalize } from 'node:path';
import { build } from 'vite';
import { chromium } from 'playwright-core';

const ici = import.meta.dirname;
const sortie = join(ici, 'dist');
const captures = join(ici, 'captures');

const TAILLES = [
  [900, 600],
  [1100, 740],
  [1366, 768],
  [1920, 1080],
  [2560, 1440],
];
const PAGES = [
  ['accueil', null],
  ['atelier', 'Atelier'],
  ['editeur', 'Éditeur'],
  ['journal', 'Journal'],
  ['parametres', 'Paramètres'],
];

/** Les mesures, faites dans la page : renvoie la liste des problèmes trouvés. */
function mesurer() {
  const problemes = [];
  const largeur = document.documentElement.clientWidth;
  const nom = (e) => `${e.tagName.toLowerCase()}${e.className && typeof e.className === 'string' ? '.' + e.className.trim().split(/\s+/).join('.') : ''}`;

  for (const e of document.querySelectorAll('body *')) {
    const r = e.getBoundingClientRect();
    if (r.width > 0 && r.height > 0 && r.right > largeur + 1) {
      problemes.push(`déborde à droite de ${Math.round(r.right - largeur)} px : ${nom(e)}`);
      break;
    }
  }

  const contenu = document.querySelector('.page');
  if (!contenu) problemes.push('page introuvable');
  else {
    const l = contenu.getBoundingClientRect().width;
    const large = contenu.classList.contains('large');
    if (!large && l > 1101) problemes.push(`page de ${Math.round(l)} px, au-delà de 1100`);
    if (large && largeur >= 1900 && l <= 1101) problemes.push(`page large restée à ${Math.round(l)} px sur un écran de ${largeur}`);
    if (large && l > 1761) problemes.push(`page large de ${Math.round(l)} px, au-delà de 1760`);
  }

  const barre = document.querySelector('.barre');
  if (!barre) problemes.push('barre de titre introuvable');
  else if (barre.getBoundingClientRect().height > 44.5) {
    problemes.push(`barre de titre sur plusieurs lignes (${Math.round(barre.getBoundingClientRect().height)} px)`);
  }

  // Les lignes d'un texte : le nombre de hauteurs distinctes de ses morceaux à l'écran.
  const lignes = (e) => {
    const plage = document.createRange();
    plage.selectNodeContents(e);
    const hauts = [...plage.getClientRects()].filter((r) => r.width > 0).map((r) => r.top).sort((x, y) => x - y);
    // Une nouvelle ligne commence quand un morceau est plus bas de 8 px que le précédent.
    return hauts.filter((h, i) => i === 0 || h - hauts[i - 1] > 8).length;
  };
  for (const e of document.querySelectorAll('.chemin')) {
    if (lignes(e) > 1) problemes.push(`chemin de la barre de titre sur plusieurs lignes : « ${e.textContent.trim().slice(0, 30)} »`);
  }
  for (const e of document.querySelectorAll('.etat-direct li')) {
    if (e.getBoundingClientRect().height > 32) problemes.push(`pastille sur plusieurs lignes : « ${e.textContent.trim().slice(0, 30)} »`);
  }

  // Chaque case à cocher, quelle que soit sa classe : la première ligne de son texte est à côté d'elle.
  for (const caseACocher of document.querySelectorAll('label input[type="checkbox"]')) {
    const etiquette = caseACocher.closest('label');
    const promenade = document.createTreeWalker(etiquette, NodeFilter.SHOW_TEXT);
    let texte = null;
    while (promenade.nextNode()) {
      if (promenade.currentNode.textContent.trim()) {
        texte = promenade.currentNode;
        break;
      }
    }
    if (!texte) continue;
    const plage = document.createRange();
    plage.selectNodeContents(texte);
    const premiere = [...plage.getClientRects()].find((r) => r.width > 0);
    const a = caseACocher.getBoundingClientRect();
    if (premiere && (premiere.left < a.right - 1 || Math.abs(premiere.top + premiere.height / 2 - (a.top + a.height / 2)) > 12)) {
      problemes.push(`case séparée de son texte : « ${etiquette.textContent.trim().slice(0, 40)} »`);
    }
  }

  for (const ligne of document.querySelectorAll('.raccourci')) {
    const hauts = [...ligne.querySelectorAll('button')].map((b) => Math.round(b.getBoundingClientRect().top));
    if (hauts.length > 1 && Math.max(...hauts) - Math.min(...hauts) > 2) {
      problemes.push(`boutons d'un raccourci sur deux lignes : « ${ligne.textContent.trim().slice(0, 30)} »`);
    }
  }

  const etat = document.querySelector('.etat-direct');
  const boutons = document.querySelector('.barre .boutons');
  if (etat && boutons) {
    const visibles = [...etat.querySelectorAll('li')].map((li) => li.getBoundingClientRect()).filter((r) => r.width > 0);
    const bord = Math.min(etat.getBoundingClientRect().right, Math.max(...visibles.map((r) => r.right)));
    if (bord > boutons.getBoundingClientRect().left + 1) problemes.push('pastilles sous les boutons de la fenêtre');
  }
  const chemin = document.querySelector('.chemin');
  if (chemin && chemin.getBoundingClientRect().width < 80) {
    problemes.push(`chemin réduit à ${Math.round(chemin.getBoundingClientRect().width)} px`);
  }

  // Sous un titre, le sous-titre garde son écart, dans une page comme dans une ZoneDepot.
  const titre = document.querySelector('.page h1');
  const sousTitre = document.querySelector('.page .sous-titre');
  if (titre && sousTitre && sousTitre.getBoundingClientRect().top - titre.getBoundingClientRect().bottom < 4) {
    problemes.push('sous-titre collé au titre');
  }
  const etire = document.querySelector('.page .panneau.etire');
  const ligneEtat = document.querySelector('.page > .etat');
  if (etire && ligneEtat) {
    const r = etire.getBoundingClientRect();
    if (r.height < 150) problemes.push(`panneau étiré écrasé à ${Math.round(r.height)} px`);
    if (r.bottom > ligneEtat.getBoundingClientRect().top + 1) problemes.push("panneau étiré par-dessus la ligne d'état");
  }
  const contenuMenu = document.querySelector('.menu > .contenu');
  if (contenuMenu && contenuMenu.getBoundingClientRect().height < 130) {
    problemes.push(`contenu du menu écrasé à ${Math.round(contenuMenu.getBoundingClientRect().height)} px`);
  }

  for (const onglet of document.querySelectorAll('.onglets .onglet')) {
    const fond = onglet.querySelector('span');
    const vide = onglet.getBoundingClientRect().height - fond.getBoundingClientRect().height;
    if (vide > 3) problemes.push(`sous-onglet « ${fond.textContent} » : ${Math.round(vide)} px de barres autour du fond`);
    if (fond.getBoundingClientRect().height > 50) problemes.push(`sous-onglet « ${fond.textContent} » sur deux lignes`);
  }

  // Les règles de Tauri (drag.js) : un élément cliquable sans l'attribut bloque ; "deep" attrape tout le sous-arbre ;
  // l'attribut nu n'attrape que l'élément lui-même.
  const cliquables = new Set(['A', 'BUTTON', 'INPUT', 'SELECT', 'TEXTAREA', 'LABEL', 'SUMMARY']);
  const roles = new Set(['button', 'link', 'menuitem', 'tab', 'checkbox', 'radio', 'switch', 'option']);
  const attrape = (cible) => {
    for (let e = cible; e; e = e.parentElement) {
      const attr = e.getAttribute('data-tauri-drag-region');
      const cliquable =
        cliquables.has(e.tagName) ||
        (e.hasAttribute('tabindex') && e.getAttribute('tabindex') !== '-1') ||
        roles.has(e.getAttribute('role'));
      if (cliquable && attr === null) return false;
      if (attr === null) continue;
      if (attr === 'false') return false;
      if (attr === 'deep') return true;
      return e === cible;
    }
    return false;
  };
  // Les trois boutons de la barre (3 × 46 px) restent à part.
  const fin = largeur - 3 * 46 - 4;
  const trous = [];
  for (const y of [6, 22, 38]) {
    for (let x = 2; x < fin; x += 16) {
      const e = document.elementFromPoint(x, y);
      if (!e || !attrape(e)) trous.push(`${x},${y} (${e ? nom(e) : 'rien'})`);
    }
  }
  if (trous.length) problemes.push(`bande du haut qui n'attrape pas la fenêtre en ${trous.length} points, dont ${trous.slice(0, 3).join(' ; ')}`);

  return problemes;
}

/** Le dialogue ouvert : tout son cadre, boutons compris, dans la fenêtre, sans défilement sur le côté. */
function mesurerDialogue() {
  const cadre = document.querySelector('dialog[open] .cadre');
  if (!cadre) return ['dialogue introuvable'];
  const problemes = [];
  const r = cadre.getBoundingClientRect();
  if (r.left < -1 || r.right > innerWidth + 1 || r.top < -1 || r.bottom > innerHeight + 1) {
    problemes.push(`cadre hors de la fenêtre : ${Math.round(r.left)}..${Math.round(r.right)} sur ${innerWidth}`);
  }
  const titre = cadre.querySelector('h2').getBoundingClientRect();
  const devant = document.elementFromPoint(titre.left + 40, titre.top + titre.height / 2);
  if (!devant || !cadre.contains(devant)) problemes.push('titre du dialogue caché');
  const dedans = cadre.querySelector('.dedans');
  if (dedans && dedans.scrollWidth > dedans.clientWidth + 1) problemes.push('contenu plus large que le dialogue');
  return problemes;
}

/** Au clavier, le dialogue ouvert garde le focus : Tab et Maj+Tab n'atteignent jamais la page derrière lui. */
async function mesurerFocus(page) {
  for (const touche of ['Tab', 'Shift+Tab']) {
    for (let i = 0; i < 12; i += 1) {
      await page.keyboard.press(touche);
      // `body` : le focus est passé au navigateur, rien de la page n'est atteint.
      const dehors = await page.evaluate(() => {
        const actif = document.activeElement;
        const cadre = document.querySelector('dialog[open]');
        if (!actif || actif === document.body || cadre?.contains(actif)) return null;
        return `${actif.tagName.toLowerCase()} « ${actif.textContent.trim().slice(0, 30)} »`;
      });
      if (dehors) return [`${touche} sort du dialogue : ${dehors}`];
    }
  }
  return [];
}

/** Après un geste qui donne un message : la ligne d'état se lit dans la fenêtre, sans défiler. */
function mesurerEtat() {
  const etat = document.querySelector('.page > .etat');
  if (!etat || !etat.textContent.trim()) return ["pas de message dans la ligne d'état"];
  if (etat.scrollHeight > etat.clientHeight + 1) {
    return [`message qui dépasse de son cadre : ${etat.scrollHeight} px de texte dans ${etat.clientHeight}`];
  }
  const r = etat.getBoundingClientRect();
  if (r.top < 0 || r.bottom > innerHeight + 1) return [`ligne d'état hors de vue : ${Math.round(r.top)} px sur ${innerHeight}`];
  const devant = document.elementFromPoint(r.left + 10, r.top + r.height / 2);
  return devant && etat.contains(devant) ? [] : ["ligne d'état cachée sous le contenu de la page"];
}

/** Un petit serveur des fichiers compilés, sur la boucle locale, port libre. */
function servir() {
  const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.svg': 'image/svg+xml', '.woff2': 'font/woff2', '.woff': 'font/woff' };
  const serveur = createServer((requete, reponse) => {
    const chemin = normalize(join(sortie, decodeURIComponent(new URL(requete.url, 'http://x').pathname)));
    const fichier = chemin.startsWith(sortie) && existsSync(chemin) && statSync(chemin).isFile() ? chemin : join(sortie, 'index.html');
    reponse.writeHead(200, { 'Content-Type': types[extname(fichier)] ?? 'application/octet-stream' });
    createReadStream(fichier).pipe(reponse);
  });
  return new Promise((ok) => serveur.listen(0, '127.0.0.1', () => ok(serveur)));
}

function lancerNavigateur() {
  const options = { headless: true };
  if (process.env.ARIA_NAVIGATEUR) options.executablePath = process.env.ARIA_NAVIGATEUR;
  else options.channel = process.platform === 'win32' ? 'msedge' : 'chrome';
  return chromium.launch(options);
}

await build({ configFile: join(ici, 'vite.config.ts') });
mkdirSync(captures, { recursive: true });
const serveur = await servir();
const adresse = `http://127.0.0.1:${serveur.address().port}/`;
const navigateur = await lancerNavigateur();
let echecs = 0;
try {
  // La fenêtre telle que la plupart des applis l'ont, puis avec un contenu d'appli dans le menu latéral.
  // Enfin avec une tâche longue en cours, qui ajoute sa pastille à trois autres.
  for (const [variante, suffixe] of [['', ''], ['menu-', '?menu'], ['tache-', '?menu&tache']])
  for (const [largeur, hauteur] of TAILLES) {
    const page = await navigateur.newPage({ viewport: { width: largeur, height: hauteur } });
    const erreurs = [];
    page.on('pageerror', (e) => erreurs.push(e.message));
    await page.goto(adresse + suffixe);
    await page.waitForSelector('.barre');
    await page.waitForTimeout(800);
    for (const [nom, bouton] of PAGES) {
      if (bouton) {
        await page.getByRole('button', { name: bouton, exact: true }).first().click();
        await page.waitForTimeout(500);
      }
      await page.screenshot({ path: join(captures, `${variante}${largeur}x${hauteur}-${nom}.png`) });
      const problemes = [...erreurs.splice(0), ...(await page.evaluate(mesurer))];
      const etiquette = `${variante}${largeur} × ${hauteur}, ${nom}`;
      if (problemes.length === 0) console.log(`  OK     ${etiquette}`);
      else {
        echecs += problemes.length;
        for (const p of problemes) console.log(`  ÉCHEC  ${etiquette} : ${p}`);
      }
      if (nom === 'journal') {
        // Le dialogue de restauration, avec un chemin et un JSON longs : entièrement dans la fenêtre.
        await page.getByRole('button', { name: 'Restaurer', exact: true }).first().click();
        await page.waitForTimeout(500);
        await page.screenshot({ path: join(captures, `${variante}${largeur}x${hauteur}-restaurer.png`) });
        const dialogue = [...(await page.evaluate(mesurerDialogue)), ...(await mesurerFocus(page))];
        if (dialogue.length === 0) console.log(`  OK     ${variante}${largeur} × ${hauteur}, dialogue`);
        else {
          echecs += dialogue.length;
          for (const p of dialogue) console.log(`  ÉCHEC  ${variante}${largeur} × ${hauteur}, dialogue : ${p}`);
        }
        await page.keyboard.press('Escape');
        await page.waitForTimeout(200);
        // Échap ferme, et le focus revient au bouton qui a ouvert le dialogue.
        const retour = await page.evaluate(() => {
          if (document.querySelector('dialog[open]')) return 'Échap ne ferme pas le dialogue';
          const actif = document.activeElement?.textContent.trim();
          return actif === 'Restaurer' ? null : `focus non rendu au bouton d'origine : ${actif?.slice(0, 30)}`;
        });
        if (retour) {
          echecs += 1;
          console.log(`  ÉCHEC  ${variante}${largeur} × ${hauteur}, dialogue : ${retour}`);
        }
      }
      if (nom === 'parametres') {
        // Un réglage changé au milieu d'une page qui défile : « Réglages enregistrés. » se voit.
        await page.getByLabel('Chercher une nouvelle version').click();
        await page.waitForTimeout(400);
        await page.screenshot({ path: join(captures, `${variante}${largeur}x${hauteur}-etat.png`) });
        const etat = await page.evaluate(mesurerEtat);
        if (etat.length === 0) console.log(`  OK     ${variante}${largeur} × ${hauteur}, ligne d'état`);
        else {
          echecs += etat.length;
          for (const p of etat) console.log(`  ÉCHEC  ${variante}${largeur} × ${hauteur}, ligne d'état : ${p}`);
        }
        // Une erreur longue, au même endroit : elle tient entière dans son cadre.
        await page.getByRole('button', { name: 'Vérifier maintenant', exact: true }).click();
        await page.waitForTimeout(400);
        await page.screenshot({ path: join(captures, `${variante}${largeur}x${hauteur}-erreur.png`) });
        const longue = await page.evaluate(mesurerEtat);
        if (longue.length === 0) console.log(`  OK     ${variante}${largeur} × ${hauteur}, erreur longue`);
        else {
          echecs += longue.length;
          for (const p of longue) console.log(`  ÉCHEC  ${variante}${largeur} × ${hauteur}, erreur longue : ${p}`);
        }
        // Puis tout en bas, et le Journal : il s'ouvre en haut.
        await page.evaluate(() => document.querySelector('.page').scrollTo(0, 1e6));
        await page.getByRole('button', { name: 'Journal', exact: true }).first().click();
        await page.waitForTimeout(400);
        const defile = await page.evaluate(() => Math.round(document.querySelector('.page').scrollTop));
        if (defile === 0) console.log(`  OK     ${variante}${largeur} × ${hauteur}, page ouverte en haut`);
        else {
          echecs += 1;
          console.log(`  ÉCHEC  ${variante}${largeur} × ${hauteur}, page ouverte à ${defile} px du haut`);
        }
      }
    }
    await page.close();
  }
} finally {
  await navigateur.close();
  serveur.close();
}
console.log(echecs === 0 ? 'Rendu : tout passe.' : `Rendu : ${echecs} problème(s). Photos dans ${captures}.`);
process.exit(echecs === 0 ? 0 : 1);
