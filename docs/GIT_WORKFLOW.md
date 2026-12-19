# Git Workflow & Правила коммитов — `Hitori`

Правила ветвления и оформления коммитов проекта (адаптированы из единого стандарта наших проектов).  
Главный принцип: **`main` — всегда стабильная рабочая ветка**, **`dev` — интеграционная ветка разработки**, новые задачи делаются в коротких тематических ветках, а изменения по ядру, ИИ, Tauri и фронтенду разделяются логически.

---

## 1. Структура веток

Не пушим новые фичи напрямую в `main`. Под каждую задачу создаём короткую ветку с префиксом области:

| Префикс ветки | Когда использовать | Примеры |
| :--- | :--- | :--- |
| `feat/core-...` | Новая математика/алгоритмы в `crates/hint-core` | `feat/core-hen-engine`, `feat/core-loops-paths` |
| `fix/core-...` | Исправление бага в расчётном ядре | `fix/core-lmtd-equal-dt` |
| `feat/parser-...` | Парсер `.int` и сериализация `.hitori.json` / `.hint.json` | `feat/parser-int-utilities`, `feat/parser-json-io` |
| `feat/ai-...` | ИИ-ассистент и tool-calling в `crates/hint-ai` | `feat/ai-copilot-tools`, `feat/ai-table-import` |
| `feat/mcp-...` | Локальный MCP-сервер `crates/hint-mcp` (`hitori-mcp.exe`) | `feat/mcp-server-and-free-tier-ux` |
| `fix/ai-...` | Исправление бага в ИИ-модуле | `fix/ai-streaming-retry` |
| `feat/tauri-...` | IPC-команды и нативная обвязка `src-tauri` | `feat/tauri-file-dialogs` |
| `feat/ui-...` | Интерфейс, графики, Grid Diagram (`ui/`) | `feat/ui-grid-diagram`, `feat/ui-composite-plots` |
| `fix/ui-...` | Исправление бага на фронтенде | `fix/ui-pinch-line-zoom` |
| `test/...` | Golden-тесты и сверка с оригинальным HINT 2.2 | `test/golden-kagalnik` |
| `docs/...` | Только документация (`README.md`, `DEVLOG.md`, `docs/*`) | `docs/ghidra-cost-tables` |
| `chore/...` | Конфиги, зависимости, CI (`.github/*`) | `chore/setup-ci`, `chore/update-deps` |

> Если задача затрагивает сразу несколько слоёв (например, ядро + Tauri + UI) — работаем в одной фиче-ветке (например, `feat/grid-diagram`), но **делим коммиты** отдельно на `core`, `tauri`, `ui` и `docs`.

---

## 2. Формат коммитов (Conventional Commits)

```text
<type>(<scope>): <краткое описание на английском или русском>
```

### Типы (`type`)
* `feat` — новая функциональность
* `fix` — исправление бага
* `perf` — оптимизация производительности и размера сборок
* `refactor` — переработка кода без изменения поведения
* `style` — правки CSS/вёрстки/форматирования без изменения логики
* `test` — добавление или обновление тестов (`cargo test`, Vitest)
* `docs` — изменения в `README.md`, `DEVLOG.md`, `docs/*`
* `chore` — зависимости, конфиги, GitHub Actions (`ci`)

### Области (`scope`)
* `core` — расчётное ядро (`crates/hint-core`)
* `parser` — импорт/экспорт `.int` и `.hitori.json` / `.hint.json`
* `ai` — ИИ-модуль (`crates/hint-ai`)
* `mcp` — локальный MCP-сервер (`crates/hint-mcp`)
* `tauri` — бэкенд-обвязка Tauri v2 (`src-tauri`)
* `ui` — веб-интерфейс (`ui/`)
* `ci` — GitHub Actions и сборка релизов
* *(без scope)* — корневые файлы (`Cargo.toml`, `README.md`, `DEVLOG.md`, `docs/*`)

### Примеры хороших коммитов
* `feat(core): implement Bath formula Area Target and Cost Target`
* `feat(parser): decode utility records from trailing .int block`
* `feat(tauri): expose analyze_pinch IPC command`
* `feat(ui): render interactive Grid Diagram with pinch line`
* `feat(ai): add tool-calling bridge to hint-core feasibility checks`
* `test(core): add golden test for 1.int against HINT 2.2`
* `docs: update DEVLOG and INT_FORMAT specification`

---

## 3. Порядок работы над задачей

```powershell
# 1. Обновить базовую ветку (dev) и создать ветку под задачу
git checkout dev
git pull origin dev
git checkout -b feat/core-my-feature

# 2. Внести изменения и проверить локально
cargo test
cargo clippy --tests -- -D warnings

# 3. Закоммитить логическими частями (отдельно core / tauri / ui / docs)
git add crates/hint-core
git commit -m "feat(core): ..."

git add DEVLOG.md docs/
git commit -m "docs: update DEVLOG for my-feature"

# 4. Отправить ветку в GitHub и открыть Pull Request (в dev, а релизы — из dev в main)
git push -u origin feat/core-my-feature
gh pr create --base dev --fill
```

После проверки и зелёных тестов ветка сливается в `dev` (или стабильный релиз из `dev` → `main` через Pull Request с тегом `v0.x.y`).

---

## 4. Чек-лист перед каждым `git push`
- [ ] В `git status` нет `.env`, API-ключей, оригинальных бинарников `Hint/` и приватных `.int`-файлов.
- [ ] Пройдены `cargo test --offline --workspace` (`44/44`), `cargo clippy --offline --workspace --tests -- -D warnings` и проверки фронтенда (`pnpm --dir ui typecheck` / `pnpm --dir ui build`).
- [ ] Изменения в `core`, `ai`, `tauri` и `ui` разложены по отдельным осмысленным коммитам.
- [ ] Обновлены `DEVLOG.md` и (при изменении архитектуры/формата) `README.md` / `docs/*`.
