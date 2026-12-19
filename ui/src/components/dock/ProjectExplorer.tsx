import React, { useState } from "react";
import {
  ChevronDown,
  ChevronRight,
  CircleDot,
  Flame,
  GitFork,
  Layers,
  PanelLeftClose,
  Plus,
  Repeat,
  Snowflake,
  SquareStack,
} from "lucide-react";
import {
  streamDh,
  streamKind,
  streamTs,
  streamTt,
  type HeatLoadLoop,
  type HeatLoadPath,
  type WorkspaceAnalysis,
} from "../../types/hint";
import type { SelectedEntity } from "../grid/GridDiagramCanvas";

interface ProjectExplorerProps {
  analysis: WorkspaceAnalysis;
  selected: SelectedEntity;
  onSelect: (e: SelectedEntity) => void;
  onHighlightLoop: (loop: HeatLoadLoop) => void;
  onHighlightPath: (path: HeatLoadPath) => void;
  onToggleIntegrityArea: (areaId: number) => void;
  onCollapse?: () => void;
  onOpenStreamEditor?: () => void;
  onQuickAddUtility?: () => void;
  onOpenModal?: (kind: "feasibility" | "cost" | "areas" | "report") => void;
}

export const ProjectExplorer: React.FC<ProjectExplorerProps> = ({
  analysis,
  selected,
  onSelect,
  onHighlightLoop,
  onHighlightPath,
  onToggleIntegrityArea,
  onCollapse,
  onOpenStreamEditor,
  onQuickAddUtility,
  onOpenModal,
}) => {
  const [openSec, setOpenSec] = useState<Record<string, boolean>>({
    streams: true,
    utilities: true,
    exchangers: true,
    loops: false,
    areas: false,
  });

  const toggle = (k: string) => setOpenSec((p) => ({ ...p, [k]: !p[k] }));
  const { document: doc, loops, paths, hen_eval } = analysis;
  const uT = doc.project.temperature_scale === "Kelvin" ? "K" : "°C";

  return (
    <div
      className="flex flex-col h-full border-r overflow-hidden"
      style={{ background: "var(--bg-panel)", borderColor: "var(--border)" }}
    >
      {/* Airy Slim Header */}
      <div
        className="h-[34px] px-2.5 border-b flex items-center justify-between shrink-0"
        style={{ borderColor: "var(--border-subtle)" }}
      >
        <div className="flex items-center gap-1.5 min-w-0">
          <span
            className="font-semibold text-[10.5px] uppercase tracking-wider truncate"
            style={{ color: "var(--text-muted)" }}
          >
            Проводник
          </span>
          <span
            className="num text-[10px] px-1.5 py-0.2 rounded-full"
            style={{ background: "var(--bg-hover)", color: "var(--text-secondary)" }}
          >
            {doc.project.streams.length}S · {doc.exchangers.length}E
          </span>
        </div>
        {onCollapse && (
          <button
            type="button"
            className="cad-btn-ghost w-6 h-6 justify-center px-0"
            onClick={onCollapse}
            title="Свернуть проводник проекта"
          >
            <PanelLeftClose size={13} />
          </button>
        )}
      </div>

      {/* Tree Content */}
      <div className="flex-1 overflow-y-auto px-2 py-2 space-y-3 text-[11.5px]">
        {/* Streams */}
        <div>
          <button
            type="button"
            className="w-full flex items-center justify-between px-1 py-1 rounded-md text-[10.5px] font-semibold uppercase tracking-wider hover:bg-[var(--bg-hover)] transition-colors cursor-pointer"
            style={{ color: "var(--text-muted)" }}
            onClick={() => toggle("streams")}
          >
            <span className="flex items-center gap-1">
              {openSec.streams ? <ChevronDown size={12} /> : <ChevronRight size={12} />}
              Потоки
            </span>
            <span className="num text-[10px]">{doc.project.streams.length}</span>
          </button>
          {openSec.streams && (
            <div className="mt-1 space-y-0.5">
              {doc.project.streams.length === 0 && (
                <div className="px-2 py-1 text-[11px]" style={{ color: "var(--text-muted)" }}>
                  Пока нет потоков
                </div>
              )}
              {doc.project.streams.map((s) => {
                const isHot = streamKind(s) === "Hot";
                const isSel = selected.kind === "stream" && selected.id === s.id;
                const hasSplit = doc.splits.some((sp) => sp.stream_id === s.id);
                const st = hen_eval.streams.find((x) => x.stream_id === s.id);
                const dh = streamDh(s);
                return (
                  <button
                    key={s.id}
                    type="button"
                    onClick={() => onSelect({ kind: "stream", id: s.id })}
                    className="w-full flex items-center justify-between gap-1.5 px-2 py-1.5 rounded-lg text-left transition-all cursor-pointer border"
                    style={{
                      background: isSel ? "var(--bg-paper)" : "transparent",
                      borderColor: isSel ? "var(--accent)" : "transparent",
                      boxShadow: isSel ? "0 1px 3px rgba(15,23,42,0.06)" : "none",
                    }}
                    title={`${s.name}: ${streamTs(s).toFixed(1)} → ${streamTt(s).toFixed(1)} ${uT} (ΔH = ${dh.toFixed(1)} кВт)`}
                  >
                    <span className="flex items-center gap-1.5 min-w-0">
                      <span
                        className="w-2 h-2 rounded-full shrink-0"
                        style={{ background: isHot ? "var(--hot)" : "var(--cold)" }}
                      />
                      <span className="num font-semibold shrink-0" style={{ color: "var(--text-main)" }}>
                        {isHot ? "H" : "C"}
                        {s.id}
                      </span>
                      <span className="num text-[10.5px] truncate" style={{ color: "var(--text-muted)" }}>
                        {streamTs(s).toFixed(0)}→{streamTt(s).toFixed(0)}{uT}
                      </span>
                      {hasSplit && <GitFork size={10} style={{ color: "var(--accent)" }} className="shrink-0" />}
                    </span>
                    <span
                      className="num text-[10.5px] font-medium shrink-0"
                      style={{
                        color: st?.is_complete
                          ? "var(--recovery)"
                          : isHot
                          ? "var(--hot)"
                          : "var(--cold)",
                      }}
                    >
                      {st?.is_complete ? "✓" : `${dh > 0 ? "+" : ""}${dh.toFixed(0)}`}
                    </span>
                  </button>
                );
              })}
            </div>
          )}
        </div>

        {/* Utilities */}
        <div>
          <button
            type="button"
            className="w-full flex items-center justify-between px-1 py-1 rounded-md text-[10.5px] font-semibold uppercase tracking-wider hover:bg-[var(--bg-hover)] transition-colors cursor-pointer"
            style={{ color: "var(--text-muted)" }}
            onClick={() => toggle("utilities")}
          >
            <span className="flex items-center gap-1">
              {openSec.utilities ? <ChevronDown size={12} /> : <ChevronRight size={12} />}
              <Layers size={11} />
              Утилиты
            </span>
            <span className="num text-[10px]">{doc.utilities.length}</span>
          </button>
          {openSec.utilities && (
            <div className="mt-1 space-y-0.5">
              {doc.utilities.map((u) => {
                const isSel = selected.kind === "utility" && selected.id === u.id;
                return (
                  <button
                    key={u.id}
                    type="button"
                    onClick={() => onSelect({ kind: "utility", id: u.id })}
                    className="w-full flex items-center justify-between gap-1.5 px-2 py-1.5 rounded-lg text-left transition-all cursor-pointer border"
                    style={{
                      background: isSel ? "var(--bg-paper)" : "transparent",
                      borderColor: isSel ? "var(--accent)" : "transparent",
                      boxShadow: isSel ? "0 1px 3px rgba(15,23,42,0.06)" : "none",
                    }}
                  >
                    <span className="flex items-center gap-1.5 min-w-0">
                      {u.kind === "Hot" ? (
                        <Flame size={11} style={{ color: "var(--hot)" }} className="shrink-0" />
                      ) : (
                        <Snowflake size={11} style={{ color: "var(--cold)" }} className="shrink-0" />
                      )}
                      <span className="truncate" style={{ color: "var(--text-secondary)" }}>
                        {u.name}
                      </span>
                    </span>
                    <span className="num text-[10.5px] shrink-0" style={{ color: "var(--text-muted)" }}>
                      {u.t_supply.toFixed(0)}
                      {uT}
                    </span>
                  </button>
                );
              })}
            </div>
          )}
        </div>

        {/* Heat Exchangers */}
        <div>
          <button
            type="button"
            className="w-full flex items-center justify-between px-1 py-1 rounded-md text-[10.5px] font-semibold uppercase tracking-wider hover:bg-[var(--bg-hover)] transition-colors cursor-pointer"
            style={{ color: "var(--text-muted)" }}
            onClick={() => toggle("exchangers")}
          >
            <span className="flex items-center gap-1">
              {openSec.exchangers ? <ChevronDown size={12} /> : <ChevronRight size={12} />}
              <CircleDot size={11} />
              Аппараты ТО
            </span>
            <span className="num text-[10px]">{doc.exchangers.length}</span>
          </button>
          {openSec.exchangers && (
            <div className="mt-1 space-y-0.5">
              {doc.exchangers.length === 0 && (
                <div className="px-2 py-1 text-[11px]" style={{ color: "var(--text-muted)" }}>
                  Нет установленных ТО
                </div>
              )}
              {doc.exchangers.map((hx) => {
                const isSel = selected.kind === "exchanger" && selected.id === hx.id;
                const res = hen_eval.exchangers.find((r) => r.exchanger_id === hx.id);
                const bad = res?.issues.some((i) => i.severity === "Error");
                const cross = (res?.cross_pinch_heat ?? 0) > 1e-3;
                return (
                  <button
                    key={hx.id}
                    type="button"
                    onClick={() => onSelect({ kind: "exchanger", id: hx.id })}
                    className="w-full flex items-center justify-between gap-1.5 px-2 py-1.5 rounded-lg text-left transition-all cursor-pointer border"
                    style={{
                      background: isSel ? "var(--bg-paper)" : "transparent",
                      borderColor: isSel ? "var(--accent)" : "transparent",
                      boxShadow: isSel ? "0 1px 3px rgba(15,23,42,0.06)" : "none",
                    }}
                  >
                    <span className="truncate font-medium">
                      <span
                        className="num font-bold mr-1"
                        style={{
                          color: bad ? "var(--danger)" : cross ? "var(--pinch)" : "var(--recovery)",
                        }}
                      >
                        E{hx.id}
                      </span>
                      <span style={{ color: "var(--text-secondary)" }}>{hx.name}</span>
                    </span>
                    <span className="num text-[10.5px] shrink-0" style={{ color: "var(--text-muted)" }}>
                      {hx.duty.toFixed(0)} кВт
                    </span>
                  </button>
                );
              })}
            </div>
          )}
        </div>

        {/* Loops & Paths */}
        {(loops.length > 0 || paths.length > 0) && (
          <div>
            <button
              type="button"
              className="w-full flex items-center justify-between px-1 py-1 rounded-md text-[10.5px] font-semibold uppercase tracking-wider hover:bg-[var(--bg-hover)] transition-colors cursor-pointer"
              style={{ color: "var(--text-muted)" }}
              onClick={() => toggle("loops")}
            >
              <span className="flex items-center gap-1">
                {openSec.loops ? <ChevronDown size={12} /> : <ChevronRight size={12} />}
                <Repeat size={11} />
                Петли и пути
              </span>
              <span className="num text-[10px]">
                {loops.length}/{paths.length}
              </span>
            </button>
            {openSec.loops && (
              <div className="mt-1 space-y-0.5 pl-1">
                {loops.map((lp, idx) => (
                  <button
                    key={`lp-${idx}`}
                    type="button"
                    onClick={() => onHighlightLoop(lp)}
                    className="w-full text-left px-2 py-1 rounded-md hover:bg-[var(--bg-hover)] num text-[10.5px] cursor-pointer"
                  >
                    Петля #{idx + 1}: {lp.steps.map((s) => `E${s.exchanger_id}`).join("–")}
                  </button>
                ))}
                {paths.map((pt, idx) => (
                  <button
                    key={`pt-${idx}`}
                    type="button"
                    onClick={() => onHighlightPath(pt)}
                    className="w-full text-left px-2 py-1 rounded-md hover:bg-[var(--bg-hover)] num text-[10.5px] cursor-pointer"
                    style={{ color: "var(--accent)" }}
                  >
                    Путь #{idx + 1}: {pt.steps.map((s) => `E${s.exchanger_id}`).join("→")}
                  </button>
                ))}
              </div>
            )}
          </div>
        )}

        {/* Integrity Areas */}
        {doc.integrity_areas.length > 0 && (
          <div>
            <button
              type="button"
              className="w-full flex items-center justify-between px-1 py-1 rounded-md text-[10.5px] font-semibold uppercase tracking-wider hover:bg-[var(--bg-hover)] transition-colors cursor-pointer"
              style={{ color: "var(--text-muted)" }}
              onClick={() => toggle("areas")}
            >
              <span className="flex items-center gap-1">
                {openSec.areas ? <ChevronDown size={12} /> : <ChevronRight size={12} />}
                <SquareStack size={11} />
                Зоны
              </span>
              <span className="num text-[10px]">{doc.integrity_areas.length}</span>
            </button>
            {openSec.areas && (
              <div className="mt-1 pl-2 pr-1 space-y-1">
                {doc.integrity_areas.map((a) => {
                  const active = doc.active_integrity_area_ids.includes(a.id);
                  return (
                    <label key={a.id} className="flex items-center gap-1.5 text-[11px] cursor-pointer">
                      <input
                        type="checkbox"
                        checked={active}
                        onChange={() => onToggleIntegrityArea(a.id)}
                      />
                      <span className="w-2.5 h-2.5 rounded-xs shrink-0" style={{ background: a.color }} />
                      <span className="truncate">{a.name}</span>
                    </label>
                  );
                })}
              </div>
            )}
          </div>
        )}

        {/* Quick Modules 2x2 Grid (Canvas-First Studio pattern) */}
        {onOpenModal && (
          <div className="pt-1 border-t" style={{ borderColor: "var(--border-subtle)" }}>
            <div
              className="px-1 py-1 text-[10px] font-semibold uppercase tracking-wider"
              style={{ color: "var(--text-muted)" }}
            >
              Модули
            </div>
            <div className="grid grid-cols-2 gap-1 mt-0.5">
              <button
                type="button"
                className="cad-btn h-7 px-2 justify-start text-[11px] truncate"
                onClick={() => onOpenModal("feasibility")}
                title="Помощник реализуемости на пинче (PDM)"
              >
                PDM
              </button>
              <button
                type="button"
                className="cad-btn h-7 px-2 justify-start text-[11px] truncate"
                onClick={() => onOpenModal("cost")}
                title="Корреляции стоимости и Коэффициент Ланга"
              >
                Цены / Ланг
              </button>
              <button
                type="button"
                className="cad-btn h-7 px-2 justify-start text-[11px] truncate"
                onClick={() => onOpenModal("areas")}
                title="Зоны целостности (Integrity Areas)"
              >
                Зоны
              </button>
              <button
                type="button"
                className="cad-btn h-7 px-2 justify-start text-[11px] truncate"
                onClick={() => onOpenModal("report")}
                title="Генератор инженерного отчёта HTML / Markdown"
              >
                Отчёт
              </button>
            </div>
          </div>
        )}
      </div>

      {/* Sleek Explorer Footer: Quick Add Stream & Utility */}
      {(onOpenStreamEditor || onQuickAddUtility) && (
        <div
          className="p-2 border-t flex items-center gap-1.5 shrink-0"
          style={{ borderColor: "var(--border-subtle)", background: "var(--bg-panel)" }}
        >
          {onOpenStreamEditor && (
            <button
              type="button"
              className="cad-btn flex-1 h-7 justify-center text-[11px]"
              onClick={onOpenStreamEditor}
              title="Добавить технологический поток (Ctrl+D)"
            >
              <Plus size={12} style={{ color: "var(--accent)" }} />
              <span>Поток</span>
            </button>
          )}
          {onQuickAddUtility && (
            <button
              type="button"
              className="cad-btn flex-1 h-7 justify-center text-[11px]"
              onClick={onQuickAddUtility}
              title="Быстро добавить утилиту"
            >
              <Plus size={12} style={{ color: "var(--text-muted)" }} />
              <span>Утилита</span>
            </button>
          )}
        </div>
      )}
    </div>
  );
};
