import { saveExportedBinary, saveExportedText } from "../api/tauriBridge";

const LIGHT_FALLBACK_VARS: Record<string, string> = {
  "--bg-chrome": "#f1f5f9",
  "--bg-panel": "#f8fafc",
  "--bg-header": "#e2e8f0",
  "--bg-paper": "#ffffff",
  "--bg-hover": "#e2e8f0",
  "--bg-selected": "#dbeafe",
  "--bg-input": "#ffffff",
  "--border": "#cbd5e1",
  "--border-subtle": "#e2e8f0",
  "--text-main": "#0f172a",
  "--text-secondary": "#334155",
  "--text-muted": "#64748b",
  "--accent": "#1d4ed8",
  "--accent-hover": "#1e40af",
  "--hot": "#dc2626",
  "--hot-soft": "#fef2f2",
  "--cold": "#2563eb",
  "--cold-soft": "#eff6ff",
  "--recovery": "#059669",
  "--recovery-soft": "#ecfdf5",
  "--pinch": "#d97706",
  "--pinch-soft": "#fef3c7",
  "--util-pinch": "#7c3aed",
  "--danger": "#b91c1c",
  "--grid-major": "#e2e8f0",
  "--grid-minor": "#f1f5f9",
  "--axis": "#334155",
};

const COLOR_ATTRS = [
  "fill",
  "stroke",
  "color",
  "stop-color",
  "flood-color",
  "lighting-color",
];

export interface SvgLegendItem {
  name: string;
  color: string;
  dashed?: boolean;
}

export interface SvgExportOptions {
  /** Optional title rendered in a clean top header banner inside the exported image. */
  headerTitle?: string;
  /** Optional subtitle rendered under headerTitle. */
  headerSubtitle?: string;
  /** Optional legend items rendered in a clean footer strip inside the exported image. */
  legendItems?: SvgLegendItem[];
  /** Force clean white Engineering Paper palette even if app is currently in dark theme. */
  forceLightPaper?: boolean;
  /** Pixel density multiplier for PNG export (default 3 = razor-sharp 300+ DPI). */
  pngScale?: number;
}

function collectThemeVars(forceLightPaper: boolean): Record<string, string> {
  if (forceLightPaper) {
    return { ...LIGHT_FALLBACK_VARS };
  }
  const resolved: Record<string, string> = { ...LIGHT_FALLBACK_VARS };
  if (typeof window !== "undefined" && typeof document !== "undefined") {
    const cs = window.getComputedStyle(document.documentElement);
    for (const key of Object.keys(LIGHT_FALLBACK_VARS)) {
      const val = cs.getPropertyValue(key).trim();
      if (val) {
        resolved[key] = val;
      }
    }
  }
  return resolved;
}

/** Splits `#rrggbbaa` or `rgba(r, g, b, a)` into SVG 1.1-safe `{ hex, alpha }` so Word/Inkscape/Photos render transparency reliably. */
function splitColorAlpha(raw: string): { color: string; alpha: number | null } {
  const trimmed = raw.trim();
  const hex8 = /^#([0-9a-fA-F]{6})([0-9a-fA-F]{2})$/.exec(trimmed);
  if (hex8) {
    const a = Number((parseInt(hex8[2], 16) / 255).toFixed(3));
    return { color: `#${hex8[1]}`, alpha: a };
  }
  const rgba = /^rgba\(\s*(\d+(?:\.\d+)?)\s*,\s*(\d+(?:\.\d+)?)\s*,\s*(\d+(?:\.\d+)?)\s*,\s*(\d+(?:\.\d+)?)\s*\)$/i.exec(
    trimmed
  );
  if (rgba) {
    const toHex = (s: string) =>
      Math.max(0, Math.min(255, Math.round(Number(s))))
        .toString(16)
        .padStart(2, "0");
    return {
      color: `#${toHex(rgba[1])}${toHex(rgba[2])}${toHex(rgba[3])}`,
      alpha: Number(Number(rgba[4]).toFixed(3)),
    };
  }
  return { color: trimmed, alpha: null };
}

function resolveCssVars(value: string, vars: Record<string, string>): string {
  if (!value.includes("var(")) {
    return value;
  }
  return value.replace(
    /var\(\s*(--[a-zA-Z0-9_-]+)\s*(?:,\s*([^)]+))?\)/g,
    (_match, varName: string, fallback?: string) => {
      const v = vars[varName];
      if (v) return v;
      if (fallback) return fallback.trim();
      return "#334155";
    }
  );
}

