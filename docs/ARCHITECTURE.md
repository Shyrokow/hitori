# Архитектура `Hitori` (`v0.5.1` — Engineering Workstation + AI + MCP)

> **Статус:** **актуально для релиза `v0.5.1`** (выполнены все фазы **A–E + D3–D4**, **44/44 теста PASS**, **0 предупреждений `clippy`**, **0 ошибок TypeScript**, **0 предупреждений Vite**, автономные бинарники **`Hitori.exe` `6.22 МБ`** и **`hitori-mcp.exe` `1.21 МБ`**). Верифицирована полным реверс-инжинирингом оригинала **HINT 2.2** в Ghidra 12.2 ([GHIDRA_RE_REPORT.md](GHIDRA_RE_REPORT.md)) и синтезом теории пинч-анализа ([THEORY_DIGEST.md](THEORY_DIGEST.md)). Единый обзор проекта см. в [MASTER_PROJECT_DOC.md](MASTER_PROJECT_DOC.md).
> **Принцип разделения:** расчётная термодинамика (`hint-core`), ИИ-движок (`hint-ai`), локальный MCP-сервер (`hint-mcp`), десктоп-хост (`src-tauri`) и графика/UI (`ui/`) строго разделены и опираются на единый источник истины.

---

## 1. Высокоуровневая архитектура системы

```mermaid
flowchart TB
    subgraph Frontend["UI Рабочей станции (ui/ — React 19 + TypeScript + Vite 6 Code-Splitting + Tailwind v4)"]
        Shell["Desktop Workbench Shell\nMenuBar · Toolbar · Resizable Docks · StatusBar · Recent Files"]
        Grid["Interactive Grid Diagram\nSVG · Direct Manipulation · Tilted HX Drag · 4-Seg Splits · Loops"]
        Charts["ScientificChart Engine (Lazy)\nCC · GCC · Cascade · DFP · SuperTarget · Exergy · Retrofit · More Plots"]
        Tables["Engineering Data Grids\nStreams · Exchangers · Utilities · Diagnostics · RPA · NAM · Baseline Compare"]
        AiUi["Hitori AI Drawer (Ctrl+I, Lazy)\nMulti-Provider · Ctrl+V Vision · Before/After Cards · MCP Config Tab"]
        Store["Workspace State + Undo/Redo (40 steps) + Autosave + External mtime Sync"]
    end

    subgraph Bridge["Tauri v2 Runtime (src-tauri/)"]
        IPC["38 Typed IPC Commands (10 Async spawn_blocking)\nProject · Targeting · HEN · Loops · Exergy · Retrofit · AI · MCP · Export"]
        FS["Native File I/O, Dialogs & OS File Associations (.int / .hitori)\n.int v22 · .hitori.json · .hint.json · .svg · .png · .dat · .html · .md · .csv"]
    end

    subgraph AI["ИИ-слой (crates/hint-ai + crates/hint-mcp)"]
        HintAi["hint-ai (Pure Rust + Native WinHTTP TLS 1.3)\nGemini /v1/interactions · OpenAI · OpenRouter · DeepSeek · Ollama\n15 Tools on Sandboxed Document Clone · KPI Diff"]
        HintMcp["hint-mcp (hitori-mcp.exe · 1.21 MB)\nJSON-RPC 2.0 over stdio · 20 Tools\nGemini CLI · Claude Desktop · Cursor · Antigravity"]
    end

    subgraph Core["Расчётное ядро (crates/hint-core — 100% pure Rust, 17 модулей)"]
        Model["model & document\nStreams (Linear/Latent/Non-Linear) · Utilities · Splits · IntegrityAreas"]
        IO["legacy_int & cp1251 & expr\n.int v22 Full Read & Export (8 sections) · CP1251 · H=f(T)/T=f(H) Parser"]
        Pinch["pinch & utilities\nPTA · Stream ΔTi · Cascade · CC/GCC · Pockets · Multiple Utilities · Utility Pinch"]
        Target["targeting\nBath Area (1-1 & 1-2) · N_min · N_shells (Ahmad-Smith) · Φ-CAPEX · StandardCrf/HintLegacy"]
        Thermal["thermal & cost_catalog\n10 HINT Nu Correlations · Wall/Fouling U · Exact 22 HX / 33 Mat / 6 Press · Lang Factor"]
        Hen["hen & feasibility\nPDM · 4x5 Parametric Specs · 500-Pass Solver · Fixed-UA Sim · 4-Seg Splits · T-Q · DFP · RPA"]
        Graph["loops & disturbances\nNAM (+ .dat) · MaxTree · Loops/Paths · Energy Relaxation · Disturbances Matrix"]
        Adv["exergy · sensitivity · retrofit · report\nCarnot η_c · Exergy CC/GCC · Network UA Sensitivity · Area α & Network Pinch · HTML/MD"]
    end

    Shell --> Store
    Grid --> Store
    Charts --> Store
    Tables --> Store
    AiUi --> Store
    Store <--> IPC
    IPC <--> Core
    IPC <--> HintAi
    HintAi <--> Core
    HintMcp <--> Core
    HintMcp <--> FS
    FS <--> IO
    FS <--> Adv
```

