export function CloudScene() {
  return (
    <svg className="cloud-scene" viewBox="0 0 440 320" fill="none" aria-hidden="true">
      <ellipse cx="220" cy="277" rx="135" ry="18" fill="currentColor" opacity=".06" />
      <circle cx="229" cy="150" r="115" className="scene-orbit" />
      <circle cx="229" cy="150" r="146" className="scene-orbit" />
      <g className="scene-cloud">
        <path
          d="M120 153a41 41 0 0 1 14-79 65 65 0 0 1 124-11 44 44 0 1 1 22 90H120Z"
          fill="#fdfdf8"
        />
        <path
          d="M142 151a35 35 0 0 1 3-68 57 57 0 0 1 109-9 36 36 0 0 1 27 77H142Z"
          fill="#e2ede3"
        />
      </g>
      <g className="scene-paper">
        <rect
          x="286"
          y="92"
          width="72"
          height="94"
          rx="10"
          transform="rotate(13 286 92)"
          fill="#fff8e9"
        />
        <path
          d="m304 117 33 8m-36 5 33 8m-36 5 22 5"
          stroke="#d3ba90"
          strokeWidth="4"
          strokeLinecap="round"
        />
      </g>
      <g className="scene-folder">
        <path
          d="M108 151a13 13 0 0 1 13-13h61l21 20h112a13 13 0 0 1 13 13v83H108V151Z"
          fill="#79a891"
        />
        <path
          d="M105 183a13 13 0 0 1 13-13h204a13 13 0 0 1 13 15l-11 63a13 13 0 0 1-13 11H124a13 13 0 0 1-13-11l-6-65Z"
          fill="#a5c7ae"
        />
        <path d="M123 184h193" stroke="#c9dfc9" strokeWidth="3" strokeLinecap="round" />
        <rect x="190" y="207" width="56" height="7" rx="3.5" fill="#64977e" opacity=".55" />
      </g>
      <g className="scene-photo" transform="rotate(-13 93 195)">
        <rect x="52" y="152" width="78" height="92" rx="10" fill="#fffdf7" />
        <rect x="60" y="160" width="62" height="59" rx="5" fill="#e5b5a0" />
        <circle cx="104" cy="175" r="7" fill="#fae6cb" />
        <path d="m60 208 19-22 20 17 10-9 13 13v12H60v-11Z" fill="#ae7864" />
        <path d="M72 231h37" stroke="#dedbd0" strokeWidth="4" strokeLinecap="round" />
      </g>
      <circle cx="346" cy="220" r="19" fill="#e5ad90" />
      <path
        d="m338 220 5 5 10-11"
        stroke="#fffaf3"
        strokeWidth="3"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      <path
        d="m73 103 3 6 6 3-6 3-3 6-3-6-6-3 6-3 3-6Zm285-61 2 5 5 2-5 2-2 5-2-5-5-2 5-2 2-5Z"
        fill="#a8ba9d"
      />
    </svg>
  );
}
