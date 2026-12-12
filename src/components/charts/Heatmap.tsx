import { useEffect, useRef, useState } from "react";

import { useI18n } from "@/i18n";
import { cn } from "@/lib/utils";
import { formatDayLabel, formatDuration, todayKey } from "@/lib/format";
import type { Heatmap as HeatmapData, HeatmapCell } from "@/lib/types";

const LEVEL_CLASS = [
  "bg-heat-0",
  "bg-heat-1",
  "bg-heat-2",
  "bg-heat-3",
  "bg-heat-4",
] as const;

const MONTH_NAMES = [
  "Jan",
  "Feb",
  "Mar",
  "Apr",
  "May",
  "Jun",
  "Jul",
  "Aug",
  "Sep",
  "Oct",
  "Nov",
  "Dec",
];

/** 格子尺寸上限（px）：窗口再宽也不让格子无限变大。下限不设，宁可小也不溢出。 */
const MAX_CELL = 16;
/** 星期标签列宽度（px） */
const LABEL_WIDTH = 12;
/** 星期标签与网格之间的间距（px） */
const LABEL_GAP = 6;
/** 月份轴高度（px） */
const AXIS_HEIGHT = 12;

/**
 * GitHub 风格的历史热力图：一列一周，从上到下为周一 → 周日。
 * 格子尺寸跟随容器宽度变化（ResizeObserver），窗口拉宽就变大、缩窄就变小。
 * 点格子可以切换"正在查看的那一天"。
 */
export function Heatmap({
  data,
  selected,
  onSelect,
}: {
  data: HeatmapData;
  selected: string;
  onSelect: (date: string) => void;
}) {
  const { t, lang } = useI18n();
  const today = todayKey();
  const containerRef = useRef<HTMLDivElement>(null);
  const [layout, setLayout] = useState({ cell: 8, gap: 3, gridWidth: 0 });

  // 补齐首周空白，使每列都是完整的 7 天
  const padded: (HeatmapCell | null)[] = [
    ...Array.from({ length: data.leadingBlanks }, () => null),
    ...data.cells,
  ];
  const columns: (HeatmapCell | null)[][] = [];
  for (let index = 0; index < padded.length; index += 7) {
    columns.push(padded.slice(index, index + 7));
  }
  const columnCount = Math.max(columns.length, 1);

  useEffect(() => {
    const element = containerRef.current;
    if (!element) return;

    const measure = () => {
      const total = element.clientWidth;
      // 网格可用宽度：扣掉星期标签列、它与网格之间的间距，再留 1px 余量。
      // 千万不能少算这里的 LABEL_GAP，否则整块会溢出容器、最后一列被裁掉。
      const avail = total - LABEL_WIDTH - LABEL_GAP - 1;
      const fit = (gap: number) => (avail - gap * (columnCount - 1)) / columnCount;
      // 先按 3px 间距试算，格子太小再把间距收到 2px，尽量让格子大一点。
      let gap = 3;
      let cell = fit(gap);
      if (cell < 7) {
        gap = 2;
        cell = fit(gap);
      }
      cell = Math.round(Math.min(cell, MAX_CELL) * 100) / 100;
      setLayout({
        cell,
        gap,
        gridWidth: cell * columnCount + gap * (columnCount - 1),
      });
    };

    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, [columnCount]);

  // 月份标签：某列里出现「1 号」就把月份标在这一列。
  // 相邻标签至少间隔 3 列，避免"11月""12月"挤在一起。
  const monthLabels: string[] = [];
  let lastMonth = "";
  let lastLabelColumn = -3;
  columns.forEach((column, index) => {
    const firstOfMonth = column.find((cell) => cell && cell.date.endsWith("-01"));
    const month = (firstOfMonth ?? column.find(Boolean))?.date.slice(5, 7) ?? "";
    if (!month || month === lastMonth) return;
    if (index - lastLabelColumn < 3) return;
    lastMonth = month;
    lastLabelColumn = index;
    monthLabels[index] = lang === "zh" ? `${Number(month)}月` : MONTH_NAMES[Number(month) - 1];
  });

  const { cell, gap, gridWidth } = layout;
  const columnTemplate = `repeat(${columnCount}, minmax(0, 1fr))`;

  return (
    <div ref={containerRef} className="flex w-full" style={{ gap: LABEL_GAP }}>
      {/* 星期标签：只显示一、三、五、日。行高与右侧网格逐行对齐。 */}
      <div
        className="shrink-0 pt-[16px] text-[8px] leading-none text-ink-faint"
        style={{ width: LABEL_WIDTH }}
      >
        <div
          className="grid"
          style={{ gridTemplateRows: `repeat(7, ${cell}px)`, rowGap: gap }}
        >
          {["一", "二", "三", "四", "五", "六", "日"].map((label, index) => (
            <span key={label} className="flex items-center">
              {index % 2 === 0 ? label : ""}
            </span>
          ))}
        </div>
      </div>

      {/* 网格宽度由 fr 列精确贴合容器，maxWidth 只用于大窗口时封顶，绝不外溢 */}
      <div className="min-w-0 flex-1" style={{ maxWidth: gridWidth }}>
        {/* 月份轴：与下面网格同列同间距；文字绝对定位，不参与宽度计算 */}
        <div
          className="mb-1 grid"
          style={{
            gridTemplateColumns: columnTemplate,
            columnGap: gap,
            height: AXIS_HEIGHT,
          }}
        >
          {columns.map((_, index) => (
            <span key={index} className="relative">
              <span
                className={cn(
                  "absolute top-0 whitespace-nowrap text-[8px] leading-[12px] text-ink-faint",
                  // 末尾几列的文字往左展开，避免超出网格右边界撑出横向滚动条
                  index >= columnCount - 2 ? "right-0" : "left-0",
                )}
              >
                {monthLabels[index]}
              </span>
            </span>
          ))}
        </div>

        <div
          className="grid"
          style={{
            gridTemplateColumns: columnTemplate,
            gridTemplateRows: `repeat(7, ${cell}px)`,
            gridAutoFlow: "column",
            columnGap: gap,
            rowGap: gap,
          }}
        >
          {padded.map((cellData, index) =>
            cellData ? (
              <button
                key={cellData.date}
                type="button"
                onClick={() => onSelect(cellData.date)}
                title={`${formatDayLabel(cellData.date, lang)} · ${
                  cellData.activeMs > 0
                    ? formatDuration(cellData.activeMs, lang)
                    : t("common.empty")
                }`}
                className={cn(
                  "rounded-[2px] transition-[box-shadow,transform]",
                  LEVEL_CLASS[cellData.level] ?? "bg-heat-0",
                  "hover:ring-1 hover:ring-ink/30",
                  cellData.date === selected && "ring-[1.5px] ring-ink/60",
                  cellData.date === today &&
                    cellData.date !== selected &&
                    "ring-1 ring-accent/70",
                )}
              />
            ) : (
              <span key={`blank-${index}`} />
            ),
          )}
        </div>
      </div>
    </div>
  );
}

/** 图例：少 → 多 */
export function HeatmapLegend() {
  const { t } = useI18n();
  return (
    <div className="flex items-center gap-1 text-[10px] text-ink-faint">
      <span>{t("stats.legendLess")}</span>
      {LEVEL_CLASS.map((className) => (
        <span key={className} className={cn("size-[8px] rounded-[2px]", className)} />
      ))}
      <span>{t("stats.legendMore")}</span>
    </div>
  );
}
