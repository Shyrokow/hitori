# Дневник разработки `Hitori` (ранее `hinttoR`) — DEVLOG

Здесь фиксируется вся история исследования оригинала, архитектурные решения, прогресс и следующие шаги.

---

## 2026-12-06 — День 1: Разведка оригинала, ресурсов `IntEn.exe` и формата `.int`

### Что сделано
1. **Идентификация программы:**
   * Изучена папка `Hint/` (`IntEn.exe`, 4 кастомных `.ocx`, 4 стандартных Microsoft ActiveX `.ocx`).
   * По метаданным PE (`Aplicación MFC IntEn`, `Dpto. Ingeniería Química`, `ProyectoCascada`) программа однозначно определена как **HINT Version 2.2 (May 2007)** — образовательное ПО для пинч-анализа и синтеза сетей теплообменников (Ángel Martín & Fidel A. Mato, Universidad de Valladolid, Испания).
2. **Извлечение структуры UI без запуска/декомпиляции:**
   * Написан Python-парсер PE-секции `.rsrc` для `IntEn.exe`.
   * Выгружены все **11 меню** и **87 диалоговых окон** (сохранено в [docs/FEATURE_MAP.md](docs/FEATURE_MAP.md)).
3. **Анализ формата проектных файлов `.int`:**
   * Проанализированы 9 реальных `.int`-файлов (выпарка, ректификация, сахарное производство, газофракционирование — от 1 до 17 потоков).
   * Установлено, что `.int` — бинарная сериализация **MFC `CArchive`**.
   * Подтверждена структура: **224-байтный заголовок** (версия `22`, `num_streams`, $\Delta T_{\min}$, дефолтные коэффициенты стоимости $a, b, c$, границы диаграммы) + **массив потоков** (322 байта на линейный поток + `CString` в `Windows-1251`) + блок `LOGFONT` (`Arial`) + опциональные блоки утилит/теплообменников.
   * Подробная спецификация записана в [docs/INT_FORMAT.md](docs/INT_FORMAT.md).
4. **Архитектура и документация:**
   * Выбран целевой стек: **Rust (`hint-core` + `hint-ai`) + Tauri v2 (React/TS)** с ИИ-ассистентом через tool-calling к расчётному ядру.
   * Согласована стратегия верификации точности: **Ghidra** (точечное чтение формул/таблиц коэффициентов) + **Golden-тесты** против оригинального HINT 2.2.
   * Созданы [README.md](README.md), [DEVLOG.md](DEVLOG.md), [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), [docs/FEATURE_MAP.md](docs/FEATURE_MAP.md), [docs/INT_FORMAT.md](docs/INT_FORMAT.md) и [.gitignore](.gitignore).
5. **Проверка окружения:**
   * Есть: `Git 2.56.1`, `Python 3.12.10`, `Node v26.14.0`.
   * Нужно установить: `Rust (rustup/cargo)`, `OpenJDK 21 + Ghidra`, `MSVC Build Tools` (если отсутствуют).
6. **Научная статья (Martín & Mato, 2008):**
   * Найден точный DOI: `10.1016/j.ece.2007.08.001` (*Education for Chemical Engineers*, Vol. 3, Issue 1, June 2008, pp. e6–e14). Прямого открытого PDF на `uva.es` нет; требуется либо OpenAlex/институциональный доступ, либо ручное добавление PDF в `docs/papers/`.

### Следующие шаги
* [x] Установить `rustup` (`rustc 1.100.1`, `cargo 1.100.1`) и `OpenJDK 21` (`Temurin 21.0.13`) — решена проблема с корневым сертификатом `GlobalSign Root R46` через `certutil`.
* [x] Зафиксировать первый коммит в Git (`main` → `dev`) и создать ветку `feat/hint-core-init` (идентичность `Shyrokow`).
* [x] Поднять Cargo workspace (`crates/hint-core`): модели, декодер `Windows-1251`, парсер `.int`, алгоритм пинч-анализа (PTA, тепловой каскад, фазовые переходы, Composite / Grand Composite Curves) и интеграционные тесты на всех 9 `.int`-файлах (`cargo check --tests` проходит без ошибок и предупреждений).
* [x] Установить **Visual Studio Build Tools 2022 (Desktop development with C++)** и прогнать `cargo test -- --nocapture` — **все 4 теста (включая все 9 реальных `.int`-файлов) успешно пройдены за 0.00с!**
  * `1.int` (12 потоков, $\Delta T_{\min}=18.5$): $Q_{H,\min}=1811.26$ кВт, $Q_{C,\min}=1810.27$ кВт, $T^*_{\text{pinch}}=50.75$ ($60.0 / 41.5$).
  * `Выпарка Быка...IntEn1` (6 потоков, $\Delta T_{\min}=8$): $Q_{H,\min}=395.39$ кВт, $Q_{C,\min}=81.20$ кВт, $T^*_{\text{pinch}}=88.0$ ($92.0 / 84.0$).
  * `Кагальник_1` (17 потоков, $\Delta T_{\min}=15$): $Q_{H,\min}=48899.96$ кВт, $Q_{C,\min}=50595.38$ кВт, $T^*_{\text{pinch}}=76.5$ ($84.0 / 69.0$).
  * `Ректификация Быка` (4 потока, $\Delta T_{\min}=10$): $Q_{H,\min}=78.79$ кВт, $Q_{C,\min}=43.38$ кВт, $T^*_{\text{pinch}}=30.0$ ($35.0 / 25.0$).
* [x] Сверить `1.int` со скриншотом Grid Diagram из оригинального HINT 2.2 и аналитическим балансом: все 12 потоков, пинч `60.0 | 41.5`, $Q_{H,\min} = 1811.263$ кВт и $Q_{C,\min} = 1810.266$ кВт совпали на 100% — закреплено как Golden-тест (`golden_test_1_int_matches_hint_2_2_screenshot_and_exact_balance`).
* [x] Ветка `feat/area-cost-targeting`: реализованы **Area Target** (Bath Formula с поддержкой фазовых переходов и сбалансированных кривых с утилитами), **$N_{\min}$** (Above / Below / MER / Overall), **Cost Target** (CAPEX / OPEX / TAC, аннуитет, Lang Factor), **свипы и оптимизация $\Delta T_{\min}$**, а также **Pinch Feasibility** (проверка критериев числа потоков и $CP$ выше и ниже пинча). Все 8 тестов и `cargo clippy --tests -- -D warnings` проходят чисто.
* [x] Добавлены [docs/GIT_WORKFLOW.md](docs/GIT_WORKFLOW.md) и [docs/DEV_RUNBOOK.md](docs/DEV_RUNBOOK.md) (единый стандарт веток, коммитов и шпаргалка окружения, перенесённые и адаптированные из проекта `site`).
* [x] Создан приватный репозиторий GitHub `Shyrokow/hinttoR` и запушены ветки `main` и `dev`.
* [x] Ветка `feat/core-hen-engine`: реализован полноценный **движок сети теплообменников (`hen.rs`)** по правилам HINT 2.2:
  * постановка **рекуперативных**, **нагревательных (Hot Utility)** и **охлаждающих (Cold Utility)** теплообменников (`place_above_pinch`, `place_below_pinch`, `place_from_inlets`, `add_exchanger_explicit`) со спецификациями `Duty`, `HotOutletTemp`, `ColdOutletTemp` и `TickOff`;
  * **разбиение потоков (`StreamSplit`)** и расчёт температуры смешения ветвей;
  * проверка **всех правил пинч-дизайна** и 2-го начала: `TEMP_CROSSOVER`, `DT_MIN_VIOLATION`, `WRONG_STREAM_KIND`, `OVER_ASSIGNED_DUTY`, **перенос тепла через пинч (`CROSS_PINCH_MATCH`)**, **холодная утилита выше пинча (`COLD_UTILITY_ABOVE_PINCH`)**, **горячая утилита ниже пинча (`HOT_UTILITY_BELOW_PINCH`)**;
  * расчёт $U$, $\Delta T_{\text{LM}}$, поправочного коэффициента $F_T$ для многокорпусных 1-2 ТО (Bowman-Mueller-Nagle), площади, CAPEX и OPEX;
  * **Remaining Problem Analysis** (прогноз энергетического и площадного штрафа для частично собранной сети);
  * протестировано на полной MER-сети с разбиением потоков (Linnhoff 4-stream) и на реальной 3-корпусной выпарной установке из `1.int` (2 рекуперативных + 1 нагреватель + 1 холодильник, штраф энергии = `0.00 кВт`). Итого **14/14 тестов** + строгий `cargo clippy --tests -- -D warnings` чисто.
* [x] Ветка `feat/core-loops-paths`: реализован модуль эволюции сети **Loops & Paths** (`loops.rs`):
  * **NAM (Node Adjacency Matrix)** с экспортом в `.dat` (`Export as .dat`) и подсчётом числа независимых петель по формуле Эйлера ($E - V + C$);
  * **Maximum Spanning Tree / Forest** (приоритет по максимальной тепловой нагрузке);
  * автоматический поиск всех **тепловых петель (`find_loops`)**, включая параллельные 2-аппаратные петли на мультиграфе и циклы длиной $\ge 4$;
  * автоматический поиск всех **тепловых путей (`find_paths`)** от горячей до холодной утилиты;
  * сдвиг тепловой нагрузки **`apply_shift`** (с пересчётом температур по потокам и удалением аппаратов при разрыве петли) и кривая **`analyze_shift_cost`** (`Loops & Paths -> Cost Analysis`).
  * Итого **16/16 тестов** за `0.00 с` и `cargo clippy --tests -- -D warnings` — 0 замечаний.
* [x] Ветка `feat/ui-tauri-mvp`: поднят первый полноценный десктопный интерфейс **Tauri v2 + React 19 + TypeScript + Tailwind v4**:
  * в `hint-core` добавлена полная `serde` / `serde_json` сериализация и модуль [document.rs](crates/hint-core/src/document.rs) (открытый формат `.hint.json`);
  * создан бэкенд `src-tauri/` с 12 IPC-командами, нативными диалогами Open/Save и сгенерированными иконками `icon.png` / `icon.ico`;
  * создан фронтенд `ui/`:
    * **Потоки и утилиты** — редактируемая таблица (UTF-8), утилиты, экономическая модель;
    * **Пинч и графики** — KPI, интерактивные SVG **Composite Curves**, **Grand Composite Curve**, **$\Delta T_{\min}$-свип и оптимизатор**, **Тепловой каскад** (замена `Cascada.ocx`) и **Feasibility**;
    * **Сетка ТО (`Grid Diagram`)** — визуальная схема в стиле HINT с пинч-пунктиром, постановкой рекуперативных/утилитных ТО (`TickOff` / `Q` / `T_out`, `AbovePinch` / `BelowPinch` / `FromInlets`), сплитом потоков, живой диагностикой ошибок и **Remaining Problem Analysis**;
    * **Петли и пути** — матрица `NAM` (+ экспорт `.dat`), `Maximum Tree`, разрыв петель в 1 клик, сдвиг по путям и график `Cost Analysis`.
  * Все проверки пройдены с 0 ошибок и 0 предупреждений: `pnpm --dir ui typecheck && pnpm --dir ui build`, `cargo test --offline --workspace` (16/16), `cargo clippy --offline --workspace --tests -- -D warnings`.
  * Собран и проверен первый автономный бинарник `hinttoR.exe` (`--release --features custom-protocol`, 10.31 МБ).

