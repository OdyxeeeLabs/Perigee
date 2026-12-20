import { useId } from "react";
import { formatNumber } from "@/lib/locale/format";
import type { VaultHistoryPoint } from "@/types/vault";
import { useLocale } from "@/components/LocaleSync";
import { formatAmount } from "@/lib/locale/format";

export interface HistoricalPerformanceChartProps {
  history: VaultHistoryPoint[];
  /** Which series to plot. Defaults to "apy". */
  metric?: "apy" | "tvl";
  width?: number;
  height?: number;
  className?: string;
}

const formatDate = (timestamp: string): string => {
  const date = new Date(timestamp);
  if (Number.isNaN(date.getTime())) return timestamp;
  return date.toISOString().slice(0, 10);
};

/**
 * Historical performance sparkline — issue #684.
 *
 * `package.json` has no charting library, and `next.config.js` already
 * splits large vendor chunks deliberately (`mermaid`, `framer-motion`,
 * `@tanstack`) to keep bundle size down (#686). Adding a chart dependency for
 * one sparkline would work against that, so this is a small inline SVG
 * polyline — no dependency, fully themeable, and cheap to render inside a
 * modal that may open/close frequently.
 */
export function HistoricalPerformanceChart({
  history,
  metric = "apy",
  width = 480,
  height = 120,
  className = "",
}: HistoricalPerformanceChartProps) {
  const locale = useLocale();
  const id = useId();
  const descriptionId = `${id}-description`;
  const metricLabel = metric === "apy" ? "APY" : "TVL";
  const validHistory = Array.isArray(history)
    ? history.filter((point) => Number.isFinite(point[metric]))
    : [];

  if (validHistory.length === 0) {
    return (
      <div
        role="status"
        aria-live="polite"
        aria-label={`No historical ${metricLabel} data available`}
        data-testid="historical-performance-empty"
        className={`flex w-full flex-col items-center justify-center rounded-lg border border-dashed border-slate-800 bg-slate-900/40 px-4 text-center text-xs text-slate-400 ${className}`}
        style={{ height }}
      >
        <p className="font-medium text-slate-300">
          No historical {metricLabel} data available.
        </p>
        <p className="mt-1 text-slate-500">
          Chart data will appear once performance points are recorded.
        </p>
      </div>
    );
  }

  const values = validHistory.map((p) => p[metric]);
  const min = Math.min(...values);
  const max = Math.max(...values);
  const range = max - min || 1;
  const padding = 8;

  const points = values.map((value, index) => {
    const x =
      validHistory.length === 1
        ? padding
        : padding + (index / (validHistory.length - 1)) * (width - padding * 2);
    const y = height - padding - ((value - min) / range) * (height - padding * 2);
    return [x, y] as const;
  });

  const polyline = points.map(([x, y]) => `${x.toFixed(1)},${y.toFixed(1)}`).join(" ");
  const areaPath = `M${points[0][0].toFixed(1)},${height} L${polyline
    .split(" ")
    .join(" L")} L${points[points.length - 1][0].toFixed(1)},${height} Z`;

  const first = values[0];
  const last = values[values.length - 1];
  const trendUp = last >= first;
  const startTime = formatDate(validHistory[0].timestamp);
  const endTime = formatDate(validHistory[validHistory.length - 1].timestamp);
  const description =
    `Historical ${metricLabel} from ${startTime} to ${endTime}: ` +
    `${validHistory.length} data points, trending ${trendUp ? "up" : "down"} ` +
    `from ${first.toLocaleString()} to ${last.toLocaleString()}. ` +
    `Lowest ${min.toLocaleString()}, highest ${max.toLocaleString()}.`;

  return (
    <svg
      data-no-mirror-rtl="true"
      viewBox={`0 0 ${width} ${height}`}
      width="100%"
      height={height}
      className={className}
      role="img"
      aria-label={`Historical ${metricLabel} chart, ${validHistory.length} data points, trending ${
        trendUp ? "up" : "down"
      } from ${formatAmount(first, locale)} to ${formatAmount(last, locale)}`}
    >
      <path d={areaPath} fill={trendUp ? "rgba(52,211,153,0.12)" : "rgba(248,113,113,0.12)"} stroke="none" />
      <polyline
        points={polyline}
        fill="none"
        stroke={trendUp ? "#34d399" : "#f87171"}
        strokeWidth={2}
        strokeLinejoin="round"
        strokeLinecap="round"
      />
      <circle
        cx={points[points.length - 1][0]}
        cy={points[points.length - 1][1]}
        r={3}
        fill={trendUp ? "#34d399" : "#f87171"}
      />
    </svg>
  );
}
