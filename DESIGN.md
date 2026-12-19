# Hitori — Design System (`DESIGN.md`)

> **Product:** **Hitori** — Engineering CAD Desktop Workstation for Pinch Analysis & Heat Exchanger Network (HEN) Synthesis (`Tauri v2` + `React 19` + `TypeScript` + `Tailwind CSS v4`).
> **Design Philosophy:** *Canvas-First Studio × Luminous Technical Paper* — high-density, low-fatigue scientific CAD workstation combining classic process engineering clarity (HINT 2.2, Aspen Energy Analyzer) with modern desktop studio ergonomics (Linear, Figma, Vercel). **Never** a generic neon consumer SaaS dashboard.

---

## 1. Visual Direction & Layout Principles (Modern Studio Shell)

* **Maximized Full-Viewport Desktop Shell (`100vw × 100vh`, `"maximized": true`, `overflow: hidden`):** Zero outer page scrolling. Standard Windows title bar and taskbar are preserved while giving maximum screen area to engineering work.
* **Solo Launch Screen (`isLaunchScreen`):** On startup with `0` streams, renders **only** a centered Launch Card over `.canvas-paper-grid` (Hitori logo, `ΔT_min` summary, theme toggle, `+ Добавить поток…`, `Мастер проекта…`, `Открыть .hitori / .int`, `Демо-проект`, `Недавние файлы`, and `Открыть рабочую станцию →`). Automatically transitions into the full workbench as soon as streams exist, a project/demo is loaded, a draft is restored, or `Ctrl+I` is pressed.
* **Spatial Hierarchy (Workbench Mode):**
  1. **Unified `44 px` Studio Header (`.studio-header`):** Single non-overflowing top bar (verified down to `1280×800`) replacing legacy multi-row chrome:
     - *Left:* Logo + 2-column categorized `Меню ▾` popover + Save (with dirty indicator) / `Undo` / `Redo` + project title + active Integrity Area badge.
     - *Center:* Segmented view switcher (`Сетка ТО`, `СК`, `БСК`, `Каскад`, `DFP`) + `Ещё ▾` overflow menu (`Супертаргетинг`, `Эксергия`, `Реконструкция`, `Чувствительность`, `More Plots`).
     - *Right:* Compact `ΔT_min` pill (`Опт.`) + `Мастера ▾` menu + `Сплит` toggle + Light/Dark theme toggle + subtle gradient `Hitori AI` pill button (`Ctrl+I`).
  2. **Single-Source Slim KPI Strip (`32 px`):** Above the central canvas whenever `streams.length > 0` (`Пинч`, `Q_H,min`, `Q_C,min`, `A_min 1–1/1–2`, `N_min / Секции`, `TAC`, optional `ΔTAC` baseline delta, RPA/cross-pinch status). Never duplicate KPI blocks in `ProjectExplorer`.
  3. **Left Dock (`ProjectExplorer`, `212 px` / collapses to `34 px` vertical rail):** Project tree + 2×2 `Модули` quick grid (`PDM`, `Цены / Ланг`, `Зоны`, `Отчёт`) + `+ Поток` / `+ Утилита` footer.
  4. **Center Multi-Tab Canvas (with Split View):** `GridDiagramCanvas` with centered floating translucent `.floating-dock` toolbar over `.canvas-paper-grid` + 8 engineering charts (`ScientificChart` / `EngineeringCharts`). When `Split View` is active, a `30 px` secondary view bar appears above the right split pane.
  5. **Contextual Right Edge Rail (`36 px` collapsed by default → `336 px` open, draggable `280–620 px`):** Collapsed rail exposes expand button, gradient `Hitori AI` sparkle trigger, and vertical `Инспектор · Свойства` trigger. Auto-opens on `"inspector"` whenever any stream, exchanger, or utility is selected (`handleSelectEntity`).
  6. **Bottom Dock (`196 px` default, single-row `36 px` non-wrapping pill tabs, collapses to `Таблицы ▲` in `26 px` Status Bar):** 7 tabs (`Потоки`, `ТО`, `Утилиты`, `Диагностика`, `RPA`, `Петли / NAM`, `Сравнение`).
* **Surface Elevation Model:** Crisp `1px` borders (`--border`, `--border-subtle`) and subtle tonal stepping (`--bg-chrome` → `--bg-panel` → `--bg-paper`) with soft shadows reserved strictly for floating canvas docks (`--shadow-float`), popovers (`--shadow-popover`), and `rounded-xl` modals.

---

## 2. Color Tokens (Exact Source: `ui/src/index.css`)

