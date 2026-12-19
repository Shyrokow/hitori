# Спецификация бинарного формата файлов `.int` (HINT 2.2)

> **Статус:** **v0.3 — ПОЛНОСТЬЮ ВЕРИФИЦИРОВАНО В GHIDRA 12.2 И РЕАЛИЗОВАНО В `Hitori v0.3.0–v0.5.0`** (декомпилированы `CProyectoCascada::Serialize` `FUN_0044da30` и все 7 дочерних сериализаторов `CCorriente`, `CCambiador`, `CCorrienteBifurcada`, `LOGFONT`, `CServicios`, `CAreaIntegridad`, `CEscenario`; полное чтение и **бинарный экспорт** всех 8 секций реализованы в `crates/hint-core/src/legacy_int.rs` и доступны также через MCP-инструмент `export_int_v22_file`).  
> Формат представляет собой последовательную бинарную сериализацию **MFC `CArchive`** (little-endian).

---

## 1. Общая структура файла `.int` v22 (`FUN_0044da30`)

```text
[ 0. Префикс CIntEnDoc (12 байт: version=22, subver=1, ui_param) ]
[ 1. Заголовок CProyectoCascada (200 байт → итого заголовок 212 байт, 0x0000..0x00D3) ]
[ 2. n_streams     × CCorriente::Serialize          (FUN_004378c0) ]
[ 3. n_exchangers  × CCambiador::Serialize          (FUN_00420be0) ]
[ 4. n_splits      × CCorrienteBifurcada::Serialize (FUN_0043c680) ]
[ 5. Diagram Font  × LOGFONT                        (FUN_0045e1f0, 34 байта для "Arial") ]
[ 6. n_utilities   × CServicios::Serialize          (FUN_004c7cb0) ]
[ 7. n_zones       × CAreaIntegridad::Serialize     (FUN_004156f0) ]
[ 8. n_scenarios   × CEscenario::Serialize          (FUN_004c3bd0, только при version > 21) ]
```

Проверка размеров для пустых (безымянных, без ТО, сплитов, утилит, зон и сценариев) файлов — совпадение **до байта**:
* 1 поток (`1горячий`): `212 + 1 × 322 + 34 = 568` байт;
* 2 потока (`1холодних`, `2горячих`): `212 + 2 × 322 + 34 = 890` байт;
* 4 потока (`4горячих`, `Ректификация`): `212 + 4 × 322 + 34 = 1534` байт.

---

## 2. Заголовок файла (`0x0000 .. 0x00D3`, 212 байт)

Смещения в памяти объекта `CProyectoCascada` приведены рядом с файловыми смещениями (`FUN_0044da30`):

| Файл | Тип | Смещение в `CProyectoCascada` | Поле / смысл |
| :---: | :---: | :---: | :--- |
| `0x0000` | `u32` | *(CIntEnDoc)* | Версия формата (`22` = HINT 2.2) |
| `0x0004` | `u32` | *(CIntEnDoc)* | Версия субструктуры (`1`) |
| `0x0008` | `u32` | *(CIntEnDoc)* | Параметр отображения / единиц |
| `0x000C` | `i32` | `+0x61c` | **`n_streams`** — число записей в массиве потоков `CCorriente` (включая подпотоки сплитов!) |
| `0x0010` | `i32` | `+0x60c` | **`n_exchangers`** — число теплообменников `CCambiador` |
| `0x0014` | `f64` | `+0x520` | **`dt_min`** — $\Delta T_{\min}$ |
| `0x001C` | `4×i32` | `+0x35c` | `CRect` рабочей области Grid Diagram (`left, top, right, bottom`) |
| `0x002C` | `3×f64` | `+0x558, +0x560, +0x568` | Дефолтная корреляция стоимости горячей утилиты `(a, b, c)` |
| `0x0044` | `3×f64` | `+0x570, +0x578, +0x580` | Дефолтная корреляция стоимости холодной утилиты `(a, b, c)` |
| `0x005C` | `2×f64` | `+0x588, +0x590` | **`op_cost`** — цены утилит `(Heating, Cooling)` в `$/кВт·год` |
| `0x006C` | `2×f64` | `+0x5a8, +0x598` | **`h_util`** — коэффициенты $h$ утилит `(Hot, Cold)` в `кВт/(м²·К)` |
| `0x007C` | `2×f64` | `+0x5b0, +0x5a0` | Температуры дефолтных утилит `(T_hot_util, T_cold_util)` |
| `0x008C` | `f64` | `+0x5b8` | **`payback_years`** — срок окупаемости / жизни проекта (лет) |
| `0x0094` | `i32` | `+0x48` | **`n_splits`** — число объектов `CCorrienteBifurcada` |
| `0x0098` | `f64` | `+0x5c8` | **`lang_factor`** — коэффициент Ланга (`3.4`, `3.15`, `2.8`, `1.0`) |
| `0x00A0` | `f64` | `+0x5c0` | **`interest_rate`** — процентная ставка (%) |
| `0x00A8` | `7×i32` | `+0x514, +0x634, +0x630, +0x624, +0x62c, +0x638, +0x628` | Флаги отображения Grid Diagram (`Show pinch`, `Show names`, `Arrange H/C`, и др.) |
| `0x00C4` | `i32` | `+0x20` | **`n_utilities`** — число именованных утилит `CServicios` |
| `0x00C8` | `i32` | `+0x34` | **`n_zones`** — число зон целостности `CAreaIntegridad` |
| `0x00CC` | `i32` | `+0x1fc` | **`n_scenarios`** — число сценариев чувствительности `CEscenario` *(только при `version > 21`)* |
| `0x00D0` | `i32` | `+0x63c` | **`use_multiple_utilities`** — флаг включения множественных утилит |

