import { afterEach, beforeEach, expect, it, vi } from 'vitest';

import * as api from './api';
import { reprendre, situation } from './situation.svelte';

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
});

afterEach(() => {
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
