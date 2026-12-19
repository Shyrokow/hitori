# Архитектура `Hitori` (ранее `hinttoR`, v2 — Engineering Workstation Architecture)

> **Статус:** **реализована в v2.0** (ветки `feat/core-v2-upgrade`, `feat/ui-workstation-v2`, ребрендинг в **Hitori**, **23/23 теста PASS**, **0 предупреждений `clippy`**, **0 ошибок TypeScript**, собран автономный `Hitori.exe` и опубликован pre-release `v0.2.0-preview`). Верифицирована полным реверс-инжинирингом оригинала в Ghidra 12.2 ([GHIDRA_RE_REPORT.md](GHIDRA_RE_REPORT.md)) и синтезом теории пинч-анализа ([THEORY_DIGEST.md](THEORY_DIGEST.md)). Единый обзор проекта см. в [MASTER_PROJECT_DOC.md](MASTER_PROJECT_DOC.md).
> **Принцип разделения:** расчётная термодинамика, графика/UI и системный слой ОС строго разделены. Модуль ИИ-ассистента (`crates/hint-ai`) **отложен** до полной реализации и отладки инженерного ядра и рабочей станции.

---

## 1. Высокоуровневая архитектура системы

```mermaid
flowchart TB
    subgraph Frontend["UI Рабочей станции (ui/ — React 19 + TypeScript + Vite + Tailwind v4)"]
        Shell["Desktop Workbench Shell\nMenuBar · Toolbar · Docks · StatusBar"]
        Grid["Interactive Grid Diagram\nSVG/Canvas · Direct Manipulation · Splits · Loops"]
        Charts["ScientificChart Engine\nCC · GCC · Cascade · DFP · SuperTarget · Exergy · Retrofit"]
        Tables["Engineering Data Grids\nStreams · Exchangers · Utilities · Diagnostics · RPA · NAM"]
        Store["Workspace Store + Undo/Redo History"]
    end

    subgraph Bridge["Tauri v2 Runtime (src-tauri/)"]
        IPC["Typed IPC Commands\nProject · Targeting · HEN · Loops · Utilities · Exergy · Retrofit · Export"]
        FS["Native File I/O & Dialogs\n.int · .hitori.json · .hint.json · .dat · .svg · .html"]
    end

    subgraph Core["Расчётное ядро (crates/hint-core — 100% pure Rust, no UI deps)"]
        Model["model & document\nStreams (Linear/Latent/Non-Linear) · Utilities · Splits · IntegrityAreas"]
        IO["io / legacy_int\n.int v22 Import & Export · CP1251 · .hitori.json"]
        Pinch["pinch & utilities\nPTA · Stream ΔTi · Cascade · CC/GCC · Pockets · Multiple Utilities · Utility Pinch"]
        Target["targeting\nBath Area (1-1 & 1-2) · N_min · N_shells (Ahmad-Smith) · Φ-weighted CAPEX · TAC · Threshold"]
        Thermal["thermal & cost_catalog\n10 HINT Nu Correlations · Wall/Fouling U · 22 HX / 33 Mat / 6 Press · Lang Factor"]
        Hen["hen & feasibility\nPDM · CP/N Rules · Stream Splits · Parametric Specs · T-Q Profiles · DFP · RPA"]
        Graph["loops & disturbances\nNAM · MaxTree · Loops/Paths · Energy Relaxation · Disturbances Matrix"]
        Adv["exergy · sensitivity · retrofit\nCarnot η_c · Exergy CC/GCC · Sensitivity · Area Efficiency α · Network Pinch"]
        Report["report\nHTML / Markdown Engineering Report Builder"]
    end

    Shell --> Store
    Grid --> Store
    Charts --> Store
    Tables --> Store
    Store <--> IPC
    IPC <--> Core
    FS <--> IO
    FS <--> Report
```

---

## 2. Принципы проектирования

1. **Единый источник истины (Single Source of Truth):**
   - Фронтенд **никогда не дублирует** термодинамические расчёты. Любое изменение проекта (`WorkspaceDocument`) отправляется в Rust через Tauri IPC и возвращает атомарный типизированный снимок `WorkspaceAnalysis` (< 1–3 мс на типовых задачах из 5–50 потоков).
   - История **Undo / Redo** строится на иммутабельных снимках `WorkspaceDocument` на стороне UI-стора — отмена/повтор любого действия (перемещение ТО, сплит, сдвиг по петле, правка потока) гарантированно консистентна.
2. **Точность + преемственность с HINT 2.2:**
   - Полная обратная совместимость со старыми файлами `.int` (импорт, а на следующем этапе и экспорт) с корректной перекодировкой `Windows-1251` → `UTF-8`.
   - Открытый, версионируемый и читаемый формат `.hitori.json` (с полной обратной совместимостью `.hint.json`) для новых проектов.
   - Двойной контур верификации: **Golden-тесты** против оригинального `IntEn.exe` (допуск `1e-4`), полная сверка формул и таблиц через **Ghidra 12.2** ([GHIDRA_RE_REPORT.md](GHIDRA_RE_REPORT.md)) + теоретические тесты по примерам из монографии Смита и др. (2000).
