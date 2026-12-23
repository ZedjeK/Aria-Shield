import { afterEach, beforeEach, expect, it, vi } from 'vitest';

import * as api from './api';
import { proposerLaReprise, reprendre, situation } from './situation.svelte';

vi.mock('./api');

const carte = (aria: boolean) => ({ aria }) as Awaited<ReturnType<typeof api.cartesReseau>>[number];

beforeEach(() => {
  vi.useFakeTimers();
  vi.mocked(api.etatProtection).mockResolvedValue({ actif: false, resolveur: false, eleve: true });
  vi.mocked(api.lireReglagesShield).mockResolvedValue({ reprise: true, derniere: 'discret' } as Awaited<
    ReturnType<typeof api.lireReglagesShield>
  >);
  vi.mocked(api.proteger).mockRejectedValue('Unbound ne répond pas');
  situation.dnsReste = true;
  situation.aReprendre = 'aucune';
});

afterEach(() => {
  vi.clearAllMocks();
  vi.clearAllTimers();
  vi.useRealTimers();
});

it('une reprise manquée qui a rendu le DNS retire le panneau', async () => {
  vi.mocked(api.cartesReseau).mockResolvedValue([carte(false)]);
  void reprendre();
  await vi.advanceTimersByTimeAsync(0);
  expect(api.proteger).toHaveBeenCalled();
  expect(situation.dnsReste).toBe(false);
});

it('une reprise manquée qui laisse le DNS sur Aria garde le panneau', async () => {
  vi.mocked(api.cartesReseau).mockResolvedValue([carte(true)]);
  void reprendre();
  await vi.advanceTimersByTimeAsync(0);
  expect(situation.dnsReste).toBe(true);
});

it('un geste qui démarre le processus élevé ne lance pas la reprise, elle se propose', async () => {
  vi.mocked(api.cartesReseau).mockResolvedValue([carte(true)]);
  vi.mocked(api.etatProtection).mockResolvedValue({ actif: false, resolveur: false, eleve: false });
  void reprendre();
  await vi.advanceTimersByTimeAsync(0);
  proposerLaReprise();
  expect(situation.aReprendre).toBe('discret');
  vi.mocked(api.etatProtection).mockResolvedValue({ actif: false, resolveur: false, eleve: true });
  await vi.advanceTimersByTimeAsync(60_000);
  expect(api.proteger).not.toHaveBeenCalled();
});
