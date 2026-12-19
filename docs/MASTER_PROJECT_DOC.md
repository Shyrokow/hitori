# Мастер-документ проекта `Hitori`

> **Версия документа:** `v3.2-doc` (актуально на `2026-12-19`, синхронизировано с релизом **`v0.5.1`**)  
> **Проект:** **Hitori** *(ранее `hinttoR`)* — инженерная десктопная рабочая станция пинч-анализа и синтеза сетей теплообменников (HEN) со встроенным ИИ-ассистентом и локальным MCP-сервером  
> **Репозиторий:** `https://github.com/Shyrokow/hitori` (публичный; релиз **`v0.5.1`** с Modern AI-Studio UI и оптимизированными `Hitori.exe` `6.22 МБ` + `hitori-mcp.exe` `1.21 МБ`)  
> **Назначение документа:** единая точка входа и сводный «источник истины» по архитектуре, теории, результатам реверс-инжиниринга оригинала **HINT 2.2** в **Ghidra 12.2**, текущему покрытию функционала, процессам сборки/тестирования, дорожной карте и перспективам развития (`v0.6+`).

---

## 1. Паспорт и цели проекта

| Параметр | Значение |
| :--- | :--- |
| **Название** | **Hitori** *(логотип: [docs/assets/logo.svg](assets/logo.svg) — красная горячая и синяя холодная колонны буквы «H» с янтарным пинч-узлом)* |
| **Прототип / эталон** | **HINT Version 2.2** (`IntEn.exe`, май 2007, Ángel Martín & Fidel A. Mato, Universidad de Valladolid, DOI `10.1016/j.ece.2007.08.001`) |
| **Технологический стек** | **Rust 2024** (`crates/hint-core`, `crates/hint-ai`, `crates/hint-mcp`) + **Tauri v2** (`src-tauri/`, 38 IPC-команд) + **React 19 / TypeScript / Vite 6 / Tailwind v4** (`ui/`) |
| **Дистрибуция** | Автономный 64-битный Windows-бинарник **`Hitori.exe`** (`6.22 МБ`, `thin LTO + strip`, `--features custom-protocol`) + локальный MCP-сервер **`hitori-mcp.exe`** (`1.21 МБ`), не требующие ActiveX/OCX и прав администратора на Windows 11 |
| **Форматы данных** | Полное чтение и **бинарный экспорт** всех 8 секций `.int` v22 (`Windows-1251 ↔ UTF-8`), нативный открытый JSON **`.hitori.json`** (обратная совместимость с `.hint.json`), экспорт **SVG / PNG 3× / HTML / Markdown / CSV / NAM `.dat`** и печать |
| **Текущий статус** | **Релиз `v0.5.1`:** 100% паритет с **HINT 2.2** + **Modern AI-Studio UI** (единая шапка `44 px`, отдельный экран запуска, контекстный правый рельс `36 px`, плавающая капсула Grid Diagram) + **Hitori AI** + **MCP-сервер `hitori-mcp.exe`** + оптимизация Фазы D3 (`Hitori.exe` `6.22 МБ`, `hitori-mcp.exe` `1.21 МБ`, async `spawn_blocking`; **44/44 теста PASS**, **0 предупреждений `clippy`**, **0 ошибок TypeScript**, **0 предупреждений Vite**) |
| **Статус ИИ (`hint-ai` + `hint-mcp`)** | **Реализовано (`v0.4.0` → `v0.4.1`, Фаза E):** встроенный чат (Google Gemini AI Studio Free/Paid + OpenRouter `:free` + OpenAI + DeepSeek + локальный Ollama, 15 инструментов к `hint-core`, вставка скриншотов `Ctrl+V`, карточки «До / После») + локальный MCP-сервер `hitori-mcp.exe` (20 инструментов) для подписок (Gemini CLI, Claude Desktop, Cursor, Antigravity) с живой синхронизацией `.hitori.json` |

---

## 2. Единая карта всей документации проекта

