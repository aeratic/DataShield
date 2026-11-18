import { useId } from "react";
// The DataShield mark: a flat rhombus on the 24 grid (design/v2/mark.svg), in currentColor.
export function Mark({ size = 24, className = "" }: { size?: number; className?: string }) {
  return (
    <svg className={`mark ${className}`} width={size} height={size} viewBox="0 0 24 24" fill="none" aria-hidden="true">
      <path d="M12 2.5 21.5 12 12 21.5 2.5 12Z" fill="currentColor" stroke="currentColor" strokeWidth="1" strokeLinejoin="round" />
    </svg>
  );
}

// The Aeratic signature, set as the aeratic.com header wordmark.
export function AeraticLockup({ className = "" }: { className?: string }) {
  return (
    <span className={`alock ${className}`} translate="no">
      <small className="alock-by">by</small>
      <b className="alock-word">ÆRATIC</b>
    </span>
  );
}

// The app-icon rhombus (design/icon): faceted gold with a soft drop shadow.
// Same geometry as the icon tile, scaled to the 24 grid; ids are per instance.
export function MarkGold({ size = 30, className = "" }: { size?: number; className?: string }) {
  const id = useId().replace(/:/g, "");
  const g = `mg-${id}`;
  const s = `ms-${id}`;
  return (
    <svg className={`mark markgold ${className}`} width={size} height={size} viewBox="0 0 24 24" fill="none" aria-hidden="true" overflow="visible">
      <defs>
        <linearGradient id={g} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#f1c34c" />
          <stop offset=".5" stopColor="#d9a828" />
          <stop offset="1" stopColor="#b6841a" />
        </linearGradient>
        <filter id={s} x="-40%" y="-40%" width="180%" height="190%">
          <feGaussianBlur in="SourceAlpha" stdDeviation=".45" />
          <feOffset dy=".7" result="o" />
          <feComponentTransfer><feFuncA type="linear" slope=".45" /></feComponentTransfer>
          <feMerge><feMergeNode /><feMergeNode in="SourceGraphic" /></feMerge>
        </filter>
      </defs>
      <g filter={`url(#${s})`}><path d="M12 2.5 21.5 12 12 21.5 2.5 12Z" fill={`url(#${g})`} /></g>
      <path d="M12 2.5 21.5 12 12 12Z" fill="#fff" opacity=".10" />
      <path d="M12 2.5 2.5 12 12 12Z" fill="#fff" opacity=".20" />
      <path d="M2.5 12 12 21.5 12 12Z" fill="#000" opacity=".06" />
      <path d="M21.5 12 12 21.5 12 12Z" fill="#000" opacity=".14" />
      <path d="M12 2.5 21.5 12 12 21.5 2.5 12Z" fill="none" stroke="#fff" strokeOpacity=".25" strokeWidth=".08" />
    </svg>
  );
}
