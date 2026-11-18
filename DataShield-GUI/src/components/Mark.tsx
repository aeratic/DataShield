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