---

## 3. Запись потока `CCorriente::Serialize` (`FUN_004378c0`)

Порядок полей строго по коду `FUN_004378c0`:

1. `f64` `mcp` (`+0xf8`) — $m \cdot c_p$ (`кВт/К`);
2. `i32` `type` (`+0x100`) — `0` = Hot, `1` = Cold;
3. `i32` `isothermal` (`+0x104`) — `0` = Sensible, `1` = Phase change (изотермический);
4. `RECT` (`4×i32`, `+0x184`) — координаты полосы потока на Grid Diagram;
5. `i32` `n_hx` (`+0x17c`) + **`n_hx × i32`** — индексы теплообменников, установленных на потоке;
6. `4×f64` (`+0x168, +0x160, +0x158, +0x150`) — `h`, `a`, `b`, `c`;
7. `CStringA` (`+0x178`) — название потока (1 байт длины + `Windows-1251`; если ≥ 255 → `0xFF` + `u16`);
8. `3×i32` (`+0x194`, `+0x170` = `split_idx` (`-1` если не ветвь сплита), `+0x18` = `htc_correlation_id`);
9. `20×f64` (`+0x20..+0xb8`) — **20 физических свойств** для мастера оценки $h$:
   `0: k (0.6)`, `1: μ (0.001)`, `2: ρ (1000)`, `3: ρ_L (1000)`, `4: ρ_V (1.0)`, `5: Cp (4180)`, `6: u (2.0)`, `7: D (0.1)`, `8: Hv (20000)`, `9: σ (0.055)`, `10: l_F (0.01)`, `11: t_F (0.002)`, `12: p_F (0.006)`, `13: D_i (0.08)`, `14: D_o (0.1)`, `15: D_v (1.0)`, `16: D_c (0.05)`, `17: L (0.1)`, `18: N (50.0)`, `19: P_P (0.05)`;
10. `CStringA` (`+0xdc`) — комментарий / тег;
11. `4×i32` (`+0xe0, +0xe8, +0xec, +0xe4`) — флаги/индексы геометрии;
12. `i32` `n_pts` + **`n_pts × (f64 T, f64 H)`** — таблица точек `(T_i, H_i)` (`(T_supply, 0.0) .. (T_target, ΔH)`);
13. `i32` (`+0x194`) — статус потока;
14. `i32` `zone_id` (`+0x174`) — индекс зоны целостности (`-1` если не назначена);
15. *(при `version > 21`)* `3×i32` + `f64`: `hx_type` (`+0xc0`, `0..21`), `material` (`+0xc4`, `0..32`), `pressure` (`+0xc8`, `0..5`), `cepci` (`+0xd0`, дефолт `390.6`).

---

## 4. Запись теплообменника `CCambiador::Serialize` (`FUN_00420be0`)