| Документ | Роль в проекте | Актуальный статус |
| :--- | :--- | :---: |
| **[MASTER_PROJECT_DOC.md](MASTER_PROJECT_DOC.md)** | **Этот файл** — единый мастер-документ проекта (обзор, матрица готовности, ссылки на все спецификации, дорожная карта и перспективы `v0.6+`) | **Актуален (`v0.5.1`)** |
| **[ARCHITECTURE.md](ARCHITECTURE.md)** | **Архитектура `Hitori` (`v0.5.1`):** 4 крейта (`hint-core`, `hint-ai`, `hint-mcp`, `src-tauri`), 38 IPC-команд (`spawn_blocking`), Vite code-splitting, покрытие всех подсистем | **Актуален (`v0.5.1`)** |
| **[UI_UX_SPEC.md](UI_UX_SPEC.md)** | **Спецификация Desktop Workbench (`UI/UX v0.5.1`):** Modern AI-Studio (единая шапка `44 px`, отдельный стартовый экран, контекстные рельсы, плавающая капсула Grid Diagram, `Hitori AI`, «База vs Текущая», 12 модальных окон) | **Актуален (`v0.5.1`)** |
| **[GHIDRA_RE_REPORT.md](GHIDRA_RE_REPORT.md)** | **Полный отчёт реверс-инжиниринга `IntEn.exe` в Ghidra 12.2:** точные алгоритмы `CCambiador` (`Dialog 138`), `CCorrienteBifurcada` (`Dialogs 151/152`), 22/33/6 стоимостей, целеуказание Бата/Холла и карта адресов функций | **Завершён и реализован** |
| **[INT_FORMAT.md](INT_FORMAT.md)** | **Спецификация бинарного `.int` v22 (v0.3, верифицировано Ghidra):** 212-байтный заголовок + все 8 секций `CProyectoCascada::Serialize` (чтение и запись реализованы) | **Верифицирован и реализован** |
| **[THEORY_DIGEST.md](THEORY_DIGEST.md)** | **Прикладная выжимка теории пинч-анализа** по Смиту и др. (2000), Cheresources PinchTech, Kemper (2009) и тепловому расчёту парогенератора НПЗ (формулы, таблицы, исправленные опечатки печатного издания) | **Актуален** |
| **[HINT_ORIGINAL_SPEC.md](HINT_ORIGINAL_SPEC.md)** | **Полный технический аудит оригинала HINT 2.2:** 11 меню, 87 диалогов, 10 корреляций `Nu`/`h`, 20 физсвойств, Lang Factor, фикс запуска `IntEn.exe` на Windows 11 | **Синхронизирован с Ghidra** |
| **[FEATURE_MAP.md](FEATURE_MAP.md)** | Карта всех пунктов меню оригинала, замен ActiveX-модулей (`.ocx`) и расширений `Hitori` сверх HINT 2.2 | **Актуален (`v0.5.0`)** |
| **[DEV_RUNBOOK.md](DEV_RUNBOOK.md)** | Шпаргалка локального окружения Windows (`rustc`, MSVC, Node/pnpm, сборка `Hitori.exe` + `hitori-mcp.exe`, 44 теста, MCP smoke-тест, Ghidra 12.2 + JDK 25) | **Актуален (`v0.5.0`)** |
| **[GIT_WORKFLOW.md](GIT_WORKFLOW.md)** | Правила веток (`main` / `dev` / `feat/*`), Conventional Commits (`core`, `parser`, `ai`, `mcp`, `tauri`, `ui`, `perf`) и чек-лист перед пушем | **Актуален (`v0.5.0`)** |
| **[DESIGN.md](../DESIGN.md)** / **[AGENTS.md](../AGENTS.md)** | Формальная дизайн-система Hitori (токены Studio, термодинамическая палитра, правила Tailwind v4 `@layer components`) и автоматические правила/скилл `.agents/skills/hitori-ui-design` | **Актуальны (`Modern Studio`)** |
| **[README.md](../README.md)** / **[DEVLOG.md](../DEVLOG.md)** | Визитка репозитория на GitHub и полный хронологический дневник разработки | **Актуальны (`Modern Studio`)** |

---

## 3. Архитектура системы и структура кода

### 3.1. Принцип Single Source of Truth
Вся термодинамика, экономика, графовый анализ, валидация и ИИ-инструменты выполняются **исключительно в чистом Rust-ядре `crates/hint-core`**. Ни фронтенд `ui/`, ни ИИ-модель никогда не «придумывают» формулы:
* Любое изменение `WorkspaceDocument` из UI передаётся в Tauri IPC (`src-tauri/`) и возвращает атомарный типизированный снимок `WorkspaceAnalysis` (ресурсоёмкие расчёты выполняются в фоновых потоках `spawn_blocking`).
* История **Undo/Redo** (до 40 шагов) хранит иммутабельные снимки `WorkspaceDocument` (включая откат действий ИИ).
* Встроенный ассистент **`crates/hint-ai`** и локальный MCP-сервер **`crates/hint-mcp`** исполняют все изменения на изолированной копии `WorkspaceDocument` через общий `ToolRunner`, возвращая точный расчётный отчёт «До / После».

