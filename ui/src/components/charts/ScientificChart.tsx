import React, { useMemo, useRef, useState } from "react";
import { Download, Image } from "lucide-react";
import { saveExportedText } from "../../api/tauriBridge";
import { exportSvgToFile, exportSvgToPngFile } from "../../utils/svgExport";

export interface ChartPoint {
  x: number;
  y: number;
  label?: string;
}

export interface ChartSeries {
  id: string;
  name: string;
  color: string;
  points: ChartPoint[];
  dashed?: boolean;
  strokeWidth?: number;
  showPoints?: boolean;
  /** Render disconnected 2-point segments (e.g. DFP exchangers) instead of a continuous polyline */
  segmentsOnly?: boolean;
}

export interface ChartPolygon {
  id: string;
  fill: string;
  stroke?: string;
  points: ChartPoint[];
  label?: string;
}

export interface ChartRefLine {
  axis: "x" | "y";
  value: number;
  color: string;
  label?: string;
  dashed?: boolean;
}

export interface ChartBand {
  axis: "x" | "y";
  from: number;
  to: number;
  fill: string;
  label?: string;
}

interface ScientificChartProps {
  title?: string;
  subtitle?: string;
  xLabel: string;
  yLabel: string;
  series: ChartSeries[];
  polygons?: ChartPolygon[];
  refLines?: ChartRefLine[];
  bands?: ChartBand[];
  height?: number;
  compact?: boolean;
  exportFileName?: string;
  extraHeader?: React.ReactNode;
}

function niceTicks(minVal: number, maxVal: number, targetCount = 6): number[] {
  if (!Number.isFinite(minVal) || !Number.isFinite(maxVal)) return [0, 1];
  let lo = minVal;
  let hi = maxVal;
  if (Math.abs(hi - lo) < 1e-9) {
    lo -= 1;
    hi += 1;
  }
  const range = hi - lo;
  const roughStep = range / Math.max(2, targetCount);
  const mag = Math.pow(10, Math.floor(Math.log10(roughStep)));
  const norm = roughStep / mag;
  const niceNorm = norm <= 1.2 ? 1 : norm <= 2.5 ? 2 : norm <= 5.5 ? 5 : 10;
  const step = niceNorm * mag;
  const start = Math.floor(lo / step) * step;
  const ticks: number[] = [];
  for (let v = start; v <= hi + step * 0.5 && ticks.length < 24; v += step) {
    if (v >= lo - step * 0.05 && v <= hi + step * 0.05) {
      ticks.push(Math.abs(v) < step * 1e-6 ? 0 : v);
    }
  }
  return ticks.length >= 2 ? ticks : [lo, hi];
}

function fmtTick(v: number): string {
  const abs = Math.abs(v);
  if (abs === 0) return "0";
  if (abs >= 10000) return v.toFixed(0);
  if (abs >= 100) return v.toFixed(0);
  if (abs >= 10) return Number(v.toFixed(1)).toString();
  if (abs >= 0.1) return Number(v.toFixed(2)).toString();
  return v.toExponential(1);
}

