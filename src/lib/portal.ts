// Moves an element to the end of <body>, so an overlay (sheet, dialog) sits above the bars.
// The screen area takes part in the slide transition (view-transition-name), which keeps
// everything inside it below the top and bottom bars whatever its z-index.
export function portal(node: HTMLElement) {
  document.body.appendChild(node);
  return {
    destroy() {
      node.remove();
    },
  };
}