```mermaid
flowchart LR
    UI["Desktop Workbench UI (ui/)\nReact 19 · TS · Tailwind v4 · Lazy Chunks\nGrid Diagram · 8+ Charts · 12 Modals · Hitori AI"]
    IPC["Tauri v2 Host (src-tauri/)\n38 Typed IPC Commands (10 Async)\nNative File Dialogs · .int/.hitori Assoc."]
    AI["hint-ai (Pure Rust + WinHTTP)\nGemini /v1/interactions · OpenAI · Ollama\n15 Tools · Before/After KPI Diff"]
    MCP["hint-mcp (hitori-mcp.exe)\nJSON-RPC 2.0 over stdio · 20 Tools\nGemini CLI · Claude · Cursor · Antigravity"]
    Core["hint-core (Pure Rust · 17 Modules)\nPTA · Utilities · Targeting · Thermal · Expr\nCost 22/33/6 · HEN+UA · Loops · Exergy · .int v22"]
    Files[("Project & Export Files\n.int v22 · .hitori.json · .hint.json\nSVG · PNG 3x · HTML · MD · CSV · NAM .dat")]

    UI <--> IPC
    IPC <--> Core
    IPC <--> AI
    AI <--> Core
    MCP <--> Core
    MCP <--> Files
    IPC <--> Files
```

### 3.2. Модульная структура репозитория

| Слой | Путь | Состав и ответственность |
| :--- | :--- | :--- |
| **Расчётное ядро** | `crates/hint-core/src/` | 17 расчётных модулей + `lib.rs`: `model.rs`, `document.rs`, `cp1251.rs`, `expr.rs`, `legacy_int.rs`, `pinch.rs`, `utilities.rs`, `thermal.rs`, `cost_catalog.rs`, `targeting.rs`, `feasibility.rs`, `hen.rs`, `loops.rs`, `exergy.rs`, `retrofit.rs`, `sensitivity.rs`, `report.rs` |
| **Эталонные тесты ядра** | `crates/hint-core/tests/` | `sample_int_files.rs` (Golden-тесты и round-trip на всех 9 `.int` файлах), `smith_textbook.rs` (7 тестов по Смиту 2000 и НПЗ) + unit-тесты (**39/39 PASS**) |
| **ИИ-движок** | `crates/hint-ai/src/` | `lib.rs`, `types.rs`, `http.rs` (нативный WinHTTP TLS 1.3), `providers.rs` (Gemini `/v1/interactions` + OpenAI/Ollama), `prompt.rs`, `tools.rs` (15 инструментов) + **4/4** mock-теста |
| **Локальный MCP-сервер** | `crates/hint-mcp/src/` | `lib.rs`, `main.rs` → `hitori-mcp.exe` (`1.21 МБ`, JSON-RPC 2.0 stdio, 20 инструментов: 5 файловых + 15 из `hint-ai`) + **1/1** сквозной интеграционный тест |
| **Десктоп-хост** | `src-tauri/src/` | `lib.rs` (**38 IPC-команд**, из них 10 асинхронных), `main.rs`, `tauri.conf.json` (ассоциации `.int` / `.hitori`), иконки `icon.png` / `icon.ico` |
| **Интерфейс** | `ui/src/` | `App.tsx`, `types/hint.ts`, `api/tauriBridge.ts`, `utils/svgExport.ts`, `components/grid/GridDiagramCanvas.tsx`, `components/charts/{ScientificChart,EngineeringCharts}.tsx`, `components/dock/{ProjectExplorer,InspectorPanel,BottomDock,AiAssistantPanel}.tsx`, `components/modals/{ProjectAuthoringModals,ExchangerSpecModal,SplitStreamModal,WorkstationModals,GridFormatAndPlotsModals}.tsx` |

---

## 4. Научная основа и ключевые открытия Ghidra 12.2

В проекте объединены **два взаимодополняющих источника истины**:
1. **Каноническая теория пинч-анализа** ([THEORY_DIGEST.md](THEORY_DIGEST.md)): монография Смита, Клемеша, Товажнянского, Капустенко и Ульева (2000), Cheresources PinchTech, Kemper (2009) и методика поверочного теплового расчёта парогенератора НПЗ (включая расширенные возможности сверх HINT 2.2: 1–2 корпуса по Ахмаду–Смиту, пороговые задачи, карманы БСК, эксергия, реконструкция `Constant/Incremental α` и Сетевой пинч).
2. **Бинарная верификация оригинала `Hint/IntEn.exe` в Ghidra 12.2** ([GHIDRA_RE_REPORT.md](GHIDRA_RE_REPORT.md), проиндексированы все 8 251 функция + PE `RT_DIALOG` / `RT_DLGINIT`), раскрывшая 5 критических механизмов HINT 2.2 (все 5 полностью реализованы в `hint-core` и `ui/`):

