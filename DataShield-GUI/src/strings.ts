// Every word the interface shows lives here, so an Italian table (like the
// TUI's i18n.rs) can be added next to `en` without touching components.

export const en = {
  appName: "DataShield",
  locale: "en-GB",
  access: {
    key: "Your vaults",
    title: "Which one shall we open?",
    lead: "Pick a vault. Your data stays encrypted on this computer.",
    passwordLabel: "Master password",
    passwordPlaceholder: "Master password",
    unlock: "Unlock",
    unlocking: "Unlocking…",
    back: "Other vaults",
    openFile: "Open another vault file",
    soon: "Coming soon",
    noVaults: "No vaults yet on this computer.",
    items: (n: number) => (n === 1 ? "1 item" : `${n} items`),
    unknownItems: "locked",
    openedToday: "opened today",
    openedYesterday: "opened yesterday",
    openedDaysAgo: (n: number) => `${n} days ago`,
    openedOn: (d: string) => `opened ${d}`,
    neverOpened: "not opened here yet",
  },
  errors: {
    wrong_password: "That password does not open this vault.",
    unreadable: "This vault file could not be read.",
    locked: "The vault is locked.",
    not_found: "That item is no longer there.",
    nothing_to_copy: "There is nothing to copy.",
    no_clipboard: "The clipboard is not available right now.",
    not_revealable: "This value cannot be shown.",
    generic: "Something went wrong.",
  },
  side: {
    personalVault: "Personal vault",
    allItems: "All items",
    favorites: "Favorites",
    memorandum: "Memorandum",
    categories: "Categories",
    lock: "Lock",
    lockHint: "Locks by itself after 10 minutes away",
    settings: "Settings",
  },
  list: {
    searchIn: (name: string) => `Search in ${name}`,
    byMeaning: "By meaning",
    newItem: "New item",
    favoritesGroup: "Favorites",
    azGroup: "A to Z",
    empty: "Nothing here yet.",
    noMatch: "No items match your search.",
    memoSoon: "The Memorandum arrives in a later version.",
  },
  detail: {
    favorite: "Favorite",
    edit: "Edit",
    copy: "Copy",
    copied: "Copied",
    reveal: "Reveal",
    hide: "Hide",
    open: "Open",
    website: "Website",
    notes: "Notes",
    otherFields: "Details",
    oneTimePassword: "One-time password",
    picture: "Picture stored in the vault",
    pictureOpen: "Click to enlarge",
    pictureClose: "Close",
    lastModified: (d: string) => `Last modified ${d}`,
    created: (d: string) => `Created ${d}`,
    pick: "Pick an item to see it here.",
    copiedToast: "Copied. It clears from the clipboard in 20 seconds.",
    seconds: (s: number) => `${s} s`,
  },
  categories: {
    login: "Logins",
    account: "Accounts",
    email: "Email accounts",
    credit_card: "Cards",
    api_key: "API keys",
    note: "Secure notes",
    ssh_key: "SSH keys",
    wifi: "Wi-Fi",
    identity: "Identities",
    database: "Databases",
    bank_account: "Bank accounts",
  } as Record<string, string>,
  categoryChip: {
    login: "Login",
    account: "Account",
    email: "Email",
    credit_card: "Card",
    api_key: "API key",
    note: "Note",
    ssh_key: "SSH key",
    wifi: "Wi-Fi",
    identity: "Identity",
    database: "Database",
    bank_account: "Bank",
  } as Record<string, string>,
  fields: {
    username: "Username",
    email: "Email",
    password: "Password",
    totp: "One-time password",
    url: "Website",
    website: "Website",
    notes: "Notes",
    body: "Note",
    recovery_email: "Recovery email",
    cardholder: "Cardholder",
    brand: "Brand",
    number: "Card number",
    expiry: "Expiry",
    cvv: "Security code",
    pin: "PIN",
    issuing_bank: "Issuing bank",
    service: "Service",
    key_id: "Key ID",
    api_key: "Key",
    api_secret: "Secret",
    environment: "Environment",
    expires: "Expires",
    host: "Host",
    port: "Port",
    private_key: "Private key",
    passphrase: "Passphrase",
    public_key: "Public key",
    ssid: "Network name",
    security: "Security",
    full_name: "Full name",
    birth_date: "Date of birth",
    fiscal_code: "Fiscal code",
    document_type: "Document type",
    document_number: "Document number",
    issued: "Issued",
    photo_front: "Front photo",
    photo_back: "Back photo",
  } as Record<string, string>,
};

type Strings = typeof en;

