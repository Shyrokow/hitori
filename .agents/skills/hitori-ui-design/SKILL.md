---
name: hitori-ui-design
description: >-
  Guides UI/UX redesign, visual polish, Tailwind CSS v4 styling, and Tauri v2
  desktop ergonomics for the Hitori Pinch Analysis CAD Workbench using 100% free
  tools (DESIGN.md, Google Stitch, Chrome DevTools, Modern Web Guidance). Use
  whenever redesigning, restyling, improving layout/density/accessibility, or
  polishing React/Tailwind/SVG components inside ui/.
---

# Hitori UI/UX & Tauri v2 CAD Design Skill

Use this skill to modernize and polish `ui/` into a crisp, high-craft desktop engineering workstation while keeping bundle size tiny, performance instantaneous, and zero paid tools required.

## 1. Grounding (Always Read First)

1. Read [DESIGN.md](../../../DESIGN.md) for the exact Hitori color tokens, thermodynamic semantics, typography, density rules, and anti-patterns.
2. Read [docs/UI_UX_SPEC.md](../../../docs/UI_UX_SPEC.md) for full panel/modal inventory and functional expectations.
3. Inspect [ui/src/index.css](../../../ui/src/index.css) before introducing any new CSS variables or utility patterns.

## 2. Free Visual Design & Audit Workflow

Combine only free, already-installed Antigravity tools:

1. **Optional Visual Exploration in Google Stitch (Free, already connected):**
   - Ground Stitch in [DESIGN.md](../../../DESIGN.md) first (`design-md` skill).
   - Capture the running Vite UI (`code-to-design`) or explore 2–4 layout alternatives side-by-side (`explore-designs`) or request a UX/contrast critique (`design-critique`).
   - Port only the approved design refinements into existing React components (`design-to-code` mindset — preserve all IPC wiring and state hooks, never replace components with static mockups).
2. **Optional Pattern Lookup (Free tier only):**
   - If checking how real pro desktop/IDE tools handle toolbars, inspectors, or split panes, you may inspect reference patterns via `mobbin` (`search` / `redesign-screen`) — never require a paid plan; proceed directly with `DESIGN.md` + Stitch if any quota limit is hit.
3. **Modern Web & Tailwind CSS v4 Craft:**
   - Apply the `modern-web-guidance` skill for clean modern CSS in WebView2 (Chromium engine).
   - Use Tailwind CSS v4 (`@import "tailwindcss";` + CSS custom properties / `@theme` / OKLCH refinements if appropriate) while keeping all `--bg-*`, `--text-*`, `--border*`, `--hot`, `--cold`, `--recovery`, `--pinch`, `--util-pinch`, `--danger` tokens working seamlessly across both `[data-theme="light"]` and `[data-theme="dark"]`.
   - Maintain clear visual hierarchy: crisp 1px borders, subtle hover/active/focus-visible states, consistent icon sizing (`lucide-react` `13–16px`), aligned `.num` tabular numerals, and balanced whitespace without sacrificing CAD density.
4. **Tauri v2 Desktop Ergonomics (Windows WebView2):**
   - Keep `100vw × 100vh` locked viewport with zero outer scrollbars.
   - Keep `user-select: none` on chrome/toolbars/SVG canvas and `user-select: text` on inputs, diagnostic details, and AI answers.
   - Ensure keyboard navigation works smoothly: visible `:focus-visible` outlines, `Escape` closes popovers/modals, all shortcuts use physical `e.code` (RU + EN layouts).
   - Protect modal backdrops: only close when both `onMouseDown` and `onClick` target the backdrop directly.
   - Never break `@media print` or standalone SVG / PNG 3× export (`ui/src/utils/svgExport.ts`).
5. **Live Accessibility & Visual Audit via Chrome DevTools (Free):**
   - Run Vite (`pnpm --dir ui dev`) and inspect real contrast ratios, focus order, overflow clipping, and dark/light parity using `chrome-devtools` / `a11y-debugging` when doing major layout overhauls.

## 3. Guardrails for Safe Refactoring

- **Scope:** Limit edits to `ui/` unless the user explicitly approves Rust/IPC changes.
- **No Bloat:** Do not add heavy component libraries (MUI, AntD, etc.). Keep `React.lazy` and `ui/vite.config.ts` `manualChunks` intact so `index.js` stays compact (`< 220 kB`, `0` Vite warnings).
- **Preserve Complex SVG Interactions:** When styling `GridDiagramCanvas.tsx` or `EngineeringCharts.tsx`, never break pointer hit-targets for independent hot/cold HX node dragging, vertical snap (`±5 px`), `Shift+Click` loop selection, right-click menus, or Split View hover highlighting.

## 4. Mandatory Verification Checklist

Run after every UI change before declaring done:

```powershell
pnpm --dir ui typecheck
pnpm --dir ui build
```

Verify:
- `0` TypeScript errors (`tsc --noEmit`).
- `0` Vite build errors and `0` chunk-size warnings.
- Both Light (`Engineering Paper`) and Dark (`Graphite Dark`) themes remain clean and readable.
- To test the standalone desktop binary in Windows:

```powershell
cargo build --offline --release -p hitori-app --features custom-protocol
Copy-Item target\release\hitori-app.exe .\Hitori.exe -Force
```