* **Параметрические теплообменники (`Dialog 138` + `FUN_00454320`):**
  * **4 режима спецификации:** `0` (`User supplied enthalpy`), `1` (`User supplied temperatures` — 3 температуры), `2` (`Enthalpy to complete cold stream`), `3` (`Enthalpy to complete hot stream`).
  * **5 типов задания для каждого из 4 концов (`T_h,in`, `T_h,out`, `T_c,in`, `T_c,out`):** `0` вычисляемая, `1` граница потока ($T_s/T_t$), `2` **пользовательское число вручную**, `3` пинч по индексу ($T^*_{\text{pinch}} \pm \Delta T_{\min}/2$), `4` связь с соседним ТО № X.
  * **Итеративный решатель сети:** до 500 проходов с частичной развязкой концов, плюс поверочный режим с фиксированным $UA$ (`FUN_004265d0`) и **7 строгих правил `Run Status`** (`FUN_00456eb0`, включая контроль перекрытия интервалов на одном потоке).
* **Интервальное расщепление потоков (`Dialogs 151 / 152` + `CCorrienteBifurcada`):**
  * Поток делится **не на всю длину**, а как **4-сегментный граф (DAG)**: `Upstream [T_s .. T_from]`, `Branch 1 [T_from .. T_to,1]`, `Branch 2 [T_from .. T_to,2]`, `Downstream [T_mix .. T_t]`.
  * Поддерживаются **вложенные сплиты** (до 4 ветвей), синхронный ползунок `% / m·cp / H`, расчёт $T_{\text{mix}}$ по точному энтальпийному балансу, изотермический сплит (`Dialog 152`) и автоподгонка температур по установленным ТО (`Calculate temperatures` `32859` → `FUN_0045f770`).
* **Точные таблицы стоимостей (`FUN_00426f50` / `FUN_0043b360`, `Dialog 306`):**
  * **22 типа ТО** `(a0, b0, c0, A_min, A_max)`, **33 материала** (`Carbon Steel` = индекс 4, для остальных 32 материалов $F_{M,\text{eff}} = 0.606 \cdot A^{0.13} \cdot F_{M,\text{base}}^{0.57}$ на ТО и $0.606 \cdot F_{M,\text{base}}^{0.57}$ на потоке), **6 классов давления** (`Full Vacuum 1.05` .. `900 psi 1.75`) и база **CEPCI = `390.6`**.
* **Точные формулы целеуказания (`FUN_00453bd0`, `FUN_00458b80`, `FUN_0045a370`):**
  * Формула Бата 1–1 для `Area Target`, метод Холла–Ахмада–Смита (1990) с $\phi_i = (b_{\text{ref}}/b_i)^{1/c_{\text{ref}}} (A_{\text{base}}/U_{\min})^{1 - c_i/c_{\text{ref}}}$ для `Cost Target`, плюс переключатель аннуитета **`StandardCrf` / `HintLegacy`** ($\text{Lang} \cdot \sum_{k=0}^{\lceil N \rceil - 1} (C_{\text{cap}}/N)(1+i)^k$).
* **Полный формат `.int` v22 (`FUN_0044da30`):**
  * Расшифрованы и реализованы (чтение + бинарный экспорт) все 8 секций файла до байта ([INT_FORMAT.md](INT_FORMAT.md) v0.3).

---

## 5. Матрица готовности подсистем: HINT 2.2 vs Hitori `v0.5.1`