3. **Zero-Friction Standalone дистрибуция:**
   - Десктопный бинарник `Hitori.exe` собирается как автономный исполняемый файл (`cargo build --release -p hitori-app --features custom-protocol`), не требующий установки ActiveX, Runtime-фреймворков или регистрации `.ocx` в реестре Windows 11.
4. **Оффлайн-устойчивость сборки:**
   - Минимум внешних зависимостей в `hint-core` (`serde`, `serde_json` — без тяжёлых сетевых/C-библиотек). Научная графика и Grid Diagram пишутся на чистом TypeScript/SVG/Canvas с полным контролем внешнего вида и векторного экспорта.

---

## 3. Детальная структура Cargo Workspace

```text
hitori/ (локальная папка hinttoR/)
├── Cargo.toml                  # Workspace: crates/hint-core, src-tauri
├── crates/
│   └── hint-core/              # Независимая библиотека расчётов (Rust 2024)
│       ├── src/
│       │   ├── lib.rs
│       │   ├── model.rs        # Project, Stream (linear/latent/piecewise), PhysicalProps, Utility, IntegrityArea
│       │   ├── document.rs     # WorkspaceDocument (.hitori.json / .hint.json v2)
│       │   ├── cp1251.rs       # Декодер/кодер Windows-1251 <-> UTF-8
│       │   ├── legacy_int.rs   # Парсер (и в v2.1 экспортёр) .int v22 (истинный 212-байтный заголовок)
│       │   ├── pinch.rs        # PTA, stream-specific ΔT_i, Heat Cascade, CC, GCC, карманы, пороговые задачи
│       │   ├── utilities.rs    # Множественные утилиты, UGCC, Combine/Fit, утилитные пинчи, КПД печи
│       │   ├── thermal.rs      # 10 корреляций Nu/h (HINT), стенка/загрязнения, U, F_T(R,P)
│       │   ├── cost_catalog.rs # 22 типа ТО, 33 материала, 6 давлений (Ghidra), CEPCI 390.6, Lang Factor, φ-веса
│       │   ├── targeting.rs    # Bath Area (1-1 и 1-2), N_min, N_shells (Ahmad-Smith), AP/BP CAPEX, Super-Targeting
│       │   ├── feasibility.rs  # PDM Above/Below Pinch, CP-таблица, матрица пар, авто-подсказка сплитов, CP-отношения
│       │   ├── hen.rs          # Сетка ТО, параметрические привязки, сплиты, T-Q профили, DFP, диагностика, RPA
│       │   ├── loops.rs        # NAM (+ .dat), MaxTree, Loops & Paths, сдвиг ΔQ, Cost Analysis, Disturbances Matrix
│       │   ├── exergy.rs       # [NEW] Carnot η_c, Exergy CC/GCC, σT_0, таблица необратимости по ТО
│       │   ├── retrofit.rs     # [NEW] Площадь-Энергия A(E), эффективность α (const/inc), окупаемость, Network Pinch
│       │   ├── sensitivity.rs  # [NEW] Параметрический анализ сети + Plus/Minus диагностика
│       │   └── report.rs       # [NEW] Генератор структурированных HTML / Markdown отчётов
│       └── tests/
│           ├── sample_int_files.rs   # Golden-тесты на 9 реальных .int-файлах
│           └── smith_textbook.rs     # [NEW] Эталонные примеры из Смита (2000): 1-2 секции, БСК, DFP, RPA, Exergy, Retrofit
├── src-tauri/                  # Тонкий десктопный хост Tauri v2
│   ├── src/
│   │   ├── lib.rs              # Регистрация IPC-команд и плагинов
│   │   ├── commands/           # Разбито по доменам: io.rs, analysis.rs, hen.rs, loops.rs, tools.rs
│   │   └── main.rs
│   └── tauri.conf.json
├── ui/                         # Новая рабочая станция (см. docs/UI_UX_SPEC.md)
└── docs/                       # Полная инженерная и проектная документация
```

---

## 4. Покрытие модулей `hint-core` v2 (Статус реализации)

Ядро `hint-core` обновлено до v2 (**23/23 теста проходят, 0 предупреждений `clippy`**), все ключевые пробелы v1 закрыты:

