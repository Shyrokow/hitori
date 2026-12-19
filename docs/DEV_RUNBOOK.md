# Dev Runbook — `Hitori` (ранее `hinttoR`)

Краткая шпаргалка для быстрого старта локального окружения (после перезапуска ПК, нового чата или `/compact`).

---

## 1. Обновление `PATH` в новой PowerShell-сессии (Windows)
Если `rustc`, `cargo`, `node`, `git` или `java` не находятся в новой сессии:
```powershell
$env:Path = [System.Environment]::GetEnvironmentVariable("Path","Machine") + ";" + [System.Environment]::GetEnvironmentVariable("Path","User")
```

## 2. Установленные инструменты (проверено)
* **Rust:** `rustc 1.100.1` / `cargo 1.100.1` (`%USERPROFILE%\.cargo\bin`)
* **MSVC Build Tools 2022:** `C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools` (компонент `VCTools`, линковщик `link.exe`)
* **OpenJDK 25 (портативный, для Ghidra 12.2):** `C:\Users\Stefan\Tools\jdk25_root\jdk-25.0.5.1+2` (также установлен Temurin 21)
* **Ghidra 12.2:** `C:\Users\Stefan\Tools\ghidra_12.2_PUBLIC` (проиндексированный кэш-проект `HintProject` в `C:\Users\Stefan\Tools\ghidra_proj\HintProject`)
* **Node.js:** `v26.14.0`
* **Python:** `3.12.10`
* **Git:** `2.56.1` + **GitHub CLI (`gh`)** (аккаунт `Shyrokow`)

---

## 3. Сборка, тесты, линтер и запуск Tauri v2 (`v0.5.0`)

### Сборка автономных бинарников `Hitori.exe` (`6.22 МБ`) и `hitori-mcp.exe` (`1.21 МБ`) в корень проекта
Профиль `[profile.release]` в `Cargo.toml` уже настроен с `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = "symbols"`, `panic = "abort"`.
```powershell
pnpm --dir ui build
cargo build --offline --release -p hitori-app --features custom-protocol
cargo build --offline --release -p hint-mcp
Copy-Item target\release\hitori-app.exe .\Hitori.exe -Force
Copy-Item target\release\hitori-mcp.exe .\hitori-mcp.exe -Force
```
*(Если локальный `hitori-mcp.exe` в данный момент занят подключённым MCP-клиентом — сначала отключите/удалите сервер `hitori` в клиенте или переименуйте `hitori-mcp.exe` во временный `.old.exe` перед копированием.)*

### Запуск десктопного приложения (dev-режим с hot-reload)
В обычном терминале Windows (из корня проекта):
```cmd
cd /d C:\Users\Stefan\Desktop\Projects\hinttoR
.\ui\node_modules\.bin\tauri.cmd dev
```

### Проверка фронтенда (`ui/`)
```powershell
pnpm --dir ui typecheck
pnpm --dir ui build
```
Ожидаемый результат: `0` ошибок TypeScript, `0` предупреждений Vite (стартовый JS-чанк `index.js` ~`172 кБ`).

### Проверка Rust (`hint-core` + `hint-ai` + `hint-mcp` + `src-tauri`)
В обычном терминале Windows (`44/44` тестов PASS, `0` предупреждений Clippy):
```powershell
cargo test --offline --workspace -- --nocapture
cargo clippy --offline --workspace --tests -- -D warnings
```

### Быстрый smoke-тест локального MCP-сервера (`hitori-mcp.exe`)
```powershell
'{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}' | .\hitori-mcp.exe
```

В песочнице / среде, где `rustc` не видит MSVC через COM-поиск, запускать с подключением `vcvars64.bat`:
```cmd
cmd /c "call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" >nul && "%USERPROFILE%\.cargo\bin\cargo.exe" test --offline --workspace && "%USERPROFILE%\.cargo\bin\cargo.exe" clippy --offline --workspace --tests -- -D warnings"
```

### Повторный запуск скриптов Ghidra 12.2 (без переанализа `IntEn.exe`, ~8–15 с)
```powershell
$env:JAVA_HOME = "C:\Users\Stefan\Tools\jdk25_root\jdk-25.0.5.1+2"
& "C:\Users\Stefan\Tools\ghidra_12.2_PUBLIC\support\analyzeHeadless.bat" "C:\Users\Stefan\Tools\ghidra_proj" HintProject -process IntEn.exe -noanalysis -scriptPath "<папка_скриптов>" -postScript <Script.java>
```

---

## 4. Важные правила проекта
* **Секреты и приватные файлы:** `.env`, API-ключи (Gemini/OpenAI/OpenAlex), оригинальная папка `Hint/` и учебные/рабочие `.int`-файлы исключены в `.gitignore` и **никогда** не попадают в GitHub.
* **Точность расчётов:** все формулы сверяются через Golden-тесты (на базе оригинального HINT 2.2) и точечный анализ в Ghidra.
* **Документация:** после каждого значимого этапа обновлять `DEVLOG.md`, `README.md` и соответствующие спецификации в `docs/`.
* **Ветки и коммиты:** не пушить фичи напрямую в `main`, использовать префиксы веток и Conventional Commits по областям (`core`, `parser`, `ai`, `tauri`, `ui`) — см. [docs/GIT_WORKFLOW.md](GIT_WORKFLOW.md).
* **Сетевые команды на Windows:** `git push`, `gh`, `winget`, `pnpm install/add` выполнять вне sandbox (`BypassSandbox: true`); внутри обычного терминала пользователя нет локального прокси агентской оболочки.
