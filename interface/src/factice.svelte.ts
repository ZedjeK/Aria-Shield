// Les données d'exemple des pages, tant que le métier n'est pas branché. Aucune adresse réelle : la plage de
// documentation 203.0.113.0/24 et des domaines « exemple ».
import type { Niveau } from './protection';

/** Le niveau montré, que les boutons de l'aperçu font changer : les pastilles et le fond le suivent. */
export const apercu = $state<{ niveau: Niveau }>({ niveau: 'aucun' });

/** Ce que dit un bouton dont le métier n'est pas encore là. */
export const PAS_ENCORE = 'Aperçu : cette action arrive avec le métier.';

export const PROFILS = [
  { id: 'nl', nom: 'Exemple Pays-Bas', serveur: '203.0.113.10:51820', actif: true },
  { id: 'ch', nom: 'Exemple Suisse', serveur: '203.0.113.20:51820', actif: false },
] as const;

export const CARTES = [
  { nom: 'Ethernet', avec: '127.0.0.1', sans: '203.0.113.1' },
  { nom: 'Wi-Fi', avec: '127.0.0.1', sans: '203.0.113.1' },
] as const;

export const DOMAINES_BLOQUES = [
  { nom: 'pub.exemple.net', fois: 412 },
  { nom: 'suivi.exemple.org', fois: 268 },
  { nom: 'mesure.exemple.com', fois: 97 },
] as const;
