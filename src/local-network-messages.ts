interface NetworkMessage {
  /** With the name Android gives the permission in that language. */
  reason: string;
  allow: string;
}

const en: NetworkMessage = {
  reason:
    'Harmony-NG reaches your Hub over the local network. To go on, give it the “Nearby devices” permission.',
  allow: 'Allow',
};

/** In the languages of the web app (app/ui, lib/i18n). */
const messages: Record<string, NetworkMessage> = {
  en,
  de: {
    reason:
      'Harmony-NG erreicht Ihren Hub über das lokale Netzwerk. Erteilen Sie dafür die Berechtigung „Geräte in der Nähe“.',
    allow: 'Erlauben',
  },
  es: {
    reason:
      'Harmony-NG se conecta a su Hub por la red local. Para continuar, conceda el permiso «Dispositivos cercanos».',
    allow: 'Permitir',
  },
  fr: {
    reason:
      'Harmony-NG communique avec votre Hub par le réseau local. Pour continuer, accordez l’autorisation « Appareils à proximité ».',
    allow: 'Autoriser',
  },
  it: {
    reason:
      'Harmony-NG raggiunge il tuo Hub attraverso la rete locale. Per continuare, concedi l’autorizzazione “Dispositivi nelle vicinanze”.',
    allow: 'Consenti',
  },
  nl: {
    reason:
      'Harmony-NG bereikt uw Hub via het lokale netwerk. Geef het recht ‘Apparaten in de buurt’ om door te gaan.',
    allow: 'Toestaan',
  },
  nb: {
    reason:
      'Harmony-NG når Huben din over det lokale nettverket. Gi tillatelsen «Enheter i nærheten» for å fortsette.',
    allow: 'Tillat',
  },
  // Android has no Nynorsk: the name is the one it gives in Bokmål.
  nn: {
    reason:
      'Harmony-NG når Huben din over det lokale nettverket. Gje løyvet «Enheter i nærheten» for å halde fram.',
    allow: 'Tillat',
  },
};

/** In the language the web app shows, which it names on the page. */
export function networkMessage(): NetworkMessage {
  return messages[document.documentElement.lang] ?? en;
}