| Подсистема | Оригинал HINT 2.2 | Реализовано в `Hitori v0.5.1` | Статус паритета |
| :--- | :--- | :--- | :---: |
| **Потоки (`CCorriente`)** | Линейные, изотермические, кусочно-линейные, формулы `H(T)/T(H)`, 20 физсвойств | Полная поддержка + zero-dep парсер формул `expr.rs` (`H = f(T)` / `T = f(H)`), Excel/TSV вставка, индивидуальные $\Delta T_i$ и загрязнения $r_f$, мастер создания проекта с нуля → сразу «Добавить поток» | **100% + расширено** |
| **Пинч, Каскад, СК, БСК** | PTA, Каскад, СК, БСК | Все расчёты + **карманы БСК**, **пороговые задачи**, **DFP с наложением ТО**, **Зоны целостности**, **синхронная подсветка потоков в Split View** | **100% + расширено** |
| **Множественные утилиты** | Combine/Fit, UGCC, Utility Pinch | Автоподгонка `fit_utilities_to_gcc`, UGCC, утилитные пинчи, КПД печи (Смит §5.6) | **100% + расширено** |
| **Теплообменники (`Dialog 138`)** | 4 режима × 5 типов концов, ручной ввод температур, связи с ТО, 500-шаговый решатель, 7 правил, фикс. $UA$ | **Полный параметрический конструктор `ExchangerSpecModal`** (4 режима × 5 типов концов, 4 пресета, живой предпросмотр), 500-шаговый решатель + 7 правил `Run Status` (полностью на русском), поверочный расчёт **фикс. $UA$ (`FUN_004265d0`)**, 1–2 корпуса $F_T$, $T$-$Q$ профили, RPA, **независимое перетаскивание горячего/холодного узлов с наклоном** | **100% + расширено** |
| **Расщепление потоков (`Dialogs 151/152`)** | Интервальный 4-сегментный DAG (`T_from`, `T_to,1`, `T_to,2`, $T_{\text{mix}}$), вложенные сплиты, `Calculate temperatures` | **Полноценный `SplitStreamModal`** (`T_from`, ползунок `% / m·cp / H`, независимые $T_{\text{to},i}$, вложенные до 4 ветвей, энтальпийная $T_{\text{mix}}$, изотермический сплит, `Calculate temperatures` `FUN_0045f770`, 4-сегментная Grid Diagram, двойной клик в PDM) | **100%** |
| **Теплопередача и Стоимость** | 10 формул `Nu`/`h`, 22 типа ТО, 33 материала, 6 давлений, CEPCI `390.6`, Lang Factor | **Точные таблицы Ghidra** (22 типа + пластинчатый, 33 материала с $F_{M,\text{eff}} = 0.606 A^{0.13} F_M^{0.57}$, 6 давлений вкл. `Full Vacuum = 1.05`, проверка $A_{\min}..A_{\max}$), 10 формул `Nu`/`h`, поверочный расчёт НПЗ | **100% + расширено** |
| **Целеуказание** | Бат 1–1, $N_{\min}$, Холл 1990 `Cost Target`, оптимизация $\Delta T_{\min}$ | Бат 1–1 и **1–2 (Ahmad–Smith)**, $\phi$-веса, CAPEX AP/BP, переключатель аннуитета **`StandardCrf` / `HintLegacy`** (`FUN_0045a370`), супертаргетинг с детектором скачков | **100% + расширено** |
| **Петли, Пути, NAM, Возмущения** | NAM (`.dat`), MaxTree, Loops & Paths, сдвиг $\Delta Q$, `Shift+Click`, Cost Analysis, Disturbances | Полностью реализовано + **ручной выбор петли/пути `Shift+Click`** на Grid Diagram с инверсией знаков `±` | **100%** |
| **Эксергия / Реконструкция / Чувствительность / Отчёты** | Эксергия, Сетевая чувствительность (`CEscenario`), `More Plots`, HTML-отчёт | Все модули + **сетевой скан фикс. $UA$** (`range 2..150` / таблица, `T/T %/%`, `T/mcp %/%`, порядок ТО), **Реконструкция** ($A(E)$, $\alpha$, Сетевой пинч), **Plus/Minus**, **`More Plots` X/Y**, **сравнение вариантов «База vs Текущая»**, HTML/MD отчёты | **100% + расширено** |
| **Импорт / Экспорт `.int` v22 и UX** | Чтение/запись 8 секций `.int`, ПКМ, `Format`, `Autosave`, печать | **Полный парсер + бинарный экспорт всех 8 секций `.int` v22** (`CP1251 ↔ UTF-8`), **автономный экспорт SVG + PNG 3×**, RU/EN горячие клавиши, «Недавние файлы», ресайзер правой панели, ПКМ, `Grid Format`, `Autosave`, `@media print`, ассоциации `.int` / `.hitori` | **100% + расширено** |
| **ИИ-ассистент и MCP (`v0.4.0–v0.4.1`)** | Отсутствует в HINT 2.2 | **Встроенный `Hitori AI`** (15 инструментов `hint-core`, Gemini Free/Paid, OpenRouter `:free`, OpenAI, DeepSeek, Ollama, `Ctrl+V` скриншоты, Safe Approve «До / После» + Auto) + **локальный `hitori-mcp.exe`** (20 инструментов, живая синхронизация `.hitori.json`) | **Эксклюзив Hitori** |

---

## 6. Рабочая станция UI (Modern AI-Studio Workbench)