| Модуль / Возможность | Реализовано в v2 | Остаток / Бэклог | Статус |
| :--- | :--- | :--- | :-: |
| **`legacy_int.rs`** | Истинный **212-байтный заголовок**, экономика (`op_cost`, `h_util`, `interest_rate`, `lang_factor`, `payback_years`), 20 физсвойств, `CP1251`, кусочно-линейные потоки, автоопределение `°C`/`K` | Формат всех 8 секций `.int` v22 расшифрован в Ghidra ([INT_FORMAT.md](INT_FORMAT.md) v0.3); реализация чтения ТО/сплитов/утилит и экспорта `.int` в v2.1 | **Готово (потоки), v2.1 (полный `.int`)** |
| **`pinch.rs`** | PTA, потоковые вклады $\Delta T_i$, детектор пороговых задач ($\Delta T_{\text{порог}}$), выделение **карманов рекуперации БСК**, **DFP**, фильтрация по **`Integrity Areas`** | — | **Готово** |
| **`utilities.rs`** | Множественные уровни утилит, UGCC, автоподгонка `fit_utilities_to_gcc`, детекция **утилитных пинчей**, расчёт печи (`evaluate_furnace`) | — | **Готово** |
| **`targeting.rs`** | Bath Area 1–1 и 1–2 ($F_k$), точное число секций 1–2 (**Ahmad–Smith** + $A_{\text{секц,max}}$), разбиение CAPEX AP/BP, $\phi$-веса для разнородных материалов, детектор топологических скачков | Опциональный режим аннуитета HINT 2.2 (см. [GHIDRA_RE_REPORT.md](GHIDRA_RE_REPORT.md) §4) | **Готово** |
| **`hen.rs`** | Постановка ТО (`AbovePinch`/`BelowPinch`/`FromInlets`), сплиты, $F_T$, RPA, 3 золотых правила, **$T$-$Q$ профили ТО**, **DFP-сегменты**, проверка зон целостности | **v2.1 (`feat/hint-exact-hx-and-splits`):** параметрические ТО (4 режима × 5 типов концов `Dialog 138` + решатель сети 500 проходов), интервальный сплит DAG (`Dialogs 151/152` + `Calculate temperatures`), все 7 правил `Run Status` | **Готово (v2.0) → Апгрейд v2.1** |
| **`thermal.rs` + `cost_catalog.rs`** | Все **10 корреляций теплоотдачи HINT** (`Nu`/`h`), поверочный расчёт стенки/загрязнений (НПЗ), каталог ТО, **CEPCI 1999 = `390.6`**, **Lang Factor** (9 статей × 3 типа) | **v2.1:** замена приближённых констант на точные 22 типа ТО, 33 материала ($0.606 A^{0.13} F_M^{0.57}$) и 6 давлений из Ghidra | **Готово (v2.0) → Синхронизация v2.1** |
| **`loops.rs`** | NAM (+ `.dat`), MaxTree, поиск петель и путей, `apply_shift`, `analyze_shift_cost`, **Матрица передачи возмущений (`DisturbancesMatrix`)** | — | **Готово** |
| **`exergy.rs`** | Фактор Карно $\eta_c$, $T_{LM}$, **Exergy CC**, **Exergy GCC**, $\sigma T_0$ и таблица `Target vs Installed` (`Rational Efficiency`) по ТО (сверена с Табл. 8.2 Смита) | — | **Готово** |
| **`retrofit.rs`** | Кривая `Площадь — Энергия` $A(E)$, эффективность $\alpha$ (`ConstantAlpha`/`IncrementalAlpha`), срок окупаемости, диагностика **Сетевого пинча** и 4 структурные модификации | — | **Готово** |
| **`sensitivity.rs` + `report.rs`** | Параметрический анализ чувствительности + эластичности, подсказки **Plus/Minus** по потокам, генератор 6-секционных **HTML / Markdown** отчётов | — | **Готово** |

---

## 5. Контракт IPC (`src-tauri` ↔ `ui`)

Чтобы интерфейс работал мгновенно и без лишних round-trip'ов:
1. **Единая команда расчёта `analyze_workspace(document, options)`** возвращает полный объект `WorkspaceAnalysis` (каскад, СК, БСК + карманы, утилитные пинчи, целеуказание 1-1/1-2, DFP, реализуемость, оценка сети + $T$-$Q$ профили всех ТО, диагностика, RPA, NAM, петли/пути, эксергия при включении).
2. **Тяжёлые / параметрические команды вызываются по запросу:**
   - `sweep_dt_min_cmd` — кривые супертаргетинга и поиск $\Delta T_{\min,\text{opt}}$ / $\Delta T_{\text{порог}}$;
   - `fit_utilities_gcc_cmd` — автоматическое распределение множественных утилит по БСК;
   - `estimate_htc_cmd` / `estimate_cost_correlation_cmd` — мастера $h$ и стоимости;
   - `analyze_shift_cost_cmd` — кривая стоимости по петле/пути;
   - `run_sensitivity_cmd` — параметрический прогон чувствительности;
   - `analyze_retrofit_cmd` — целеуказание реконструкции и диагностика сетевого пинча;
   - `export_report_cmd` / `export_int_cmd` — экспорт отчёта и файлов.
