const paths = {
  share:
    'M18 3a3 3 0 1 0 0 6 3 3 0 0 0 0-6ZM6 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6Zm12 6a3 3 0 1 0 0 6 3 3 0 0 0 0-6ZM8.6 10.5l6.8-3M8.6 13.5l6.8 3',
  cloud: 'M7 18a5 5 0 1 1 .8-9.9 6.5 6.5 0 0 1 12.3 2.5A3.8 3.8 0 0 1 19 18H7Z',
  files: 'M4 6h6l2 2h8v11H4V6Zm3-3h6l2 2h6v10',
  folder:
    'M9.75191 3.00000 A7.25191 7.25191 0 0 1 16.33881 7.21828 Q16.58485 7.75250 17.18611 7.84385 A5.07634 5.07634 0 0 1 21.49171 13.15267 V17.43053 Q21.49171 19.03053 19.89171 19.03053 H4.10000 Q2.50000 19.03053 2.50000 17.43053 V10.25191 A7.25191 7.25191 0 0 1 9.75191 3.00000Z',
  trash: 'M4 6h16M9 6V3h6v3M6 6l1 15h10l1-15M10 10v7m4-7v7',
  restore: 'M3 4v6h6M3 10a9 9 0 1 1 2 9M12 7v5l3 2',
  shield: 'm12 3 8 3v6c0 5-8 9-8 9s-8-4-8-9V6l8-3Zm-4 9 3 3 5-6',
  user: 'M12 3a4 4 0 1 0 0 8 4 4 0 0 0 0-8ZM4 21v-2a4 4 0 0 1 4-4h8a4 4 0 0 1 4 4v2',
  settings: 'M5 3v9m0 4v5M12 3v3m0 4v11M19 3v11m0 4v3M2 12h6m1-6h6m1 8h6',
  sun: 'M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8ZM12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5',
  moon: 'M20 15.5A9 9 0 0 1 8.5 4 9 9 0 1 0 20 15.5Z',
  upload: 'M12 16V3m-5 5 5-5 5 5M4 15v5h16v-5',
  plus: 'M12 5v14M5 12h14',
  grid: 'M3 3h7v7H3V3Zm11 0h7v7h-7V3ZM3 14h7v7H3v-7Zm11 0h7v7h-7v-7Z',
  list: 'M8 5h13M8 12h13M8 19h13M3 5h.01M3 12h.01M3 19h.01',
  grip: 'M9 5h.01M15 5h.01M9 12h.01M15 12h.01M9 19h.01M15 19h.01',
  search: 'M10.5 3a7.5 7.5 0 1 0 0 15 7.5 7.5 0 0 0 0-15ZM16 16l5 5',
  chevron: 'm9 5 7 7-7 7',
  'chevron-left': 'm15 5-7 7 7 7',
  'more-vertical':
    'M11 5a1 1 0 1 0 2 0 1 1 0 0 0-2 0Zm0 7a1 1 0 1 0 2 0 1 1 0 0 0-2 0Zm0 7a1 1 0 1 0 2 0 1 1 0 0 0-2 0Z',
  minus: 'M5 12h14',
  back: 'm10 5-7 7 7 7M3 12h18',
  download: 'M12 3v13m-5-5 5 5 5-5M4 16v5h16v-5',
  close: 'm6 6 12 12M6 18 18 6',
  more: 'M5 11a1 1 0 1 0 0 2 1 1 0 0 0 0-2Zm7 0a1 1 0 1 0 0 2 1 1 0 0 0 0-2Zm7 0a1 1 0 1 0 0 2 1 1 0 0 0 0-2Z',
  check: 'm5 12 4 4L19 6',
  copy: 'M8 8h13v13H8V8ZM16 8V3H3v13h5',
  rename: 'm4 16 12-12 4 4L8 20H4v-4Zm9-9 4 4M14 21h7',
  move: 'M3 5h7l2 3h9v12H3V5Zm4 9h10m-3-3 3 3-3 3',
  image: 'M3 3h18v18H3V3Zm0 13 5-5 6 6 3-3 4 4M15 7h.01',
  document: 'M5 3h9l5 5v13H5V3Zm9 0v6h5M8 13h8m-8 4h6',
  video: 'M3 5h18v14H3V5Zm6 3v8l7-4-7-4Z',
  audio: 'M9 18V5l12-2v13M9 9l12-2M9 18a3 3 0 1 1-3-3c2 0 3 1 3 3Zm12-2a3 3 0 1 1-3-3c2 0 3 1 3 3Z',
  archive: 'M3 3h18v5H3V3Zm2 5v13h14V8M10 12h4',
  refresh: 'M20 4v5h-5M4 20v-5h5M4 9a8.5 8.5 0 0 1 16 0M20 15a8.5 8.5 0 0 1-16 0',
  logout: 'M9 4H4v16h5M9 12h12m-5-5 5 5-5 5',
  lock: 'M6 10h12v11H6V10Zm2 0V6a4 4 0 0 1 8 0v4M12 14v3',
  arrow: 'M5 19 19 5M5 5h14v14',
} as const;

export type IconName = keyof typeof paths;

export function Icon({ name, className = '' }: { name: IconName; className?: string }) {
  return (
    <svg
      className={`icon ${className}`}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.65}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d={paths[name]} />
    </svg>
  );
}

export function Brand() {
  return (
    <span className="brand">
      <span className="brand-mark">
        <Icon name="cloud" />
      </span>
      litecloud<span className="brand-dot">.</span>
    </span>
  );
}
