import bloodyRarLogo from '../assets/images/bloodyrar-logo.png';

interface BloodyRarIconProps {
  size?: number;
  className?: string;
  alt?: string;
}

/**
 * BloodyRAR emblem generated with Nano Banana: three obsidian-and-oxblood
 * stacked archive volumes bound by a brushed pewter-silver clasp with a
 * crimson ruby cabochon jewel.
 */
export function BloodyRarIcon({ size = 24, className = '', alt = '' }: BloodyRarIconProps) {
  return (
    <img
      src={bloodyRarLogo}
      alt={alt}
      aria-hidden={alt === '' ? true : undefined}
      width={size}
      height={size}
      decoding="async"
      draggable={false}
      style={{ width: size, height: size }}
      className={`inline-block shrink-0 select-none object-contain ${className}`}
    />
  );
}
