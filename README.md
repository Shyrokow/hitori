<p align="center">
  <img src="docs/assets/logo.svg" alt="Hitori Logo" width="84" height="84" />
</p>

<h1 align="center">Hitori</h1>

<p align="center">
  <b>Инженерная рабочая станция пинч-анализа и синтеза теплообменных сетей (HEN) на Rust + Tauri v2</b><br/>
  Современное переосмысление <b>HINT 2.2</b> (Universidad de Valladolid, 2000–2007)
</p>

---

## Ключевые цели проекта
1. **Полная замена легаси-стека** (32-битный C++/MFC + ActiveX `.ocx` 1998–2006 гг., требующие ручной регистрации в реестре Windows 11) на нативный 64-битный движок на **Rust** и автономный бинарник `Hitori.exe` на **Tauri v2**.
2. **Инженерная рабочая станция (CAD Workbench):** чистый высококонтрастный интерфейс вокруг интерактивной **Grid Diagram**, научные векторные диаграммы (СК, БСК с карманами, Каскад, DFP, Супертаргетинг, Эксергия, Реконструкция), табличные редакторы и инспектор аппаратов с $T$-$Q$ профилями.
3. **Строгая термодинамическая и экономическая точность:** опора на каноническую теорию пинч-анализа (Смит, Клемеш, Товажнянский, Капустенко, Ульев, 2000) и верификация 1-в-1 против оригинального `IntEn.exe` через Golden-тесты и точечную сверку формул.
4. **Полная совместимость с проектами `.int` v22** (чтение и **бинарный экспорт** всех 8 секций с перекодировкой `Windows-1251 ↔ UTF-8`) + современный открытый формат `.hitori.json` (с обратной совместимостью с `.hint.json`).

> **Текущее состояние (`v0.3.0`):** достигнут 100% функциональный и формульный паритет с оригинальным **HINT 2.2** (по итогам полного реверс-инжиниринга в Ghidra 12.2) при сохранении всех расширений Hitori v2: **17 модулей** чистого Rust-ядра **`hint-core`** (**38/38 тестов PASS**, **0 предупреждений Clippy**), **29 IPC-команд** Tauri v2, CAD-рабочая станция **Desktop Workbench** (параметрические ТО `Dialog 138`, интервальные 4-сегментные сплиты `Dialogs 151/152`, точные стоимости 22/33/6, поверочный решатель фикс. $UA$ `FUN_004265d0` и сетевая чувствительность, `Shift+Click` петли/пути, ПКМ-меню, `Grid Format`, `More Plots`, `Autosave` и печать) и автономный бинарник **`Hitori.exe`**.
> **Статус ИИ-модуля (`crates/hint-ai`):** намеренно отложен до окончания инженерной отладки.
> *(Ранее проект разрабатывался под рабочим названием `hinttoR` и был переименован в **Hitori**).*

---

## Полная документация проекта

| Документ | Назначение |
| :--- | :--- |
| **[docs/MASTER_PROJECT_DOC.md](docs/MASTER_PROJECT_DOC.md)** | **Мастер-документ всего проекта `Hitori`:** единая точка входа, паспорт, архитектура, сводка науки и Ghidra, матрица готовности `HINT 2.2 vs Hitori v2.0 vs v2.1` и полная дорожная карта |
| [docs/GHIDRA_RE_REPORT.md](docs/GHIDRA_RE_REPORT.md) | **Отчёт полного реверс-инжиниринга `IntEn.exe` в Ghidra 12.2:** точная спецификация ТО (`Dialog 138` + решатель сети), интервальный сплит (`Dialogs 151/152` + DAG), точные 22 типа ТО / 33 материала / 6 давлений, формулы Бата/Холла, карта адресов функций и план переработки `Hitori` |
| [docs/INT_FORMAT.md](docs/INT_FORMAT.md) | **Спецификация бинарного формата `.int` (v0.3, Ghidra-верифицировано):** полная байтовая карта всех 8 секций `CProyectoCascada::Serialize` (потоки, ТО, сплиты, шрифт, утилиты, зоны, сценарии) |
| [docs/THEORY_DIGEST.md](docs/THEORY_DIGEST.md) | **Прикладная выжимка теории пинч-анализа** (Смит и др. 2000, PinchTech, Kemper 2009, парогенератор НПЗ): все формулы, алгоритмы, таблицы $\Delta T_{\min}$, секции 1–2, DFP, RPA, Эксергия, Реконструкция и Сетевой пинч |
| [docs/HINT_ORIGINAL_SPEC.md](docs/HINT_ORIGINAL_SPEC.md) | **Полный аудит оригинала HINT 2.2 (`IntEn.exe`):** 11 меню, 87 диалогов, 10 корреляций `Nu`/`h`, 20 физсвойств, 22 типа ТО / 33 материала / 6 давлений, Lang Factor и фикс запуска `IntEn.exe` на Windows 11 |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | **Архитектура `Hitori` v2:** схема `hint-core` / `src-tauri` / `ui`, покрытие ядра, IPC-контракт и дорожная карта |
| [docs/UI_UX_SPEC.md](docs/UI_UX_SPEC.md) | **Спецификация интерфейса рабочей станции (UI/UX v2):** компоновка Desktop Workbench, тема «Engineering Paper», прямая работа на Grid Diagram и библиотека графиков |
| [docs/FEATURE_MAP.md](docs/FEATURE_MAP.md) | Краткая карта меню и ActiveX-замен оригинала |
| [docs/GIT_WORKFLOW.md](docs/GIT_WORKFLOW.md) | Стандарт веток (`main` / `dev` / `feat/*`), Conventional Commits и правила пуша |
| [docs/DEV_RUNBOOK.md](docs/DEV_RUNBOOK.md) | Шпаргалка сборки, тестов, Clippy и выпуска автономного `Hitori.exe` |
| [DEVLOG.md](DEVLOG.md) | Хронологический дневник разработки (все решения, находки и результаты) |

---

## Структура репозитория

```text
hitori/
├── crates/hint-core/      # Чистое расчётное ядро на Rust (17 модулей: PTA, Targeting, HEN+UA, Loops, Exergy, Retrofit, Expr, .int v22)
├── src-tauri/             # Десктопный хост Tauri v2 (29 IPC-команд, диалоги ОС, сборка Hitori.exe)
├── ui/                    # Фронтенд рабочей станции (React 19 + TypeScript + Vite 6 + Tailwind v4)
├── docs/                  # Вся инженерная, теоретическая и архитектурная документация + logo.svg
├── Cargo.toml             # Cargo workspace
└── DEVLOG.md              # Дневник разработки
```

---

## Быстрый старт сборки и проверки (Windows)

Установленное окружение: `rustc/cargo 1.100+`, `MSVC Build Tools 2022`, `Node.js 26+`, `pnpm 12+`, `OpenJDK 21`, `Python 3.12`.

```powershell
# 1. Тесты и строгий линтер расчётного ядра (оффлайн, кэш crates.io уже загружен)
cargo test --offline --workspace
cargo clippy --offline --workspace --tests -- -D warnings

# 2. Проверка типов и сборка фронтенда
pnpm --dir ui typecheck
pnpm --dir ui build

# 3. Сборка автономного исполняемого файла Hitori.exe в корне проекта
cargo build --offline --release -p hitori-app --features custom-protocol
Copy-Item target\release\hitori-app.exe .\Hitori.exe -Force
```

> **Безопасность репозитория:** оригинальные бинарники (`Hint/`), учебные и промышленные `.int`-файлы, PDF-учебники (`*.pdf`, `*.doc`), собранный `Hitori.exe` и секреты (`.env`) исключены через `.gitignore`.