---

## 2. Принципы проектирования

1. **Единый источник истины (Single Source of Truth):**
   - Ни фронтенд `ui/`, ни LLM никогда не дублируют термодинамические расчёты. Любое изменение проекта (`WorkspaceDocument`) отправляется в Rust через Tauri IPC (`src-tauri/`) и возвращает атомарный типизированный снимок `WorkspaceAnalysis` (8 тяжёлых расчётных команд вынесены в фоновый пул `tauri::async_runtime::spawn_blocking`, чтобы не блокировать UI).
   - История **Undo / Redo** (до 40 шагов) строится на иммутабельных снимках `WorkspaceDocument` на стороне UI — отмена/повтор любого действия (перемещение узла ТО, сплит, сдвиг по петле, правка потока или применение предложения ИИ) гарантированно консистентна.
2. **Точность + преемственность с HINT 2.2:**
   - Полное чтение и **бинарный экспорт всех 8 секций** оригинальных файлов `.int` v22 (`Windows-1251 ↔ UTF-8`), верифицированное по `CProyectoCascada::Serialize` в Ghidra 12.2 ([INT_FORMAT.md](INT_FORMAT.md)).
   - Открытый, версионируемый JSON-формат **`.hitori.json`** (с полной обратной совместимостью `.hint.json`).
   - Двойной контур верификации: **Golden-тесты** против `IntEn.exe` (допуск `1e-4`), полная сверка формул и таблиц через **Ghidra 12.2** ([GHIDRA_RE_REPORT.md](GHIDRA_RE_REPORT.md)) + теоретические тесты по монографии Смита и др. (2000).
3. **Zero-Friction Standalone дистрибуция и компактность:**
   - Десктопный бинарник **`Hitori.exe`** (`6.22 МБ`, `thin LTO + strip`, `panic = "abort"`, `--features custom-protocol`) и MCP-сервер **`hitori-mcp.exe`** (`1.21 МБ`) работают без ActiveX/OCX, без прав администратора и без внешнего рантайма.
   - Нативный Windows-транспорт в `crates/hint-ai` (`winhttp.dll` FFI) обеспечивает TLS 1.3 и системный прокси/VPN **без добавления тяжёлых HTTP/TLS крейтов** и со 100% оффлайн-сборкой.
4. **Оптимизация фронтенда:**
   - `ui/vite.config.ts` разделяет вендорные чанки (`react-vendor`, `lucide-icons`, `tauri-api`), а `App.tsx` лениво подгружает графики, модальные окна и `Hitori AI` через `React.lazy` + `Suspense`: стартовый JS-чанк составляет всего **`172.4 кБ`** (−70.3% от монолитной сборки, **0 предупреждений Vite**).

---

## 3. Детальная структура Cargo Workspace (`v0.5.1`)

