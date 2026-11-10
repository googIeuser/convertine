import { useId } from 'react';

// Fixed brand colours: the mark must not follow the user's accent colour.
export default function BrandMark() {
  const clip = useId();
  return (
    <svg viewBox="0 0 64 64" fill="none" aria-hidden="true">
      <defs>
        <clipPath id={clip}>
          <circle cx="25.75" cy="25.75" r="14.5" />
        </clipPath>
      </defs>
      <rect x="2" y="2" width="60" height="60" rx="20" fill="#2F3A40" />
      <circle cx="25.75" cy="25.75" r="14.5" fill="#9FB4BE" />
      <rect x="25.75" y="25.75" width="27" height="27" rx="8" fill="#F4F7F8" />
      <rect
        x="25.75"
        y="25.75"
        width="27"
        height="27"
        rx="8"
        fill="#5F737D"
        clipPath={`url(#${clip})`}
      />
    </svg>
  );
}
