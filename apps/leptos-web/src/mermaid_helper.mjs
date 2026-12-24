import mermaid from '/mermaidjs-12.4.1/mermaid.esm.mjs';

// Mermaid 12 made ELK the default layout and restyled flowcharts. Parse trees
// read top-down, so keep the dagre layout and the classic look and theme that
// this app rendered with under Mermaid 11. This module imports a different URL
// from the preload script in index.html and initializes its own Mermaid instance.
// Use strict rendering for parser-generated diagrams.
mermaid.initialize({
  securityLevel: 'strict',
  layout: 'dagre',
  look: 'classic',
  theme: 'default',
});

export async function renderMermaid() {
  document.querySelectorAll('pre.mermaid').forEach(async (el) => {
    const src = el.dataset.raw;
    el.classList.add('invisible');             // hide
    const { svg } = await mermaid.render(`m-${crypto.randomUUID()}`, src);
    el.innerHTML = svg;
    el.classList.remove('invisible');          // show
  });
}