```text
hitori/ (локальная папка hinttoR/)
├── Cargo.toml                      # Workspace (4 крейта) + [profile.release] thin LTO & strip
├── crates/
│   ├── hint-core/                  # Независимая библиотека расчётов (Rust 2024, 18 файлов)
│   │   ├── src/
│   │   │   ├── lib.rs
│   │   │   ├── model.rs            # Project, Stream, PhysicalProps, Utility, IntegrityArea, AnnuityMode
│   │   │   ├── document.rs         # WorkspaceDocument (.hitori.json / .hint.json v2)
│   │   │   ├── cp1251.rs           # Декодер/кодер Windows-1251 <-> UTF-8
│   │   │   ├── expr.rs             # Zero-dep парсер формул нелинейных потоков H=f(T) / T=f(H)
│   │   │   ├── legacy_int.rs       # Полный парсер и экспортёр .int v22 (212 Б заголовок + 8 секций)
│   │   │   ├── pinch.rs            # PTA, stream-specific ΔT_i, Heat Cascade, CC, GCC, карманы, пороги
│   │   │   ├── utilities.rs        # Множественные утилиты, UGCC, Combine/Fit, утилитные пинчи, печь
│   │   │   ├── thermal.rs          # 10 корреляций Nu/h (HINT), стенка/загрязнения (НПЗ), U, F_T(R,P)
│   │   │   ├── cost_catalog.rs     # Точные 22 типа ТО, 33 материала, 6 давлений (Ghidra), CEPCI 390.6, Lang
│   │   │   ├── targeting.rs        # Bath Area (1-1 и 1-2), N_min, N_shells (Ahmad-Smith), φ-веса, Super-Targeting
│   │   │   ├── feasibility.rs      # PDM Above/Below Pinch, CP-таблица, матрица пар, рекомендации на русском
│   │   │   ├── hen.rs              # 4x5 параметрические ТО, 500-шаговый решатель, фикс. UA, 4-сегм. сплиты, RPA, T-Q, DFP
│   │   │   ├── loops.rs            # NAM (+ .dat), MaxTree, Loops & Paths, сдвиг ΔQ, Cost Analysis, Disturbances
│   │   │   ├── exergy.rs           # Carnot η_c, Exergy CC/GCC, σT_0, таблица необратимости по ТО
│   │   │   ├── retrofit.rs         # Площадь-Энергия A(E), эффективность α (const/inc), окупаемость, Network Pinch
│   │   │   ├── sensitivity.rs      # Параметрический и сетевой (фикс. UA) анализ чувствительности + Plus/Minus
│   │   │   └── report.rs           # Генератор структурированных HTML / Markdown отчётов
│   │   └── tests/
│   │       ├── sample_int_files.rs # Golden-тесты и round-trip на 9 реальных .int-файлах
│   │       └── smith_textbook.rs   # 7 эталонных тестов по Смиту (2000) и НПЗ (итого 39 тестов ядра)
│   ├── hint-ai/                    # Встроенный ИИ-движок (Rust 2024, 6 файлов, 4 mock-теста)
│   │   └── src/
│   │       ├── lib.rs              # Агентный цикл (до 8 раундов tool-calling), аудит KPI «До/После»
│   │       ├── types.rs            # Конфиг провайдеров, сообщения, изображения, ProposedChangeSet
│   │       ├── http.rs             # Нативный WinHTTP FFI (TLS 1.3, auto-proxy, NO_PROXY для localhost)
│   │       ├── providers.rs        # Google Gemini Interactions API (/v1/interactions) + OpenAI/Ollama
│   │       ├── prompt.rs           # Экспертный инженерный системный промпт на русском
│   │       └── tools.rs            # ToolRunner: 15 инструментов (7 аналитических + 8 синтезирующих)
│   └── hint-mcp/                   # Локальный MCP-сервер → hitori-mcp.exe (Rust 2024, 2 файла, 1 e2e-тест)
│       └── src/
│           ├── lib.rs              # JSON-RPC 2.0 роутер (20 инструментов: 5 файловых + 15 из hint-ai)
│           └── main.rs             # Stdio-транспорт (логи строго в stderr)
├── src-tauri/                      # Десктопный хост Tauri v2 (Hitori.exe)
│   ├── src/
│   │   ├── lib.rs                  # 38 типизированных IPC-команд (10 асинхронных)
│   │   └── main.rs
│   └── tauri.conf.json             # Конфиг окна, плагинов и ассоциаций файлов (.int, .hitori)
├── ui/                             # Фронтенд рабочей станции (см. docs/UI_UX_SPEC.md)
└── docs/                           # Полная инженерная, RE- и проектная документация
```

---

## 4. Покрытие модулей (`v0.5.1`, 44/44 теста PASS)