---

## 2026-12-06 — День 1 (Часть 2): Полный аудит HINT 2.2, синтез теории пинч-анализа и проектирование архитектуры v2

### Причины архитектурного разворота
По результатам проверки прототипа v1 принято решение:
1. **Полностью перепроектировать UI и архитектуру** — отказаться от «веб-дашборда с тёмными карточками» в пользу классической инженерной CAD-рабочей станции (**Desktop Workbench**) вокруг живой Grid Diagram.
2. **Отложить ИИ-модуль (`crates/hint-ai`)** до готовности полноценного расчётного ядра v2 и удобного интерфейса.
3. **Сначала глубоко разобрать оригинал `IntEn.exe` и теорию пинч-анализа** по 4 справочным источникам.

### Что сделано
1. **Изучены 4 теоретических и промышленных источника (добавлены в `.gitignore` локально):**
   * *Смит Р., Клемеш Й., Товажнянский Л.Л., Капустенко П.А., Ульев Л.М. «Основы интеграции тепловых процессов»* (Харьков, НТУ «ХПИ», 2000, 458 с. — извлечены все 459 страниц текста и разобраны гл. 1–9 + Приложения Д, Е + Глоссарий).
   * *Cheresources «Pinch Technology: Basics for the Beginners»* (`pinchtech.pdf`, 32 с.).
   * *Kemper / Desmet Ballestra «Energy Integration & Steam Economy»* (`Kemper IOMSA 2009 KC.pdf`, 43 с.).
   * *Поверочный тепловой расчёт парогенератора НПЗ* (`Парогенератор для НПЗ.doc`).
   * Создана прикладная формульная выжимка для ядра и UI: [docs/THEORY_DIGEST.md](docs/THEORY_DIGEST.md) (включая выявленные опечатки в печатном издании Смита 2000: знаменатель $P$ в (4.23), $\Delta T_{LM}$ vs $T_{LM}$ в (8.3), знак в (8.5–8.6)).
2. **Завершён глубокий статический аудит `Hint/IntEn.exe` ([docs/HINT_ORIGINAL_SPEC.md](docs/HINT_ORIGINAL_SPEC.md)):**
   * Детально проанализированы все **11 меню, 87 диалогов, таблица строк и секция `.data`** `IntEn.exe`.
   * Извлечены **все 10 корреляций теплоотдачи (`Nu`/`h`)**, **20 физических свойств** (с дефолтами воды), **22 типа теплообменников**, **26 материалов**, **5 классов давления (`150–900 psi`)**, база **CEPCI 1999 = `390.6`**, таблица **Lang Factor** (`3.40` / `3.15` / `2.80` по 9 статьям), встроенный LP-решатель (GLPK), все 9 диагностических ошибок/предупреждений и точная модель горячих клавиш Grid Diagram.
   * Задокументирован проверенный пользователем фикс запуска оригинального `IntEn.exe` на **Windows 11** (`for %i in (*.ocx) do C:\Windows\SysWOW64\regsvr32.exe "%i"` от администратора).
   * Сформирован точечный чек-лист из 5 функций для сверки в Ghidra.
3. **Уточнена бинарная спецификация `.int` до v0.2 ([docs/INT_FORMAT.md](docs/INT_FORMAT.md)):**
   * Установлен **истинный размер заголовка — 212 байт** (в v0.1 был сдвиг +12 байт на `mcp` и `is_cold` первого потока).
   * Расшифрованы поля экономики (`op_cost`, `h_util`, `interest_rate`, `lang_factor`, `payback_years`), все 20 физических свойств потока и запись теплообменника `CCambiador` в `Выпарка БыкаBackup_of_IntEn1.int.int` (`Cost = 5473.6597`, `Area = 0.9288` — совпадение по $a + b A^c$ до 13 знаков!).
