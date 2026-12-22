//! Pour les tests : des entrées abîmées au hasard, toujours les mêmes d'un passage à l'autre. Un lecteur de données
//! venues de dehors les refuse ou les lit, sans jamais paniquer.

/// Appelle `lire` sur `tours` versions abîmées d'`origine` : octets changés, coupés, retirés ou répétés.
pub fn abimer(origine: &[u8], tours: u32, mut lire: impl FnMut(&[u8])) {
    let mut etat = 0x9E37_79B9_7F4A_7C15_u64;
    let mut tirer = |borne: usize| {
        etat ^= etat << 13;
        etat ^= etat >> 7;
        etat ^= etat << 17;
        usize::try_from(etat % (borne.max(1) as u64)).unwrap()
    };
    for _ in 0..tours {
        let mut octets = origine.to_vec();
        for _ in 0..=tirer(4) {
            if octets.is_empty() {
                break;
            }
            let rang = tirer(octets.len());
            match tirer(5) {
                0 => octets[rang] = u8::try_from(tirer(256)).unwrap(),
                1 => octets[rang] = [0, 0x7F, 0x80, 0xFF][tirer(4)],
                2 => octets.truncate(rang),
                3 => drop(octets.remove(rang)),
                _ => {
                    let fin = (rang + tirer(16)).min(octets.len());
                    let morceau = octets[rang..fin].to_vec();
                    octets.splice(rang..rang, morceau);
                }
            }
        }
        lire(&octets);
    }
}
