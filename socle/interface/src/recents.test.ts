import { describe, expect, it } from 'vitest';
import { nombresProposes } from './recents';

describe('nombresProposes', () => {
  it('propose 10, 20 et 50', () => {
    expect(nombresProposes(20)).toEqual([10, 20, 50]);
  });

  it('ajoute à sa place un réglage écrit à la main', () => {
    expect(nombresProposes(30)).toEqual([10, 20, 30, 50]);
    expect(nombresProposes(100)).toEqual([10, 20, 50, 100]);
  });
});