Интерфейс построен как полноэкранная CAD-станция (`100vw × 100vh`, запуск в максимизированном окне `"maximized": true`) с ленивой подгрузкой чанков (`React.lazy` + `manualChunks`, стартовый `index.js` — **`197.95 кБ`**, gzip **`50.21 кБ`**, `0` предупреждений Vite):
* **Отдельный экран запуска, темы и печать:** при старте без потоков показывается чистая центрированная карточка запуска на `.canvas-paper-grid` (быстрый старт, мастер проекта, «Недавние файлы», демо); светлая тема по умолчанию (**Engineering Paper**) и тёмная (**Graphite Dark**), RU/EN горячие клавиши (`e.code`), `Autosave`, живой баннер внешнего обновления `.hitori.json` и чистый режим печати (`Ctrl+P` / `@media print`).
* **Единая шапка `44 px` и контекстные рельсы:** компактный `.studio-header` (`Меню ▾`, сегментные вкладки + `Ещё ▾`, `ΔT_min + Опт.`, `Мастера ▾`, `Сплит`, `Hitori AI`), тонкая строка KPI `32 px`, левый проводник (`212 px` с блоком `Модули 2×2` → рельс `34 px`), контекстный правый рельс **`36 px`** (автоматически раскрывается в `336 px` Инспектор с аккордеонами проекта или `Hitori AI` с ресайзером `280–620 px`), однострочный 7-вкладочный Нижний док (`196 px`, без переноса вкладок) и компактный Status Bar (`26 px`).
* **Холст, графики и 12 модальных окон:** интерактивная `GridDiagramCanvas` с плавающей полупрозрачной капсулой `.floating-dock` (прямое соединение, независимое перетаскивание узлов ТО с наклоном и вертикальной привязкой, `Shift+Click` петли/пути, ПКМ, 4-сегментные сплиты) + `ScientificChart` (8+ диаграмм + `More Plots`, Split View подсветка потоков, экспорт SVG / PNG 3× / CSV) + 12 унифицированных `rounded-xl` модальных окон с защитой фона (`mousedown === click`).

---

## 7. Сборка, тестирование, верификация и правила безопасности

### 7.1. Команды проверки и сборки (подробнее см. [DEV_RUNBOOK.md](DEV_RUNBOOK.md))
```powershell
# 1. Тесты (44/44 PASS) и строгий линтер всего Cargo workspace (0 предупреждений)
cargo test --offline --workspace
cargo clippy --offline --workspace --tests -- -D warnings

# 2. Типы и production-сборка фронтенда (0 ошибок, 0 предупреждений Vite)
pnpm --dir ui typecheck
pnpm --dir ui build

# 3. Автономные бинарники Hitori.exe (6.22 МБ) и hitori-mcp.exe (1.21 МБ)
cargo build --offline --release -p hitori-app --features custom-protocol
cargo build --offline --release -p hint-mcp
Copy-Item target\release\hitori-app.exe .\Hitori.exe -Force
Copy-Item target\release\hitori-mcp.exe .\hitori-mcp.exe -Force
```

### 7.2. Контур верификации (`44/44 PASS`)
* **`hint-core` (`39` тестов):**
  * **Golden-тесты (`sample_int_files.rs`):** 100% численное совпадение на `1.int` (12 потоков, пинч `60.0 / 41.5`, $Q_{H,\min} = 1811.263$ кВт, $Q_{C,\min} = 1810.266$ кВт), успешный парсинг и round-trip всех 9 реальных `.int`-файлов (включая сложную сеть `Выпарка БыкаBackup_of_IntEn1.int.int`).
  * **Теоретические тесты (`smith_textbook.rs`):** 7 эталонных проверок по Смиту (2000) (1–2 секции Ахмада–Смита `3.9 → 4`, эксергия Табл. 8.2 `-5.07 МВт`, БСК, DFP, RPA, поверочный расчёт НПЗ, 212-байтный заголовок `.int`).
  * **Unit-тесты ядра:** PTA, сплиты, параметрические ТО, фикс. $UA$, 22/33/6 стоимостей, `expr.rs`, петли/пути/возмущения, реконструкция, чувствительность.
* **`hint-ai` (`4` теста):** mock-транспортные сквозные тесты циклов tool-calling для Gemini Interactions API и OpenAI-совместимого API, валидация `ToolRunner` и расчёта KPI «До / После».
* **`hint-mcp` (`1` сквозной тест):** полный цикл JSON-RPC 2.0 (`initialize` → `tools/list` (20 инструментов) → `create_new_project` → `add_or_update_stream` → `place_exchanger` → `save_project_file` → `export_int_v22_file` → `generate_engineering_report`).
* **Эталонный запуск оригинала на Windows 11:** регистрация 32-битных ActiveX-компонентов через `for %i in (*.ocx) do C:\Windows\SysWOW64\regsvr32.exe "%i"` от имени администратора (подробно — [HINT_ORIGINAL_SPEC.md](HINT_ORIGINAL_SPEC.md) §2).

### 7.3. Политика репозитория и безопасности
* **Никогда не коммитить** (закрыто `.gitignore`): `Hint/`, `*.int`, `*.exe`, `*.mp4`, `*.pdf`, `*.doc`, `*.docx`, `*.gpr`, `*.rep/`, `.env`.
* **Git-процесс ([GIT_WORKFLOW.md](GIT_WORKFLOW.md)):** ветки `feat/*`, `fix/*`, `docs/*` от `dev`, слияние в `dev` через `--no-ff`, стабильные релизы из `dev` в `main` с тегом `v0.x.y` и бинарниками `Hitori.exe` + `hitori-mcp.exe` в GitHub Releases.

