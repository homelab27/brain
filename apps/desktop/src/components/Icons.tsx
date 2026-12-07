import type { ReactNode } from "react";

export type IconName =
  | "search"
  | "knowledge"
  | "context"
  | "power"
  | "warning"
  | "shield"
  | "code"
  | "clock";

const ICONS: Record<IconName, ReactNode> = {
  search: (
    <>
      <circle cx="7" cy="7" r="4.2" />
      <path d="m10.2 10.2 3.3 3.3" />
    </>
  ),
  knowledge: (
    <>
      <path d="M3 4.5A2.5 2.5 0 0 1 5.5 2H13v12H5.5A2.5 2.5 0 0 0 3 16.5v-12Z" />
      <path d="M3 14.5A2 2 0 0 1 5 12.5h8" />
    </>
  ),
  context: (
    <>
      <rect x="2.5" y="3" width="11" height="10" rx="2" />
      <path d="M5.5 6h5M5.5 9h3" />
    </>
  ),
  power: (
    <>
      <path d="M8 2v5" />
      <path d="M4.4 4.4a5 5 0 1 0 7.2 0" />
    </>
  ),
  warning: (
    <>
      <path d="M8 2.2 14 13H2L8 2.2Z" />
      <path d="M8 6.2v3.2M8 11.6h.01" />
    </>
  ),
  shield: (
    <>
      <path d="M8 2 13 4v4c0 3-2.2 5.2-5 6-2.8-.8-5-3-5-6V4l5-2Z" />
      <path d="m6 8 1.4 1.4L10.2 6.6" />
    </>
  ),
  code: (
    <>
      <path d="m5 5-3 3 3 3M11 5l3 3-3 3M9 3 7 13" />
    </>
  ),
  clock: (
    <>
      <circle cx="8" cy="8" r="5.5" />
      <path d="M8 4.8V8l2.2 1.5" />
    </>
  ),
};

export function Icon({
  name,
  size = 16,
}: {
  name: IconName;
  size?: number;
}) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {ICONS[name]}
    </svg>
  );
}

export function LogoMark({ size = 24 }: { size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 32 32"
      aria-hidden="true"
      className="logo-mark"
    >
      <defs>
        <linearGradient id="brain-logo" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#0a84ff" />
          <stop offset="1" stopColor="#32ade6" />
        </linearGradient>
      </defs>
      <rect width="32" height="32" rx="8" fill="url(#brain-logo)" />
      <path
        d="M11 9v14M11 9h5.4a3.4 3.4 0 0 1 0 6.8H13m3.4 0H11m3.4 0h3.4a3.4 3.4 0 0 1 0 6.8H11"
        stroke="#fff"
        strokeWidth="2"
        strokeLinecap="round"
        strokeLinejoin="round"
        fill="none"
      />
      <circle cx="11" cy="9" r="1.7" fill="#fff" />
      <circle cx="17.6" cy="16" r="1.5" fill="#c7f2ff" />
      <circle cx="18.6" cy="23" r="1.7" fill="#fff" />
    </svg>
  );
}
