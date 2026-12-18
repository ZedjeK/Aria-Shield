// L'état réel de la protection, partagé entre les pages, les pastilles et le fond. Il est relu auprès du processus
// élevé ; une action en cours suspend la relecture et grise les boutons.
import {
  deproteger,
  demarrerResolveur,
  etatProtection,
  mesurerIp,
  proteger,
  lireReglagesShield,
  retenirProtection,
  type Adresses,
  type DerniereProtection,
  type EtatProtection,
} from './api';
import { derniereDe, type Niveau } from './protection';

type Signaler = (texte: string, erreur?: boolean) => void;

export const situation = $state<{
  niveau: Niveau;
  tunnel: EtatProtection;
  occupe: boolean;
  /** L'adresse vue avant la protection, pour la page Tests. */
  avant: Adresses | null;
  /** La protection à reprendre quand elle demande l'accord de Windows : l'Accueil la propose. */
  aReprendre: DerniereProtection;
}>({
  niveau: 'aucun',
  tunnel: { actif: false, resolveur: false, eleve: false },
  occupe: false,
  avant: null,
  aReprendre: 'aucune',
});

/** Les essais de reprise au lancement : toutes les quinze secondes, pendant trois minutes au plus. */
const ATTENTE_REPRISE = 15_000;
const ESSAIS_REPRISE = 12;

let lecture = false;
/** Toute action de l'utilisateur annule la reprise en cours. */
let gestes = 0;

/** Relit l'état ; une lecture à la fois, aucune pendant une action. */
export async function relire(): Promise<void> {
  if (lecture || situation.occupe) return;
  lecture = true;
  try {
    const tunnel = await etatProtection();
    situation.tunnel = tunnel;
    situation.niveau = tunnel.actif ? 'discret' : tunnel.resolveur ? 'resolveur' : 'aucun';
  } catch {
    // Sans réponse, l'affichage reste tel qu'il est : la prochaine lecture le corrige.
  } finally {
    lecture = false;
  }
}

/** Mène une action sur la protection, dit ce qu'elle a donné, puis relit l'état. Rend vrai quand elle a réussi. */
export async function agir(action: () => Promise<unknown>, fait: string, signaler: Signaler): Promise<boolean> {
  if (situation.occupe) return false;
  gestes += 1;
  situation.occupe = true;
  try {
    await action();
    signaler(fait);
    return true;
  } catch (e) {
    signaler(String(e), true);
    return false;
  } finally {
    situation.occupe = false;
    await relire();
  }
}

/** Comme `agir`, pour une action qui change la protection : ce qui est en place sera repris au prochain lancement. */
export async function changer(action: () => Promise<unknown>, fait: string, signaler: Signaler): Promise<void> {
  if (await agir(action, fait, signaler)) {
    situation.aReprendre = 'aucune';
    await retenirProtection(derniereDe(situation.niveau)).catch((e: unknown) => signaler(String(e), true));
  }
}

/** Mesure l'adresse d'origine, puis active la protection complète. */
export async function activer(signaler: Signaler): Promise<void> {
  await changer(
    async () => {
      situation.avant = await mesurerIp().catch(() => null);
      await proteger();
    },
    'Protection activée.',
    signaler,
  );
}

export async function desactiver(signaler: Signaler, fait = 'Protection désactivée.'): Promise<void> {
  await changer(deproteger, fait, signaler);
}

/**
 * Au lancement : reprend la dernière protection si le processus élevé est déjà là (démarrage avec Windows). Sans
 * lui, rien ne demande l'accord de Windows de lui-même : l'Accueil le propose.
 */
export async function reprendre(): Promise<void> {
  const reglages = await lireReglagesShield().catch(() => null);
  if (!reglages?.reprise || reglages.derniere === 'aucune') return;
  const voulue = reglages.derniere;
  const debut = gestes;
  for (let essai = 0; essai < ESSAIS_REPRISE && gestes === debut; essai += 1) {
    await relire();
    if (situation.niveau !== 'aucun') return;
    if (situation.tunnel.eleve) {
      try {
        await (voulue === 'discret' ? proteger() : demarrerResolveur());
        await relire();
        return;
      } catch {
        // Le réseau n'est pas toujours prêt à l'ouverture de session : on réessaie.
      }
    } else if (essai >= 2) {
      // Le processus élevé lancé à l'ouverture de session se serait montré : c'est un lancement à la main.
      situation.aReprendre = voulue;
      return;
    }
    await new Promise((suite) => setTimeout(suite, ATTENTE_REPRISE));
  }
}