| Крейт / Модуль | Реализовано в `v0.5.1` | Тесты / Статус |
| :--- | :--- | :-: |
| **`hint-core/legacy_int.rs` + `cp1251.rs`** | Полный парсер и **бинарный экспорт** всех 8 секций `.int` v22 (212-байтный заголовок, потоки, ТО, DAG-сплиты, `LOGFONT`, утилиты, зоны, сценарии), `Windows-1251 ↔ UTF-8`, round-trip верификация | **Готово (100%)** |
| **`hint-core/expr.rs`** | Zero-dep парсер формул нелинейных потоков `H = f(T)` и `T = f(H)` с генерацией монотонной таблицы точек | **Готово (100%)** |
| **`hint-core/pinch.rs`** | PTA, потоковые $\Delta T_i$, детектор пороговых задач ($\Delta T_{\text{порог}}$), **карманы БСК**, **DFP**, фильтрация по `Integrity Areas` | **Готово (100%)** |
| **`hint-core/utilities.rs`** | Множественные уровни утилит, UGCC, автоподгонка `fit_utilities_to_gcc`, **утилитные пинчи**, расчёт печи (`evaluate_furnace`) | **Готово (100%)** |
| **`hint-core/targeting.rs`** | Bath Area 1–1 и 1–2 ($F_k$), число секций 1–2 (**Ahmad–Smith** + $A_{\text{секц,max}}$), CAPEX AP/BP, $\phi$-веса Холла, аннуитет `StandardCrf` / `HintLegacy`, детектор топологических скачков | **Готово (100%)** |
| **`hint-core/hen.rs` + `feasibility.rs`** | Параметрические ТО (`Dialog 138`: 4 режима × 5 типов концов), 500-шаговый решатель, все 7 правил `Run Status` (на русском), поверочная симуляция **фикс. $UA$ (`FUN_004265d0`)**, интервальный 4-сегментный сплит DAG (`Dialogs 151/152` + `Calculate temperatures`), независимые координаты `diagram_x_hot`/`diagram_x_cold`, $F_T$, $T$-$Q$ профили, DFP, RPA | **Готово (100%)** |
| **`hint-core/thermal.rs` + `cost_catalog.rs`** | 10 корреляций `Nu`/`h`, поверочный расчёт стенки/загрязнений (НПЗ), точные Ghidra-таблицы **22 типа ТО / 33 материала ($0.606 A^{0.13} F_M^{0.57}$) / 6 давлений**, `CEPCI 390.6`, **Lang Factor** | **Готово (100%)** |
| **`hint-core/loops.rs`** | NAM (+ `.dat`), MaxTree, поиск петель и путей, `apply_shift`, `analyze_shift_cost`, **Матрица передачи возмущений (`DisturbancesMatrix`)** | **Готово (100%)** |
| **`hint-core/exergy.rs` + `retrofit.rs`** | Фактор Карно $\eta_c$, Exergy CC/GCC, $\sigma T_0$, рациональный КПД по ТО; плоскость $A(E)$, эффективность $\alpha$ (`Constant`/`Incremental`), окупаемость, **Сетевой пинч** | **Готово (100%)** |
| **`hint-core/sensitivity.rs` + `report.rs`** | Параметрическая и **сетевая чувствительность фикс. $UA$** (`range 2..150` / таблица, `T/T %/%`, `T/mcp %/%`), подсказки **Plus/Minus**, генератор 6-секционных **HTML / Markdown** отчётов | **Готово (100%)** |
| **`crates/hint-ai`** | WinHTTP TLS 1.3 (zero-dep), Gemini Interactions API `/v1/interactions` + OpenAI/OpenRouter/DeepSeek/Ollama, 15 инструментов `ToolRunner`, Vision (`Ctrl+V`), KPI Diff «До/После» | **Готово (4/4 теста)** |
| **`crates/hint-mcp`** | Standalone `hitori-mcp.exe` (`1.21 МБ`), JSON-RPC 2.0 stdio, 20 инструментов (5 файловых + 15 из `hint-ai`) | **Готово (1/1 e2e)** |

---

## 5. Контракт IPC (`src-tauri/src/lib.rs` — 38 команд)

Все 38 команд разделены на 5 логических групп; 10 тяжёлых/сетевых команд выполняются асинхронно (`spawn_blocking`):

1. **Файлы, проекты и внешняя синхронизация (10 команд):**
   `list_sample_int_files`, `open_int_file`, `export_int_file`, `open_json_file`, `save_json_file`, `save_text_file`, `save_binary_file`, `new_empty_workspace`, `new_demo_workspace`, `get_file_mtime_cmd`.
