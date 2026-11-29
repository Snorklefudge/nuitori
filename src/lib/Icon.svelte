<script lang="ts">
  // Proste ikony liniowe (24×24, stroke).
  let { name, size = 15 }: { name: string; size?: number } = $props();
  const paths: Record<string, string> = {
    folder: "M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z",
    save: "M5 3h11l3 3v13a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM8 3v5h7V3M7 21v-7h10v7",
    image: "M4 5h16v14H4zM4 16l5-5 4 4 3-3 4 4M15 9.5a1.5 1.5 0 1 0 0-.01",
    file: "M6 3h8l4 4v14H6zM14 3v4h4M9 12h6M9 16h6",
    spool: "M7 4h10M7 20h10M8 4v16M16 4v16M8 8l8 2M8 12l8 2M8 16l8 2",
    ruler: "M3 17L17 3l4 4L7 21zM7 13l2 2M10 10l2 2M13 7l2 2",
    eye: "M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12zM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6",
    eyeoff: "M3 3l18 18M10.6 5.1A10 10 0 0 1 12 5c6.5 0 10 7 10 7a17 17 0 0 1-3 3.9M6.6 6.6A17 17 0 0 0 2 12s3.5 7 10 7a9.7 9.7 0 0 0 5.4-1.6",
    up: "M12 19V5M6 11l6-6 6 6",
    down: "M12 5v14M6 13l6 6 6-6",
    trash: "M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3",
    cursor: "M5 3l14 8-6 2-2 6z",
    hand: "M8 12V5a1.5 1.5 0 0 1 3 0v6M11 10V4a1.5 1.5 0 0 1 3 0v6M14 10V5.5a1.5 1.5 0 0 1 3 0V14a7 7 0 0 1-7 7h-.5A6 6 0 0 1 5 18l-2.5-4a1.5 1.5 0 0 1 2.5-1.6L8 15",
    pipette: "M14 6l4 4M17 3a2.1 2.1 0 0 1 3 3l-3 3-3-3zM14 6L5 15v4h4l9-9",
    hoop: "M12 3a8 9 0 1 0 0 18 8 9 0 1 0 0-18zM12 6a5 6 0 1 0 0 12 5 6 0 1 0 0-12",
    palette: "M12 3a9 9 0 1 0 0 18c1.5 0 2-1 2-2s-1-1.5-1-2.5S14 15 15 15h2a4 4 0 0 0 4-4c0-4.4-4-8-9-8zM7.5 11h.01M10 7.5h.01M14.5 7.5h.01",
    shirt: "M8 3l-5 3 2 5 3-1v11h8V10l3 1 2-5-5-3a4 4 0 0 1-8 0z",
    object: "M12 3l8 4.5v9L12 21l-8-4.5v-9zM12 12l8-4.5M12 12v9M12 12L4 7.5",
    chart: "M4 20V10M10 20V4M16 20v-7M22 20H2",
    fit: "M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5",
    check: "M5 12l5 5 9-10",
    chevron: "M9 6l6 6-6 6",
    caret: "M7 10l5 5 5-5",
    search: "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM21 21l-5-5",
    eraser: "M7 21h10M5 15l9-9 5 5-8 8H8zM10 10l5 5",
    lasso: "M12 4c5 0 9 2.2 9 5.5S17 15 12 15 3 12.8 3 9.5 7 4 12 4zM7 14c-1.5 1.5-1 3.5 1 3.5s2.5 2 .5 3.5",
    wand: "M4 20L15 9M13 7l4 4M18 3v3M21 6h-3M8 4v2M9 5H7M19 14v2M20 15h-2",
    undo: "M9 14L4 9l5-5M4 9h11a5 5 0 0 1 0 10h-3",
    redo: "M15 14l5-5-5-5M20 9H9a5 5 0 0 0 0 10h3",
    sliders: "M4 6h9M17 6h3M4 12h3M11 12h9M4 18h11M19 18h1M15 4v4M9 10v4M17 16v4",
    minus: "M6 12h12",
    plus: "M12 6v12M6 12h12",
    running: "M3 20l3-3M9 14l3-3M15 8l3-3M19 4l2-2",
    satin: "M4 17L17 4M5 21L21 5M3 13L13 3M9 21L21 9",
    rails: "M4 8c5-4 11-4 16 0M4 16c5 4 11 4 16 0M7 7v10M12 5.5v13M17 7v10",
    fill: "M4 4h16v16H4zM4 12l8-8M4 20L20 4M12 20l8-8",
    layers: "M12 3l9 5-9 5-9-5zM3 13l9 5 9-5",
    close: "M6 6l12 12M18 6L6 18",
    text: "M5 6V4h14v2M12 4v16M9 20h6",
    rect: "M4 6h16v12H4z",
    ellipse: "M12 5c5 0 9 3.1 9 7s-4 7-9 7-9-3.1-9-7 4-7 9-7z",
    pen: "M12 19l7-7-3-3-7 7-2 5zM16 9l-4-4M3 21l4-1",
    density: "M3 3h4v4H3zM10 3h4v4h-4zM17 3h4v4h-4zM3 10h4v4H3zM17 17h4v4h-4zM10 10h4v4h-4zM11 11h2v2h-2z",
    bake: "M12 3c2 3-2 4 0 7M8 5c1.5 2-1.5 3 0 5M16 5c1.5 2-1.5 3 0 5M4 14h16l-2 7H6z",
    // Typy uchwytów (jak ikony w Blenderze): punkt + uchwyty.
    h_auto: "M3 17C7 8 17 8 21 17M12 10.2a1.3 1.3 0 1 0 0 .01",
    h_vector: "M3 19L12 7l9 12M12 7h.01",
    h_aligned: "M3 16L21 8M12 12h.01M3 16a1.5 1.5 0 1 0 0 .01M21 8a1.5 1.5 0 1 0 0 .01",
    h_free: "M3 9l9 7 9-9M12 16h.01M3 9a1.5 1.5 0 1 0 0 .01M21 7a1.5 1.5 0 1 0 0 .01",
  };
</script>

<svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8"
  stroke-linecap="round" stroke-linejoin="round" style="flex:none">
  <path d={paths[name] ?? ""} />
</svg>
