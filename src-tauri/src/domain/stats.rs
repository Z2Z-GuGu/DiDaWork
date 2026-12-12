//! 统计聚合：把"按天存储的时间段"整理成前端直接可画的形状。
//!
//! 所有聚合都在后端完成，前端只负责渲染——避免把逐日数据传到 WebView 再算一遍。

use chrono::NaiveDate;
use serde::Serialize;

use crate::domain::activity::{coalesce, ActiveSegment};
use crate::domain::alarm::{active_on, Alarm};
use crate::domain::time::{at_minutes, date_key, end_of_day_ms, start_of_day_ms, today};

/// 一天的详情。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DaySummary {
    pub date: String,
    pub active_ms: i64,
    pub segments: Vec<ActiveSegment>,
    /// 当天最早的开始时间（毫秒时间戳），没有记录时为 None。
    pub first_start_ms: Option<i64>,
    /// 当天最晚的结束时间。
    pub last_end_ms: Option<i64>,
    /// 最长的一段连续活跃。
    pub longest_ms: i64,
    /// 该天是否包含"正在进行中"的时段。
    pub live: bool,
    /// 是否是今天。
    pub is_today: bool,
}

/// 近期趋势（每根柱子一天）。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrendPoint {
    pub date: String,
    pub active_ms: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Trend {
    pub points: Vec<TrendPoint>,
    pub total_ms: i64,
    /// 只对"有记录的天"求平均，避免把休息日拉低均值。
    pub average_ms: i64,
    pub max_ms: i64,
}

/// 一条趋势样本。`recorded` 由调用方按当前模式判定"这天算不算有效数据"。
#[derive(Debug, Clone, Copy)]
pub struct TrendSample {
    pub date: NaiveDate,
    pub value_ms: i64,
    pub recorded: bool,
}

/// 某天的时间段分布（时间段曲线用）。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineDay {
    pub date: String,
    pub active_ms: i64,
    pub segments: Vec<ActiveSegment>,
}

/// 热力图格子。`level` 0..=4，0 表示没有任何活跃。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HeatmapCell {
    pub date: String,
    pub active_ms: i64,
    pub level: u8,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Heatmap {
    pub cells: Vec<HeatmapCell>,
    pub max_ms: i64,
    /// 四档颜色对应的下界，供图例展示。
    pub thresholds: [i64; 4],
    /// 首个格子的星期偏移（周一=0），前端据此补空白。
    pub leading_blanks: u8,
}

impl DaySummary {
    pub fn from_segments(date: NaiveDate, mut segments: Vec<ActiveSegment>, live: bool) -> Self {
        segments.retain(|segment| !segment.is_empty());
        segments.sort_by_key(|segment| segment.start_ms);
        let active_ms = segments.iter().map(|segment| segment.duration_ms()).sum();
        DaySummary {
            date: date_key(date),
            active_ms,
            first_start_ms: segments.first().map(|segment| segment.start_ms),
            last_end_ms: segments.last().map(|segment| segment.end_ms),
            longest_ms: segments.iter().map(|segment| segment.duration_ms()).max().unwrap_or(0),
            segments,
            live,
            is_today: date == today(),
        }
    }
}

pub fn trend(points: Vec<TrendSample>, exclude: Option<NaiveDate>) -> Trend {
    let total_ms = points.iter().map(|sample| sample.value_ms).sum::<i64>();
    // 日均只统计"已经有数据、且不是今天"的天：
    // * 今天还在增长，算进去会让均值偏低且一直跳动；
    // * 什么记录都没有的天（还没装应用 / 整天没开机）没有参考价值。
    //
    // 注意 `recorded` 由调用方按模式给出：工作模式用"有活跃记录"，
    // 摸鱼模式用"当天有原始活跃记录"——摸鱼 0 分钟是认真干活，不能当没数据剔掉。
    let values: Vec<i64> = points
        .iter()
        .filter(|sample| Some(sample.date) != exclude && sample.recorded)
        .map(|sample| sample.value_ms)
        .collect();
    let average_ms = if values.is_empty() {
        0
    } else {
        values.iter().sum::<i64>() / values.len() as i64
    };
    Trend {
        max_ms: points.iter().map(|sample| sample.value_ms).max().unwrap_or(0),
        total_ms,
        average_ms,
        points: points
            .into_iter()
            .map(|sample| TrendPoint {
                date: date_key(sample.date),
                active_ms: sample.value_ms,
            })
            .collect(),
    }
}

