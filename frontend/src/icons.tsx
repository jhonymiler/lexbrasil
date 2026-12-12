// Sprite de ícones do template (símbolos SVG inline, sem fonte nem requisição externa).
export type IconName =
  | 'bank' | 'home' | 'graph' | 'alert' | 'layers' | 'scale' | 'clock' | 'flask' | 'search' | 'bell' | 'user' | 'check' | 'shield'
  | 'sigma' | 'expand' | 'plus' | 'minus' | 'target' | 'bars' | 'file' | 'swap' | 'copy' | 'dots' | 'menu' | 'x' | 'download' | 'list'

export function Sprite() {
  return (
    <svg xmlns="http://www.w3.org/2000/svg" style={{ position: 'absolute', width: 0, height: 0, overflow: 'hidden' }} aria-hidden="true">
      <defs>
        <symbol id="i-bank" viewBox="0 0 24 24"><path d="M3 9h18L12 3 3 9zm0 12h18M5 18h14M6 10v8m4-8v8m4-8v8m4-8v8" /></symbol>
        <symbol id="i-home" viewBox="0 0 24 24"><path d="m3 10 9-7 9 7v11h-6v-7H9v7H3z" /></symbol>
        <symbol id="i-graph" viewBox="0 0 24 24"><circle cx="12" cy="5" r="3" /><circle cx="5" cy="19" r="3" /><circle cx="19" cy="19" r="3" /><path d="m10 8-4 8m8-8 4 8M8 19h8" /></symbol>
        <symbol id="i-alert" viewBox="0 0 24 24"><path d="m12 3 10 18H2L12 3zM12 9v5m0 3v.2" /></symbol>
        <symbol id="i-layers" viewBox="0 0 24 24"><path d="m12 3 10 5-10 5L2 8l10-5zm-10 9 10 5 10-5M2 16l10 5 10-5" /></symbol>
        <symbol id="i-scale" viewBox="0 0 24 24"><path d="M12 3v18M5 21h14M4 7h16M5 7l-3 7h6L5 7zm14 0-3 7h6l-3-7z" /></symbol>
        <symbol id="i-clock" viewBox="0 0 24 24"><circle cx="12" cy="12" r="9" /><path d="M12 6v6l4 2" /></symbol>
        <symbol id="i-flask" viewBox="0 0 24 24"><path d="M9 3h6m-5 0v7L4 20h16l-6-10V3M7 15h10" /></symbol>
        <symbol id="i-search" viewBox="0 0 24 24"><circle cx="10.5" cy="10.5" r="6.5" /><path d="m16 16 5 5" /></symbol>
        <symbol id="i-bell" viewBox="0 0 24 24"><path d="M18 8a6 6 0 0 0-12 0c0 7-3 8-3 8h18s-3-1-3-8M10 20h4" /></symbol>
        <symbol id="i-user" viewBox="0 0 24 24"><circle cx="12" cy="12" r="10" /><circle cx="12" cy="9" r="3" /><path d="M5 19c1-6 13-6 14 0" /></symbol>
        <symbol id="i-check" viewBox="0 0 24 24"><path d="m5 12 4 4L19 6" /></symbol>
        <symbol id="i-shield" viewBox="0 0 24 24"><path d="m12 3 8 3v6c0 5-4 8-8 10-4-2-8-5-8-10V6l8-3zM8 12l3 3 5-6" /></symbol>
        <symbol id="i-sigma" viewBox="0 0 24 24"><path d="M19 3H5l8 9-8 9h14" /></symbol>
        <symbol id="i-expand" viewBox="0 0 24 24"><path d="M9 3H3v6m12-6h6v6m0 6v6h-6M3 15v6h6" /></symbol>
        <symbol id="i-plus" viewBox="0 0 24 24"><path d="M12 5v14M5 12h14" /></symbol>
        <symbol id="i-minus" viewBox="0 0 24 24"><path d="M5 12h14" /></symbol>
        <symbol id="i-target" viewBox="0 0 24 24"><circle cx="12" cy="12" r="4" /><path d="M12 2v5m0 10v5M2 12h5m10 0h5" /></symbol>
        <symbol id="i-bars" viewBox="0 0 24 24"><path d="M3 21V12h4v9H3zm7 0V7h4v14h-4zm7 0V3h4v18h-4z" /></symbol>
        <symbol id="i-file" viewBox="0 0 24 24"><path d="M5 3h9l5 5v13H5zM14 3v6h5M8 13h8m-8 4h8" /></symbol>
        <symbol id="i-swap" viewBox="0 0 24 24"><path d="M3 8h17l-4-4M21 16H4l4 4" /></symbol>
        <symbol id="i-copy" viewBox="0 0 24 24"><rect x="8" y="8" width="12" height="13" rx="2" /><path d="M16 8V3H4v13h4" /></symbol>
        <symbol id="i-dots" viewBox="0 0 24 24"><circle cx="12" cy="5" r="1" /><circle cx="12" cy="12" r="1" /><circle cx="12" cy="19" r="1" /></symbol>
        <symbol id="i-menu" viewBox="0 0 24 24"><path d="M3 6h18M3 12h18M3 18h18" /></symbol>
        <symbol id="i-x" viewBox="0 0 24 24"><path d="m6 6 12 12M18 6 6 18" /></symbol>
        <symbol id="i-download" viewBox="0 0 24 24"><path d="M12 3v12m-5-5 5 5 5-5M4 16v5h16v-5" /></symbol>
        <symbol id="i-list" viewBox="0 0 24 24"><path d="M8 5h13M8 12h13M8 19h13M3 5h1m-1 7h1m-1 7h1" /></symbol>
      </defs>
    </svg>
  )
}

export function Ico({ name }: { name: IconName }) {
  return (
    <svg className="ico" aria-hidden="true">
      <use href={`#i-${name}`} />
    </svg>
  )
}
