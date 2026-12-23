// Les réglages fond.* de l'utilisateur, tels que le décor du fond les lit à chaque image (voir couloirs.ts).
import type { Vitesse } from 'aria-interface';

export const reglageFond = $state<{ vitesse: Vitesse; minimum: number; maximum: number }>({
  vitesse: 'normale',
  minimum: 5,
  maximum: 12,
});