pub fn heatmap(cells: Vec<(NaiveDate, i64)>, reference_floor_ms: i64) -> Heatmap {
    let max_ms = cells.iter().map(|(_, ms)| *ms).max().unwrap_or(0);
    // 参考值取"实际最大值"与下限中的较大者——空闲期不会让颜色全部变深。
    // 下限按模式给：工作时长按 4 小时，摸鱼时长按 1.5 小时。
    let reference = max_ms.max(reference_floor_ms);
    let thresholds = [
        reference / 4,
        reference / 2,
        reference * 3 / 4,
        reference,
    ];
    let leading_blanks = cells
        .first()
        .map(|(date, _)| crate::domain::time::weekday_index(*date) as u8)
        .unwrap_or(0);
    Heatmap {
        max_ms,
        thresholds,
        leading_blanks,
        cells: cells
            .into_iter()
            .map(|(date, active_ms)| HeatmapCell {
                date: date_key(date),
                active_ms,
                level: level_of(active_ms, &thresholds),
            })
            .collect(),
    }
}

fn level_of(active_ms: i64, thresholds: &[i64; 4]) -> u8 {
    if active_ms <= 0 {
        return 0;
    }
    let mut level = 1;
    for (index, threshold) in thresholds.iter().enumerate() {
        if active_ms >= *threshold {
            level = (index + 1) as u8;
        }
    }
    level.min(4)
}

/// 一天的可用区间（用于把跨天时段裁剪到当天）。
pub fn day_bounds(date: NaiveDate) -> (i64, i64) {
    (start_of_day_ms(date), end_of_day_ms(date))
}

// ---------------------------------------------------------------------------
// 摸鱼：上班时间段内"不在工作"的时间
// ---------------------------------------------------------------------------

/// 某天生效的上班时间段（毫秒），按开始时间排序并合并重叠。
///
/// 时间段来自闹钟：只有"启用 + 今天重复"的闹钟算数，所以调休、周末没排班时
/// 摸鱼统计自然为空——没有上班时间，也就谈不上上班时间摸鱼。
pub fn work_windows(alarms: &[Alarm], date: NaiveDate) -> Vec<(i64, i64)> {
    let mut windows: Vec<(i64, i64)> = alarms
        .iter()
        .filter(|alarm| active_on(alarm, date))
        .map(|alarm| {
            (
                at_minutes(date, alarm.clock_in.minutes()),
                at_minutes(date, alarm.clock_out.minutes()),
            )
        })
        .filter(|(start, end)| end > start)
        .collect();
    windows.sort_by_key(|(start, _)| *start);

    let mut merged: Vec<(i64, i64)> = Vec::with_capacity(windows.len());
    for (start, end) in windows {
        match merged.last_mut() {
            Some(last) if start <= last.1 => last.1 = last.1.max(end),
            _ => merged.push((start, end)),
        }
    }
    merged
}

/// `[from, to)` 里没有被 `active` 覆盖的部分。`active` 需按开始时间排序。
fn gaps_in(active: &[ActiveSegment], from: i64, to: i64) -> Vec<ActiveSegment> {
    let mut gaps = Vec::new();
    let mut cursor = from;
    for segment in active {
        if segment.end_ms <= cursor {
            continue;
        }
        if segment.start_ms >= to {
            break;
        }
        if segment.start_ms > cursor {
            gaps.push(ActiveSegment::new(cursor, segment.start_ms.min(to)));
        }
        cursor = cursor.max(segment.end_ms);
        if cursor >= to {
            break;
        }
    }
    if cursor < to {
        gaps.push(ActiveSegment::new(cursor, to));
    }
    gaps
}

/// 上班时间段内没有键鼠活动的时间段。
///
/// `until_ms` 供今天使用：只统计到此刻为止，未来的上班时间还不能算"已经摸了"。
/// 传 `None` 则按整段上班时间算（历史某天）。
pub fn fish_segments(
    alarms: &[Alarm],
    date: NaiveDate,
    active: &[ActiveSegment],
    until_ms: Option<i64>,
) -> Vec<ActiveSegment> {
    let (day_start, day_end) = day_bounds(date);
    let limit = until_ms.unwrap_or(day_end).clamp(day_start, day_end);
    let mut fish = Vec::new();
    for (start, end) in work_windows(alarms, date) {
        let from = start.max(day_start);
        let to = end.min(limit);
        if to <= from {
            continue;
        }
        fish.extend(gaps_in(active, from, to));
    }
    coalesce(&mut fish);
    fish
}