4. **Спроектирована полная архитектура v2 и UI/UX спецификация:**
   * [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — полная модульная архитектура, Gap Analysis текущего `hint-core`, IPC-контракт и 4-фазный план чистой пересборки.
   * [docs/UI_UX_SPEC.md](docs/UI_UX_SPEC.md) — дизайн-система **«Engineering Paper»**, полноэкранный Desktop Workbench (MenuBar, Toolbar, Проводник, Инспектор с $T$-$Q$ профилями ТО, Нижний док, Split View, Status Bar) и интерактивная Grid Diagram с прямым соединением потоков.
   * Обновлён [README.md](README.md) и [.gitignore](.gitignore).

### Итоговый статус плана пересборки (Фазы B, C и сборка v2 `.exe`)
* [x] **Фаза B (`feat/core-v2-upgrade`, вмержено в `dev`):** полный апгрейд расчётного ядра `crates/hint-core` и IPC-слоя `src-tauri/`.
* [x] **Фаза C (`feat/ui-workstation-v2`, вмержено в `dev`):** чистая пересборка фронтенда `ui/` в CAD-рабочую станцию (**Desktop Workbench v2**).
* [x] **Фаза D (Часть 1 — автономный бинарник):** собран и верифицирован автономный `hinttoR.exe` v2 (`10.2 МБ`, `--release --features custom-protocol`, встроенный бандл `ui/dist`).
* [ ] **Фаза D (Часть 2 — дальнейшая верификация):** точечная сверка 5 таблиц стоимости и десериализации в Ghidra + экспорт обратно в бинарный `.int`.
* [ ] **Фаза E (отложено по решению пользователя):** `crates/hint-ai`.

---

## 2026-12-07 — День 2: Реализация ядра v2 (`hint-core`), CAD-рабочей станции (`ui/` v2) и выпуск `hinttoR.exe` v2

### Фаза B — Апгрейд вычислительного ядра `crates/hint-core` и `src-tauri/` (ветка `feat/core-v2-upgrade`)
1. **Модели и бинарный парсер `.int` (`model.rs`, `legacy_int.rs`, `document.rs`):**
   * Введены `TemperatureScale` (`Celsius`/`Kelvin`), 20 физических свойств потока (`PhysicalProperties` с дефолтами воды из HINT 2.2), `IntegrityArea`, `ProjectEconomics`, `AnalysisSettings` (`use_1_2_shells`, `x_p=0.9`, `max_shell_area=500`, `split_capex_above_below`, `t_ambient_k=298.15`, параметры реконструкции `existing_area_m2` / `existing_hot_utility_kw`).
   * Поток (`Stream`) расширен индивидуальным вкладом $\Delta T_i$ (`dt_shift`), термическим сопротивлением загрязнений (`fouling_m2k_per_w`), ссылкой на формулу `htc_correlation_id`, зоной целостности `integrity_area_id`, методами `effective_h()`, `enthalpy_at_temp()`, `temp_at_enthalpy()` и конструктором кусочно-линейных потоков `Stream::piecewise()`.
   * Парсер `legacy_int.rs` переведён на **истинный 212-байтный заголовок**: декодируются экономические параметры (`op_cost_hot/cold`, `h_hot/cold_util`, `t_offset`, `interest_rate`, `lang_factor`, `payback_years`), все 20 физических свойств потоков, имена `CP1251` → `UTF-8`, кусочно-линейные точки и автоматическое определение шкалы `°C`/`K`. На `1.int` точно прочитаны экономика (`300 / 30 $/кВт·год`, `2.4%`, `Lang = 1.0`, `4.5 года`) и все 12 потоков.
2. **Пинч-анализ, утилиты и целеуказание (`pinch.rs`, `utilities.rs`, `targeting.rs`):**
   * `pinch.rs`: поддержка индивидуальных $\Delta T_i$, классификация задач `PinchProblemKind` (`Pinched`, `ThresholdHotOnly`, `ThresholdColdOnly`, `BalancedZeroUtilities`), бисекция порогового $\Delta T_{\text{порог}}$ (`threshold_dt`), выделение **карманов рекуперации БСК** (`GccPocket`), **График движущих сил** (`DrivingForcePoint`), полные тепловые балансы и потоки каскада `heat_in`/`heat_out`.
   * `utilities.rs` *(новый)*: авторазмещение множественных уровней утилит на БСК (`fit_utilities_to_gcc`), ступенчатые кривые UGCC, детекция **утилитных пинчей** (`UtilityPinch`) и расчёт КПД и расхода топлива печи (`evaluate_furnace` по Смиту § 5.6).
   * `targeting.rs`: формула Бата для 1–1 и 1–2 аппаратов (`compute_area_and_shell_target`), точное число секций 1–2 по **Ахмаду–Смиту** (`shells_above/below/total` с ограничением `A_shell,max`), $\phi$-взвешенная площадь (`compute_phi_weighted_area_target`), разбиение CAPEX выше/ниже пинча, детектирование топологических скачков (`is_topological_jump`) и супертаргетинг (`sweep_dt_min_with_settings`, `optimize_dt_min_with_settings`).
3. **Теплотехника и каталог стоимостей (`thermal.rs`, `cost_catalog.rs`):**
   * `thermal.rs` *(новый)*: реализованы все **10 корреляций теплоотдачи HINT 2.2** (`HtcCorrelation`, `estimate_film_h`), поверочный тепловой расчёт по методике НПЗ (`verify_exchanger_thermal`: $1/U = 1/\alpha_1 + r_1 + \delta/\lambda + r_2 + 1/\alpha_2$ и запас на потери тепла) и точный расчёт $F_T$ / числа секций 1–2 (`ft_1_2_shells`, `ahmad_smith_shells_exact` — сверено с примером Смита, с. 138: `3.9 → 4 секции`).
   * `cost_catalog.rs` *(новый)*: таблица **Lang Factor** (3 типа производств: `3.40 / 3.15 / 2.80` × 9 статей), каталог из **23 типов аппаратов** (все 22 типа HINT + пластинчатый ТО), **14 материалов** ($F_M$), **5 классов давления** ($F_P$), индексация от базы **CEPCI 1999 = `390.6`** и $\phi$-фактор Смита (`mixed_spec_phi_factor`).
4. **Сеть ТО, граф, эксергия, реконструкция, чувствительность и отчёты (`hen.rs`, `loops.rs`, `exergy.rs`, `retrofit.rs`, `sensitivity.rs`, `report.rs`):**
   * `hen.rs`: добавлены индивидуальные **$T$-$Q$ профили каждого ТО** (`exchanger_tq_profile`, с поддержкой нелинейных потоков), сегменты ТО на DFP (`dfp_exchanger_segments`) и проверка зон целостности (`check_integrity_area_warnings`).
   * `loops.rs`: добавлена **Матрица передачи возмущений** (`build_disturbances_matrix`, кратчайшие направленные пути между потоками).
   * `exergy.rs` *(новый)*: фактор Карно $\eta_c = 1 - T_0/T$, $T_{LM}$ (`log_mean_temperature_k`), расчёт эксергии сегментов (сверен с Табл. 8.2 Смита: `-5.07 МВт`), Exergy CC, Exergy GCC, Target vs Installed и таблица рационального КПД по каждому ТО.
   * `retrofit.rs` *(новый)*: кривая «Площадь — Энергия» $A(E)$, эффективность площади $\alpha$, автовыбор метода `ConstantAlpha` / `IncrementalAlpha` (при $\alpha < 0.85$), срок окупаемости, диагностика **Сетевого пинча** и 4 структурные рекомендации.
   * `sensitivity.rs` *(новый)*: параметрический прогон (`DtMin`, `StreamSupplyTemp`, `StreamMcp`) с расчётом эластичностей и советчик **Plus/Minus** (Смит § 6.1).
   * `report.rs` *(новый)*: генератор структурированных 6-секционных инженерных отчётов в **HTML** и **Markdown**.
5. **Тесты и Tauri IPC (`tests/smith_textbook.rs`, `src-tauri/src/lib.rs`):**
   * Добавлены **7 эталонных тестов** по учебнику Смита (2000), методике НПЗ и 212-байтному парсеру `.int` — итого **23/23 теста** проходят за `< 0.1 с`, `cargo clippy --offline --workspace --tests -- -D warnings` — **0 предупреждений**.
   * В `src-tauri/src/lib.rs` зарегистрированы **22 типизированные IPC-команды** (`list_sample_int_files`, `open_int_file`, `open_json_file`, `save_json_file`, `save_text_file`, `new_demo_workspace`, `analyze_workspace`, `sweep_dt_min_cmd`, `place_exchanger_cmd`, `update_exchanger_cmd`, `remove_exchanger_cmd`, `set_stream_split_cmd`, `apply_loop_path_shift_cmd`, `analyze_shift_cost_cmd`, `estimate_htc_cmd`, `verify_exchanger_thermal_cmd`, `get_cost_catalog_cmd`, `estimate_cost_correlation_cmd`, `analyze_retrofit_cmd`, `run_sensitivity_cmd`, `evaluate_furnace_cmd`, `generate_report_cmd`).

### Фаза C — Полная пересборка фронтенда в CAD Desktop Workbench v2 (ветка `feat/ui-workstation-v2`)
Удалены устаревшие представления прототипа v1 и с нуля собран модульный интерфейс по спецификации [docs/UI_UX_SPEC.md](docs/UI_UX_SPEC.md):
1. **Дизайн-система «Engineering Paper» (`ui/index.html`, `ui/src/index.css`):** светлая CAD-палитра по умолчанию (`#FFFFFF` / `#F8FAFC` / `#F1F5F9`) + переключатель тёмной темы (`Graphite Dark`), табличные моноширинные числа `.num`, плотные инженерные таблицы `.cad-table` и компактные контролы `.cad-input` / `.cad-btn`.
2. **Типы и мост IPC (`ui/src/types/hint.ts`, `ui/src/api/tauriBridge.ts`):** полное 1-в-1 соответствие DTO ядра Rust и обёртки для всех 22 Tauri-команд и нативных диалогов сохранения/экспорта.
3. **Научный векторный графический движок (`ui/src/components/charts/ScientificChart.tsx`, `EngineeringCharts.tsx`):**
   * Единый SVG-движок с сеткой, «красивыми» делениями осей, заштрихованными зонами/полигонами, референсными линиями пинча, интерактивным перекрестием и экспортом **SVG / CSV**.
   * **8 инженерных диаграмм:** `CompositeCurvesView` (+ диаграмма сравнения тепла Kemper), `GccView` (+ изумрудные карманы рекуперации, таблица подгонки утилит и калькулятор печи), `CascadeView` (вертикальный тепловой каскад + таблица PTA), `DfpView` (DFP + наложенные отрезки установленных ТО), `SuperTargetView` (4-панельный оптимизатор $\Delta T_{\min}$ с отметками топологических скачков), `ExergyView` (Exergy CC, Exergy GCC, таблица КПД по ТО), `RetrofitView` (кривая $A(E)$, эффективность $\alpha$, окупаемость, Сетевой пинч и 4 модификации), `SensitivityView` (параметрический расчёт, подсказки Plus/Minus и Матрица возмущений).
4. **Интерактивная Grid Diagram (`ui/src/components/grid/GridDiagramCanvas.tsx`):**
   * Инструменты `Выбор / Соединить ТО / Сплит`, переключение раскладки (`По пинчу` / `В масштабе T`), шины утилит (`Shift+M`), визуальные параллельные ветви сплитов.
   * Прямое соединение потоков кликом на холсте с живыми бейджами реализуемости `✓ CP OK` / `⚠ CP`, всплывающим `QuickPlacePopover`, ползунком сплита, встроенной панелью сдвига нагрузки по выделенной петле/пути (`LoopShiftBar`), зумом и экспортом SVG.
5. **Панели рабочей станции и 6 инженерных мастеров (`dock/ProjectExplorer.tsx`, `dock/InspectorPanel.tsx`, `dock/BottomDock.tsx`, `modals/WorkstationModals.tsx`, `App.tsx`):**
   * **Desktop Workbench Shell (`App.tsx`):** верхнее меню (`Файл | Правка | Вид | Потоки | Теплообменники | Диаграммы | Справка`), тулбар с быстрым выбором `.int`, стеком **Undo/Redo** (до 40 шагов), вводом $\Delta T_{\min}$ и кнопкой **«Оптимум»**, режимом **Split View** (2 синхронизированные вкладки рядом, например `Сетка ТО` + `СК`/`БСК`/`DFP`), сворачиваемыми доками с изменением высоты нижней панели, строкой состояния (пинч, $Q_H/Q_C$, число ТО, площадь, штраф RPA) и горячими клавишами (`Ctrl+Z/Y/S/O/T/M/E`, `Shift+C/G/M`, `Esc`).
   * **Правый инспектор (`InspectorPanel.tsx`):** для выбранного ТО — параметры + встроенный график **$T$-$Q$ профиля с пинч-полосой** и запуск поверочного расчёта; для потока — редактор линейных и кусочно-линейных `(T, H)` точек + кнопки мастеров `h`, стоимости и сплита; для проекта — экономика и параметры 1–2 корпусов.
   * **Нижний док (`BottomDock.tsx`):** 6 вкладок (`Потоки` со вставкой из буфера Excel/TSV, `Теплообменники`, `Утилиты`, `Диагностика`, `Остающаяся задача RPA`, `Петли, Пути и NAM` с экспортом `.dat`).
   * **6 модальных окон (`WorkstationModals.tsx`):** Мастер коэффициента `h` (10 формул + 20 физсвойств), Поверочный тепловой расчёт НПЗ, Мастер стоимости (22 типа ТО, CEPCI) + таблица Lang Factor, Помощник реализуемости PDM (установка ТО в 1 клик), Зоны целостности (`Integrity Areas`), Генератор отчётов HTML/Markdown с предпросмотром.

### Верификация и сборка автономного `hinttoR.exe` v2
* `pnpm --dir ui typecheck`: **0 ошибок** (`tsc --noEmit`).
* `pnpm --dir ui build`: **1641 модуль, 0 ошибок** (`ui/dist/assets/index-BdVncP-u.js` 412.75 КБ, `index-BxPZoiM7.css` 21.54 КБ).
* `cargo test --offline --workspace`: **23/23 теста PASS** (13 unit + 3 `sample_int_files` + 7 `smith_textbook`).
* `cargo clippy --offline --workspace --tests -- -D warnings`: **0 предупреждений**.
* `cargo build --offline --release -p hinttor-app --features custom-protocol`: собран и скопирован в корень проекта **`hinttoR.exe` (`10 690 560 байт`, `10.2 МБ`)**. Проверено бинарно: содержит встроенный бандл `index-BdVncP-u.js` / `index-BxPZoiM7.css` и собран без `cfg(dev)` (запускается автономно без локального dev-сервера).

### Ребрендинг: `hinttoR` → `Hitori` и минималистичный логотип
* Проект и GitHub-репозиторий переименованы из `hinttoR` в **`Hitori`** (`https://github.com/Shyrokow/hitori`, публичный репозиторий).
* Создан минималистичный векторный логотип [docs/assets/logo.svg](docs/assets/logo.svg) (и [ui/public/logo.svg](ui/public/logo.svg)) — геометрическая буква **H** из красного горячего потока, синего холодного потока и янтарной перемычки с узлом пинч-точки; сгенерированы многоразмерные иконки `src-tauri/icons/icon.png` (256×256) и `src-tauri/icons/icon.ico` (16–256 px).
* Обновлены `src-tauri` (`hitori-app` / `com.shyrokow.hitori`), UI (`Hitori v2.0`, иконка в верхнем меню, сохранение `.hitori.json` с обратной совместимостью `.hint.json`), HTML/Markdown-отчёты и вся документация; собран автономный **`Hitori.exe`** и опубликован Pre-Release **`v0.2.0-preview`**.
* Подготовлена озвученная Full HD видеопрезентация `Hitori_Presentation.mp4` (47.7 с, локально в `.gitignore`).

---

## 2026-12-19 — День 3: Полный реверс-инжиниринг `Hint/IntEn.exe` в Ghidra 12.2

### Что сделано
По решению пользователя перед переделкой постановки теплообменников и расщепления потоков выполнен **полный целевой реверс-инжиниринг `Hint/IntEn.exe`** в **Ghidra 12.2** (с OpenJDK 25, проиндексированы все 8 251 функции) + дамп PE-ресурсов `RT_DIALOG` / `RT_DLGINIT`. Все находки задокументированы в [docs/GHIDRA_RE_REPORT.md](docs/GHIDRA_RE_REPORT.md) и [docs/INT_FORMAT.md](docs/INT_FORMAT.md) (v0.3):

1. **Точная модель теплообменников (`CCambiador`, `Dialog 138`, решатель `FUN_00454320`):**
   * Извлечены **4 режима спецификации** (`0`: `User supplied enthalpy`, `1`: `User supplied temperatures`, `2`: `Enthalpy to complete cold stream`, `3`: `Enthalpy to complete hot stream`) и **5 типов задания для каждого из 4 концов** (`0`: вычисляемая, `1`: граница потока, `2`: пользовательское число, `3`: пинч по индексу, `4`: связь с соседним ТО № X).
   * Декомпилирован итеративный решатель сети (до 500 проходов + частичная развязка концов), поверочный режим с фиксированным $UA$ (`FUN_004265d0`, бисекция до 2 000 шагов), формулы площади 1–1 (`FUN_00426ea0`), эксергии (`FUN_00427b70/be0`) и все **7 правил диагностики `Run Status`** (`FUN_00456eb0`).
2. **Точная модель интервального расщепления (`CCorrienteBifurcada`, `Dialogs 151 / 152`):**
   * Установлено, что HINT строит **4-сегментный граф подпотоков** (`Upstream [Ts..T_from]`, `Branch 1 [T_from..T_to1]`, `Branch 2 [T_from..T_to2]`, `Downstream [T_mix..Tt]`) с поддержкой **вложенных сплитов** (отрицательные ID), синхронизацией `ползунок / % / m·cp / H`, энтальпийным расчётом $T_{\text{mix}}$, изотермическим сплитом (`Dialog 152`) и автоподгонкой температур по установленным ТО (`Calculate temperatures` `WM_COMMAND 32859` → `FUN_0045f770`).
3. **Точные таблицы стоимости (`FUN_00426f50` / `FUN_0043b360`, `Dialogs 306–308`):**
   * Извлечены из IEEE-754 констант и `RT_DLGINIT` **все 22 типа ТО** `(a0, b0, c0, A_min, A_max)`, **все 33 материала** (`Carbon Steel` = индекс 4, для остальных $F_{M,\text{eff}} = 0.606 \cdot A^{0.13} \cdot F_{M,\text{base}}^{0.57}$ на ТО и $0.606 \cdot F_{M,\text{base}}^{0.57}$ на потоке), **6 классов давления** (`Full Vacuum` `1.05` .. `900 psi` `1.75`) и базовый **CEPCI = `390.6`**.
4. **Точные формулы целеуказания (`FUN_00453bd0`, `FUN_00458b80`, `FUN_0045a370`):**
   * Подтверждены формула Бата 1–1, метод Холла–Ахмада–Смита (1990) для $\phi$-взвешивания разнородных спецификаций и нестандартная формула годовой амортизации HINT 2.2 ($\text{Lang} \cdot \sum_{k=0}^{\lceil N \rceil - 1} (C_{\text{cap}}/N)(1+i)^k$).
5. **Полная расшифровка бинарного `.int` v22 (`FUN_0044da30`):**
   * Задокументированы все 8 секций файла: `Header`, `CCorriente`, `CCambiador`, `CCorrienteBifurcada`, `LOGFONT`, `CServicios`, `CAreaIntegridad` и `CEscenario`.
6. **Консолидация и синхронизация всей документации проекта:**
   * Создан единый мастер-документ проекта **[docs/MASTER_PROJECT_DOC.md](docs/MASTER_PROJECT_DOC.md)** (паспорт, карта всей документации, архитектура, сводка теории и Ghidra, матрица готовности `HINT 2.2 vs Hitori v2.0 vs v2.1`, сборка/тесты и дорожная карта).
   * Отчёт [docs/GHIDRA_RE_REPORT.md](docs/GHIDRA_RE_REPORT.md) дополнен Приложением А — картой ключевых адресов и функций `IntEn.exe`.
   * Синхронизированы со статусом `Hitori` v2.0 и итогами Ghidra все ранее созданные документы: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), [docs/HINT_ORIGINAL_SPEC.md](docs/HINT_ORIGINAL_SPEC.md), [docs/FEATURE_MAP.md](docs/FEATURE_MAP.md), [docs/UI_UX_SPEC.md](docs/UI_UX_SPEC.md), [docs/DEV_RUNBOOK.md](docs/DEV_RUNBOOK.md), [docs/GIT_WORKFLOW.md](docs/GIT_WORKFLOW.md) и [README.md](README.md).