2. **Основной расчёт и супертаргетинг (2 async-команды):**
   `analyze_workspace` *(async)*, `sweep_dt_min_cmd` *(async)*.
3. **Синтез сети ТО, сплиты и петли (10 команд):**
   `place_exchanger_cmd`, `place_parametric_exchanger_cmd`, `preview_parametric_exchanger_cmd`, `update_exchanger_cmd`, `remove_exchanger_cmd`, `set_stream_split_cmd`, `set_ranged_split_cmd`, `auto_calculate_split_temps_cmd`, `apply_loop_path_shift_cmd`, `analyze_shift_cost_cmd`.
4. **Инженерные мастера, симуляция, реконструкция и отчёты (12 команд, 6 async):**
   `estimate_htc_cmd`, `verify_exchanger_thermal_cmd`, `get_cost_catalog_cmd`, `estimate_cost_correlation_cmd`, `evaluate_enthalpy_formula_cmd`, `evaluate_furnace_cmd`, `analyze_retrofit_cmd` *(async)*, `run_sensitivity_cmd` *(async)*, `run_sensitivity_sweep_cmd` *(async)*, `simulate_fixed_ua_cmd` *(async)*, `run_network_sensitivity_cmd` *(async)*, `generate_report_cmd` *(async)*.
5. **Hitori AI и локальный MCP (4 команды, 2 async):**
   `ai_provider_presets_cmd`, `ai_test_connection_cmd` *(async)*, `ai_chat_turn_cmd` *(async)*, `get_mcp_setup_info_cmd`.

---

## 6. Статус дорожной карты и перспективы `v0.6+`

* [x] **Фаза A** (`docs/theory-audit-and-architecture`): теория, аудит `IntEn.exe`, архитектура и UI/UX v2.
* [x] **Фаза B** (`feat/core-v2-upgrade`): апгрейд ядра `hint-core` v2 + Tauri IPC.
* [x] **Фаза C** (`feat/ui-workstation-v2`): пересборка UI в Desktop Workbench v2.
* [x] **Фаза D1** (`v0.2.0-preview` + Ghidra 12.2): ребрендинг в **Hitori**, `Hitori.exe` и полный реверс-инжиниринг `IntEn.exe`.
* [x] **Фаза D2** (`v0.3.0`): 100% паритет с HINT 2.2 (параметрические ТО `Dialog 138`, 4-сегментные сплиты `Dialogs 151/152`, точные `22/33/6`, чтение/экспорт `.int` v22, фикс. $UA$, `More Plots`, `Autosave`, печать).
* [x] **Фаза D2.5** (`v0.3.1` → `v0.3.6`): создание проектов с нуля, экспорт SVG + PNG 3×, независимое перетаскивание узлов ТО с наклоном, RU/EN горячие клавиши, полная русификация диагностики.
* [x] **Фаза E** (`v0.4.0` → `v0.4.1`): встроенный ИИ-ассистент `Hitori AI` (`crates/hint-ai`) + локальный MCP-сервер `hitori-mcp.exe` (`crates/hint-mcp`) + Free Tier онбординг и живая синхронизация `.hitori.json`.
* [x] **Фаза D3** (`v0.5.0`): оптимизация размера бинарников (`thin LTO + strip`), `spawn_blocking`, code-splitting UI (−70% стартового чанка), «Недавние файлы», ресайзер правой панели, Split View подсветка потоков и сравнение вариантов «База vs Текущая».
* [x] **Фаза D4** (`v0.5.1`): редизайн Modern AI-Studio (`feat/ui-modern-studio-redesign`, Google Stitch + Chromium аудит): отдельный стартовый экран, `"maximized": true`, единая шапка `44 px`, строка KPI `32 px`, контекстный правый рельс `36 px`, плавающая капсула Grid Diagram и `@layer components` Tailwind v4.
* [ ] **Горизонты `v0.6+`:** см. [MASTER_PROJECT_DOC.md §9](MASTER_PROJECT_DOC.md#9-что-ещё-не-реализовано-перспективы-развития-v06) (алгоритмический авто-синтез PDM/MILP, Total Site / ТЭЦ / ТН / CGCC, экспорт `.xlsx`/PDF, системы единиц, кроссплатформенный CI + установщик, RU/EN локализация, SSE-стриминг ИИ).
