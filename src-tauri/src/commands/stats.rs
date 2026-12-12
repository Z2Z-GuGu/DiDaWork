//! 统计相关命令。聚合全部在后端完成，前端拿到的就是可以直接画的数组。
//!
//! 所有命令都走 `day_view()`：它按设置里的统计口径（工作 / 摸鱼）给出"要展示的时段"，
//! 所以切换模式后四块图表（总览、趋势、时间段、热力图）会一起换口径，不需要各自判断。

use chrono::{Days, NaiveDate};
use tauri::State;

use crate::domain::activity::{coalesce, ActiveSegment};
use crate::domain::settings::StatsMode;
use crate::domain::stats::{
    fish_now, fish_segments, heatmap, trend, DaySummary, Heatmap, TimelineDay, Trend, TrendSample,
};
use crate::domain::time::{self, date_key, weekday_index};
use crate::state::{LiveStatus, SharedState};

/// 工作模式下热力图的参考下限：4 小时。
const WORK_HEATMAP_FLOOR_MS: i64 = 4 * 3_600_000;
/// 摸鱼模式下的参考下限：1.5 小时已经算"摸得挺多"。
const FISH_HEATMAP_FLOOR_MS: i64 = 90 * 60_000;

/// 某天按当前统计模式得到的视图。
struct DayView {
    /// 要展示的时段：工作模式是活跃段，摸鱼模式是上班时间内的空闲段。
    segments: Vec<ActiveSegment>,
    /// 此刻是否仍处于其中（进行中的时段）。
    live: bool,
    /// 原始活跃毫秒数。摸鱼模式下用它判断"这天到底有没有数据"——摸鱼 0 分钟是有效样本。
    raw_active_ms: i64,
}

fn value_of(segments: &[ActiveSegment]) -> i64 {
    segments.iter().map(ActiveSegment::duration_ms).sum()
}

fn day_view(state: &SharedState, date: NaiveDate) -> DayView {
    let is_today = date == time::today();
    let (raw, raw_live) = if is_today {
        state.today_segments()
    } else {
        (state.store.segments_on(date), false)
    };
    let raw_active_ms = value_of(&raw);

    if state.settings().stats_mode == StatsMode::Work {
        return DayView {
            segments: raw,
            live: raw_live,
            raw_active_ms,
        };
    }

    // 摸鱼 = 上班时间段 ∩ 非活跃时间。
    // 但整天一条活跃记录都没有时（应用没在跑、或还没装），把整个班次都算成摸鱼显然不对，
    // 这一天就按"没有数据"处理，跟工作模式下的 0 保持一致。
    if raw_active_ms == 0 {
        return DayView {
            segments: Vec::new(),
            live: false,
            raw_active_ms,
        };
    }

    let alarms = state.alarms();
    if is_today {
        let view = fish_now(&alarms, date, &raw, raw_live, time::now_ms());
        DayView {
            segments: view.segments,
            live: view.live,
            raw_active_ms,
        }
    } else {
        DayView {
            segments: fish_segments(&alarms, date, &raw, None),
            live: false,
            raw_active_ms,
        }
    }
}

#[tauri::command]
pub fn get_live_status(state: State<'_, SharedState>) -> LiveStatus {
    state.live_status()
}

/// 某天的详情；不传日期默认今天。今天的统计会包含"进行中"的时段。
#[tauri::command]
pub fn get_day_summary(state: State<'_, SharedState>, date: Option<String>) -> DaySummary {
    let day = date
        .as_deref()
        .and_then(time::parse_date)
        .unwrap_or_else(time::today);
    let view = day_view(state.inner(), day);
    DaySummary::from_segments(day, view.segments, view.live)
}

/// 截止到 `end`（默认今天）的最近 `days` 天统计（含今天进行中的部分）。
///
/// 日均刻意排除今天：今天的数据还在增长，算进去会让均值偏低并一直跳动。
#[tauri::command]
pub fn get_trend(state: State<'_, SharedState>, days: u32, end: Option<String>) -> Trend {
    let days = days.clamp(1, 120) as u64;
    let to = resolve_end(end);
    let from = to - Days::new(days.saturating_sub(1));
    let mode = state.settings().stats_mode;
    let samples = state
        .store
        .segments_between(from, to)
        .into_iter()
        .map(|(date, _)| {
            let view = day_view(state.inner(), date);
            let value_ms = value_of(&view.segments);
            // "算不算有效数据"按模式定：
            // 工作模式看有没有活跃记录；摸鱼模式看这天有没有上过班——
            // 摸鱼 0 分钟是"认真干活"，不能像休息日那样从日均里剔掉。
            let recorded = match mode {
                StatsMode::Work => value_ms > 0,
                StatsMode::Fish => view.raw_active_ms > 0,
            };
            TrendSample {
                date,
                value_ms,
                recorded,
            }
        })
        .collect();
    trend(samples, Some(time::today()))
}

/// 截止到 `end`（默认今天）的最近 `days` 天时间段分布。
#[tauri::command]
pub fn get_timeline(state: State<'_, SharedState>, days: u32, end: Option<String>) -> Vec<TimelineDay> {
    let days = days.clamp(1, 31) as u64;
    let to = resolve_end(end);
    let from = to - Days::new(days.saturating_sub(1));
    state
        .store
        .segments_between(from, to)
        .into_iter()
        .map(|(date, _)| {
            let mut view = day_view(state.inner(), date);
            coalesce(&mut view.segments);
            TimelineDay {
                date: date_key(date),
                active_ms: value_of(&view.segments),
                segments: view.segments,
            }
        })
        .collect()
}

/// 历史热力图，`weeks` 列，最后一列是本周。
#[tauri::command]
pub fn get_heatmap(state: State<'_, SharedState>, weeks: u32) -> Heatmap {
    let weeks = weeks.clamp(1, 53) as u64;
    let today = time::today();
    // 从 (weeks-1) 周前的周一开始，保证格子按整周对齐。
    let back = weekday_index(today) as u64 + (weeks - 1) * 7;
    let from = today - Days::new(back);
    let cells = state
        .store
        .segments_between(from, today)
        .into_iter()
        .map(|(date, _)| (date, value_of(&day_view(state.inner(), date).segments)))
        .collect();
    let floor = match state.settings().stats_mode {
        StatsMode::Work => WORK_HEATMAP_FLOOR_MS,
        StatsMode::Fish => FISH_HEATMAP_FLOOR_MS,
    };
    heatmap(cells, floor)
}

fn resolve_end(end: Option<String>) -> NaiveDate {
    end.as_deref()
        .and_then(time::parse_date)
        .filter(|date| *date <= time::today())
        .unwrap_or_else(time::today)
}
