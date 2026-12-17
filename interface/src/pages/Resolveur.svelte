<!-- Le résolveur DNS : le démarrer et le tester, bloquer les pubs, et voir vers qui va le DNS de Windows. -->
<script lang="ts">
  import { Bouton, CarteChoix, Panneau, SousOnglets } from 'aria-interface';
  import { onMount } from 'svelte';
  import {
    appliquerBlocage,
    arreterResolveur,
    cartesReseau,
    demarrerResolveur,
    enregistrerBlocage,
    lireReglagesShield,
    suspendreBlocage,
    testerResolveur,
    type CarteReseau,
    type EssaiResolveur,
    type ReglagesShield,
  } from '../api';
  import Puce from '../composants/Puce.svelte';
  import { dateDe } from '../protection';
  import { agir, changer, situation } from '../situation.svelte';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();

  const onglets = [
    { id: 'resolveur', titre: 'Résolveur' },
    { id: 'blocage', titre: 'Blocage des pubs' },
    { id: 'cartes', titre: 'Cartes réseau' },
  ];
  let onglet = $state('resolveur');
  let reglages = $state.raw<ReglagesShield | null>(null);
  let essai = $state.raw<EssaiResolveur | null>(null);
  let cartes = $state.raw<CarteReseau[]>([]);
  let nouveau = $state('');
  const actif = $derived(situation.niveau !== 'aucun');
  const protege = $derived(situation.niveau === 'discret');
  const blocage = $derived(situation.tunnel.blocage);

  async function lire(): Promise<void> {
    try {
      reglages = await lireReglagesShield();
      cartes = await cartesReseau();
    } catch (e) {
      signaler(String(e), true);
    }
  }

  onMount(() => void lire());

  async function basculer(demarrer: boolean): Promise<void> {
    essai = null;
    await (demarrer
      ? changer(demarrerResolveur, 'Résolveur démarré.', signaler)
      : changer(arreterResolveur, 'Résolveur arrêté, ton DNS est revenu.', signaler));
    await lire();
  }

  function tester(): void {
    void agir(
      async () => {
        essai = await testerResolveur();
      },
      'Tests du résolveur terminés.',
      signaler,
    );
  }

  /** Enregistre le blocage, puis l'applique si le résolveur tourne. */
  async function regler(change: Partial<ReglagesShield>, fait: string): Promise<void> {
    if (!reglages) return;
    const voulu = { ...reglages, ...change };
    try {
      reglages = await enregistrerBlocage(voulu.blocagePubs, voulu.listeBlocage, voulu.exceptions);
    } catch (e) {
      signaler(String(e), true);
      return;
    }
    if (actif) await agir(() => appliquerBlocage(false), fait, signaler);
    else signaler(fait);
  }

  function ajouter(domaine: string): void {
    const propre = domaine.trim();
    if (!reglages || !propre) return;
    nouveau = '';
    void regler({ exceptions: [...reglages.exceptions, propre] }, `« ${propre} » ne sera plus bloqué.`);
  }

  function retirer(domaine: string): void {
    if (!reglages) return;
    void regler({ exceptions: reglages.exceptions.filter((d) => d !== domaine) }, `« ${domaine} » sera bloqué.`);
  }

  function choisirListe(liste: string): void {
    if (reglages && liste !== reglages.listeBlocage && (liste === 'petite' || liste === 'grande')) {
      void regler({ listeBlocage: liste }, 'Liste choisie.');
    }
  }
</script>

<h1>Résolveur DNS</h1>
<p class="sous-titre">Unbound, chez toi : récursion complète, DNSSEC, aucun DNS tiers.</p>
<SousOnglets {onglets} bind:actif={onglet} />