function parseViewBox(svg: SVGSVGElement): { x: number; y: number; w: number; h: number } {
  const vb = svg.getAttribute("viewBox");
  if (vb) {
    const parts = vb
      .trim()
      .split(/[\s,]+/)
      .map(Number);
    if (parts.length === 4 && parts.every((n) => Number.isFinite(n)) && parts[2] > 0 && parts[3] > 0) {
      return { x: parts[0], y: parts[1], w: parts[2], h: parts[3] };
    }
  }
  const wAttr = Number(svg.getAttribute("width"));
  const hAttr = Number(svg.getAttribute("height"));
  if (Number.isFinite(wAttr) && wAttr > 0 && Number.isFinite(hAttr) && hAttr > 0) {
    return { x: 0, y: 0, w: wAttr, h: hAttr };
  }
  const rect = svg.getBoundingClientRect();
  return {
    x: 0,
    y: 0,
    w: Math.max(400, Math.round(rect.width) || 960),
    h: Math.max(300, Math.round(rect.height) || 540),
  };
}

/**
 * Produces a 100% self-contained, standalone SVG XML document with:
 * - all CSS custom properties (`var(--...)`) resolved to literal hex/rgba colors,
 * - explicit solid paper background,
 * - embedded sans-serif & monospace font styles,
 * - optional publication header title & subtitle,
 * - UI-only selection highlights, hover crosshairs, and invisible hit-targets stripped.
 */