---

## 8. Полная дорожная карта проекта (выполненные фазы `v0.1` → `v0.5.1`)

| Фаза | Ветка / Релиз | Содержание | Статус |
| :---: | :--- | :--- | :---: |
| **A** | `docs/theory-audit-and-architecture` | Теория пинч-анализа, аудит `IntEn.exe`, спецификация `.int` v0.2, архитектура и UI/UX v2 | **Выполнено** |
| **B** | `feat/core-v2-upgrade` | Апгрейд ядра `hint-core` v2 (16 модулей, 23 теста) + 22 IPC-команды Tauri v2 | **Выполнено** |
| **C** | `feat/ui-workstation-v2` | Полная пересборка `ui/` в CAD Desktop Workbench v2 (Grid Diagram, 8 графиков, 6 мастеров) | **Выполнено** |
| **D1** | `v0.2.0-preview` + `docs/ghidra-re-ground-truth` | Ребрендинг в **Hitori**, логотип, автономный `Hitori.exe`, релиз на GitHub, видеопрезентация и **полный реверс-инжиниринг в Ghidra 12.2** | **Выполнено** |
| **D2** | **6-этапный план `v0.3.0`** (см. §8.1) | Полный паритет с HINT 2.2 по итогам Ghidra + сохранение всех расширений Hitori v2 | **Выполнено (`v0.3.0`)** |
| **D2.5** | **`v0.3.1` → `v0.3.6`** | Создание проектов с нуля, автономный экспорт SVG + PNG 3×, фикс модалок, перетаскивание узлов ТО с наклоном, RU/EN горячие клавиши, 100% русификация диагностики | **Выполнено (`v0.3.6`)** |
| **E** | `feat/ai-assistant` + `feat/mcp-server-and-free-tier-ux` (**`v0.4.0`–`v0.4.1`**) | Встроенный `Hitori AI` (`crates/hint-ai`, 15 инструментов, WinHTTP, Gemini Free/Paid, OpenRouter `:free`, Ollama, скриншоты `Ctrl+V`) + локальный MCP-сервер `hitori-mcp.exe` (20 инструментов) + живая синхронизация файла | **Выполнено (`v0.4.1`)** |
| **D3** | `feat/perf-and-ux-polish` (**`v0.5.0`**) | Оптимизация `thin LTO + strip` (`Hitori.exe` −46%, `hitori-mcp.exe` −32%), async `spawn_blocking`, code-splitting UI (−70% стартового чанка), «Недавние файлы», ресайзер правой панели, Split View подсветка потоков, сравнение «База vs Текущая» | **Выполнено (`v0.5.0`)** |
| **D4** | `feat/ui-modern-studio-redesign` (**`v0.5.1`**) | Редизайн Modern AI-Studio (Google Stitch + аудит Chromium): отдельный экран запуска, `"maximized": true`, единая шапка `44 px`, строка KPI `32 px`, плавающая капсула Grid Diagram, контекстный правый рельс `36 px`, однострочный BottomDock, унифицированные `rounded-xl` модалки и `@layer components` Tailwind v4 | **Выполнено (`v0.5.1`)** |

### 8.1. Детализация Фазы D2 (6-этапный план внедрения до `v0.3.0`)