3. **Команды мутации с валидацией в Rust:** `place_exchanger_cmd`, `update_exchanger_cmd`, `remove_exchanger_cmd`, `set_stream_split_cmd`, `apply_loop_path_shift_cmd`, `auto_calculate_split_temps_cmd`.

---

## 6. Дорожная карта пересборки приложения (Phased Rebuild Plan)

Вся работа ведётся в ветках от `dev` по [docs/GIT_WORKFLOW.md](GIT_WORKFLOW.md):

1. **Фаза A — Документация и аудит (`docs/theory-audit-and-architecture`) — ВЫПОЛНЕНО:**
   - `docs/THEORY_DIGEST.md`, `docs/HINT_ORIGINAL_SPEC.md`, `docs/INT_FORMAT.md`, `docs/ARCHITECTURE.md`, `docs/UI_UX_SPEC.md`, обновлённые `README.md` и `DEVLOG.md`.
2. **Фаза B — Апгрейд ядра `hint-core` v2 (`feat/core-v2-upgrade`) — ВЫПОЛНЕНО:**
   - Истинный 212-байтный парсер `.int` + экономика и 20 физсвойств;
   - Потоковые $\Delta T_i$, пороговые задачи, карманы БСК, множественные утилиты и утилитные пинчи;
   - Целеуказание числа секций 1–2 ($N_{\text{секц}}$ Ahmad–Smith), AP/BP CAPEX, $\phi$-веса, DFP, $T$-$Q$ профили аппаратов;
   - Модули `thermal.rs`, `cost_catalog.rs`, `exergy.rs`, `retrofit.rs`, `sensitivity.rs`, `report.rs`, `disturbances` в `loops.rs` + 23 теста (включая 7 эталонных тестов по Смиту 2000) и 22 IPC-команды в `src-tauri/`.
3. **Фаза C — Полная пересборка рабочей станции UI v2 (`feat/ui-workstation-v2`) — ВЫПОЛНЕНО:**
   - Каркас Desktop Workbench (светлая тема Engineering Paper + тёмная тема, MenuBar, Toolbar, сворачиваемые доки `Проводник`, `Инспектор`, `Нижний док`, `StatusBar`, `Undo/Redo`, `Split View`);
   - Новая **интерактивная Grid Diagram** с прямым соединением потоков, подсветкой $CP$-реализуемости, визуальными ветвями сплитов, шинами утилит и контурами петель;
   - Единый движок графиков `ScientificChart` (8 инженерных диаграмм + $T$-$Q$ профиль ТО в инспекторе);
   - 6 модальных мастеров (`h`, Поверочный расчёт НПЗ, Стоимость + Lang Factor, PDM-помощник, Зоны целостности, Отчёт HTML/MD).
4. **Фаза D — Релиз v0.2.0-preview и полный реверс-инжиниринг в Ghidra 12.2 — ВЫПОЛНЕНО:**
   - [x] Ребрендинг в **Hitori**, минималистичный логотип, сборка автономного `Hitori.exe` (`--release --features custom-protocol`, 10.2 МБ) и публикация `v0.2.0-preview` на GitHub;
   - [x] Полный реверс-инжиниринг `Hint/IntEn.exe` в Ghidra 12.2: декомпилированы `CCambiador` + `Dialog 138`, `CCorrienteBifurcada` + `Dialogs 151/152`, точные таблицы 22/33/6 стоимостей, целеуказание Бата/Холла и все 8 секций `.int` v22 ([GHIDRA_RE_REPORT.md](GHIDRA_RE_REPORT.md), [INT_FORMAT.md](INT_FORMAT.md) v0.3).
5. **Фаза D2 — Приведение ТО, сплитов, каталога стоимостей и `.int` к 100% паритету с HINT 2.2 (`feat/hint-exact-hx-and-splits`, релиз `v0.3.0`) — СЛЕДУЮЩИЙ ПРИОРИТЕТ:**
   - Параметрический конструктор ТО (`Dialog 138`: 4 режима × 5 типов концов + ручной ввод температур) и итеративный решатель сети (`solve_hen_network`, до 500 проходов + 7 правил `Run Status`);
   - Интервальное расщепление потоков (`Dialogs 151/152`: `T_from`, `T_to_1`, `T_to_2`, ползунок `% / m·cp / H`, расчёт $T_{\text{mix}}$, 4-сегментный граф и `Calculate temperatures`);
   - Точные таблицы 22/33/6 из Ghidra в `cost_catalog.rs` + полное чтение и экспорт `.int` v22.
6. **Фаза E (отложено по решению пользователя) — `crates/hint-ai`:**
   - Подключение ИИ-ассистента с tool-calling к уже стабильному ядру и интерфейсу.
