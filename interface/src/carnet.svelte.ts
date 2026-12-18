// Le carnet des profils VPN, partagé entre les pages : une lecture par ouverture de page, et ce que rend chaque
// commande le remplace.
import { lireProfils, type Profil } from './api';

export const carnet = $state<{ profils: Profil[]; lu: boolean; erreur: string }>({
  profils: [],
  lu: false,
  erreur: '',
});

export function poserProfils(profils: Profil[]): void {
  carnet.profils = profils;
  carnet.lu = true;
  carnet.erreur = '';
}

export async function chargerProfils(): Promise<void> {
  try {
    poserProfils(await lireProfils());
  } catch (e) {
    carnet.erreur = `Profils illisibles : ${String(e)}`;
  }
}
