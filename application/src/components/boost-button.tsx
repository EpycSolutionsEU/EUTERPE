/**
 * Per-application boost control for the compact tray mixer.
 *
 * Boost raises an application's output above 100%. The backend accepts whole
 * factors up to `MAX_BOOST`, so the icon carries one chevron per stage: nothing
 * lit is 100%, all three lit is the highest factor. A click advances one stage
 * and wraps from the highest factor back to 100%.
 */

import type { SVGProps } from "react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

interface BoostIconProps extends SVGProps<SVGSVGElement> {
  level?: 0 | 1 | 2 | 3;
  activeColor?: string;
  inactiveColor?: string;
  size?: number | string;
}

const BoostIcon: React.FC<BoostIconProps> = ({
  level = 0,
  activeColor = "#0A84FF",
  inactiveColor = "currentColor",
  size = 22,
  ...props
}) => {
  const chevrons = [
    "M7 17.5 L12 14 L17 17.5",
    "M7 12 L12 8.5 L17 12",
    "M7 6.5 L12 3 L17 6.5",
  ];

  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      width={size}
      height={size}
      viewBox="0 0 14 22"
      fill="none"
      strokeWidth="2.5"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      {...props}
    >
      {chevrons.map((path, index) => (
        <path
          key={index}
          d={path}
          stroke={level >= index + 1 ? activeColor : inactiveColor}
          style={{ transition: "stroke 120ms ease" }}
        />
      ))}
    </svg>
  );
};

interface BoostButtonProps {
  /** Volume the source currently sits at; anything above 1 is boosted. */
  volume: number;
  /** Reports the selected factor; `1` clears the boost. */
  onChange: (factor: number) => void;
}

const BoostButton: React.FC<BoostButtonProps> = ({ volume, onChange }) => {
  const { t } = useTranslation();

  // Applying a boost starts a Core Audio tap, which takes a moment to come up,
  // and the snapshot that reports the new volume is only polled every 1.5s.
  // Without help the icon would therefore sit still for over a second after a
  // click. The clicked factor is reflected immediately and replaced by the
  // backend value as soon as it arrives; the timer drops it even when the write
  // fails and no new value ever follows, so the icon always reconciles.
  const [pending, setPending] = useState<number | null>(null);

  useEffect(() => {
    if (pending === null) return undefined;
    if (Math.abs(volume - pending) < 1e-3) {
      setPending(null);
      return undefined;
    }
    const handle = window.setTimeout(() => setPending(null), 4000);
    return () => window.clearTimeout(handle);
  }, [pending, volume]);

  const shown = pending ?? volume;

  // One chevron per stage above 100%. A silent or fractional volume maps to the
  // nearest stage so the icon always shows a real position.
  const level = Math.min(3, Math.max(0, Math.round(shown) - 1)) as 0 | 1 | 2 | 3;

  // Clicking advances one stage and wraps from the highest factor back to 100%.
  const next = ((level + 1) % 4) as 0 | 1 | 2 | 3;

  return (
    <button
      type='button'
      onClick={() => {
        setPending(next + 1);
        onChange(next + 1);
      }}
      aria-label={t("tray.boost")}
      title={level > 0 ? t("tray.boostLevel", { factor: level + 1 }) : t("tray.boost")}
      className='inline-flex items-center justify-center rounded-md pt-1.5 p-1 text-white/40 transition-colors hover:text-white/70'
    >
      <BoostIcon level={level} />
    </button>
  );
};

export { BoostButton, BoostIcon };