Both themes are mandatory. **Light (`Engineering Paper`)** is the default because clean white technical surfaces maximize readability for thin lines, temperature labels, and exported vector figures.

### 2.1. Surfaces, Chrome & Studio Gradients

| Role | CSS Variable | Light (`Engineering Paper`) | Dark (`Graphite Dark`) | Usage |
| :--- | :--- | :--- | :--- | :--- |
| App Chrome | `--bg-chrome` | `#f4f6fb` | `#0b1120` | Outer shell, split dividers |
| Dock Panel | `--bg-panel` | `#f8fafd` | `#10182b` | Left/Right/Bottom dock backgrounds |
| Section / Table Header | `--bg-header` | `#eef2f8` | `#162036` | Sticky table headers, panel strips |
| Engineering Canvas / Paper | `--bg-paper` | `#ffffff` | `#0c1322` | Grid Diagram, plots, active tabs, cards |
| Hover Surface | `--bg-hover` | `#edf1f7` | `#1c2842` | Interactive row/button hover |
| Selected Surface | `--bg-selected` | `#e0ecff` | `rgba(59, 130, 246, 0.22)` | Selected row, active toggle button |
| Input Field | `--bg-input` | `#ffffff` | `#0b1120` | Text/number fields & selects |
| Primary Border | `--border` | `#d5dde8` | `#28354e` | Panel edges, buttons, inputs |
| Subtle Grid / Divider | `--border-subtle` | `#e6ecf4` | `#1b263d` | Table cell dividers, card borders |
| Primary Text | `--text-main` | `#0f172a` | `#f1f5f9` | Titles, data values, stream labels |
| Secondary Text | `--text-secondary` | `#334155` | `#cbd5e1` | Table headers, labels, metadata |
| Muted Text | `--text-muted` | `#64748b` | `#94a3b8` | Units, hints, secondary annotations |
| Primary Interactive Accent | `--accent` / `--accent-hover` | `#1d4ed8` / `#1e40af` | `#3b82f6` / `#60a5fa` | Primary CTA, focus ring, active pill |
| Soft Accent Tint | `--accent-soft` | `rgba(37, 99, 235, 0.1)` | `rgba(59, 130, 246, 0.18)` | Active badges, subtle selection pills |
| Studio Header Gradient | `--bg-header-grad` | `#ffffff → #f8faff → #eef2ff → #f0f9ff` | `#0c1322 → #10182c → #171e3a → #0f1d32` | `44 px` unified header & modal headers |
| AI Accent Gradient | `--bg-ai-grad` / `--bg-ai-grad-hover` | `#1d4ed8 → #4338ca → #0284c7` | `#2563eb → #4f46e5 → #0284c7` | `Hitori AI` pill button & icon badge |
| AI Subtle Surface & Glow | `--bg-ai-subtle` / `--bg-hero-glow` | low-opacity indigo/sky wash | low-opacity indigo/sky wash | AI panel header, launch card highlight |
| Floating Dock / Segmented | `--bg-float` / `--bg-segmented` | `rgba(255,255,255,0.93)` / `rgba(226,232,240,0.62)` | `rgba(16,24,43,0.92)` / `rgba(30,41,59,0.72)` | `.floating-dock` & segmented switchers |
| Canvas Dot Grid | `--dot-grid` | `#e2e8f0` | `#1c2740` | `.canvas-paper-grid` subtle engineering dots |

### 2.2. Thermodynamic Semantic Colors (STRICT — Do Not Repurpose)

In chemical engineering & pinch analysis, colors carry **physical meaning**. Never use red/blue/green/amber arbitrarily for decoration:

| Meaning | CSS Variable | Light | Dark | Where Used |
| :--- | :--- | :--- | :--- | :--- |
| **Hot Stream / Hot Utility / Hot CC** | `--hot` / `--hot-soft` | `#dc2626` / `#fef2f2` | `#f87171` / `rgba(239,68,68,0.14)` | Hot arrows (L→R), heaters, Hot Composite Curve |
| **Cold Stream / Cold Utility / Cold CC** | `--cold` / `--cold-soft` | `#2563eb` / `#eff6ff` | `#60a5fa` / `rgba(59,130,246,0.14)` | Cold arrows (R→L), coolers, Cold Composite Curve |
| **Heat Recovery / GCC Pockets / Feasible** | `--recovery` / `--recovery-soft` | `#059669` / `#ecfdf5` | `#34d399` / `rgba(16,185,129,0.14)` | Recovery overlap, GCC pockets, valid PDM pairs, positive `ΔTAC` savings |
| **Process Pinch / Warnings** | `--pinch` / `--pinch-soft` | `#d97706` / `rgba(245,158,11,0.14)` | `#fbbf24` / `rgba(251,191,36,0.14)` | Vertical pinch dashed line (`6 4`), pinch band, cross-pinch warnings |
| **Utility Pinch** | `--util-pinch` | `#7c3aed` | `#a78bfa` | Utility pinch dash-dot line (`8 3 2 3`) |
| **Blocking Error (2nd Law / Overlap)** | `--danger` | `#b91c1c` | `#ef4444` | Temperature crossover, range errors, destructive buttons |
| **Chart Grid & Axes** | `--grid-major` / `--grid-minor` / `--axis` | `#e2e8f0` / `#f1f5f9` / `#334155` | `#1e293b` / `#141e33` / `#94a3b8` | Scientific plots and SVG exports |