1. `5×f64`: `Q` (`+0x138`), кэш `H_hot` (`+0x118`), `H_cold` (`+0xf0`), `mcp_hot` (`+0x110`), `mcp_cold` (`+0xe8`);
2. `2×i32`: `hot_stream_id` (`+0x130`), `cold_stream_id` (`+0x108`) (`0..999` = поток, `>=1000` = утилита `id-1000`, `-1` = абстрактная утилита);
3. `8×f64`: `T_h_in` (`+0x148`), `T_c_in` (`+0x158`), `T_h_s` (`+0x128`), `T_c_s` (`+0x100`), `T_h_out` (`+0x140`), `T_c_out` (`+0x150`), `T_h_t` (`+0x120`), `T_c_t` (`+0xf8`);
4. `2×RECT` (`32` байта): `hot_rect` (`+0xb8`), `cold_rect` (`+0xc8`);
5. `5×f64`: `spec_Q` (`+0x20`), `spec_val_hin` (`+0x28`), `spec_val_cin` (`+0x30`), `spec_val_hout` (`+0x38`), `spec_val_cout` (`+0x40`);
6. `6×i32`: `spec_Q_flag` (`+0x08`), `spec_hin` (`+0x0c`), `spec_cin` (`+0x10`), `spec_hout` (`+0x14`), `spec_cout` (`+0x18`), **`spec_mode`** (`+0x48`, `0..3`);
7. `6×i32` + `f64` + `i32`: параметры отрисовки/позиции (`+0xa0, +0x9c, +0x98, +0x94, +0xb0, +0x90`, `f64 +0xa8`) и `is_calculated` (`+0xa4`);
8. *(при `version > 21`)* `3×i32` + `9×f64`: `hx_type` (`+0x50`), `material` (`+0x54`), `pressure` (`+0x58`), `cepci` (`+0x60`), `UA` (`+0x160`), `a` (`+0x168`), `b` (`+0x170`), `c` (`+0x178`), `h_hot` (`+0x180`), `h_cold` (`+0x188`), `cost` (`+0x190`), `area` (`+0x198`).

---

## 5. Записи остальных 5 секций

### 5.1. Расщепление `CCorrienteBifurcada::Serialize` (`FUN_0043c680`)
1. `i32` `initialized` (`+0x264`), `i32` `max_branches` (`+0x268`), `RECT` (`16` байт, `+0x254`);
2. `i32 n_stream_ids` + **`n_stream_ids × i32`** (индексы всех подпотоков сплита в массиве `CCorriente`);
3. `i32 n_nodes` (`+0x38`), `i32 n_edges` (`+0x24`);
4. **`n_nodes × CNodo::Serialize`** (`FUN_0044adf0`): `4×i32` (`upstream_id +0x210`, `branch1_id +0x20c`, `branch2_id +0x208`, `downstream_id +0x204`; отрицательные значения `< 0` ссылаются на вложенный `CNodo`) + вложенный `CCorriente::Serialize`;
5. **`n_edges × CArista::Serialize`** (`FUN_0042f5a0`): `3×i32` (`from_id +0xc`, `to_id +0x8`, `edge_type +0x4`);
6. **`CCorriente::Serialize`** (`FUN_004378c0`) — исходный (нерасщеплённый) поток (`+0x70`).

### 5.2. Шрифт диаграммы `LOGFONT` (`FUN_0045e1f0`)
* `5×i32` (`lfHeight, lfWidth, lfEscapement, lfOrientation, lfWeight`) + `8×u8` (`lfItalic .. lfPitchAndFamily`) + `CStringA` (`lfFaceName`, обычно `"Arial"`, итого `20 + 8 + 6 = 34` байта).

### 5.3. Именованная утилита `CServicios::Serialize` (`FUN_004c7cb0`)
* Полная запись `CCorriente::Serialize` (`FUN_004378c0`) + `3×f64`: `cost_per_kw_yr` (`+0x1e0`), `max_duty` (`+0x1c8`), `assigned_duty` (`+0x1d0`).

### 5.4. Зона целостности `CAreaIntegridad::Serialize` (`FUN_004156f0`)
* `i32` `id_or_color` (`+0xc`), `CStringA` `name` (`+0x8`), `i32` `active` (`+0x4`), `i32` `n_streams` + **`n_streams × i32`** (`stream_ids`, где `>= 1000` — утилита `id - 1000`).

### 5.5. Сценарий чувствительности `CEscenario::Serialize` (`FUN_004c3bd0`, только `version > 21`)
* `CStringA` `name` (`+0x4`), `i32` `mode` (`0`=диапазон, `1`=таблица), `f64` `min_val`, `f64` `max_val`, `i32` `n_steps`, `i32 n_table` + `n_table × f64`, `i32` `var_stream`, `i32` `var_prop`, `i32 n_out_ids` + `n_out_ids × i32`, `i32 n_out_props` + `n_out_props × i32`.
