interface BloodyRarIconProps {
  size?: number;
  className?: string;
}

/**
 * BloodyRAR emblem: three obsidian-and-oxblood stacked archive volumes
 * bound by a brushed pewter-silver clasp with a crimson ruby lacquer jewel.
 */
export function BloodyRarIcon({ size = 24, className = '' }: BloodyRarIconProps) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 32 32"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
      className={className}
      aria-hidden="true"
    >
      {/* Top obsidian volume */}
      <rect x="3" y="4.5" width="26" height="6.5" rx="2" fill="#231B24" stroke="#4D3D4E" strokeWidth="1" />
      <rect x="4.5" y="6" width="23" height="1.2" rx="0.6" fill="#5D4A5E" opacity="0.55" />

      {/* Middle oxblood-lacquer volume */}
      <rect x="3" y="12.75" width="26" height="6.5" rx="2" fill="#8C172B" stroke="#C42B43" strokeWidth="1" />
      <rect x="4.5" y="14.25" width="23" height="1.2" rx="0.6" fill="#F06A7E" opacity="0.45" />

      {/* Bottom obsidian volume */}
      <rect x="3" y="21" width="26" height="6.5" rx="2" fill="#171219" stroke="#3E3240" strokeWidth="1" />

      {/* Brushed pewter-silver vertical clasp */}
      <rect x="12.2" y="3.5" width="7.6" height="25" rx="1.6" fill="#C9C3CA" stroke="#5E5660" strokeWidth="0.8" />
      <rect x="13.4" y="4.5" width="1.5" height="23" rx="0.75" fill="#F4EFF5" opacity="0.55" />

      {/* Faceted crimson ruby cabochon jewel inlay */}
      <rect x="14.3" y="12.4" width="3.4" height="7.2" rx="1.7" fill="#4E0914" />
      <rect x="14.9" y="13.2" width="2.2" height="5.6" rx="1.1" fill="#D42640" />
      <rect x="15.35" y="14" width="0.8" height="2.4" rx="0.4" fill="#FFA6B3" opacity="0.85" />
    </svg>
  );
}
