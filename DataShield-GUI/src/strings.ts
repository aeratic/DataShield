// Every word the interface shows lives here, so an Italian table (like the
// TUI's i18n.rs) can be added next to `en` without touching components.

export const en = {
  appName: "DataShield",
  access: {
    title: "Open a vault",
    lead: "Your passwords stay on this computer, encrypted.",
    vaultLabel: "Vault",
    passwordLabel: "Master password",
    passwordPlaceholder: "Enter your master password",
    unlock: "Unlock",
    unlocking: "Unlocking…",
    newVault: "New vault",
    soon: "Coming soon",
    noVaults: "No vaults yet on this computer.",
    show: "Show",
    hide: "Hide",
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

export const t = en;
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
  return new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "long", year: "numeric" }).format(d);
}