export function buildStandaloneSvg(
  svgEl: SVGSVGElement,
  options: SvgExportOptions = {}
): { svgText: string; width: number; height: number } {
  const SVG_NS = "http://www.w3.org/2000/svg";
  const vars = collectThemeVars(Boolean(options.forceLightPaper));
  const vb = parseViewBox(svgEl);

  const hasTitle = Boolean(options.headerTitle?.trim());
  const hasSubtitle = Boolean(options.headerSubtitle?.trim());
  const legendItems = options.legendItems ?? [];
  const headerH = hasTitle ? (hasSubtitle ? 48 : 32) : 0;
  const footerH = legendItems.length > 0 ? 28 : 0;
  const totalW = Math.ceil(vb.w);
  const totalH = Math.ceil(vb.h + headerH + footerH);

  const clone = svgEl.cloneNode(true) as SVGSVGElement;

  // Strip UI-only overlays (selection strips, hover crosshairs) & invisible click hitboxes
  const toRemove: Element[] = [];
  clone.querySelectorAll("[data-export-ignore='true']").forEach((el) => toRemove.push(el));
  clone.querySelectorAll("line, rect, circle, path").forEach((el) => {
    const st = el.getAttribute("stroke");
    const fl = el.getAttribute("fill");
    if (st === "transparent" && (!fl || fl === "none" || fl === "transparent")) {
      toRemove.push(el);
    }
  });
  toRemove.forEach((el) => el.remove());

  // Resolve all CSS variables on every node in the cloned SVG
  const allNodes: Element[] = [clone, ...Array.from(clone.querySelectorAll("*"))];
  for (const el of allNodes) {
    for (const attr of COLOR_ATTRS) {
      const val = el.getAttribute(attr);
      if (val !== null) {
        const resolved = resolveCssVars(val, vars);
        const { color, alpha } = splitColorAlpha(resolved);
        el.setAttribute(attr, color);
        if (alpha !== null && (attr === "fill" || attr === "stroke")) {
          const opAttr = attr === "fill" ? "fill-opacity" : "stroke-opacity";
          const existingOp = Number(el.getAttribute(opAttr));
          const merged = Number.isFinite(existingOp) && existingOp > 0 ? existingOp * alpha : alpha;
          el.setAttribute(opAttr, Number(merged.toFixed(3)).toString());
        }
      }
    }
    const inlineStyle = el.getAttribute("style");
    if (inlineStyle !== null) {
      el.setAttribute("style", resolveCssVars(inlineStyle, vars));
    }
    // Keep only `.num` class for monospace styling; strip Tailwind utility classes
    const cls = el.getAttribute("class");
    if (cls !== null) {
      if (/\bnum\b/.test(cls)) {
        el.setAttribute("class", "num");
      } else {
        el.removeAttribute("class");
      }
    }
  }

  // Configure root <svg>
  clone.setAttribute("xmlns", SVG_NS);
  clone.setAttribute("xmlns:xlink", "http://www.w3.org/1999/xlink");
  clone.setAttribute("width", String(totalW));
  clone.setAttribute("height", String(totalH));
  clone.setAttribute("viewBox", `${vb.x} ${vb.y} ${totalW} ${totalH}`);
  clone.removeAttribute("style");

  // Extract <defs> (if any) and wrap diagram content so we can place background + optional header cleanly
  const defsEl = clone.querySelector("defs");
  const contentChildren = Array.from(clone.childNodes).filter((n) => n !== defsEl);

  const styleEl = document.createElementNS(SVG_NS, "style");
  styleEl.textContent = [
    `text, tspan { font-family: "Segoe UI", Inter, -apple-system, Arial, Helvetica, sans-serif; }`,
    `.num { font-family: "Cascadia Mono", "JetBrains Mono", Consolas, "Courier New", monospace; font-variant-numeric: tabular-nums; }`,
  ].join("\n");

  const bgRect = document.createElementNS(SVG_NS, "rect");
  bgRect.setAttribute("x", String(vb.x));
  bgRect.setAttribute("y", String(vb.y));
  bgRect.setAttribute("width", String(totalW));
  bgRect.setAttribute("height", String(totalH));
  bgRect.setAttribute("fill", vars["--bg-paper"]);

  // Clear root and re-assemble cleanly
  while (clone.firstChild) {
    clone.removeChild(clone.firstChild);
  }
  clone.appendChild(styleEl);
  if (defsEl) {
    clone.appendChild(defsEl);
  }
  clone.appendChild(bgRect);

  if (headerH > 0) {
    const headerGroup = document.createElementNS(SVG_NS, "g");

    const hdrBg = document.createElementNS(SVG_NS, "rect");
    hdrBg.setAttribute("x", String(vb.x));
    hdrBg.setAttribute("y", String(vb.y));
    hdrBg.setAttribute("width", String(totalW));
    hdrBg.setAttribute("height", String(headerH));
    hdrBg.setAttribute("fill", vars["--bg-panel"]);
    headerGroup.appendChild(hdrBg);

    const hdrLine = document.createElementNS(SVG_NS, "line");
    hdrLine.setAttribute("x1", String(vb.x));
    hdrLine.setAttribute("y1", String(vb.y + headerH));
    hdrLine.setAttribute("x2", String(vb.x + totalW));
    hdrLine.setAttribute("y2", String(vb.y + headerH));
    hdrLine.setAttribute("stroke", vars["--border"]);
    hdrLine.setAttribute("stroke-width", "1");
    headerGroup.appendChild(hdrLine);

    const t1 = document.createElementNS(SVG_NS, "text");
    t1.setAttribute("x", String(vb.x + 16));
    t1.setAttribute("y", String(vb.y + (hasSubtitle ? 20 : 21)));
    t1.setAttribute("font-size", "13.5");
    t1.setAttribute("font-weight", "700");
    t1.setAttribute("fill", vars["--text-main"]);
    t1.textContent = options.headerTitle ?? "";
    headerGroup.appendChild(t1);

    if (hasSubtitle) {
      const t2 = document.createElementNS(SVG_NS, "text");
      t2.setAttribute("x", String(vb.x + 16));
      t2.setAttribute("y", String(vb.y + 37));
      t2.setAttribute("font-size", "10.5");
      t2.setAttribute("fill", vars["--text-muted"]);
      t2.textContent = options.headerSubtitle ?? "";
      headerGroup.appendChild(t2);
    }

    clone.appendChild(headerGroup);
  }

  const bodyGroup = document.createElementNS(SVG_NS, "g");
  if (headerH > 0) {
    bodyGroup.setAttribute("transform", `translate(0, ${headerH})`);
  }
  for (const child of contentChildren) {
    bodyGroup.appendChild(child);
  }
  clone.appendChild(bodyGroup);

  if (footerH > 0) {
    const fy = vb.y + headerH + vb.h;
    const footerGroup = document.createElementNS(SVG_NS, "g");

    const fBg = document.createElementNS(SVG_NS, "rect");
    fBg.setAttribute("x", String(vb.x));
    fBg.setAttribute("y", String(fy));
    fBg.setAttribute("width", String(totalW));
    fBg.setAttribute("height", String(footerH));
    fBg.setAttribute("fill", vars["--bg-panel"]);
    footerGroup.appendChild(fBg);

    const fLine = document.createElementNS(SVG_NS, "line");
    fLine.setAttribute("x1", String(vb.x));
    fLine.setAttribute("y1", String(fy));
    fLine.setAttribute("x2", String(vb.x + totalW));
    fLine.setAttribute("y2", String(fy));
    fLine.setAttribute("stroke", vars["--border-subtle"]);
    fLine.setAttribute("stroke-width", "1");
    footerGroup.appendChild(fLine);

    let cursorX = vb.x + 16;
    const cy = fy + 15;
    for (const item of legendItems) {
      const col = resolveCssVars(item.color, vars);
      const swatch = document.createElementNS(SVG_NS, "line");
      swatch.setAttribute("x1", String(cursorX));
      swatch.setAttribute("y1", String(cy));
      swatch.setAttribute("x2", String(cursorX + 16));
      swatch.setAttribute("y2", String(cy));
      swatch.setAttribute("stroke", col);
      swatch.setAttribute("stroke-width", "2.2");
      if (item.dashed) {
        swatch.setAttribute("stroke-dasharray", "4 2");
      }
      footerGroup.appendChild(swatch);

      const lbl = document.createElementNS(SVG_NS, "text");
      lbl.setAttribute("x", String(cursorX + 21));
      lbl.setAttribute("y", String(cy + 3.5));
      lbl.setAttribute("font-size", "10.5");
      lbl.setAttribute("fill", vars["--text-secondary"]);
      lbl.textContent = item.name;
      footerGroup.appendChild(lbl);

      cursorX += 34 + item.name.length * 6.4;
      if (cursorX > vb.x + totalW - 60) break;
    }

    clone.appendChild(footerGroup);
  }

  const rawXml = new XMLSerializer().serializeToString(clone);
  const svgText = `<?xml version="1.0" encoding="UTF-8"?>\n${rawXml}`;
  return { svgText, width: totalW, height: totalH };
}