export const ScientificChart: React.FC<ScientificChartProps> = ({
  title,
  subtitle,
  xLabel,
  yLabel,
  series,
  polygons = [],
  refLines = [],
  bands = [],
  height = 360,
  compact = false,
  exportFileName,
  extraHeader,
}) => {
  const svgRef = useRef<SVGSVGElement | null>(null);
  const [hover, setHover] = useState<{ sx: number; sy: number; vx: number; vy: number } | null>(
    null
  );

  const width = compact ? 360 : 720;
  const pad = compact
    ? { top: 14, right: 14, bottom: 32, left: 46 }
    : { top: 20, right: 24, bottom: 42, left: 62 };
  const plotW = width - pad.left - pad.right;
  const plotH = height - pad.top - pad.bottom;

  const bounds = useMemo(() => {
    const xs: number[] = [];
    const ys: number[] = [];
    for (const s of series) {
      for (const p of s.points) {
        if (Number.isFinite(p.x) && Number.isFinite(p.y)) {
          xs.push(p.x);
          ys.push(p.y);
        }
      }
    }
    for (const poly of polygons) {
      for (const p of poly.points) {
        if (Number.isFinite(p.x) && Number.isFinite(p.y)) {
          xs.push(p.x);
          ys.push(p.y);
        }
      }
    }
    if (xs.length === 0) {
      return { xMin: 0, xMax: 100, yMin: 0, yMax: 100 };
    }
    let xMin = Math.min(...xs);
    let xMax = Math.max(...xs);
    let yMin = Math.min(...ys);
    let yMax = Math.max(...ys);
    const dx = Math.max(1e-6, xMax - xMin);
    const dy = Math.max(1e-6, yMax - yMin);
    xMin -= dx * 0.04;
    xMax += dx * 0.04;
    yMin -= dy * 0.06;
    yMax += dy * 0.06;
    return { xMin, xMax, yMin, yMax };
  }, [series, polygons]);

  const xTicks = useMemo(
    () => niceTicks(bounds.xMin, bounds.xMax, compact ? 4 : 7),
    [bounds.xMin, bounds.xMax, compact]
  );
  const yTicks = useMemo(
    () => niceTicks(bounds.yMin, bounds.yMax, compact ? 4 : 6),
    [bounds.yMin, bounds.yMax, compact]
  );

  const sx = (x: number) =>
    pad.left + ((x - bounds.xMin) / Math.max(1e-9, bounds.xMax - bounds.xMin)) * plotW;
  const sy = (y: number) =>
    pad.top + plotH - ((y - bounds.yMin) / Math.max(1e-9, bounds.yMax - bounds.yMin)) * plotH;

  const handleMouseMove = (e: React.MouseEvent<SVGSVGElement>) => {
    const rect = e.currentTarget.getBoundingClientRect();
    const rx = ((e.clientX - rect.left) / rect.width) * width;
    const ry = ((e.clientY - rect.top) / rect.height) * height;
    if (rx >= pad.left && rx <= width - pad.right && ry >= pad.top && ry <= height - pad.bottom) {
      const vx = bounds.xMin + ((rx - pad.left) / plotW) * (bounds.xMax - bounds.xMin);
      const vy = bounds.yMin + ((pad.top + plotH - ry) / plotH) * (bounds.yMax - bounds.yMin);
      setHover({ sx: rx, sy: ry, vx, vy });
    } else {
      setHover(null);
    }
  };

  const buildExportOptions = () => ({
    headerTitle: title,
    headerSubtitle: subtitle,
    legendItems: series.map((s) => ({ name: s.name, color: s.color, dashed: s.dashed })),
  });

  const handleExportSvg = async () => {
    if (!svgRef.current) return;
    await exportSvgToFile(svgRef.current, `${exportFileName ?? "chart"}.svg`, buildExportOptions());
  };

  const handleExportPng = async () => {
    if (!svgRef.current) return;
    await exportSvgToPngFile(svgRef.current, `${exportFileName ?? "chart"}.png`, buildExportOptions());
  };

  const handleExportCsv = async () => {
    const lines = ["series,x,y"];
    for (const s of series) {
      for (const p of s.points) {
        lines.push(`"${s.name.replace(/"/g, '""')}",${p.x},${p.y}`);
      }
    }
    await saveExportedText(
      `${exportFileName ?? "chart"}.csv`,
      "Таблица CSV",
      "csv",
      lines.join("\n")
    );
  };

  return (
    <div
      className="flex flex-col border rounded-xl overflow-hidden"
      style={{ background: "var(--bg-paper)", borderColor: "var(--border-subtle)" }}
    >
      {(title || extraHeader || exportFileName) && (
        <div
          className="flex items-center justify-between gap-2 px-3 py-2 border-b"
          style={{ background: "var(--bg-panel)", borderColor: "var(--border-subtle)" }}
        >
          <div className="min-w-0">
            {title && (
              <div className="font-semibold text-[12px] truncate" style={{ color: "var(--text-main)" }}>
                {title}
              </div>
            )}
            {subtitle && (
              <div className="text-[10.5px] truncate" style={{ color: "var(--text-muted)" }}>
                {subtitle}
              </div>
            )}
          </div>
          <div className="flex items-center gap-1 shrink-0">
            {extraHeader}
            {exportFileName && (
              <>
                <button
                  type="button"
                  className="cad-btn-ghost h-6 px-2 text-[11px] num"
                  onClick={handleExportSvg}
                  title="Экспорт в автономный векторный SVG (все цвета и шрифты встроены)"
                >
                  <Download size={11} /> SVG
                </button>
                <button
                  type="button"
                  className="cad-btn-ghost h-6 px-2 text-[11px] num"
                  onClick={handleExportPng}
                  title="Экспорт в чёткий PNG высокого разрешения (3×)"
                >
                  <Image size={11} /> PNG
                </button>
                {!compact && (
                  <button
                    type="button"
                    className="cad-btn-ghost h-6 px-2 text-[11px] num"
                    onClick={handleExportCsv}
                    title="Экспорт данных в CSV"
                  >
                    CSV
                  </button>
                )}
              </>
            )}
          </div>
        </div>
      )}

      <div className="relative flex-1 min-h-0">
        <svg
          ref={svgRef}
          viewBox={`0 0 ${width} ${height}`}
          className="w-full h-full block"
          style={{ background: "var(--bg-paper)" }}
          onMouseMove={handleMouseMove}
          onMouseLeave={() => setHover(null)}
        >
          {/* Plot area border */}
          <rect
            x={pad.left}
            y={pad.top}
            width={plotW}
            height={plotH}
            fill="none"
            stroke="var(--border)"
            strokeWidth={1}
          />

          {/* Gridlines & ticks */}
          {xTicks.map((t, i) => {
            const x = sx(t);
            return (
              <g key={`xt-${i}`}>
                <line
                  x1={x}
                  y1={pad.top}
                  x2={x}
                  y2={pad.top + plotH}
                  stroke="var(--grid-major)"
                  strokeWidth={0.8}
                />
                <text
                  x={x}
                  y={pad.top + plotH + 14}
                  textAnchor="middle"
                  fill="var(--text-muted)"
                  fontSize={compact ? 9 : 10.5}
                  className="num"
                >
                  {fmtTick(t)}
                </text>
              </g>
            );
          })}
          {yTicks.map((t, i) => {
            const y = sy(t);
            return (
              <g key={`yt-${i}`}>
                <line
                  x1={pad.left}
                  y1={y}
                  x2={pad.left + plotW}
                  y2={y}
                  stroke="var(--grid-major)"
                  strokeWidth={0.8}
                />
                <text
                  x={pad.left - 6}
                  y={y + 3.5}
                  textAnchor="end"
                  fill="var(--text-muted)"
                  fontSize={compact ? 9 : 10.5}
                  className="num"
                >
                  {fmtTick(t)}
                </text>
              </g>
            );
          })}

          {/* Shaded Bands (e.g. Pinch Band) */}
          {bands.map((b, i) => {
            if (b.axis === "y") {
              const y1 = Math.max(pad.top, Math.min(pad.top + plotH, sy(Math.max(b.from, b.to))));
              const y2 = Math.max(pad.top, Math.min(pad.top + plotH, sy(Math.min(b.from, b.to))));
              return (
                <g key={`band-${i}`}>
                  <rect x={pad.left} y={y1} width={plotW} height={Math.max(1, y2 - y1)} fill={b.fill} />
                  {b.label && (
                    <text x={pad.left + plotW - 4} y={y1 + 11} textAnchor="end" fontSize={9.5} fill="var(--pinch)" fontWeight={600}>
                      {b.label}
                    </text>
                  )}
                </g>
              );
            }
            const x1 = Math.max(pad.left, Math.min(pad.left + plotW, sx(Math.min(b.from, b.to))));
            const x2 = Math.max(pad.left, Math.min(pad.left + plotW, sx(Math.max(b.from, b.to))));
            return (
              <rect key={`band-${i}`} x={x1} y={pad.top} width={Math.max(1, x2 - x1)} height={plotH} fill={b.fill} />
            );
          })}

          {/* Shaded Polygons (GCC Pockets, Overlap, Exergy Irreversibility) */}
          {polygons.map((poly) => {
            if (poly.points.length < 3) return null;
            const pts = poly.points.map((p) => `${sx(p.x).toFixed(1)},${sy(p.y).toFixed(1)}`).join(" ");
            return (
              <polygon
                key={poly.id}
                points={pts}
                fill={poly.fill}
                stroke={poly.stroke ?? "none"}
                strokeWidth={poly.stroke ? 0.9 : 0}
              />
            );
          })}

          {/* Reference Lines (Pinch, Utility Pinch, Threshold) */}
          {refLines.map((rl, i) => {
            if (rl.axis === "y") {
              const y = sy(rl.value);
              if (y < pad.top - 2 || y > pad.top + plotH + 2) return null;
              return (
                <g key={`rl-${i}`}>
                  <line
                    x1={pad.left}
                    y1={y}
                    x2={pad.left + plotW}
                    y2={y}
                    stroke={rl.color}
                    strokeWidth={1.2}
                    strokeDasharray={rl.dashed !== false ? "5 3" : undefined}
                  />
                  {rl.label && (
                    <text x={pad.left + 5} y={y - 4} fill={rl.color} fontSize={compact ? 8.5 : 10} fontWeight={600}>
                      {rl.label}
                    </text>
                  )}
                </g>
              );
            }
            const x = sx(rl.value);
            if (x < pad.left - 2 || x > pad.left + plotW + 2) return null;
            return (
              <g key={`rl-${i}`}>
                <line
                  x1={x}
                  y1={pad.top}
                  x2={x}
                  y2={pad.top + plotH}
                  stroke={rl.color}
                  strokeWidth={1.2}
                  strokeDasharray={rl.dashed !== false ? "5 3" : undefined}
                />
                {rl.label && (
                  <text x={x + 4} y={pad.top + 12} fill={rl.color} fontSize={compact ? 8.5 : 10} fontWeight={600}>
                    {rl.label}
                  </text>
                )}
              </g>
            );
          })}

          {/* Data Series */}
          {series.map((s) => {
            if (s.points.length === 0) return null;
            if (s.segmentsOnly) {
              const segs: React.ReactNode[] = [];
              for (let i = 0; i + 1 < s.points.length; i += 2) {
                const a = s.points[i];
                const b = s.points[i + 1];
                const x1 = sx(a.x);
                const y1 = sy(a.y);
                const x2 = sx(b.x);
                const y2 = sy(b.y);
                segs.push(
                  <g key={`${s.id}-seg-${i}`}>
                    <line
                      x1={x1}
                      y1={y1}
                      x2={x2}
                      y2={y2}
                      stroke={s.color}
                      strokeWidth={s.strokeWidth ?? 2.2}
                      strokeDasharray={s.dashed ? "5 3" : undefined}
                    />
                    <circle cx={x1} cy={y1} r={2.8} fill={s.color} />
                    <circle cx={x2} cy={y2} r={2.8} fill={s.color} />
                    {a.label && (
                      <text
                        x={(x1 + x2) / 2}
                        y={(y1 + y2) / 2 - 5}
                        textAnchor="middle"
                        fontSize={9.5}
                        fontWeight={600}
                        fill={s.color}
                      >
                        {a.label}
                      </text>
                    )}
                  </g>
                );
              }
              return <g key={s.id}>{segs}</g>;
            }

            const pts = s.points.map((p) => `${sx(p.x).toFixed(1)},${sy(p.y).toFixed(1)}`).join(" ");
            return (
              <g key={s.id}>
                <polyline
                  points={pts}
                  fill="none"
                  stroke={s.color}
                  strokeWidth={s.strokeWidth ?? 2}
                  strokeDasharray={s.dashed ? "5 3" : undefined}
                  strokeLinejoin="round"
                  strokeLinecap="round"
                />
                {s.showPoints &&
                  s.points.map((p, idx) => (
                    <circle
                      key={idx}
                      cx={sx(p.x)}
                      cy={sy(p.y)}
                      r={compact ? 2.2 : 3}
                      fill="var(--bg-paper)"
                      stroke={s.color}
                      strokeWidth={1.6}
                    />
                  ))}
              </g>
            );
          })}

          {/* Axis Labels */}
          <text
            x={pad.left + plotW / 2}
            y={height - 6}
            textAnchor="middle"
            fill="var(--text-secondary)"
            fontSize={compact ? 9.5 : 11}
            fontWeight={600}
          >
            {xLabel}
          </text>
          <text
            x={14}
            y={pad.top + plotH / 2}
            textAnchor="middle"
            fill="var(--text-secondary)"
            fontSize={compact ? 9.5 : 11}
            fontWeight={600}
            transform={`rotate(-90 14 ${pad.top + plotH / 2})`}
          >
            {yLabel}
          </text>

          {/* Interactive Hover Crosshair */}
          {hover && (
            <g pointerEvents="none" data-export-ignore="true">
              <line
                x1={hover.sx}
                y1={pad.top}
                x2={hover.sx}
                y2={pad.top + plotH}
                stroke="var(--text-muted)"
                strokeWidth={0.8}
                strokeDasharray="3 3"
              />
              <line
                x1={pad.left}
                y1={hover.sy}
                x2={pad.left + plotW}
                y2={hover.sy}
                stroke="var(--text-muted)"
                strokeWidth={0.8}
                strokeDasharray="3 3"
              />
              <rect
                x={Math.min(width - pad.right - 132, hover.sx + 6)}
                y={Math.max(pad.top + 4, hover.sy - 26)}
                width={126}
                height={20}
                rx={3}
                fill="var(--text-main)"
                opacity={0.88}
              />
              <text
                x={Math.min(width - pad.right - 132, hover.sx + 6) + 63}
                y={Math.max(pad.top + 4, hover.sy - 26) + 13}
                textAnchor="middle"
                fill="var(--bg-paper)"
                fontSize={9.5}
                className="num"
              >
                {fmtTick(hover.vx)} ; {fmtTick(hover.vy)}
              </text>
            </g>
          )}
        </svg>
      </div>

      {/* Compact inline legend */}
      {!compact && series.length > 0 && (
        <div
          className="flex flex-wrap items-center gap-x-4 gap-y-1 px-3 py-1.5 border-t text-[11px]"
          style={{ background: "var(--bg-panel)", borderColor: "var(--border-subtle)" }}
        >
          {series.map((s) => (
            <span key={s.id} className="inline-flex items-center gap-1.5" style={{ color: "var(--text-secondary)" }}>
              <span
                className="inline-block w-3.5 h-0.5"
                style={{
                  background: s.dashed ? "transparent" : s.color,
                  borderTop: s.dashed ? `2px dashed ${s.color}` : undefined,
                }}
              />
              {s.name}
            </span>
          ))}
        </div>
      )}
    </div>
  );
};
