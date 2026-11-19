// Hand-drawn 24-grid icons (1.8 stroke, round caps), as in the round 2 mockup.
import type { ReactNode } from "react";

const S = ({ size = 17, sw = 1.8, children }: { size?: number; sw?: number; children: ReactNode }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={sw} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    {children}
  </svg>
);

export const IconGrid = () => (<S><rect x="3" y="3" width="7" height="7" rx="2" /><rect x="14" y="3" width="7" height="7" rx="2" /><rect x="3" y="14" width="7" height="7" rx="2" /><rect x="14" y="14" width="7" height="7" rx="2" /></S>);
export const IconStar = () => (<S><path d="m12 3 2.7 5.6 6.1.8-4.5 4.2 1.1 6L12 16.8 6.6 19.6l1.1-6L3.2 9.4l6.1-.8z" /></S>);
export const IconStarFilled = () => (<svg width="15" height="15" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="m12 3 2.7 5.6 6.1.8-4.5 4.2 1.1 6L12 16.8 6.6 19.6l1.1-6L3.2 9.4l6.1-.8z" /></svg>);
export const IconMemo = () => (<S><path d="M5 4h11l3 3v13H5z" /><path d="M9 10h6M9 14h6M9 18h3" /></S>);
export const IconLock = () => (<S size={15} sw={2}><rect x="5" y="11" width="14" height="10" rx="2.5" /><path d="M8 11V8a4 4 0 0 1 8 0v3" /></S>);
export const IconSearch = () => (<S size={16} sw={2}><circle cx="11" cy="11" r="7" /><path d="m20 20-3.5-3.5" /></S>);
export const IconPlus = () => (<S size={13} sw={2.6}><path d="M12 5v14M5 12h14" /></S>);
export const IconEdit = () => (<S size={14} sw={2}><path d="M4 20h4L19 9l-4-4L4 16z" /></S>);
export const IconGear = () => (<S><circle cx="12" cy="12" r="3" /><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z" /></S>);
export const IconVault = () => (<S size={16}><rect x="3" y="4" width="18" height="16" rx="3" /><circle cx="12" cy="12" r="3.2" /><path d="M12 8.8V7M15.2 12H17" /></S>);

export const IconDrag = () => (<S size={16} sw={2.2}><path d="M9 6h.01M15 6h.01M9 12h.01M15 12h.01M9 18h.01M15 18h.01" /></S>);
/** a browser window: tab bar and a page */
export const IconBrowser = ({ size = 18 }: { size?: number }) => (<S size={size}><rect x="3" y="4.5" width="18" height="15" rx="3" /><path d="M3 9h18M6.5 6.8h.01M9 6.8h.01" /></S>);
export const IconX = () => (<S size={14} sw={2}><path d="M6 6l12 12M18 6 6 18" /></S>);
export const IconMore = () => (<S size={16} sw={2.4}><path d="M6 12h.01M12 12h.01M18 12h.01" /></S>);
export const IconDice = () => (<S size={14} sw={2}><rect x="4" y="4" width="16" height="16" rx="3.5" /><path d="M9 9h.01M15 15h.01M15 9h.01M9 15h.01" /></S>);
export const IconEye = ({ off }: { off?: boolean }) => (<S size={15} sw={1.9}><path d="M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z" /><circle cx="12" cy="12" r="2.8" />{off && <path d="M4 20 20 4" />}</S>);
export const IconImage = () => (<S size={15} sw={1.9}><rect x="3" y="4" width="18" height="16" rx="3" /><circle cx="9" cy="10" r="1.8" /><path d="m21 16-5-5-9 9" /></S>);

/** The icons a custom category can take (stored as `x_icon` in the vault). */
export const CUSTOM_ICONS = ["folder", "server", "home", "briefcase", "heart", "cart", "bolt", "globe"] as const;

const cat: Record<string, ReactNode> = {
  folder: <><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" /></>,
  server: <><rect x="3.5" y="4" width="17" height="7" rx="2" /><rect x="3.5" y="13" width="17" height="7" rx="2" /><path d="M7.5 7.5h.01M7.5 16.5h.01" /></>,
  home: <><path d="M4 11 12 4l8 7v9H4z" /><path d="M10 20v-5h4v5" /></>,
  briefcase: <><rect x="3" y="7" width="18" height="13" rx="2.5" /><path d="M9 7V5h6v2M3 12h18" /></>,
  heart: <><path d="M12 20s-7.5-4.5-7.5-10A4.3 4.3 0 0 1 12 7.4 4.3 4.3 0 0 1 19.5 10C19.5 15.5 12 20 12 20z" /></>,
  cart: <><path d="M3 4h2.5l2.2 11h10.6L20.5 7H7" /><circle cx="9.5" cy="19" r="1.3" /><circle cx="17" cy="19" r="1.3" /></>,
  bolt: <><path d="M13 3 5 13h6l-1 8 8-10h-6z" /></>,
  globe: <><circle cx="12" cy="12" r="8.5" /><path d="M3.5 12h17M12 3.5c2.5 2.6 2.5 14.4 0 17M12 3.5c-2.5 2.6-2.5 14.4 0 17" /></>,
  login: <><circle cx="8" cy="15" r="4" /><path d="m11 12 9-9M17 6l3 3" /></>,
  account: <><circle cx="12" cy="8" r="3.5" /><path d="M5 20c1.2-3.5 4-5 7-5s5.8 1.5 7 5" /></>,
  email: <><rect x="3" y="5" width="18" height="14" rx="2" /><path d="m3 7 9 6 9-6" /></>,
  credit_card: <><rect x="2.5" y="5" width="19" height="14" rx="2.5" /><path d="M2.5 10h19M6 15h4" /></>,
  identity: <><circle cx="12" cy="9" r="3.5" /><path d="M5 20c1.2-3.5 4-5 7-5s5.8 1.5 7 5" /></>,
  note: <><path d="M6 3h9l4 4v14H6z" /><path d="M14 3v5h5" /></>,
  api_key: <><path d="m8 8-4 4 4 4M16 8l4 4-4 4" /></>,
  ssh_key: <><rect x="3" y="4" width="18" height="16" rx="2.5" /><path d="m7 10 3 2-3 2M12 15h4" /></>,
  wifi: <><path d="M2.5 9a14 14 0 0 1 19 0M5.5 12.5a9.5 9.5 0 0 1 13 0M8.7 16a5 5 0 0 1 6.6 0" /><circle cx="12" cy="19" r=".9" /></>,
};

export const CategoryIcon = ({ id, icon }: { id: string; icon?: string | null }) => <S>{cat[icon ?? id] ?? <><rect x="4" y="4" width="16" height="16" rx="3" /><path d="M8 10h8M8 14h5" /></>}</S>;

/** Where a vault lives: this computer, an Aeratic account, an organization. */
export const IconLocal = ({ size = 18 }: { size?: number }) => (<S size={size}><rect x="3" y="4.5" width="18" height="12" rx="2.5" /><path d="M8 20h8M12 16.5V20" /></S>);
export const IconCloud = ({ size = 18 }: { size?: number }) => (<S size={size}><path d="M7 18.5h10.5a4 4 0 0 0 .6-7.95A6 6 0 0 0 6.6 9.1 4.75 4.75 0 0 0 7 18.5z" /></S>);
export const IconOrg = ({ size = 18 }: { size?: number }) => (<S size={size}><path d="M4 20.5V6.5L12 3.5v17M12 9.5l8 2.5v8.5M2.5 20.5h19" /><path d="M7.5 9h1.5M7.5 12.5h1.5M7.5 16h1.5M15.5 14.5h1.5M15.5 17.5h1.5" /></S>);
export const WhereIcon = ({ where, size }: { where: "local" | "cloud" | "org"; size?: number }) =>
  where === "cloud" ? <IconCloud size={size} /> : where === "org" ? <IconOrg size={size} /> : <IconLocal size={size} />;