/** Saves a clean standalone `.svg` file with all colors and fonts embedded. */
export async function exportSvgToFile(
  svgEl: SVGSVGElement,
  defaultFileName: string,
  options: SvgExportOptions = {}
): Promise<boolean> {
  const { svgText } = buildStandaloneSvg(svgEl, options);
  const name = defaultFileName.endsWith(".svg") ? defaultFileName : `${defaultFileName}.svg`;
  return saveExportedText(name, "Векторная графика SVG (*.svg)", "svg", svgText);
}

/** Renders the standalone resolved SVG to a high-DPI raster PNG (default 3×) and saves it. */
export async function exportSvgToPngFile(
  svgEl: SVGSVGElement,
  defaultFileName: string,
  options: SvgExportOptions = {}
): Promise<boolean> {
  const scale = options.pngScale ?? 3;
  const { svgText, width, height } = buildStandaloneSvg(svgEl, options);

  const svgBlob = new Blob([svgText], { type: "image/svg+xml;charset=utf-8" });
  const url = URL.createObjectURL(svgBlob);

  try {
    const img = await new Promise<HTMLImageElement>((resolve, reject) => {
      const image = new Image();
      image.onload = () => resolve(image);
      image.onerror = () => reject(new Error("Не удалось растеризовать SVG в PNG"));
      image.src = url;
    });

    const canvas = document.createElement("canvas");
    canvas.width = Math.round(width * scale);
    canvas.height = Math.round(height * scale);
    const ctx = canvas.getContext("2d");
    if (!ctx) throw new Error("Canvas 2D контекст недоступен");

    ctx.scale(scale, scale);
    ctx.drawImage(img, 0, 0, width, height);

    const pngBlob = await new Promise<Blob>((resolve, reject) => {
      canvas.toBlob(
        (b) => (b ? resolve(b) : reject(new Error("Ошибка кодирования PNG"))),
        "image/png"
      );
    });
    const bytes = new Uint8Array(await pngBlob.arrayBuffer());
    const base = defaultFileName.replace(/\.(svg|png)$/i, "");
    return await saveExportedBinary(`${base}.png`, "Изображение PNG (*.png)", "png", "image/png", bytes);
  } finally {
    URL.revokeObjectURL(url);
  }
}
