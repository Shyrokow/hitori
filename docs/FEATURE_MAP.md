# Карта функционала и UI оригинального Hint 2.2 (`IntEn.exe`)

Извлечено из PE-ресурсов (`RT_MENU`, `RT_DIALOG`, `RT_STRING`) файла `Hint/IntEn.exe` (Hint Version 2.2, May 2007, C++/MFC).

## 1. Внешние ActiveX-зависимости оригинала (полностью заменены в `Hitori`)
| Файл | Назначение в оригинале | Реализация в `Hitori v0.5.0` |
| :--- | :--- | :--- |
| `Cascada.ocx` | Визуализация теплового каскада | Нативный SVG-компонент `CascadeView` + расчёт PTA в `hint-core` |
| `ExtMSFlexGrid.ocx` + `Msflxgrd.ocx` | Таблицы потоков, ТО, утилит | Компактные CAD-таблицы `.cad-table` (React/TS) со вставкой Excel/TSV и вкладкой **«База vs Текущая»** |
| `ExtScript.ocx` + `msscript.ocx` | Вычисление пользовательских формул $H(T)$ | Встроенный zero-dep парсер `expr.rs` (`H = f(T)` / `T = f(H)`) + кусочно-линейные таблицы `(T, H)` (`Stream::piecewise`) |
| `Mschrt20.ocx` | Графики кривых и анализа $\Delta T_{\min}$ | Векторный движок `ScientificChart` (8+ диаграмм + конструктор `More Plots` X/Y + автономный экспорт SVG/PNG 3×/CSV + Split View подсветка) |
| `ScrollCtrl.ocx` | Скроллинг диаграммы сетки | Интерактивный `GridDiagramCanvas` (SVG с зумом, `Dialog 138`, независимым перетаскиванием узлов ТО с наклоном, 4-сегментными сплитами, `Shift+Click` петлями, ПКМ и `Format`) |
| `Msinet.ocx` | Рассылка/обратная связь 2007 г. | Не переносится |

---

## 2. Полная структура главного меню (`Menu 129`)

### `File` / `Edit` / `View`
* **File:** New, Open (`.int`), Save, Save As, Print, Print Preview, Printer Setup, Recent Files, Exit.
* **Edit:** Undo, Redo, Copy.
* **View:** Toolbars (Standard, Main, Diagram, Loops & Paths, Integrity Areas), Status Bar, **Stream Table**, **Object Viewer**.

### `Streams` (Потоки)
* **Add / Delete** (линейные $m \cdot c_p = \text{const}$ и нелинейные $H = f(T)$, $T = f(H)$).
* **Split:** New, Modify, Delete, Calculate temperatures.
* **Cascade** (Problem Table Algorithm, $\Delta T_{\min}$, минимальные горячие/холодные утилиты, пинч).
* **Feasibility:** Above Pinch, Below Pinch, Feasible Matches Table, «Use feasibility dialogs to define heat exchangers».
* **Area Target** (целевая площадь теплообмена).
* **Cost Target** (целевые капитальные, эксплуатационные и суммарные затраты).
* **Integrity Areas** (зоны целостности — группировка потоков).
* **Properties** (температуры, $h$, физические свойства, корреляции стоимости).

### `Heat Exchangers` (Теплообменники)
* **Add / Delete / Modify / Properties / Format**.
* **Errors** (проверка термодинамических и топологических ошибок).
* **Area & Cost** (расчёт площади и стоимости каждого ТО).
* **Results / Table** (сводные таблицы и детальные результаты по ТО).
* **Remaining Problem** (Remaining Problem Analysis — оценка штрафа на площадь/энергию).
* **Matches across the pinch** (поиск переноса тепла через пинч).

### `Utilities` (Утилиты)
* **Add / Delete / Properties / Table**.
* **Combine** (комбинирование нескольких уровней горячих/холодных утилит).
* **Cost** (расчёт эксплуатационных затрат, \$/год).
* **Show** (отображение на диаграммах).

### `Loops & Paths` (Петли и пути)
* **Add / Analysis** (перераспределение тепловой нагрузки по петле/пути и влияние на стоимость).
* **NAM & Maximum Tree** (Node Adjacency Matrix — матрица смежности узлов, экспорт в `.dat`).
* **Search / Previous / Next** (поиск и навигация по петлям и путям).
* **Disturbances** (Disturbances Transmission Matrix — матрица передачи возмущений).

