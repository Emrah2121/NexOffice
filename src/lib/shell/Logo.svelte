<script lang="ts">
  // The same drawing as docs/brand/mark.svg.
  let { height = 16 }: { height?: number } = $props();
</script>

<svg {height} width={(height * 650) / 378} viewBox="504 176 650 378" aria-hidden="true">
  <defs>
    <linearGradient id="nex-left" gradientUnits="userSpaceOnUse" x1="640" y1="290" x2="530" y2="540">
      <stop offset="0" stop-color="#c0000d" /><stop offset=".38" stop-color="#ff0a10" /><stop
        offset="1"
        stop-color="#ff4a1c"
      />
    </linearGradient>
    <linearGradient id="nex-right" gradientUnits="userSpaceOnUse" x1="925" y1="205" x2="965" y2="465">
      <stop offset="0" stop-color="#ff6a1a" /><stop offset=".6" stop-color="#ff0a10" /><stop
        offset="1"
        stop-color="#cf000c"
      />
    </linearGradient>
    <linearGradient id="nex-band" gradientUnits="userSpaceOnUse" x1="700" y1="205" x2="850" y2="550">
      <stop offset="0" stop-color="#ff980c" /><stop offset=".42" stop-color="#ff4d1a" /><stop
        offset=".85"
        stop-color="#ff0509"
      />
    </linearGradient>
    <linearGradient id="nex-dots" gradientUnits="userSpaceOnUse" x1="1090" y1="177" x2="1070" y2="322">
      <stop offset="0" stop-color="#ff7d14" /><stop offset="1" stop-color="#ff2a1c" />
    </linearGradient>
    <linearGradient id="nex-edge" gradientUnits="userSpaceOnUse" x1="800" y1="291" x2="1000" y2="460">
      <stop offset="0" stop-color="#ff8a1c" stop-opacity="0" /><stop offset=".35" stop-color="#ff7a1c" /><stop
        offset="1"
        stop-color="#ff5a1c"
      />
    </linearGradient>
  </defs>
  <path
    fill="url(#nex-left)"
    d="M505 310c0-32 22-56 51-56 30 0 52 20 70 48l40 51v102c0 20-9 35-28 45l-86 45c-12 6-22 8-32 8s-15-5-15-15z"
  />
  <path
    fill="url(#nex-right)"
    d="M873 372v-94c0-19 9-32 25-41l47-28c13-7 26-10 41-10 11 0 16 4 16 14v217c0 22-10 35-28 35-14 0-25-8-37-21z"
  />
  <path
    fill="url(#nex-band)"
    d="M512 281c2-9 6-15 12-22l35-38c13-14 28-20 48-20h78c26 0 43 10 61 29l190 207c13 15 22 27 39 27 15 0 24-8 26-20 -1 15-7 25-15 34l-47 51c-15 16-33 22-59 22-29 0-52-13-75-36-12-12-24-27-35-40L606 283c-14-18-30-27-50-27-20 0-36 9-44 24z"
  />
  <path
    fill="none"
    stroke="url(#nex-edge)"
    stroke-width="3.5"
    stroke-linecap="round"
    d="M800 291l136 147c13 15 22 26 39 26 13 0 21-6 25-16"
  />
  <g fill="url(#nex-dots)">
    <rect x="1036" y="177" width="66" height="66" rx="14" />
    <rect x="1048" y="268" width="54" height="54" rx="12" />
    <rect x="1114" y="229" width="39" height="38" rx="8" />
  </g>
</svg>
