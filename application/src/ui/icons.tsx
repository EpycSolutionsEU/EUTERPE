
import type { SVGProps } from "react";

export interface EuterpeIconProps
  extends Omit<SVGProps<SVGSVGElement>, "ref"> {
  size?: number | string;
}

export function Volume3({
  size = 24,
  strokeWidth = 2,
  ...props
}: EuterpeIconProps) {
  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={strokeWidth}
      strokeLinecap="round"
      strokeLinejoin="round"
      {...props}
    >
      {/* Speaker */}
      <path d="M11 5.2a.8.8 0 0 0-1.36-.57L6.2 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h3.2l3.44 3.37a.8.8 0 0 0 1.36-.57z" />

      {/* Sound waves */}
      <path d="M14 9a4 4 0 0 1 0 6" />
      <path d="M17 6.5a7.5 7.5 0 0 1 0 11" />
      <path d="M20 3.5a11 11 0 0 1 0 17" />
    </svg>
  );
}