/// 今天的摸鱼结果。
pub struct FishView {
    pub segments: Vec<ActiveSegment>,
    /// 此刻是否正处在"摸鱼"中（在上班时间内、且已经判定离开）。
    pub live: bool,
}

/// 计算今天的摸鱼时段。
///
/// `active_now` 表示状态机里还留着一段"进行中"的时段——也就是最后一次输入还在冻结窗口内。
/// 这段时间按产品规则仍算工作，不能提前算成摸鱼，所以把时间轴截到那段时段的末尾，
/// 等冻结阈值真的过了（时段被关闭）再把它计进来。
pub fn fish_now(
    alarms: &[Alarm],
    date: NaiveDate,
    active: &[ActiveSegment],
    active_now: bool,
    now_ms: i64,
) -> FishView {
    let cutoff = if active_now {
        active.last().map_or(now_ms, |segment| segment.end_ms.min(now_ms))
    } else {
        now_ms
    };
    let segments = fish_segments(alarms, date, active, Some(cutoff));
    // 摸鱼时段被裁到 cutoff，所以"最后一段正好顶到 cutoff"就意味着此刻还在摸鱼。
    let live = !active_now && segments.last().is_some_and(|segment| segment.end_ms >= cutoff);
    FishView { segments, live }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::alarm::ClockTime;

    const HOUR: i64 = 3_600_000;
    const MIN: i64 = 60_000;

    fn day(day_of_month: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, day_of_month).unwrap()
    }

    fn at(date: NaiveDate, hour: u32, minute: u32) -> i64 {
        at_minutes(date, hour * 60 + minute)
    }

    fn alarm(id: &str, start: &str, end: &str) -> Alarm {
        Alarm {
            id: id.into(),
            label: "上班".into(),
            clock_in: ClockTime::parse(start).unwrap(),
            clock_out: ClockTime::parse(end).unwrap(),
            ringtone_in: "a".into(),
            ringtone_out: "a".into(),
            weekdays: vec![true; 7],
            enabled: true,
        }
    }

    fn sample(date: NaiveDate, value_ms: i64, recorded: bool) -> TrendSample {
        TrendSample {
            date,
            value_ms,
            recorded,
        }
    }

    #[test]
    fn 热力图分级在四档内() {
        let thresholds = [HOUR, 2 * HOUR, 3 * HOUR, 4 * HOUR];
        assert_eq!(level_of(0, &thresholds), 0);
        assert_eq!(level_of(HOUR / 2, &thresholds), 1);
        assert_eq!(level_of(HOUR, &thresholds), 1);
        assert_eq!(level_of(2 * HOUR, &thresholds), 2);
        assert_eq!(level_of(3 * HOUR, &thresholds), 3);
        assert_eq!(level_of(9 * HOUR, &thresholds), 4);
    }

    #[test]
    fn 平均值忽略没有记录的天() {
        let base = day(20);
        let result = trend(
            vec![
                sample(base, 2 * HOUR, true),
                sample(base.succ_opt().unwrap(), 0, false),
                sample(base.succ_opt().unwrap().succ_opt().unwrap(), 4 * HOUR, true),
            ],
            None,
        );
        assert_eq!(result.average_ms, 3 * HOUR);
        assert_eq!(result.max_ms, 4 * HOUR);
        assert_eq!(result.total_ms, 6 * HOUR);
    }

    #[test]
    fn 摸鱼模式下的零值仍然计入日均() {
        let base = day(20);
        let result = trend(
            vec![
                // 两小时摸鱼
                sample(base, 2 * HOUR, true),
                // 一分钟没摸，但这天确实上班了，算有效样本
                sample(base.succ_opt().unwrap(), 0, true),
            ],
            None,
        );
        assert_eq!(result.average_ms, HOUR);
        assert_eq!(result.total_ms, 2 * HOUR);
    }

    #[test]
    fn 日均不包含今天() {
        let base = day(20);
        let today = base.succ_opt().unwrap();
        let result = trend(
            vec![sample(base, 8 * HOUR, true), sample(today, 1 * HOUR, true)],
            Some(today),
        );
        // 今天只有 1 小时且还在涨，不参与均值；累计仍然算上它。
        assert_eq!(result.average_ms, 8 * HOUR);
        assert_eq!(result.total_ms, 9 * HOUR);
        assert_eq!(result.points.len(), 2);
    }

    #[test]
    fn 上班时间段只取当天生效的闹钟() {
        let mut off = alarm("b", "20:00", "22:00");
        off.enabled = false;
        let mut other_day = alarm("c", "08:00", "09:00");
        other_day.weekdays = vec![false, true, false, false, false, false, false];
        let date = day(25); // 2026-11-25 是周三
        let windows = work_windows(&[alarm("a", "09:00", "12:00"), off, other_day], date);
        assert_eq!(windows, vec![(at(date, 9, 0), at(date, 12, 0))]);
    }

    #[test]
    fn 摸鱼是上班时间段减去活跃时间() {
        let date = day(25);
        let alarms = vec![alarm("a", "09:00", "12:00"), alarm("b", "14:00", "18:00")];
        // 09:00–10:00 干活，10:30–11:00 干了 30 分钟，午休不算，14:00–18:00 全程没动
        let active = vec![
            ActiveSegment::new(at(date, 9, 0), at(date, 10, 0)),
            ActiveSegment::new(at(date, 10, 30), at(date, 11, 0)),
        ];
        let fish = fish_segments(&alarms, date, &active, None);
        assert_eq!(
            fish,
            vec![
                ActiveSegment::new(at(date, 10, 0), at(date, 10, 30)),
                ActiveSegment::new(at(date, 11, 0), at(date, 12, 0)),
                ActiveSegment::new(at(date, 14, 0), at(date, 18, 0)),
            ]
        );
    }

    #[test]
    fn 上班时间之前和午休时段都不算摸鱼() {
        let date = day(25);
        let alarms = vec![alarm("a", "09:00", "12:00"), alarm("b", "14:00", "18:00")];
        let active = vec![ActiveSegment::new(at(date, 7, 0), at(date, 8, 0))];
        let fish = fish_segments(&alarms, date, &active, Some(at(date, 13, 0)));
        // 只统计到 13:00：上午整段 3 小时，午休 12:00–14:00 不进入任何区间
        assert_eq!(fish, vec![ActiveSegment::new(at(date, 9, 0), at(date, 12, 0))]);
    }

    #[test]
    fn 今天只统计到此刻() {
        let date = day(25);
        let alarms = vec![alarm("a", "09:00", "12:00")];
        let fish = fish_segments(&alarms, date, &[], Some(at(date, 10, 15)));
        assert_eq!(
            fish,
            vec![ActiveSegment::new(at(date, 9, 0), at(date, 10, 15))]
        );
    }

    #[test]
    fn 冻结窗口内不提前算摸鱼() {
        let date = day(25);
        let alarms = vec![alarm("a", "09:00", "12:00")];
        let now = at(date, 10, 5);
        // 最后一次输入在 10:00，状态机还留着进行中的时段
        let active = vec![ActiveSegment::new(at(date, 9, 0), at(date, 10, 0))];
        let view = fish_now(&alarms, date, &active, true, now);
        // 10:00–10:05 还在冻结窗口里，仍算工作，不产生摸鱼段
        assert!(view.segments.is_empty());
        assert!(!view.live);
    }

    #[test]
    fn 判定离开后进入摸鱼并标记进行中() {
        let date = day(25);
        let alarms = vec![alarm("a", "09:00", "12:00")];
        let now = at(date, 10, 30);
        let active = vec![ActiveSegment::new(at(date, 9, 0), at(date, 10, 0))];
        let view = fish_now(&alarms, date, &active, false, now);
        assert_eq!(
            view.segments,
            vec![ActiveSegment::new(at(date, 10, 0), now)]
        );
        assert!(view.live);
    }

    #[test]
    fn 下班之后的空闲不算摸鱼() {
        let date = day(25);
        let alarms = vec![alarm("a", "09:00", "12:00")];
        let view = fish_now(&alarms, date, &[], false, at(date, 15, 0));
        assert_eq!(view.segments, vec![ActiveSegment::new(at(date, 9, 0), at(date, 12, 0))]);
        // 12:00 之后已经不在上班时间段里，虽然空闲但不算"在摸鱼"
        assert!(!view.live);
    }

    #[test]
    fn 没有闹钟就没有摸鱼统计() {
        let date = day(25);
        assert!(work_windows(&[], date).is_empty());
        assert!(fish_segments(&[], date, &[], None).is_empty());
    }

    #[test]
    fn 摸鱼段的毫秒数可以逐段相加() {
        let date = day(25);
        let alarms = vec![alarm("a", "09:00", "11:00")];
        let active = vec![ActiveSegment::new(at(date, 9, 0), at(date, 9, 30))];
        let total: i64 = fish_segments(&alarms, date, &active, None)
            .iter()
            .map(ActiveSegment::duration_ms)
            .sum();
        assert_eq!(total, 90 * MIN);
    }
}
