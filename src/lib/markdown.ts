// A small Markdown renderer for deck notes. Everything is HTML-escaped first, so notes can
// never inject markup or scripts; then headings, lists, bold, italics, code, links and
// mana symbols ({G}, {2/W}) are turned into HTML.

import { symbolClass } from "./mana.ts";

const escape = (s: string) =>
  s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");

function inline(s: string): string {
  return escape(s)
    .replace(/`([^`]+)`/g, "<code>$1</code>")
    .replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>")
    .replace(/(^|[^*])\*([^*\s][^*]*)\*/g, "$1<em>$2</em>")
    .replace(/\[([^\]]+)\]\((https?:\/\/[^)\s]+)\)/g, '<a href="$2" target="_blank" rel="noopener">$1</a>')
    .replace(/\{([0-9WUBRGCXSTQ/P]{1,5})\}/gi, (_, m: string) => `<i class="ms ms-${symbolClass(m)} ms-cost"></i>`);
}

/** One line with its inline Markdown (bold, italics, mana symbols…), for one-line previews; a leading
 *  "#" or "-" is dropped. Escaped like the rest. */
export function markdownLine(line: string): string {
  return inline(line.replace(/^\s*(#{1,6}\s+|[-*]\s+|\d+[.)]\s+)/, ""));
}

export function markdown(text: string): string {
  const out: string[] = [];
  let list: "ul" | "ol" | null = null;
  let para: string[] = [];
  const flush = () => {
    if (para.length) out.push(`<p>${para.map(inline).join("<br>")}</p>`);
    para = [];
  };
  const close = () => {
    if (list) out.push(`</${list}>`);
    list = null;
  };
  for (const raw of text.split(/\r?\n/)) {
    const line = raw.trimEnd();
    const h = /^(#{1,4})\s+(.*)$/.exec(line);
    const ul = /^\s*[-*]\s+(.*)$/.exec(line);
    const ol = /^\s*\d+[.)]\s+(.*)$/.exec(line);
    if (!line.trim()) {
      flush();
      close();
    } else if (h) {
      flush();
      close();
      const n = Math.min(h[1].length + 2, 6);
      out.push(`<h${n}>${inline(h[2])}</h${n}>`);
    } else if (ul || ol) {
      flush();
      const kind = ul ? "ul" : "ol";
      if (list !== kind) {
        close();
        out.push(`<${kind}>`);
        list = kind;
      }
      out.push(`<li>${inline((ul ?? ol)![1])}</li>`);
    } else {
      close();
      para.push(line);
    }
  }
  flush();
  close();
  return out.join("\n");
}
