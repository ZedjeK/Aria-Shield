// Tor Browser : son état et la version plus récente trouvée, partagés entre l'Accueil et la page Mode Fantôme.
import { etatTor, installerTor, lancerTor, mettreAJourTor, verifierTor, type EtatTor } from './api';

type Signaler = (texte: string, erreur?: boolean) => void;

export const tor = $state<{ etat: EtatTor | null; nouvelle: string | null; occupe: string }>({
  etat: null,
  nouvelle: null,
  /** Ce qui est en cours, à montrer ; vide quand rien ne l'est. */
  occupe: '',
});

export async function lireTor(): Promise<void> {
  try {
    tor.etat = await etatTor();
  } catch {
    // La page dira qu'elle n'a rien lu ; la prochaine lecture le corrige.
  }
}

/** À chaque lancement de l'appli : sans réseau, rien ne se dit, le journal le note. */
export async function chercherAuLancement(): Promise<void> {
  try {
    tor.nouvelle = (await verifierTor(true))?.version ?? null;
  } catch {
    tor.nouvelle = null;
  }
}

async function mener(quoi: string, geste: () => Promise<string>, signaler: Signaler): Promise<void> {
  if (tor.occupe) return;
  tor.occupe = quoi;
  try {
    signaler(await geste());
  } catch (e) {
    signaler(String(e), true);
  } finally {
    tor.occupe = '';
    await lireTor();
  }
}

export function chercher(signaler: Signaler): Promise<void> {
  return mener(
    'Recherche…',
    async () => {
      tor.nouvelle = (await verifierTor(false))?.version ?? null;
      return tor.nouvelle ? `Tor Browser ${tor.nouvelle} est disponible.` : 'Tor Browser est à jour.';
    },
    signaler,
  );
}

export function mettreAJour(signaler: Signaler): Promise<void> {
  return mener(
    'Téléchargement et vérification…',
    async () => {
      await mettreAJourTor();
      tor.nouvelle = null;
      return 'Tor Browser est à jour.';
    },
    signaler,
  );
}

/** Lance Tor Browser, en l'installant d'abord s'il n'est pas là. */
export function ouvrirTor(signaler: Signaler): Promise<void> {
  return mener(
    tor.etat?.installee ? 'Lancement…' : 'Vérification et installation…',
    async () => {
      if (!tor.etat?.installee) await installerTor();
      await lancerTor();
      return 'Tor Browser démarre.';
    },
    signaler,
  );
}