### `Diagram` (Диаграммы)
* **Основные:** Composite Curves, Composite Curves with Utilities, Grand Composite Curve (GCC), Available Temperature Difference, **Grid Diagram**.
* **Эксергетические:** Exergy Composite Curves, Exergy Grand Composite Curves, Available Exergy.
* **Анализ по $\Delta T_{\min}$:** Energy Targets, Area Target, Pinch Temperature, Minimum Number of Heat Exchangers, Cost Targets (Operating / Capital / Total Cost), **More Plots** (произвольные оси X/Y).
* **Loops & Paths:** Cost Analysis in a Loop or Path.
* **Форматирование и экспорт:** Format, Export, Save.

### `Tools` (Инструменты)
* **Optimization:** Optimum $\Delta T_{\min}$.
* **Sensitivity:** Анализ чувствительности по дереву параметров (`Range` / `User-defined points`).
* **Exergy Analysis:** Эксергетический анализ ($T_{\text{amb}}$ в K).
* **Autosave** и **Report** (конструктор отчёта по всем разделам).

---

## 3. Ключевые диалоги с нетривиальными формулами (сверены в Ghidra 12.2)
Все перечисленные ниже диалоги и их расчётные функции полностью декомпилированы и зафиксированы в [docs/GHIDRA_RE_REPORT.md](GHIDRA_RE_REPORT.md):
1. **ID 138 (`Specifications`) и ID 151/152 (`Split Stream`):** 4 режима спецификации ТО × 5 типов концов + 4-сегментный граф интервального сплита.
2. **ID 306 / 307 / 308 — `Cost Correlation Estimation Wizard`:** точные 22 типа ТО `(a0, b0, c0, A_min, A_max)`, 33 материала ($F_{M,\text{eff}} = 0.606 A^{0.13} F_{M,\text{base}}^{0.57}$), 6 классов давления, база `CEPCI = 390.6`.
3. **ID 267 — `Lang Factor`:** 3 типа производств (`3.40 / 3.15 / 2.80`) × 9 статей CAPEX.
4. **ID 153 / 155 / 272 — `Area Target`, `Cost Target`, `Area and Cost`:** формула Бата 1–1, $\phi$-взвешивание Холла (1990) и точная формула годовой амортизации HINT 2.2.
5. **ID 156 — `Heat Transfer Coefficients`:** 10 корреляций `Nu`/`h` и 20 физических свойств.
6. **ID 249 / 317 — `Exergy Analysis` и ID 250 / 252 / 261 — `Sensitivity Analysis`:** карно-эксергия ТО (`FUN_00427b70/be0`) и сериализация сценариев (`CEscenario`).

---

## 4. Расширения `Hitori v0.5.0` сверх оригинального HINT 2.2
1. **Теория пинч-анализа (Смит и др. 2000):** 1–2 корпуса (Ахмад–Смит $F_T$ и целевое $N_{\text{shells}}$), карманы рекуперации БСК, детектор пороговых задач, DFP с наложением ТО, КПД печи, поверочный тепловой расчёт стенки и загрязнений (методика НПЗ), **Реконструкция** ($A(E)$, `Constant / Incremental α`, Сетевой пинч), диагностика **Plus/Minus**, переключатель аннуитета `StandardCrf` / `HintLegacy`.
2. **Современный CAD-интерфейс:** создание проектов с нуля (`Новый проект → Добавить поток`), независимое перетаскивание горячего/холодного узлов ТО вдоль потоков с наклоном и вертикальной привязкой, **Split View** с синхронной подсветкой потоков на СК и БСК, сравнение вариантов сети **«База vs Текущая»** (`ΔTAC` в Status Bar), RU/EN горячие клавиши, «Недавние файлы», 100% русская диагностика и автономный экспорт **SVG / PNG 3× / Markdown / HTML / CSV**.
3. **Встроенный ИИ и локальный MCP (`v0.4.0–v0.4.1`):** панель **`Hitori AI` (`Ctrl+I`)** с 15 инструментами к `hint-core` (Gemini AI Studio Free/Paid, OpenRouter `:free`, OpenAI, DeepSeek, Ollama, вставка скриншотов `Ctrl+V`, карточки «До / После») + автономный MCP-сервер **`hitori-mcp.exe`** (20 инструментов) для работы по подписке с живой синхронизацией `.hitori.json`.