| Этап | Ветка | Содержание | Статус |
| :---: | :--- | :--- | :---: |
| **1** | `feat/core-exact-costs-and-formulas` | Точные таблицы стоимости HINT 2.2 (`22` типа ТО, `33` материала с $F_{M,\text{eff}} = 0.606 A^{0.13} F_{M,\text{base}}^{0.57}$, `6` давлений с `Full Vacuum = 1.05`, проверка диапазона $A_{\min}..A_{\max}$), режим амортизации `StandardCrf` / `HintLegacy` (`FUN_0045a370`), парсер формул нелинейных потоков `H = f(T)` / `T = f(H)` (`expr.rs`) и UI в Мастере стоимости и Инспекторе | **Выполнено** |
| **2** | `feat/hint-parametric-exchangers` | Параметрическая модель ТО (`4` режима спецификации × `5` типов концов: вычисляемая, граница потока, ввод числа, пинч, связь с ТО №X), итеративный решатель сети (до 500 проходов + развязка концов), все `7` правил `Run Status` (вкл. перекрытие интервалов и утилитные пинчи), диалог и инспектор ТО в стиле `Dialog 138` | **Выполнено** |
| **3** | `feat/hint-ranged-splits` | Интервальное 4-сегментное расщепление (`Upstream`, `Branch 1`, `Branch 2`, `Downstream`), `T_from` / `T_to,1` / `T_to,2`, $T_{\text{mix}}$ по энтальпии, изотермический сплит (`Dialog 152`), вложенные сплиты, автоподгонка температур (`FUN_0045f770`), UI в стиле `Dialogs 151/152` (ползунок `% / m·cp / H`), отрисовка на Grid Diagram и двойной клик в окне PDM | **Выполнено** |
| **4** | `feat/parser-int-v22-full` | Кодировщик `Windows-1251`, полное чтение и **экспорт (запись)** всех 8 секций `.int` v22 (`CServicios`, `CCambiador`, `CCorrienteBifurcada`, `CAreaIntegridad`, `CEscenario`), Golden-тест на `Выпарка БыкаBackup_of_IntEn1.int.int` и round-trip тест | **Выполнено** |
| **5** | `feat/core-ua-simulation-and-sensitivity` | Поверочный режим симуляции сети при фиксированном $UA$ (`FUN_004265d0`, бисекция до 2 000 итераций), анализ чувствительности по сети (`range 2..150` / пользовательская таблица, `T/T %/%`, `T/mcp %/%`, порядок обхода ТО) и переключатель в `SensitivityView` | **Выполнено** |
| **6** | `feat/ui-hint-ux-polish` → **`v0.3.0`** | Ручной выбор петли/пути `Shift+Click`, контекстные меню ПКМ, диалог `Format` для Grid Diagram, конструктор графиков `More Plots`, `Autosave` и CSS-печать, пересборка автономного `Hitori.exe`, финализация документации, слияние `dev → main` и релиз `v0.3.0` | **Выполнено** |

---

## 9. Что ещё не реализовано (перспективы развития `v0.6+`)

Паритет с оригинальным **HINT 2.2** и все запланированные фазы A–E + D3–D4 полностью закрыты в `v0.5.1`. Дальнейшие возможности для следующих версий (`v0.6+`):

1. **Инженерная математика и расширенная теория пинч-анализа:**
   * **Автоматический синтез оптимальной сети (PDM Auto-Synthesizer / MILP-MINLP):** кнопка «Синтезировать базовую MER-сеть» (алгоритмически по правилам PDM + авто-сплиты без обращения к LLM, а также LP-таргетинг площади при разбросе $h_i > 10\times$).
   * **Интеграция промышленного комплекса (Total Site Integration, Смит §8.5):** объединение нескольких процессов/установок в общие профили источников и стоков ПТК, расчёт паровых коллекторов, когенерации (**ТЭЦ / CHP** с контролем влажности выхлопа турбины $x' \le 0.15$) и оценки выбросов $\text{CO}_2 / \text{SO}_2$.
   * **Тепловые насосы (ТН), холодильные циклы и ректификационные колонны (CGCC):** анализ «подходящего размещения» (*Appropriate Placement*, Смит §4.2), расчёт работы сжатия $W_{\text{хол}}$ и $\varepsilon_{\text{пр}}$, наложение профиля колонн на БСК.
   * **Периодические процессы (Batch Pinch / Time Slice Model):** пинч-анализ с временными интервалами и тепловыми аккумуляторами.
   * **Гидравлика и перепады давления ($\Delta P$):** учёт допустимых $\Delta P$ при подборе оптимальных плёночных $h$ и интенсификации теплообмена.
2. **Инженерная экосистема и импорт/экспорт:**
   * **Нативный Excel `.xlsx` импорт/экспорт** (многостраничные книги: Потоки, ТО, Утилиты, Каскад, Цели, RPA) и **экспорт отчёта напрямую в PDF** (с встроенными векторными графиками).
   * **Системы единиц измерения и валюты:** переключение `кВт / МВт / Гкал/ч / BTU/h`, `°C / K / °F`, `$ / € / ₽`.
   * **Установщик Windows (`.msi` / NSIS `.exe`), автообновление (GitHub Releases)** и **кроссплатформенный CI (GitHub Actions)** со сборками для Windows, Linux и macOS (вкл. переносимый HTTP-клиент для `hint-ai` на Linux/macOS вместо Windows-only `winhttp`).
   * **Интернационализация UI (RU / EN переключатель)** для публикации в международном инженерном и академическом сообществе.
3. **Развитие `Hitori AI`:**
   * **Потоковая выдача ответа (Streaming SSE)** для мгновенного отображения рассуждений и шагов `hint-core`.
   * **Импорт многостраничных PDF-спецификаций / технологических схем (PFD)** и сохранение истории чатов ИИ внутри проекта (`.hitori.json`).
   * **Библиотека встроенных учебных и промышленных кейсов** (интерактивный «Учебник пинч-анализа» прямо внутри Hitori с пошаговой проверкой).