### Фаза D2 — Этап 1 (`feat/core-exact-costs-and-formulas`): точные стоимости HINT 2.2, аннуитет и формулы `H(T) / T(H)`
Утверждён 6-этапный план внедрения всех возможностей HINT 2.2 до релиза **`v0.3.0`** (зафиксирован в [docs/MASTER_PROJECT_DOC.md](docs/MASTER_PROJECT_DOC.md) §8.1). Выполнен **Этап 1**:
1. **Точный каталог стоимостей (`crates/hint-core/src/cost_catalog.rs`):**
   * Заменены приближённые значения на точные IEEE-754 таблицы из `FUN_00426f50` / `FUN_0043b360`: **все 22 типа ТО** (`hint_index: 0..21`, + сохранён пластинчатый ТО как расширение Hitori), **все 33 материала** (`Carbon Steel = 4`, точная формула $F_{M,\text{eff}} = 0.606 \cdot A^{0.13} \cdot F_{M,\text{base}}^{0.57}$ при заданной площади $A$ и $0.606 \cdot F_{M,\text{base}}^{0.57}$ на уровне потока), **все 6 классов давления** (вкл. `Full Vacuum = 1.05`).
   * Добавлены `CostCorrelationSpec`, `CostCorrelationEstimate` (с проверкой $A \in [A_{\min}, A_{\max}]$ и предупреждением `area_warning`) и индексный расчёт `estimate_cost_correlation_by_spec`.
2. **Совместимость аннуитета (`document.rs`, `targeting.rs`, `hen.rs`):**
   * В `AnalysisSettings` добавлен переключатель `AnnualizationMode` (`StandardCrf` по Смиту по умолчанию vs `HintLegacy` — точный расчёт `FUN_0045a370`: $M_{\text{HINT}} = \frac{1}{N} \sum_{k=0}^{\lceil N \rceil - 1}(1+i)^k$, годовой CAPEX $= C_{\text{tot,HINT}} / N$). Применено единообразно в целеуказании и оценке сети ТО.
3. **Парсер уравнений нелинейных потоков (`crates/hint-core/src/expr.rs`, `model.rs`):**
   * Написан собственный zero-dep парсер математических выражений (`+ - * / ^`, научная нотация, `ln/log/log10/log2/exp/sqrt/abs/sin/cos/tan/pow/min/max`, `pi/e`, переменные `T/H/x`) и сэмплер `sample_stream_formula` для режимов `H = f(T)` и `T = f(H)` с нормализацией $H_0 = 0$ и проверкой физической монотонности.
   * В `Stream` добавлены обратно совместимые опциональные поля `enthalpy_formula` и `cost_spec`.
4. **Tauri IPC и UI (`src-tauri/src/lib.rs`, `WorkstationModals.tsx`, `InspectorPanel.tsx`):**
   * Обновлён `estimate_cost_correlation_cmd` (поддержка опорной площади `area_m2` и возврат `CostCorrelationEstimate`), добавлена команда `evaluate_enthalpy_formula_cmd`.
   * Обновлён **Мастер стоимости** (`CostAndLangModal`): 22+1 типов ТО, 33 материала, 6 давлений, поле опорной площади $A$, вывод $F_{M,\text{eff}}, F_P, \text{CEPCI}$ и предупреждение при выходе за $[A_{\min}, A_{\max}]$.
   * В **Инспекторе потока** добавлена кнопка `f(T)` (генератор нелинейной кривой по формуле `H = f(T)` или `T = f(H)`), в **Инспекторе проекта** — переключатель `Аннуитет CAPEX` (`CRF Смита` / `HINT 2.2`).
5. **Верификация Этапа 1:**
   * `cargo test --offline --workspace`: **30/30 тестов PASS** (+7 новых тестов на таблицы Ghidra, аннуитет `FUN_0045a370` и парсер формул).
   * `cargo clippy --offline --workspace --tests -- -D warnings`: **0 предупреждений**.
   * `pnpm --dir ui typecheck && pnpm --dir ui build`: **0 ошибок**.

