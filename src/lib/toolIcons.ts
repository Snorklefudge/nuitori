// Ikony paska narzędzi: siatka 22×22, płaskie, jasnoszary kształt i jeden stonowany kolor (jak w Blenderze), bez cieni i obrysów.
// Zakładki i mniejsze rozmiary biorą jednobarwne ikony z Icon.svelte.
const W = "#dedede", ORANGE = "#e39a4a", BLUE = "#7aa7dc", GREEN = "#7fb98c", RED = "#d9756c", YELLOW = "#dfc165", PINK = "#cf86a8";

export const TOOL_ICONS: Record<string, string> = {
  cursor: `<path d="M14.500 6V2.500h-12v12H6" stroke="${ORANGE}" stroke-width="1.500" stroke-dasharray="2.600 2.100" stroke-linecap="butt"/><path d="M8.500 8l12 4.800-5 1.900-2.200 5z" fill="${W}"/>`,
  pipette: `<g transform="rotate(45 11 11)"><rect x="8.500" y="-1" width="5" height="6.500" rx="2" fill="${W}"/><rect x="6.500" y="6" width="9" height="2" rx=".6" fill="${W}"/><path d="M8.500 9h5v8L11 22l-2.500-5z" fill="${BLUE}"/></g>`,
  wand: `<path d="M3 19 12.500 9.500" stroke="${W}" stroke-width="2.600"/><path d="M16 1.500l1.200 3.300L20.500 6l-3.300 1.200L16 10.500l-1.200-3.300L11.500 6l3.300-1.200zM7 2.500l.7 1.800 1.800.7-1.800.7L7 7.500l-.7-1.800L4.500 5l1.800-.7zM18 13l.7 1.800 1.800.7-1.800.7L18 18l-.7-1.800-1.800-.7 1.800-.7z" fill="${YELLOW}"/>`,
  lasso: `<ellipse cx="11" cy="8" rx="8.700" ry="5.700" stroke="${ORANGE}" stroke-width="1.600" stroke-dasharray="3 2" stroke-linecap="butt"/><circle cx="6" cy="13" r="2" fill="${W}"/><path d="M6 13.500c-1.500 1.700-.8 3.300 1 3.300s2.200 1.700.8 3.200" stroke="${W}" stroke-width="1.600"/>`,
  running: `<path d="M2 17C5.500 6 10 20 14 10.500" stroke="${RED}" stroke-width="2.200" stroke-dasharray="3.600 2.600" stroke-linecap="butt"/><path d="M20.200 1.500c.9.500 1 1.500.5 2.300L15.600 12l-2.300 1.900.7-2.900 4.700-8.700c.3-.7.900-1.100 1.500-.8z" fill="${W}"/>`,
  satin: `<path d="M2 13l7 7M4.800 10.200l7 7M7.600 7.400l7 7M10.400 4.600l7 7M13.200 1.800l7 7" stroke="${BLUE}" stroke-width="2.500" stroke-linecap="butt"/>`,
  rails: `<path d="M6 6v10M9.300 5v12M12.700 5v12M16 6v10" stroke="${GREEN}" stroke-width="1.900" stroke-linecap="butt"/><path d="M2.500 6.500c5-4.500 12-4.500 17 0M2.500 15.500c5 4.500 12 4.500 17 0" stroke="${W}" stroke-width="1.500"/><path d="M1 5h3v3H1zM18 5h3v3h-3zM1 14h3v3H1zM18 14h3v3h-3z" fill="${W}"/>`,
  pen: `<path d="M2 20 5 10.500C6.200 7.500 8.500 6 11.800 5.800l4.400 4.400c-.2 3.300-1.700 5.600-4.700 6.800zM10.600 10a1.700 1.700 0 1 0 0 3.400 1.700 1.700 0 0 0 0-3.400z" fill="${W}" fill-rule="evenodd"/><path d="M12.800 4.600 15 2.400c.5-.5 1.100-.5 1.600 0l3 3c.5.5.5 1.100 0 1.600l-2.200 2.200z" fill="${BLUE}"/>`,
  shapes: `<path d="M2 9h5.660A7 7 0 0 0 13 14.340V20H2z" fill="${BLUE}"/><circle cx="14.500" cy="7.500" r="5.500" fill="${ORANGE}"/>`,
  text: `<path d="M3 2h16v5h-1.700L16.500 4.300h-4.100v9.900l2.100.6v1.700h-7v-1.700l2.100-.6V4.300H5.500L4.700 7H3z" fill="${W}"/><path d="M3 19.500h16" stroke="${PINK}" stroke-width="2" stroke-dasharray="3.400 2.900" stroke-linecap="butt"/>`,
  eraser: `<g transform="rotate(-45 10 10)"><path d="M8 5.500h10a1.500 1.500 0 0 1 1.500 1.500v6a1.500 1.500 0 0 1-1.500 1.500H8z" fill="${W}"/><path d="M2 5.500h4.700v9H2A1.500 1.500 0 0 1 .5 13V7A1.500 1.500 0 0 1 2 5.500z" fill="${PINK}"/></g><path d="M12 19.500h8" stroke="${W}" stroke-width="1.500"/>`,
};
