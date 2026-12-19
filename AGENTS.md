# Hitori — Workspace Agent Rules

These rules apply automatically to all AI agents working inside the **Hitori** repository (`c:\Users\Stefan\Desktop\Projects\hinttoR`).

## 1. Architecture & Single Source of Truth
- **Core (`crates/hint-core`)**: 100% pure Rust thermodynamics, economics, HEN solver, splits, loops, exergy, retrofit, and `.int` v22 binary I/O. Never duplicate formulas or validation in `ui/`.
- **AI & MCP (`crates/hint-ai`, `crates/hint-mcp`)**: Native WinHTTP (zero external HTTP/TLS crate bloat) + 15/20 `ToolRunner` tools running on cloned `WorkspaceDocument`.
- **Desktop Host (`src-tauri/`)**: Tauri v2 with 38 typed IPC commands (`10` async via `spawn_blocking`).
- **Frontend (`ui/`)**: React 19 + TypeScript (strict) + Vite 6 + Tailwind CSS v4 + `lucide-react`. Keep `ui/src/types/hint.ts` and `ui/src/api/tauriBridge.ts` strictly aligned with Rust IPC.
- **Reference Docs**: Read [docs/MASTER_PROJECT_DOC.md](docs/MASTER_PROJECT_DOC.md), [docs/UI_UX_SPEC.md](docs/UI_UX_SPEC.md), [DESIGN.md](DESIGN.md), and [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) before major changes.

## 2. Non-Negotiable UI / UX Invariants
When modifying `ui/`, preserve every verified user feature:
1. **100% Russian UI & Diagnostics**: All labels, tooltips, modals, and `formatIssueCode()` diagnostics stay in natural Russian.
2. **Dual Themes & Print**: Preserve both `Engineering Paper` (light default) and `Graphite Dark` themes in `ui/src/index.css`, plus `@media print` and standalone SVG / PNG 3× export (`ui/src/utils/svgExport.ts`).
3. **RU + EN Hotkeys**: Bind keyboard shortcuts via physical key codes (`e.code`), never layout-dependent `e.key` letters.
4. **Grid Diagram Direct Manipulation**: Keep independent hot/cold HX node dragging (tilted connector + `±5 px` vertical snap), 4-segment interval splits, `Shift+Click` loop/path selection, and right-click context menus.
5. **Safe Modal Dismissal**: Backdrop click closes a modal only when `mousedown` and `click` both occur on the backdrop (never while selecting text inside inputs).
6. **Performance & Bundle Discipline**: Do not add heavy UI frameworks (MUI/AntD/etc.). Preserve Vite `manualChunks` and `React.lazy` code-splitting (`0` Vite chunk warnings).

## 3. UI Design & Audit Tooling (Free Stack)
- Follow [DESIGN.md](DESIGN.md) and activate the local workspace skill `.agents/skills/hitori-ui-design/SKILL.md` for any UI redesign or polish task.
- Prefer already-installed free tools: **Google Stitch** (`code-to-design`, `design-critique`, `explore-designs`, `design-to-code`), **Modern Web Guidance**, and **Chrome DevTools** (`a11y-debugging`, `inspect-in-devtools`) against Vite dev server (`pnpm --dir ui dev`).

## 4. Verification & Git Safety
- Before committing UI changes: run `pnpm --dir ui typecheck` and `pnpm --dir ui build` (`0` errors, `0` Vite warnings).
- Before committing Rust changes: run `cargo test --offline --workspace` and `cargo clippy --offline --workspace --tests -- -D warnings`.
- Never push features directly to `main`; branch from `dev` (`feat/ui-...`, `feat/core-...`, `fix/...`, `docs/...`) per [docs/GIT_WORKFLOW.md](docs/GIT_WORKFLOW.md).
- Never commit `*.exe`, `*.int`, `Hint/`, `*.pdf`, `*.doc`, `*.mp4`, or `.env`.