### Фаза D2 — Этап 2 (`feat/hint-parametric-exchangers`): параметрические теплообменники (`Dialog 138`), решатель 500 проходов и 7 правил `Run Status`
1. **Параметрическая модель ТО и итеративный решатель (`crates/hint-core/src/hen.rs`, `model.rs`, `document.rs`, `loops.rs`):**
   * Добавлены структуры `ExchangerSpecMode` (`UserEnthalpy`, `UserTemperatures`, `ExhaustCold`, `ExhaustHot`), `TempEndpointSpec` (`Calculated`, `StreamBoundary`, `UserValue(f64)`, `Pinch(usize)`, `LinkedExchanger(usize)`) и `ParametricExchangerSpec` + поля `spec`, `cost_spec`, `is_solved` на `HeatExchanger` (полная обратная совместимость).
   * В `Stream` добавлена экстраполированная интерполяция `enthalpy_at_temp_extrapolated` / `temp_at_enthalpy_extrapolated` для точной диагностики выхода за границы потока.
   * Реализован итеративный топологический решатель `HeatExchangerNetwork::solve_network()` (до 500 проходов + частичная развязка связанных концов по `FUN_00425870..930` + фазовые переходы + диагностика `INDETERMINATE_SPEC` при циклах или двойном Tick-Off).
   * В `evaluate_with_pinches()` доведены до 100% паритета все **7 правил диагностики `Run Status` (`FUN_00456eb0`)**: добавлены `TEMP_OUT_OF_RANGE` (Правило #4), `OVERLAPPING_INTERVALS` (Правило #6 — сортировка ТО вдоль каждого потока/ветви) и `UTILITY_PINCH_CROSS` (Правило #2 — проверка переноса через все дополнительные и утилитные пинчи), а также расчёт стоимости с учётом `cost_spec` ($F_{M,\text{eff}}(A)$).
2. **Tauri IPC и UI в стиле HINT `Dialog 138` (`src-tauri/src/lib.rs`, `ExchangerSpecModal.tsx`, `GridDiagramCanvas.tsx`, `InspectorPanel.tsx`, `App.tsx`):**
   * `compute_analysis` автоматически прогоняет `solve_network(&util_pinch_temps)` и `evaluate_with_pinches` на каждом обновлении сети; добавлены IPC-команды `place_parametric_exchanger_cmd` и `preview_parametric_exchanger_cmd`.
   * Создан модальный диалог **[ExchangerSpecModal.tsx](ui/src/components/modals/ExchangerSpecModal.tsx)**: выбор сторон, 4 быстрых пресета, все 4 режима спецификации, матрица 2×2 из 5 типов концов (вкл. прямой ввод температур числами, выбор пинча и связку `Как у ТО №…`), мгновенный живой предпросмотр `Q`, 4 температур, $\Delta T_{\text{LM}}$, площади, CAPEX/OPEX и ошибок `Run Status` до сохранения.
   * Подключено к инструменту «Соединить ТО» и двойному клику по ТО на Grid Diagram, к Инспектору ТО и к меню `Теплообменники → Новый теплообменник (Dialog 138)…`.
3. **Верификация Этапа 2:**
   * `cargo test --offline --workspace`: **32/32 теста PASS** (+2 комплексных теста на все 4 режима, связку ТО, частичную развязку, циклический `INDETERMINATE_SPEC`, `TEMP_OUT_OF_RANGE` и `OVERLAPPING_INTERVALS`).
   * `cargo clippy --offline --workspace --tests -- -D warnings`: **0 предупреждений**.
   * `pnpm --dir ui typecheck && pnpm --dir ui build`: **0 ошибок**.

### Фаза D2 — Этап 3 (`feat/hint-ranged-splits`): интервальное 4-сегментное расщепление (`Dialogs 151/152`) и автоподгонка $T_{\text{mix}}$
1. **Интервальная 4-сегментная модель сплита (`crates/hint-core/src/hen.rs`):**
   * `StreamSplit` расширен обратно совместимыми полями `t_from`, `t_to_branches`, `t_mix`, `is_isothermal`, `parent_branch`.
   * Реализованы конструкторы `StreamSplit::ranged` (`Dialog 151`), `StreamSplit::isothermal` (`Dialog 152`), энтальпийный расчёт температуры смешения `compute_t_mix` ($H_{\text{mix}} = H(T_{\text{from}}) + \sum f_i (H(T_{\text{to},i}) - H(T_{\text{from}}))$ — работает точно и на нелинейных кусочно-заданных потоках), расчёт нагрузок всех 4 сегментов (`upstream_duty`, `branch_duty`, `downstream_duty`) и вложенное деление ветви `subdivide_branch` (до 4 параллельных ветвей).
   * Границы ветвей интегрированы в `solve_network()` (`StreamBoundary`, `ExhaustHot/Cold`) и `Run Status` Правило #4 (`TEMP_OUT_OF_RANGE`).
   * Реализована команда `auto_calculate_split_temperatures()` (точный аналог HINT `WM_COMMAND 32859` → `FUN_0045f770`): автоподгонка $T_{\text{from}}$ по входным ТО, $T_{\text{to},i}$ по ТО на ветвях, пересчёт энтальпийной $T_{\text{mix}}$ и перерешение сети.
2. **Tauri IPC и UI (`src-tauri/src/lib.rs`, `SplitStreamModal.tsx`, `GridDiagramCanvas.tsx`, `WorkstationModals.tsx`, `InspectorPanel.tsx`, `App.tsx`):**
   * Добавлены IPC-команды `set_ranged_split_cmd` и `auto_calculate_split_temps_cmd`.
   * Создан модальный диалог **[SplitStreamModal.tsx](ui/src/components/modals/SplitStreamModal.tsx)** в стиле `Dialogs 151/152`: ввод $T_{\text{from}}$ (с пресетами `От T_нач` / `От пинча`), синхронный ползунок и поля `% / m·cp / ΔH ветви`, независимые целевые температуры $T_{\text{кон}}$ для каждой ветви, добавление вложенных ветвей (до 4), живой расчёт $T_{\text{mix}}$ и кнопка **«Подогнать температуры по ТО»**.
   * На **Grid Diagram** реализована интервальная отрисовка 4 сегментов (кликабельные входной и выходной участки магистрали `branch: null`, точка деления $T_{\text{from}}$, параллельные ветви с $T_{\text{to}}$, узел смешения $T_{\text{mix}}$ с двойным кликом для настройки).
   * В окне **PDM Feasibility** добавлен двойной клик по именам потоков `H/C` и кнопка сплита, сразу открывающие `SplitStreamModal` на температуре пинча.
3. **Верификация Этапа 3:**
   * `cargo test --offline --workspace`: **33/33 теста PASS** (добавлен комплексный тест на нелинейный 4-сегментный сплит, сохранение энтальпии, вложенное подразделение, `auto_calculate_split_temperatures` и изотермический сплит).
   * `cargo clippy --offline --workspace --tests -- -D warnings`: **0 предупреждений**.
   * `pnpm --dir ui typecheck && pnpm --dir ui build`: **0 ошибок**.

### Фаза D2 — Этап 4 (`feat/parser-int-v22-full`): полное чтение и бинарный экспорт всех 8 секций `.int` v22
1. **Кодировщик `Windows-1251` (`crates/hint-core/src/cp1251.rs`):**
   * Добавлена функция `encode_cp1251(&str) -> Vec<u8>` с обратной таблицей маппинга для кириллицы (русский, украинский, белорусский), инженерных символов (`°`, `±`, `µ`, `×`, `–`, `—`) и заменой неподдерживаемых символов на `?` + unit-тест round-trip.
2. **Полный парсер и бинарный сериализатор `.int` v22 (`crates/hint-core/src/legacy_int.rs`):**
   * Переписан парсер в точном соответствии со структурой `CIntEnDoc::Serialize` из Ghidra (`docs/INT_FORMAT.md`): исправлен свап полей заголовка `0x8C = payback_years` и `0xA0 = interest_rate (%)`, реализовано полное чтение всех 8 секций (`Header 212 B`, `CCorriente` с переменным `n_hx × i32` + v22 `cost_spec`, `CCambiador` 328 B со всеми параметрическими флагами, `CCorrienteBifurcada` с 4-сегментным DAG `CNodo/CArista`, `LOGFONT 34 B`, `CServicios`, `CAreaIntegridad`, `CEscenario`).
   * Реализован бинарный экспортёр `write_int_v22` / `save_int_file` и загрузчик полного рабочего пространства `parse_int_workspace` / `load_int_workspace` (с сохранением обратной совместимости `parse_int_bytes` / `load_int_file`).
   * Подтверждён и задокументирован 445-байтный хвост `Выпарка БыкаBackup_of_IntEn1.int.int` (хвост старого резервного сохранения с записью `CCambiador`, где `Cost = 4600 + 920·0.928827^0.7 = 5473.6597`, совпадает с точностью `< 1e-3`).
3. **Tauri IPC и UI (`src-tauri/src/lib.rs`, `tauriBridge.ts`, `App.tsx`):**
   * `open_int_file` переведён на `load_int_workspace` (импортирует потоки, утилиты, сплиты, параметрические ТО и зоны целостности целиком); добавлена IPC-команда `export_int_file` и пункт меню **`Файл → Экспорт в HINT 2.2 (*.int)…`**.
4. **Верификация Этапа 4:**
   * `cargo test --offline --workspace`: **36/36 тестов PASS** (+3 новых теста: `round_trips_cyrillic_and_engineering_symbols`, `round_trips_full_8_section_int_v22_with_cyrillic_splits_exchangers_utilities_and_zones`, `int_v22_full_workspace_loader_and_round_trip_on_all_samples` на всех 9 реальных `.int`-файлах).
   * `cargo clippy --offline --workspace --tests -- -D warnings`: **0 предупреждений**.
   * `pnpm --dir ui typecheck && pnpm --dir ui build`: **0 ошибок**.

### Фаза D2 — Этап 5 (`feat/core-ua-simulation-and-sensitivity`): поверочная симуляция при фикс. $UA$ (`FUN_004265d0`) и сетевой анализ чувствительности (`CEscenario`)
1. **Поверочный решатель при фиксированном $UA$ (`crates/hint-core/src/hen.rs`):**
   * Реализована функция `simulate_exchanger_fixed_ua` — точный аналог HINT 2.2 `FUN_004265d0` (монотонная бисекция по нагрузке $Q$ до 2 000 итераций с точностью $< 10^{-6}$ K), расширенный на кусочно-нелинейные потоки, изотермические/фазовые стороны, доли ветвей сплитов и поправку $F_T$ для многокорпусных 1–2 аппаратов.
   * Добавлены методы `design_ua_map()`, `default_calc_sequence()` (топологическая сортировка вдоль потоков с учётом разветвлений и узлов смешения $T_{\text{mix}}$) и `HeatExchangerNetwork::simulate_fixed_ua()` (внешняя сходимость до 200 проходов с демпфированием для рециклов, пересчётом температур ветвей/смешения и полной оценкой сети).
2. **Сетевой анализ чувствительности (`crates/hint-core/src/sensitivity.rs`):**
   * Добавлен генератор `SweepValues` (`Range { min, max, num_points: 2..150 }` и пользовательская таблица `Table(Vec<f64>)`) для обоих режимов анализа.
   * Реализована функция `run_network_sensitivity` (паритет HINT `CEscenario`): заморозка проектных $UA_i$ (с опциональными `ua_overrides`), параметры `DtMin`, `StreamSupplyTemp`, `StreamMcp` и парные процентные режимы **`T/T %/%`** (`TempTempPct`) и **`T/mcp %/%`** (`TempMcpPct`), пользовательский порядок обхода ТО (`calc_sequence`), фиксация температур/нагрузок каждого ТО и детекция температурных пересечений на каждой точке скана.
3. **Tauri IPC и UI (`src-tauri/src/lib.rs`, `hint.ts`, `tauriBridge.ts`, `EngineeringCharts.tsx`):**
   * Добавлены IPC-команды `simulate_fixed_ua_cmd`, `run_sensitivity_sweep_cmd` и `run_network_sensitivity_cmd`.
   * В `SensitivityView` добавлен переключатель режимов **«Целевые показатели»** / **«Поверочная симуляция сети (Фикс. UA)»**, выбор **«Диапазон (2..150)»** / **«Таблица значений»**, парные режимы `T/T %/%` и `T/m·cp %/%`, поле порядка обхода ТО, кнопка мгновенного **«Поверочного снимка (Фикс. UA)»** с таблицей по каждому аппарату, а также графики сетевых утилит/рекуперации и выходных температур выбранного ТО + `min ΔT`.
4. **Верификация Этапа 5:**
   * `cargo test --offline --workspace`: **38/38 тестов PASS** (+2 комплексных теста: точное воспроизведение 6-аппаратной MER-сети Линнхоффа со сплитами и 2-корпусного $F_T$ при проектном $UA$ + отклик на возмущение $T_s$, а также тест сетевой чувствительности по диапазону, таблице и парным режимам).
   * `cargo clippy --offline --workspace --tests -- -D warnings`: **0 предупреждений**.
   * `pnpm --dir ui typecheck && pnpm --dir ui build`: **0 ошибок**.

### Фаза D2 — Этап 6 (`feat/ui-hint-ux-polish` → релиз **`v0.3.0`**): полировка CAD UX, сборка `Hitori.exe` и релиз
1. **Интерактивные инструменты Grid Diagram (`GridDiagramCanvas.tsx`):**
   * Реализован **ручной выбор петель и путей `Shift + Клик`** по любым теплообменникам (рекуперативным, нагревателям, холодильникам) с чередованием знаков `+ΔQ / −ΔQ`, инверсией знаков `±`, автоматическим расчётом физических пределов сдвига и мгновенным применением из встроенной панели `LoopShiftBar`.
   * Добавлены **контекстные меню ПКМ (`onContextMenu`)** для потоков (свойства, сплит `Dialog 151`, Мастер `h`, Мастер стоимости, удаление), теплообменников (спецификация `Dialog 138`, добавление в ручную петлю/путь, поверочный расчёт НПЗ, удаление) и утилит (свойства, удаление).
2. **Форматирование диаграмм и конструктор графиков (`GridFormatAndPlotsModals.tsx`):**
   * Создан диалог **`Grid Format`** (`Вид → Формат сеточной диаграммы…` и кнопка на панели сетки): настройка размера шрифта (`8..14 px`), шага потоков (`38..74 px`), зазора ветвей сплита, 3 пресета (`Компактный`, `Стандарт HINT`, `Презентация`) и переключатели видимости 4 температур ТО, табличек `Q`, линий пинча/УТП, `m·cp` и остатков нагрузок (с сохранением в `localStorage`).
   * Создан конструктор произвольных графиков **`More Plots`** (`Диаграммы → More Plots…`): выбор источника данных (`Потоки`, `Установленные ТО`, `Свип ΔT_min`, `Тепловой каскад`), осей `X` и до 3 серий `Y1/Y2/Y3`, сортировка по `X` и экспорт в **SVG / CSV**.
3. **Автосохранение, печать и релизная упаковка (`App.tsx`, `index.css`, `Cargo.toml`, `tauri.conf.json`, `package.json`):**
   * Реализован настраиваемый таймер **`Autosave`** (`Выкл / 1 / 2 / 5 мин`) в `localStorage` с индикатором времени в Status Bar и баннером восстановления черновика при повторном запуске.
   * Добавлена чистая инженерная вёрстка печати **`@media print`** и команда **`Файл → Печать…` (`Ctrl+P`)**.
   * Версия проекта синхронизирована до **`0.3.0`**, пересобран автономный бинарник **`Hitori.exe`**, синхронизирована вся документация (`MASTER_PROJECT_DOC.md`, `FEATURE_MAP.md`, `README.md`, `DEVLOG.md`), ветка `dev` слита в `main` и оформлен релиз **`v0.3.0`**.
4. **Итоговая верификация `v0.3.0`:**
   * `cargo test --offline --workspace`: **38/38 тестов PASS**.
   * `cargo clippy --offline --workspace --tests -- -D warnings`: **0 предупреждений**.
   * `pnpm --dir ui typecheck && pnpm --dir ui build`: **0 ошибок**.
   * Автономный `Hitori.exe` (`--release --features custom-protocol`) собран и обновлён в корне проекта.

### Релиз `v0.3.1` (`feat/project-authoring-workflow`): полноценное создание проектов с нуля и ручной ввод потоков
По запросу пользователя приложение переведено из режима «просмотр примеров» в полноценный рабочий инструмент для проектирования своих систем с нуля:
1. **Чистый старт и API пустого проекта (`crates/hint-core/src/document.rs`, `src-tauri/src/lib.rs`):**
   * Добавлены `WorkspaceDocument::empty(...)` и IPC-команда `new_empty_workspace` (30 IPC-команд итого) с настройкой названия, шкалы температур (`°C / K`), $\Delta T_{\min}$, базовых утилит (Пар + Охл. вода) и экономики, плюс тест `empty_workspace_analyzes_cleanly_without_panics_or_nans` (39/39 тестов PASS).
   * При запуске `Hitori` сразу открывает чистый новый проект с интерактивной стартовой панелью прямо на холсте `GridDiagramCanvas` (примеры `.int` и демо-проект по-прежнему доступны в 1 клик в тулбаре и меню).
2. **Мастер нового проекта и Мастер ввода потоков (`ProjectAuthoringModals.tsx`):**
   * **`NewProjectModal` (`Ctrl+N` / кнопка «+ Новый»):** выбор имени, шкалы `°C/K`, $\Delta T_{\min}$, температур/цен базовых утилит, Ланга, ставки, срока службы и аннуитета с переходом сразу в ввод потоков.
   * **`StreamEditorModal` (кнопка «+ Поток» / двойной клик по потоку):** 4 режима задания потока (`По m·cp`, `По нагрузке Q`, `Фазовый переход T=const`, `Кусочно-нелинейный / Формула H(T)`), автоопределение Горячий/Холодный, ввод `h`, индивидуального $\Delta T_i/2$ и $r_f$, потоковый ввод **«Добавить и ещё один»** без закрытия окна.
3. **Прямое табличное редактирование как в Excel (`BottomDock.tsx`, `InspectorPanel.tsx`):**
   * Ячейки **Таблицы потоков** (`Имя`, `T_s`, `T_t`, `ΔH`, `m·cp`, `h`) и **Таблицы утилит** сделаны редактируемыми прямо в таблице (фиксация по `Enter`/`Blur`, сохранение `m·cp` и автоматический знак `ΔH` при смене температур).
   * Внизу Таблицы потоков добавлена строка **быстрого ввода `+`** (`Имя · T_s · T_t · m·cp/|Q| · h` → `Enter`), а вставка **`Из Excel`** теперь распознаёт и `ΔH`, и `m·cp` с уведомлением о числе вставленных строк.
   * В Инспекторе потока числовые поля переведены на фиксацию по `Enter`/`Blur` и добавлена кнопка «Открыть мастер потока…».
4. **Верификация `v0.3.1`:** `cargo test --offline --workspace` (**39/39 PASS**), `clippy -D warnings` (**0**), `tsc --noEmit` + `vite build` (**0**), пересобран `Hitori.exe`.

### Релиз `v0.3.2` (`fix/standalone-svg-and-png-export`): исправление экспорта SVG и добавление экспорта PNG (3×)
1. **Причина проблемы в старом экспорте SVG:**
   * Прежний экспорт сериализовал DOM `<svg>` как есть с CSS-переменными `var(--hot)`, `var(--cold)`, `var(--bg-paper)` и т.д. В автономных `.svg`-файлах эти переменные не определены, из-за чего линии потоков исчезали (`stroke: none`), а заливки блоков, утилит и выделения превращались в сплошные чёрные прямоугольники (`fill: #000`).
2. **Новый модуль автономного экспорта (`ui/src/utils/svgExport.ts`, `src-tauri/src/lib.rs`, `tauriBridge.ts`):**
   * Реализован `buildStandaloneSvg()`: разрешает **все** CSS-переменные `var(--...)` в SVG 1.1-совместимые hex-цвета (`#rrggbb` + `fill-opacity`/`stroke-opacity` для `rgba(...)`), встраивает сплошной бумажный фон, шрифты (`Segoe UI` / `Cascadia Mono`), заголовок/подзаголовок, легенду, и вырезает служебные элементы UI (рамки выделения, перекрестия курсора, невидимые хитбоксы).
   * Добавлена Tauri-команда `save_binary_file` и экспорт в **чёткий растровый PNG (3× DPI)** — `exportSvgToPngFile()`.
3. **Интеграция по всему интерфейсу (`GridDiagramCanvas.tsx`, `ScientificChart.tsx`, `InspectorPanel.tsx`):**
   * Кнопки **`SVG`** и **`PNG`** добавлены на **Сеточной диаграмме (Grid Diagram)**, на **всех 8 научных графиках** (СК, БСК, DFP, Супертаргетинг, Эксергия, Реконструкция, Чувствительность, More Plots) и на **индивидуальном $T$-$Q$ профиле ТО** в Инспекторе.
   * Расширена левая область подписей на Grid Diagram (`X_LEFT = 175`) для аккуратного отображения длинных названий утилит.
4. **Верификация `v0.3.2`:** `cargo test --offline --workspace` (**39/39 PASS**), `clippy -D warnings` (**0**), `tsc --noEmit` + `vite build` (**0**), пересобран `Hitori.exe`.

### Релиз `v0.3.3` (`fix/modal-backdrop-and-project-wizard-flow`): исправление закрытия модальных окон и перехода к вводу потоков
1. **Исправлено ложное закрытие всех модальных окон при выделении текста мышью:** во всех 8 оверлеях (`ProjectAuthoringModals`, `ExchangerSpecModal`, `SplitStreamModal`, `GridFormatAndPlotsModals`, `WorkstationModals`, `App`) обработчик `onClick={onClose}` заменён на `onMouseDown={(e) => { if (e.target === e.currentTarget) onClose(); }}` — теперь протяжка выделения текста за границу поля ввода никогда не закрывает окно, а обычный клик вне окна по-прежнему работает.
2. **Исправлен немедленный переход «Новый проект → Ввод потоков»:** убран лишний вызов `onClose()` в `NewProjectModal.submit`, который сбрасывал `setModal("streamEditor")` сразу после создания проекта; расширена колонка «Шкала температур» (`°C (Цельсий)` не обрезается), а в `StreamEditorModal` добавлен живой список уже добавленных потоков проекта с быстрым удалением.
3. **Верификация `v0.3.3`:** `tsc --noEmit` + `vite build` (**0 ошибок**), `cargo test --offline --workspace` (**39/39 PASS**), пересобран `Hitori.exe`.

### Релиз `v0.3.4` (`feat/drag-exchangers-and-ru-hotkeys`): перетаскивание ТО вдоль потоков и горячие клавиши для RU/EN раскладок
1. **Перетаскивание теплообменников влево/вправо вдоль потоков (`hen.rs`, `GridDiagramCanvas.tsx`, `App.tsx`):**
   * В `HeatExchanger` добавлено обратно совместимое поле `diagram_x: Option<f64>` (сохраняется в `.hitori.json`, Undo/Redo, Autosave и SVG/PNG экспорте).
   * На `GridDiagramCanvas` любой теплообменник (рекуперативный, нагреватель, холодильник) можно плавно перетаскивать мышью влево/вправо строго в границах своего потока или ветви сплита (60fps + вертикальная направляющая + пункт ПКМ «Сбросить позицию по потоку (авто)»).
2. **Универсальные горячие клавиши (RU + EN через `e.code`) и быстрое сохранение (`App.tsx`):**
   * Все сочетания клавиш переведены на физические коды клавиш (`e.code`), поэтому `Ctrl+S`, `Ctrl+Shift+S`, `Ctrl+N`, `Ctrl+O`, `Ctrl+Z`, `Ctrl+Y`, `Ctrl+P`, `Ctrl+D`, `Ctrl+H`, `Ctrl+Shift+E`, `Delete`, `Ctrl + / − / 0` работают одинаково на **русской и английской** раскладках.
   * `Ctrl+S` теперь сохраняет прямо в текущий `.hitori.json` без повторного окна выбора файла (с уведомлением в Status Bar), а `Ctrl+Shift+S` открывает «Сохранить как…».
3. **Верификация `v0.3.4`:** `cargo test --offline --workspace` (**39/39 PASS**), `clippy -D warnings` (**0**), `tsc --noEmit` + `vite build` (**0**), пересобран `Hitori.exe`.

### Релиз `v0.3.5` (`feat/independent-hx-node-drag`): независимое перетаскивание горячего и холодного узлов ТО (наклон как в HINT)
1. **Независимые координаты узлов ТО (`crates/hint-core/src/hen.rs`, `ui/src/types/hint.ts`, `GridDiagramCanvas.tsx`):**
   * В `HeatExchanger` добавлены поля `diagram_x_hot: Option<f64>` и `diagram_x_cold: Option<f64>` (обратная совместимость с `diagram_x`).
   * На `GridDiagramCanvas` верхний (горячий) и нижний (холодный) кружки рекуперативного ТО теперь перетаскиваются **независимо влево/вправо по своим потокам** — соединительная линия плавно наклоняется/поворачивается, табличка нагрузки `Q` движется по центру отрезка, а перетаскивание за саму линию или табличку `Q` сдвигает оба узла синхронно.
   * Работает мягкая магнитная привязка к вертикали (`±5 px` с зелёной направляющей), перетаскивание доступно сразу без выхода из режима `+Теплообменник`, а в ПКМ-меню добавлены пункты **«Выровнять вертикально»** и **«Сбросить позицию по потоку (авто)»**.
2. **Верификация `v0.3.5`:** `cargo test --offline --workspace` (**39/39 PASS**), `clippy -D warnings` (**0**), `tsc --noEmit` + `vite build` (**0**), пересобран `Hitori.exe`.

### Релиз `v0.3.6` (`fix/ru-diagnostics-localization`): полная русификация диагностики и ошибок расчётного ядра
1. **Локализация всех оставшихся англоязычных сообщений (`hen.rs`, `feasibility.rs`, `loops.rs`, `cost_catalog.rs`, `legacy_int.rs`):**
   * Переведены на русский все ранние диагностические сообщения `HenIssue.message` (`DT_MIN_VIOLATION`, `TEMP_CROSSOVER`, `CROSS_PINCH_MATCH`, `COLD_UTILITY_ABOVE_PINCH`, `HOT_UTILITY_BELOW_PINCH`, `FT_INFEASIBLE`, `OVER_ASSIGNED_DUTY`, `WRONG_STREAM_KIND`), рекомендации PDM в `feasibility.rs` и все пользовательские тексты ошибок валидации `Err(...)` при сохранении машинных кодов `code` для обратной совместимости и тестов.
2. **Человекочитаемые названия кодов диагностики в UI (`hint.ts`, `InspectorPanel.tsx`, `BottomDock.tsx`, `ExchangerSpecModal.tsx`):**
   * Добавлен словарь `formatIssueCode()` для всех 13 диагностических кодов (например, `DT_MIN_VIOLATION` → **«Нарушение ΔT_min»**, `TEMP_CROSSOVER` → **«Температурное пересечение»**, `CROSS_PINCH_MATCH` → **«Перенос тепла через пинч»**); исходный код сохранён во всплывающей подсказке `title`.
3. **Верификация `v0.3.6`:** `cargo test --offline --workspace` (**39/39 PASS**), `clippy -D warnings` (**0**), `tsc --noEmit` + `vite build` (**0**), пересобран `Hitori.exe`.

### Фаза E — Релиз `v0.4.0` (`feat/ai-assistant`): встроенный ИИ-ассистент `Hitori AI` (`crates/hint-ai`)
1. **Новый крейт `crates/hint-ai` (zero external HTTP/TLS bloat):**
   * Нативный Windows-транспорт [`http.rs`](crates/hint-ai/src/http.rs) через `winhttp.dll` (TLS 1.3, системные сертификаты, автоматический прокси/VPN для облачных API и прямой обход прокси для `localhost`/`127.0.0.1` Ollama/LM Studio, 100% оффлайн-сборка).
   * Двойной адаптер протоколов [`providers.rs`](crates/hint-ai/src/providers.rs): нативный **Google Gemini Interactions API (`POST /v1/interactions`)** со схемой `steps`, `previous_interaction_id` и актуальными моделями (`gemini-4-hydrogen`, `gemini-4-neon`, `gemini-4-carbon`, `gemini-3.5-flash-lite`) + **OpenAI-совместимый API (`/chat/completions`)** для **OpenAI**, **OpenRouter**, **DeepSeek**, **локального Ollama** и пользовательских серверов (BYOK, ключи хранятся только локально).
   * **15 инженерных инструментов над `hint-core` ([`tools.rs`](crates/hint-ai/src/tools.rs)):**
     * *Аналитика (read-only):* `get_workspace_summary`, `check_pinch_feasibility`, `preview_exchanger`, `optimize_dt_min`, `find_loops_and_paths`, `simulate_fixed_ua`, `analyze_exergy_and_retrofit`.
     * *Синтез и правки в песочнице:* `import_project_data` (импорт из текста, таблиц и скриншотов), `update_project_settings`, `add_or_update_stream`, `add_or_update_utility`, `split_stream`, `place_exchanger`, `remove_exchanger`, `apply_loop_or_path_shift`.
   * Все мутации выполняются на изолированной копии `WorkspaceDocument`, проверяются решателем `hint-core` и возвращаются в виде **`ProposedChangeSet`** с точным сравнением KPI **«До / После»** ($Q_H$, $Q_C$, рекуперация, площадь, TAC, ошибки/предупреждения).
2. **Tauri IPC и выдвижная правая панель (`src-tauri/src/lib.rs`, `AiAssistantPanel.tsx`, `App.tsx`, `InspectorPanel.tsx`, `BottomDock.tsx`):**
   * Добавлены 3 асинхронные IPC-команды (`ai_provider_presets_cmd`, `ai_test_connection_cmd`, `ai_chat_turn_cmd` через `spawn_blocking`).
   * В правой панели рабочей станции добавлен переключатель **Инспектор / ИИ-ассистент**, кнопка **«ИИ»** в тулбаре и горячая клавиша **`Ctrl+I`** (работает на RU и EN раскладках).
   * Реализованы: выбор провайдера/модели и тест подключения (`⚙`), **безопасный режим с подтверждением** (карточка «До / После» + «Применить к проекту» / «Отклонить») + переключатель **«Авторежим»** (с откатом по `Ctrl+Z`), вставка скриншотов таблиц по **`Ctrl+V`** или через файл, сворачиваемая трассировка вызовов `hint-core` и контекстные кнопки **«Спросить ИИ»** на всех диагностических предупреждениях.
3. **Верификация `v0.4.0`:** `cargo test --offline --workspace` (**43/43 PASS**, вкл. сквозные тесты циклов Gemini Interactions и OpenAI tool-calling), `clippy -D warnings` (**0**), `tsc --noEmit` + `vite build` (**0**), пересобран `Hitori.exe`.

### Релиз `v0.4.1` (`feat/mcp-server-and-free-tier-ux`): локальный MCP-сервер для подписок (`hitori-mcp.exe`) + быстрый старт Free Tier
1. **Новый крейт `crates/hint-mcp` → автономный бинарник `hitori-mcp.exe` (MCP JSON-RPC 2.0 over stdio):**
   * Реализован легковесный локальный MCP-сервер с нулевыми лишними зависимостями и **20 инженерными инструментами** над `hint-core`: 5 инструментов работы с файлами и отчётами (`open_project_file` для `.hitori.json` / `.int`, `create_new_project`, `save_project_file`, `export_int_v22_file`, `generate_engineering_report`) + все 15 аналитических и синтезирующих инструментов из `hint-ai`.
   * Позволяет работать с Hitori по уже оплаченной подписке в **Gemini CLI**, **Claude Desktop**, **Cursor** или **Antigravity** без дополнительных расходов на API.
2. **Удобный онбординг Free Tier + вкладка «Подписка (MCP)» + живая синхронизация файла (`AiAssistantPanel.tsx`, `src-tauri/src/lib.rs`, `App.tsx`):**
   * В `hint-ai` добавлены пресеты бесплатных моделей (**Google AI Studio Free Tier**: `gemini-3.5-flash-lite`, `gemma-4-31b-it`; **OpenRouter `:free`**; локальный **Ollama**), ссылки получения ключа и кликабельные чипы моделей, обнаруженных после проверки подключения.
   * В настройках панели `Hitori AI` добавлена вкладка **«Подписка (MCP)»** с автоопределением пути к `hitori-mcp.exe` и кнопками копирования готовых JSON-конфигов для **Gemini CLI**, **Claude Desktop** и **Cursor / Antigravity**.
   * В `App.tsx` добавлено отслеживание внешнего изменения открытого `.hitori.json` (через `get_file_mtime_cmd`) с баннером **«Обновить проект»** в 1 клик (с сохранением истории `Ctrl+Z`).
3. **Верификация `v0.4.1`:** `cargo test --offline --workspace` (**44/44 PASS**, вкл. полный сквозной тест MCP-сервера), `clippy -D warnings` (**0**), `tsc --noEmit` + `vite build` (**0**), собраны оба автономных бинарника: **`Hitori.exe`** и **`hitori-mcp.exe`**.

### Фаза D3 — Релиз `v0.5.0` (`feat/perf-and-ux-polish`): оптимизация скорости/размера, code-splitting и UX-полировка
1. **Оптимизация сборки и размера бинарников (`Cargo.toml`, `src-tauri/src/lib.rs`, `src-tauri/tauri.conf.json`):**
   * В `[profile.release]` включены `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = "symbols"`, `panic = "abort"`:
     * **`Hitori.exe` уменьшен с `12.05 МБ` до `6.22 МБ` (−46%)**;
     * **`hitori-mcp.exe` уменьшен с `1.76 МБ` до `1.21 МБ` (−32%)**.
   * **8 ресурсоёмких IPC-команд** (`analyze_workspace`, `sweep_dt_min_cmd`, `analyze_retrofit_cmd`, `run_sensitivity_cmd`, `run_sensitivity_sweep_cmd`, `simulate_fixed_ua_cmd`, `run_network_sensitivity_cmd`, `generate_report_cmd`) переведены на фоновые потоки `tauri::async_runtime::spawn_blocking` — интерфейс не блокируется даже на крупных сетях.
   * В `tauri.conf.json` добавлены ассоциации файлов `.int` / `.hitori` и метаданные бандла.
2. **Code-splitting фронтенда (`ui/vite.config.ts`, `ui/src/App.tsx`, `ui/src/types/hint.ts`):**
   * Настроены `manualChunks` (`react-vendor`, `lucide-icons`, `tauri-api`) и ленивая загрузка (`React.lazy` + `Suspense`) для всех 8 графиков, панели `Hitori AI` и 12 модальных окон.
   * **Стартовый JS-чанк `index.js` сокращён с `579.9 кБ` до `172.4 кБ` (−70.3%)** при **0 предупреждений Vite**.
3. **UX-полировка (`App.tsx`, `GridDiagramCanvas.tsx`, `EngineeringCharts.tsx`, `BottomDock.tsx`):**
   * **«Недавние файлы»** (`localStorage`, до 8 проектов) в меню `Файл` и на стартовом экране пустого проекта.
   * **Перетаскиваемый ресайзер правой панели** (`280–620 px`, запоминает ширину) для комфортной работы с Инспектором и `Hitori AI`.
   * **Синхронная подсветка потока в Split View:** наведение на поток на `GridDiagramCanvas` подсвечивает его температурный диапазон на **Составных кривых** и **БСК (GCC)**.
   * **Сравнение вариантов сети «База vs Текущая»:** новая вкладка в нижнем доке («📌 Зафиксировать базу» → таблица дельт по $Q_H$, $Q_C$, рекуперации, площади, CAPEX, OPEX, TAC, числу ТО и кросс-пинчу + живой бейдж `ΔTAC` в Status Bar).
4. **Верификация `v0.5.0`:** `cargo test --offline --workspace` (**44/44 PASS**), `clippy -D warnings` (**0**), `tsc --noEmit` + `vite build` (**0 ошибок и 0 предупреждений чанков**).

### Итог и дальнейшие горизонты
* [x] **Фазы A–D2 (`v0.3.0` → `v0.3.6`):** 100% паритет с HINT 2.2 (Ghidra 12.2) + расширенная теория пинч-анализа, создание проектов с нуля, перетаскивание узлов ТО с наклоном, экспорт SVG/PNG 3×, полная русификация.
* [x] **Фаза E (`v0.4.0` → `v0.4.1`):** встроенный мульти-провайдерный ИИ-ассистент `Hitori AI` (`crates/hint-ai`) + локальный MCP-сервер `hitori-mcp.exe` (20 инструментов) для подписок с живой синхронизацией файла.
* [x] **Фаза D3 (`feat/perf-and-ux-polish` → `v0.5.0`):** оптимизация размера (`Hitori.exe` −46%, `hitori-mcp.exe` −32%), code-splitting UI (−70% стартового чанка), async `spawn_blocking`, «Недавние файлы», ресайз правой панели, Split View подсветка потоков и сравнение вариантов сети «База vs Текущая».
* [x] **Аудит и синхронизация всей документации (`docs/sync-v0.5.0-docs`):** обновлены `README.md`, `docs/MASTER_PROJECT_DOC.md`, `docs/ARCHITECTURE.md`, `docs/UI_UX_SPEC.md`, `docs/FEATURE_MAP.md`, `docs/DEV_RUNBOOK.md`, `docs/GIT_WORKFLOW.md`, `docs/GHIDRA_RE_REPORT.md`, `docs/INT_FORMAT.md` и `docs/THEORY_DIGEST.md` до единого состояния `v0.5.0`, зафиксирован список перспектив `v0.6+` в `MASTER_PROJECT_DOC.md §9`.
* [x] **Бесплатный стек UI/UX-кастомизации для ИИ-агентов (`AGENTS.md`, `DESIGN.md`, `.agents/skills/hitori-ui-design/SKILL.md`):** добавлены автоматические правила проекта, формальная дизайн-система (`Engineering Paper` + `Graphite Dark` + термодинамическая семантика для Stitch / UI-агентов) и локальный скилл `hitori-ui-design` (Tailwind v4 + Tauri v2 + бесплатный пайплайн Google Stitch + Modern Web Guidance + Chrome DevTools).

---

### Фаза D4 — Релиз `v0.5.1` (`feat/ui-modern-studio-redesign`, `2026-12-19`): редизайн интерфейса Modern AI-Studio
Проведён масштабный редизайн десктопной рабочей станции `ui/` (3 визуальные концепции в **Google Stitch**, утверждён гибрид **Canvas-First Studio** + **Luminous Technical Paper**) с полным сохранением Single Source of Truth (`crates/*`, `src-tauri/src/*`, `types/hint.ts`, `tauriBridge.ts`, `svgExport.ts` и `package.json` не затронуты):

1. **Отдельный стартовый экран (`Solo Launch Screen`) и максимизированное окно запуска (`App.tsx`, `src-tauri/tauri.conf.json`):**
   * В `tauri.conf.json` добавлено `"maximized": true` — окно `Hitori.exe` открывается на весь рабочий стол с сохранением стандартного заголовка и панели задач Windows.
   * При старте без потоков (`isLaunchScreen`) отображается чистая центрированная карточка запуска на точечной сетке `.canvas-paper-grid` (логотип Hitori, $\Delta T_{\min}$, переключатель светлой/тёмной темы, кнопки `+ Добавить поток…`, `Мастер проекта…`, `Открыть .hitori / .int`, `Демо-проект`, «Недавние файлы» и переход `Открыть рабочую станцию →`). Автоматически переходит в рабочую станцию при добавлении потока, загрузке файла/демо, восстановлении черновика или вызове `Ctrl+I`.
2. **Единая шапка `44 px` (`.studio-header`) и единая строка KPI (`32 px`, `App.tsx`):**
   * Три старые верхние полосы (меню `26 px` + тулбар `36 px` + вкладки `30 px`) объединены в одну компактную шапку `44 px` без горизонтального переполнения даже на `1280×800`: слева логотип, двухколоночное `Меню ▾`, `Сохранить` / `Undo` / `Redo` и название проекта; по центру сегментный переключатель (`Сетка ТО`, `СК`, `БСК`, `Каскад`, `DFP` + `Ещё ▾`); справа пилюля `ΔT_min + Опт.`, меню `Мастера ▾`, `Сплит`, переключение темы и градиентная кнопка `Hitori AI` (`Ctrl+I`).
   * Над холстом выводится тонкая строка KPI `32 px` (`Пинч`, $Q_{H,\min}$, $Q_{C,\min}$, $A_{\min}$ 1–1/1–2, $N_{\min}$/секции, `TAC`, `ΔTAC`, статус RPA/кросс-пинча), убрано дублирование KPI из `ProjectExplorer`. При `Split View` сверху правой панели появляется вторичная панель выбора графика (`30 px`).
3. **Контекстные сворачиваемые рельсы и переработка доков (`App.tsx`, `ProjectExplorer.tsx`, `InspectorPanel.tsx`, `BottomDock.tsx`, `AiAssistantPanel.tsx`):**
   * Правая панель по умолчанию свёрнута в вертикальный рельс **`36 px`** (кнопки раскрытия, `Hitori AI` и «Инспектор · Свойства») и **автоматически раскрывается** (`handleSelectEntity`) на вкладке «Инспектор» при выборе любого потока, ТО или утилиты (ширина `336 px`, ресайзер `280–620 px`).
   * Левый `ProjectExplorer` (`212 px`) сворачивается в рельс `34 px`, дополнен сеткой быстрого доступа 2×2 `Модули` (`PDM`, `Цены / Ланг`, `Зоны`, `Отчёт`) и футером `+ Поток` / `+ Утилита`.
   * В `InspectorPanel` свойства проекта сгруппированы в компактную сводку с кнопкой `Разобрать проект с Hitori AI` и двумя аккордеонами (`Экономика` + `Секции 1–2 и шкала`).
   * В `BottomDock` исправлен перенос вкладок: единая строка `36 px` с `whitespace-nowrap shrink-0` пилюлями (7 вкладок + индикаторы диагностики), высота по умолчанию `196 px`, сворачивается в кнопку `Таблицы ▲` в `Status Bar` (`26 px`).
   * В `AiAssistantPanel` обновлён заголовок (`--bg-ai-subtle` + градиентный бейдж), карточки приветствия/быстрых промптов и поле ввода.
4. **Плавающая капсула `GridDiagramCanvas`, обновлённые графики и единая система модалок (`GridDiagramCanvas.tsx`, `ScientificChart.tsx`, `modals/*.tsx`):**
   * Двухстрочная панель над `Grid Diagram` заменена на центрированную полупрозрачную плавающую капсулу `.floating-dock` (с кликабельным сбросом масштаба `100%`) на фоне `.canvas-paper-grid`; вся интерактивная SVG-логика (независимый наклон узлов ТО + привязка `±5 px`, 4-сегментные сплиты, `Shift+Click` петли, ПКМ, экспорт SVG/PNG 3×) полностью сохранена.
   * Все 12 модальных окон (`ProjectAuthoringModals`, `ExchangerSpecModal`, `SplitStreamModal`, `WorkstationModals`, `GridFormatAndPlotsModals` и `О программе`) унифицированы в стиле `rounded-xl` + `.studio-header` + `backdrop-blur-[2px]` с единой защитой фона (`mousedown === click`).
5. **Токены Studio и исправление каскада Tailwind CSS v4 (`ui/src/index.css`):**
   * Добавлены студийные токены для обеих тем (`--accent-soft`, `--bg-header-grad`, `--bg-ai-grad`, `--bg-ai-subtle`, `--bg-hero-glow`, `--bg-float`, `--bg-segmented`, `--dot-grid`, `--shadow-float`, `--shadow-popover`).
   * Все кастомные классы `.cad-*`, `.studio-*`, `.floating-dock`, `.ai-pill-btn` обёрнуты в `@layer components { ... }` + `flex-shrink: 0` для SVG-иконок (исправлен конфликт каскада Tailwind v4, сжимавший иконки внутри квадратных icon-only кнопок).
6. **Верификация (`feat/ui-modern-studio-redesign` → PR в `dev` и синхронизация `main`):**
   * Живой визуальный аудит в Chromium (Light `Engineering Paper` и Dark `Graphite Dark`, `1440×900` и `1280×800`, `0` ошибок консоли, `0` клиппинга).
   * `pnpm --dir ui typecheck` (`0` ошибок), `pnpm --dir ui build` (`0` предупреждений Vite, `index.js = 197.95 kB` / gzip `50.21 kB`), `cargo test --offline --workspace` (**44/44 PASS**), `cargo clippy --offline --workspace --tests -- -D warnings` (`0` предупреждений), пересобран `Hitori.exe` (`6.22 МБ`).