---

## 3. Typography & Numeric Formatting

* **UI Sans:** `Inter, "Segoe UI", -apple-system, BlinkMacSystemFont, Roboto, sans-serif`, base size `12px`, line-height `1.35`.
* **Engineering Monospace (`.num`):** `"JetBrains Mono", "Cascadia Mono", Consolas, ui-monospace, monospace` with `font-variant-numeric: tabular-nums`.
* **Rules:**
  * Every temperature, duty (`кВт`), heat capacity flowrate (`CP`), area (`м²`), cost (`$`, `$/год`), ΔT, and coordinate **must** use `.num` (tabular numerals) and right-alignment in tables.
  * Keep labels concise in Russian (`ru-RU`); avoid wrapping table headers, bottom-dock tabs (`whitespace-nowrap shrink-0`), or button captions.
  * `user-select: none` on window chrome, buttons, and SVG canvas; `user-select: text` on inputs, tables/selectable inspection text, and AI responses.

---

## 4. Component, Tailwind v4 Cascade & Density Standards

* **Critical Tailwind CSS v4 Cascade Rule (`ui/src/index.css`):**
  * **ALWAYS** wrap custom component classes (`.cad-btn`, `.cad-btn-ghost`, `.cad-input`, `.cad-table`, `.ai-pill-btn`, `.floating-dock`, `.studio-header`, `.studio-popover`, `.canvas-paper-grid`) inside **`@layer components { ... }`**. Unlayered CSS overrides Tailwind v4 `@layer utilities` (`px-0`, `w-6`, `w-7`) and can squash SVG icons inside square icon-only buttons!
  * Keep `.cad-btn svg, .cad-btn-ghost svg { flex-shrink: 0; }`.
  * When using Tailwind `border` / `border-*` in dark-themed surfaces, explicitly set `borderColor: "var(--border)"` or `"var(--border-subtle)"` (Tailwind v4 defaults border color to `currentColor` when omitted).
* **Radii:** Compact CAD radii — `5px`–`6px` for inputs/buttons/tabs, `10px`–`12px` (`rounded-xl`) for floating docks, popovers, chart cards, and modals.
* **Modals & Popovers:**
  * Unified `rounded-xl` shell with `.studio-header` title bar + close `×`, `bg-slate-950/40 backdrop-blur-[2px]` scrim, scrollable body, and right-aligned action footer.
  * **Mandatory Backdrop Rule:** Close on backdrop only when both `onMouseDown` and `onClick` target the backdrop element itself (prevents accidental close while dragging text selection inside an input).
* **Grid Diagram & Scientific Charts (SVG):**
  * Must look publication-ready on `#ffffff` background and survive standalone SVG + PNG 3× export (`ui/src/utils/svgExport.ts`) and `@media print`.
  * Maintain visual clarity for tilted HX connectors, branch split labels (`% | CP`), pinch dashed lines, and loop `±ΔQ` highlights.

---

## 5. Explicit Anti-Patterns (Avoid in All Redesigns)

* **No generic AI SaaS clutter:** Keep AI gradients strictly scoped to subtle studio accents (`--bg-ai-grad`, `--bg-ai-subtle`, `--bg-header-grad`) — never loud neon cards, giant hero banners, or oversized `p-6` padding that steals space from the Grid Diagram.
* **No decorative color collisions:** Never style ordinary buttons/charts in red or amber where engineers expect "Hot stream" or "Pinch warning".
* **No heavy component libraries:** Do not install MUI, Ant Design, Chakra, etc. Keep the frontend lean on Tailwind CSS v4 + `lucide-react` + custom SVG (`index.js` initial chunk stays `< 220 kB` via `React.lazy` and Vite `manualChunks`).
* **No logic duplication:** Never compute LMTD, PTA, cost, or feasibility inside React components — always call Rust (`ui/src/api/tauriBridge.ts`).