export const it: Strings = {
  appName: "DataShield",
  locale: "it-IT",
  access: {
    key: "I tuoi vault",
    title: "Quale apriamo?",
    lead: "Scegli un vault. I dati restano cifrati su questo computer.",
    passwordLabel: "Password principale",
    passwordPlaceholder: "Password principale",
    unlock: "Sblocca",
    unlocking: "Sblocco…",
    back: "Altri vault",
    openFile: "Apri un altro file vault",
    soon: "In arrivo",
    noVaults: "Ancora nessun vault su questo computer.",
    items: (n: number) => (n === 1 ? "1 elemento" : `${n} elementi`),
    unknownItems: "chiuso",
    openedToday: "aperto oggi",
    openedYesterday: "aperto ieri",
    openedDaysAgo: (n: number) => `${n} giorni fa`,
    openedOn: (d: string) => `aperto il ${d}`,
    neverOpened: "mai aperto qui",
  },
  errors: {
    wrong_password: "Password errata. Riprova.",
    unreadable: "Non riesco a leggere questo file vault.",
    locked: "Il vault è bloccato.",
    not_found: "Questo elemento non c'è più.",
    nothing_to_copy: "Non c'è niente da copiare.",
    no_clipboard: "Gli appunti non sono disponibili in questo momento.",
    not_revealable: "Questo valore non si può mostrare.",
    generic: "Qualcosa è andato storto.",
  },
  side: {
    personalVault: "Vault personale",
    allItems: "Tutti gli elementi",
    favorites: "Preferiti",
    memorandum: "Memorandum",
    categories: "Categorie",
    lock: "Blocca",
    lockHint: "Si blocca da solo dopo 10 minuti di assenza",
    settings: "Impostazioni",
  },
  list: {
    searchIn: (name: string) => `Cerca in ${name}`,
    byMeaning: "Per significato",
    newItem: "Nuovo",
    favoritesGroup: "Preferiti",
    azGroup: "Dalla A alla Z",
    empty: "Ancora niente qui.",
    noMatch: "Nessun elemento corrisponde alla ricerca.",
    memoSoon: "Il Memorandum arriva in una prossima versione.",
  },
  detail: {
    favorite: "Preferito",
    edit: "Modifica",
    copy: "Copia",
    copied: "Copiato",
    reveal: "Mostra",
    hide: "Nascondi",
    open: "Apri",
    website: "Sito web",
    notes: "Note",
    otherFields: "Dettagli",
    oneTimePassword: "Codice monouso",
    picture: "Immagine salvata nel vault",
    pictureOpen: "Clic per ingrandire",
    pictureClose: "Chiudi",
    lastModified: (d: string) => `Ultima modifica ${d}`,
    created: (d: string) => `Creato il ${d}`,
    pick: "Scegli un elemento per vederlo qui.",
    copiedToast: "Copiato. Sparisce dagli appunti fra 20 secondi.",
    seconds: (s: number) => `${s} s`,
  },
  categories: {
    login: "Accessi",
    account: "Account",
    email: "Account email",
    credit_card: "Carte",
    api_key: "Chiavi API",
    note: "Note sicure",
    ssh_key: "Chiavi SSH",
    wifi: "Wi-Fi",
    identity: "Identità",
    database: "Database",
    bank_account: "Conti bancari",
  },
  categoryChip: {
    login: "Accesso",
    account: "Account",
    email: "Email",
    credit_card: "Carta",
    api_key: "Chiave API",
    note: "Nota",
    ssh_key: "Chiave SSH",
    wifi: "Wi-Fi",
    identity: "Identità",
    database: "Database",
    bank_account: "Banca",
  },
  fields: {
    ...en.fields,
    username: "Nome utente",
    email: "Email",
    totp: "Codice monouso",
    url: "Sito web",
    website: "Sito web",
    notes: "Note",
    body: "Nota",
    recovery_email: "Email di recupero",
    cardholder: "Intestatario",
    brand: "Circuito",
    number: "Numero carta",
    expiry: "Scadenza",
    cvv: "Codice di sicurezza",
    issuing_bank: "Banca emittente",
    service: "Servizio",
    key_id: "ID chiave",
    api_key: "Chiave",
    api_secret: "Segreto",
    environment: "Ambiente",
    expires: "Scade",
    private_key: "Chiave privata",
    public_key: "Chiave pubblica",
    ssid: "Nome rete",
    security: "Sicurezza",
    full_name: "Nome completo",
    birth_date: "Data di nascita",
    fiscal_code: "Codice fiscale",
    document_type: "Tipo documento",
    document_number: "Numero documento",
    issued: "Rilasciato",
    photo_front: "Foto fronte",
    photo_back: "Foto retro",
  },
};

// The interface follows the system language: Italian when the OS is Italian,
// English otherwise.
const lang = typeof navigator !== "undefined" ? navigator.language.toLowerCase() : "en";
export const t: Strings = lang.startsWith("it") ? it : en;
export type ErrorCode = keyof typeof en.errors;

export function errorText(e: unknown): string {
  const code = typeof e === "string" ? e : "";
  return (t.errors as Record<string, string>)[code] ?? t.errors.generic;
}

export function categoryName(id: string, custom?: string | null): string {
  return custom ?? t.categories[id] ?? humanize(id);
}

export function categoryChip(id: string, custom?: string | null): string {
  return t.categoryChip[id] ?? custom ?? humanize(id);
}

export function fieldLabel(key: string, custom?: string | null): string {
  return custom ?? t.fields[key] ?? humanize(key);
}

export function humanize(key: string): string {
  const s = key.replace(/[_-]+/g, " ").trim();
  return s.charAt(0).toUpperCase() + s.slice(1);
}

export function longDate(iso: string): string {
  const d = new Date(`${iso}T12:00:00`);
  if (Number.isNaN(d.getTime())) return iso;
  return new Intl.DateTimeFormat(t.locale, { day: "numeric", month: "long", year: "numeric" }).format(d);
}

/** "opened today" / "3 days ago" / "opened 2 March 2026" from a Unix time. */
export function openedText(unix: number | null): string {
  if (!unix) return t.access.neverOpened;
  const then = new Date(unix * 1000);
  const day = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  const days = Math.round((day(new Date()) - day(then)) / 86_400_000);
  if (days <= 0) return t.access.openedToday;
  if (days === 1) return t.access.openedYesterday;
  if (days < 7) return t.access.openedDaysAgo(days);
  return t.access.openedOn(new Intl.DateTimeFormat(t.locale, { day: "numeric", month: "short" }).format(then));
}
