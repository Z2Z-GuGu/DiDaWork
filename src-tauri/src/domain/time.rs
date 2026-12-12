//! 本地时间小工具。
//!
//! 全项目统一使用「毫秒时间戳（i64）+ 本地日期」两个概念：
//! 时间戳用于记录精确区间，本地日期用于按天归档。
//!
//! 注意：这里的「一天」不是自然日，而是从**早上 6 点**到次日早上 6 点。

use chrono::{Datelike, Local, NaiveDate, NaiveDateTime, TimeZone, Timelike};

/// 一个统计日的起点（本地时间）。
///
/// 0–6 点的活动归到前一天，熬夜加班才不会算到"第二天"头上。
pub const DAY_START_HOUR: u32 = 6;

/// 当前时间的毫秒时间戳。
pub fn now_ms() -> i64 {
    Local::now().timestamp_millis()
}

/// 时间戳 → 本地日期时间。
pub fn to_local(ms: i64) -> NaiveDateTime {
    match Local.timestamp_millis_opt(ms).single() {
        Some(dt) => dt.naive_local(),
        None => Local.timestamp_millis_opt(0).unwrap().naive_local(),
    }
}

/// 时间戳所属的统计日：凌晨 6 点之前算前一天。
pub fn date_of(ms: i64) -> NaiveDate {
    let local = to_local(ms);
    if local.hour() < DAY_START_HOUR {
        local.date().pred_opt().unwrap_or_else(|| local.date())
    } else {
        local.date()
    }
}

/// 当前统计日。
pub fn today() -> NaiveDate {
    date_of(now_ms())
}

/// 某个统计日的起点（当天 06:00）的时间戳。
pub fn start_of_day_ms(date: NaiveDate) -> i64 {
    let naive = date
        .and_hms_opt(DAY_START_HOUR, 0, 0)
        .expect("06:00:00 一定合法");
    Local
        .from_local_datetime(&naive)
        .earliest()
        .map(|dt| dt.timestamp_millis())
        .unwrap_or_else(|| naive.and_utc().timestamp_millis())
}

/// 某个统计日的终点（次日 06:00）的时间戳。
pub fn end_of_day_ms(date: NaiveDate) -> i64 {
    start_of_day_ms(date.succ_opt().unwrap_or(date))
}

pub fn date_key(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
}

pub fn month_key(date: NaiveDate) -> String {
    date.format("%Y-%m").to_string()
}

/// 某天「当天第几分钟」（例如 09:00 → 540）对应的本地时间戳。
///
/// 用来把闹钟的上下班时刻换算成时间戳，按本地日历走，跨夏令时也不会偏移。
pub fn at_minutes(date: NaiveDate, minutes: u32) -> i64 {
    let midnight = date.and_hms_opt(0, 0, 0).expect("00:00:00 一定合法");
    let naive = midnight + chrono::Duration::minutes(minutes as i64);
    Local
        .from_local_datetime(&naive)
        .earliest()
        .map(|dt| dt.timestamp_millis())
        .unwrap_or_else(|| naive.and_utc().timestamp_millis())
}

pub fn parse_date(value: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d").ok()
}

/// 周一 = 0，周日 = 6。
pub fn weekday_index(date: NaiveDate) -> usize {
    date.weekday().num_days_from_monday() as usize
}

/// 把天数换算成给人看的字符串，仅用于日志。
pub fn clock_label(ms: i64) -> String {
    to_local(ms).format("%H:%M").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms_at(date: NaiveDate, hour: u32) -> i64 {
        let naive = date.and_hms_opt(hour, 0, 0).unwrap();
        Local
            .from_local_datetime(&naive)
            .earliest()
            .unwrap()
            .timestamp_millis()
    }

    #[test]
    fn 凌晨六点之前算前一天() {
        let day = NaiveDate::from_ymd_opt(2026, 11, 25).unwrap();
        let prev = day.pred_opt().unwrap();
        assert_eq!(date_of(ms_at(day, 0)), prev);
        assert_eq!(date_of(ms_at(day, 3)), prev);
        assert_eq!(date_of(ms_at(day, 5)), prev);
        assert_eq!(date_of(ms_at(day, 6)), day);
        assert_eq!(date_of(ms_at(day, 23)), day);
    }

    #[test]
    fn 统计日从早上六点跨到次日六点() {
        let day = NaiveDate::from_ymd_opt(2026, 11, 25).unwrap();
        let start = to_local(start_of_day_ms(day));
        let end = to_local(end_of_day_ms(day));
        assert_eq!((start.date(), start.hour()), (day, DAY_START_HOUR));
        assert_eq!(
            (end.date(), end.hour()),
            (day.succ_opt().unwrap(), DAY_START_HOUR)
        );
    }
}