{#if onglet === 'resolveur'}
  <Panneau titre="Résolveur" accentue>
    <div class="rangee">
      <span class="quoi">Unbound<small>Répond sur 127.0.0.1</small></span>
      <Puce ton={actif ? 'ok' : 'attente'} texte={actif ? 'en marche' : 'arrêté'} />
    </div>
    <div class="rangee">
      <span class="quoi">Résolution locale<small>Un nom connu doit se résoudre</small></span>
      <Puce ton={essai ? (essai.resolution ? 'ok' : 'alerte') : 'attente'} texte={essai ? (essai.resolution ? 'réussie' : 'ratée') : 'à tester'} />
    </div>
    <div class="rangee">
      <span class="quoi">Validation DNSSEC<small>Une signature cassée doit être rejetée</small></span>
      <Puce ton={essai ? (essai.dnssec ? 'ok' : 'alerte') : 'attente'} texte={essai ? (essai.dnssec ? 'réussie' : 'ratée') : 'à tester'} />
    </div>
    {#if essai?.detail}<p class="aide">{essai.detail}</p>{/if}
    <div class="actions">
      <Bouton genre="discret" desactive={!actif || situation.occupe} onclick={tester}>Tester</Bouton>
      {#if actif}
        <Bouton genre="principal" desactive={protege || situation.occupe} onclick={() => void basculer(false)}>
          Arrêter
        </Bouton>
      {:else}
        <Bouton genre="principal" desactive={situation.occupe} onclick={() => void basculer(true)}>
          {situation.occupe ? 'En cours…' : 'Démarrer le résolveur'}
        </Bouton>
      {/if}
    </div>
    {#if protege}<p class="aide">Fait partie de la protection active : désactive-la depuis l’Accueil.</p>{/if}
  </Panneau>
{:else if onglet === 'blocage' && reglages}
  <Panneau titre="Bloquer les pubs et les traceurs" accentue>
    <label class="case">
      <input
        type="checkbox"
        checked={reglages.blocagePubs}
        disabled={situation.occupe}
        onchange={(e) => void regler({ blocagePubs: e.currentTarget.checked }, 'Blocage réglé.')}
      />
      <span>Bloquer les pubs et les traceurs</span>
    </label>
    <p class="aide">
      Seuls des noms de domaine valides sortent de la liste : une liste piégée ne peut rien rediriger, seulement bloquer.
    </p>
    <div class="deux">
      <CarteChoix groupe="liste" valeur="petite" titre="Petite liste" bind:choisie={() => reglages?.listeBlocage ?? 'petite', choisirListe}>
        Peu de faux blocages
      </CarteChoix>
      <CarteChoix groupe="liste" valeur="grande" titre="Grande liste" bind:choisie={() => reglages?.listeBlocage ?? 'petite', choisirListe}>
        Bloque plus, casse parfois un site
      </CarteChoix>
    </div>
    {#if blocage?.domaines}
      <p class="aide">
        {blocage.domaines.toLocaleString('fr-FR')} domaines bloqués{blocage.maj ? `, liste du ${dateDe(blocage.maj)}` : ''} ;
        {blocage.bloquees} requêtes arrêtées depuis le démarrage.
      </p>
    {/if}
    <div class="actions">
      {#if blocage?.suspendu}
        <Bouton genre="discret" desactive={situation.occupe} onclick={() => void agir(() => suspendreBlocage(0), 'Blocage repris.', signaler)}>
          Reprendre ({Math.ceil(blocage.suspendu / 60)} min)
        </Bouton>
      {:else}
        <Bouton
          genre="discret"
          desactive={!actif || !reglages.blocagePubs || situation.occupe}
          onclick={() => void agir(() => suspendreBlocage(10), 'Blocage suspendu 10 minutes.', signaler)}
        >
          Suspendre 10 min
        </Bouton>
      {/if}
      <Bouton
        genre="principal"
        desactive={!reglages.blocagePubs || situation.occupe}
        onclick={() => void agir(() => appliquerBlocage(true), 'Liste à jour.', signaler)}
      >
        Mettre à jour la liste
      </Bouton>
    </div>
  </Panneau>
  <div class="deux">
    <Panneau titre="Domaines les plus bloqués">
      {#each blocage?.classement ?? [] as domaine (domaine.nom)}
        <div class="rangee">
          <span class="quoi code">{domaine.nom}<small>{domaine.fois} fois</small></span>
          <Bouton genre="discret" petit desactive={situation.occupe} onclick={() => ajouter(domaine.nom)}>Débloquer</Bouton>
        </div>
      {:else}
        <p class="aide">Rien de bloqué pour l’instant.</p>
      {/each}
      <p class="aide">Si un site ne marche plus, le coupable est souvent ici.</p>
    </Panneau>
    <Panneau titre="Exceptions">
      <form
        class="case"
        onsubmit={(e) => {
          e.preventDefault();
          ajouter(nouveau);
        }}
      >
        <input type="text" class="code" placeholder="suivi.exemple.fr" maxlength="253" aria-label="Domaine à ne pas bloquer" bind:value={nouveau} />
        <Bouton genre="discret" petit desactive={situation.occupe || !nouveau.trim()} onclick={() => ajouter(nouveau)}>
          Ajouter
        </Bouton>
      </form>
      {#each reglages.exceptions as domaine (domaine)}
        <div class="rangee">
          <span class="quoi code">{domaine}</span>
          <Bouton genre="discret" petit desactive={situation.occupe} onclick={() => retirer(domaine)}>Retirer</Bouton>
        </div>
      {/each}
      <p class="aide">Un domaine ajouté ici, et ses sous-domaines, ne seront plus bloqués.</p>
    </Panneau>
  </div>
{:else if onglet === 'cartes'}
  <Panneau titre="Utiliser pour tout Windows" accentue>
    <label class="case">
      <input
        type="checkbox"
        checked={actif}
        disabled={protege || situation.occupe}
        onchange={(e) => void basculer(e.currentTarget.checked)}
      />
      <span>Toutes tes cartes réseau passent par Unbound</span>
    </label>
    <p class="aide">
      Ta configuration d’origine est notée avant toute modification, et remise si tu coupes ou si tu quittes l’appli.
    </p>
    {#each cartes as carte (carte.nom)}
      <div class="rangee">
        <span class="quoi">{carte.nom}<small class="code">{carte.serveurs.join(', ') || 'aucun serveur'}</small></span>
        <Puce ton={carte.aria ? 'ok' : 'attente'} texte={carte.aria ? 'Aria' : 'autre DNS'} />
      </div>
    {:else}
      <p class="aide">Aucune carte réseau active.</p>
    {/each}
    <div class="actions">
      {#if !actif && cartes.some((c) => c.aria)}
        <Bouton genre="principal" desactive={situation.occupe} onclick={() => void basculer(false)}>Remettre mon DNS</Bouton>
      {/if}
      <Bouton genre="discret" onclick={() => void lire()}>Relire</Bouton>
    </div>
  </Panneau>
{/if}
