// 2026-12-01：离线中国农历（阴历）历表（1900–2100），用于阴历生日/传统节日自动换算每年公历日期与提前提醒。
use chrono::{Datelike, Duration, NaiveDate};

const START_YEAR: i32 = 1900;
const END_YEAR: i32 = 2100;

// 2026-12-01：位布局（经 ICU Asia/Shanghai 1900–2100 全量连续性校验）：
// - bits 0..3：闰月月份（1..12，0 表示无闰月）
// - bit 4：闰月是否大月（1=30天，0=29天）
// - bits 5..16：第 m 月（1..12）是否大月，位于 bit (17 - m)
const LUNAR_INFO: [u32; 201] = [
    0x097a8, 0x095c0, 0x14ae0, 0x0a9a5, 0x1a4c0, 0x1b2a0, 0x0cab4, 0x0ad40, 0x135a0, 0x0aba2,
    0x095c0, 0x14b66, 0x149a0, 0x1a4a0, 0x1a4b5, 0x16a80, 0x1ad40, 0x11b53, 0x12b60, 0x092f7,
    0x092e0, 0x14960, 0x16176, 0x0d4a0, 0x0da80, 0x156b4, 0x056c0, 0x12ae0, 0x0a5e2, 0x092e0,
    0x0cac6, 0x1a940, 0x1d4a0, 0x0d535, 0x0b5a0, 0x056c0, 0x10dd3, 0x125c0, 0x191b7, 0x192a0,
    0x1a940, 0x1b156, 0x16aa0, 0x0ad40, 0x14b74, 0x04ba0, 0x125a0, 0x1a562, 0x152a0, 0x16aa7,
    0x0d940, 0x16aa0, 0x0a6b5, 0x09b60, 0x04b60, 0x10af3, 0x0a560, 0x15348, 0x1d2a0, 0x0d540,
    0x15d46, 0x156a0, 0x096c0, 0x155c4, 0x14ae0, 0x0a4c0, 0x1e4c3, 0x1b2a0, 0x0b6a7, 0x0ad40,
    0x12da0, 0x09ba5, 0x095a0, 0x149a0, 0x1a9a4, 0x1a4a0, 0x1aaa8, 0x16a80, 0x16d40, 0x12b56,
    0x12b60, 0x09360, 0x152e4, 0x14960, 0x164ea, 0x0d4a0, 0x0da80, 0x15a97, 0x156c0, 0x12ae0,
    0x095e5, 0x092e0, 0x0c960, 0x0e943, 0x1d4a0, 0x0d6a8, 0x0b580, 0x156c0, 0x12dc5, 0x125c0,
    0x192c0, 0x1b2a4, 0x1a940, 0x1b4a0, 0x0eaa2, 0x0ad40, 0x15767, 0x04ba0, 0x125a0, 0x19565,
    0x152a0, 0x16940, 0x17944, 0x15aa0, 0x0aba9, 0x09740, 0x14b60, 0x0a2f6, 0x0a4e0, 0x15260,
    0x0f2a4, 0x0d540, 0x15aa0, 0x0b6a2, 0x096c0, 0x14dc6, 0x149e0, 0x0a4c0, 0x1d4c5, 0x1aa40,
    0x1b540, 0x0ed43, 0x12da0, 0x095eb, 0x095a0, 0x149a0, 0x1a176, 0x1a4a0, 0x1aa40, 0x1ba85,
    0x16b40, 0x0ada0, 0x0ab62, 0x09360, 0x14ae7, 0x14960, 0x154a0, 0x164b5, 0x0da40, 0x15b40,
    0x096d3, 0x126e0, 0x093e8, 0x092e0, 0x0c960, 0x0d156, 0x1d4a0, 0x0d640, 0x14d94, 0x155c0,
    0x125c0, 0x1a5c3, 0x192c0, 0x1aaa7, 0x1a940, 0x1b4a0, 0x0baa5, 0x0ad40, 0x14da0, 0x0aba4,
    0x125a0, 0x15368, 0x152a0, 0x16940, 0x16d46, 0x15aa0, 0x0ab40, 0x15744, 0x14b60, 0x0a560,
    0x164e3, 0x0d260, 0x0e667, 0x0d540, 0x15aa0, 0x096b5, 0x096c0, 0x14ae0, 0x0a9c4, 0x1a2c0,
    0x1d2c8, 0x1aa40, 0x1b540, 0x0d556, 0x0ada0, 0x095c0, 0x153a4, 0x145a0, 0x1a2a0, 0x1e4a2,
    0x1aa40,
];

fn month_days(info: u32, month: u8) -> i64 {
    if (info & (1 << (17 - month as u32))) != 0 {
        30
    } else {
        29
    }
}

fn leap_month(info: u32) -> u8 {
    (info & 0xf) as u8
}

fn leap_days(info: u32) -> i64 {
    if leap_month(info) == 0 {
        0
    } else if (info & 0x10) != 0 {
        30
    } else {
        29
    }
}

fn year_days(info: u32) -> i64 {
    let mut total = 0;
    for m in 1..=12 {
        total += month_days(info, m);
    }
    total + leap_days(info)
}

/// 将指定农历年的某月某日（非闰月；若当年该月仅 29 天则 30 日平滑落到 29 日）换算为公历日期。
pub fn lunar_to_solar(lunar_year: i32, month: u8, day: u8) -> Option<NaiveDate> {
    if !(START_YEAR..=END_YEAR).contains(&lunar_year) || !(1..=12).contains(&month) || !(1..=30).contains(&day) {
        return None;
    }
    let base = NaiveDate::from_ymd_opt(1900, 1, 31)?;
    let mut offset: i64 = 0;
    for y in START_YEAR..lunar_year {
        offset += year_days(LUNAR_INFO[(y - START_YEAR) as usize]);
    }
    let info = LUNAR_INFO[(lunar_year - START_YEAR) as usize];
    let leap = leap_month(info);
    for m in 1..month {
        offset += month_days(info, m);
        if leap == m {
            offset += leap_days(info);
        }
    }
    let clamped_day = (day as i64).min(month_days(info, month));
    offset += clamped_day - 1;
    Some(base + Duration::days(offset))
}

/// 查找从 `today` 起（含当天）最近一次该农历月日对应的公历日期；检查前后跨年农历年份。
pub fn next_lunar_occurrence(month: u8, day: u8, today: NaiveDate) -> Option<NaiveDate> {
    for ly in [today.year() - 1, today.year(), today.year() + 1, today.year() + 2] {
        if let Some(d) = lunar_to_solar(ly, month, day) {
            if d >= today {
                return Some(d);
            }
        }
    }
    None
}

/// 返回 `today` 附近所有可能的该农历月日公历日期（用于提前提醒与跨公历年边界匹配）。
pub fn lunar_occurrences_near(month: u8, day: u8, today: NaiveDate) -> Vec<NaiveDate> {
    [today.year() - 1, today.year(), today.year() + 1]
        .into_iter()
        .filter_map(|ly| lunar_to_solar(ly, month, day))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_known_lunar_festivals_and_cross_year_dates_accurately() {
        // 2025 中秋（闰六月年份）：2025-10-06
        assert_eq!(lunar_to_solar(2025, 8, 15), NaiveDate::from_ymd_opt(2025, 10, 6));
        // 2026 春节与中秋
        assert_eq!(lunar_to_solar(2026, 1, 1), NaiveDate::from_ymd_opt(2026, 2, 17));
        assert_eq!(lunar_to_solar(2026, 8, 15), NaiveDate::from_ymd_opt(2026, 9, 25));
        // 2026 腊月廿三小年落在公历 2027-01-30
        assert_eq!(lunar_to_solar(2026, 12, 23), NaiveDate::from_ymd_opt(2027, 1, 30));
        // 2027 春节与中秋
        assert_eq!(lunar_to_solar(2027, 1, 1), NaiveDate::from_ymd_opt(2027, 2, 7));
        assert_eq!(lunar_to_solar(2027, 8, 15), NaiveDate::from_ymd_opt(2027, 9, 15));
        // 2028 端午（闰五月年份，取非闰五月）
        assert_eq!(lunar_to_solar(2028, 5, 5), NaiveDate::from_ymd_opt(2028, 5, 28));
    }

    #[test]
    fn next_occurrence_handles_cross_gregorian_year_and_small_month_day_30() {
        // 2027-01-15 查询腊月廿三，应匹配农历 2026 年的腊月廿三（2027-01-30）而非跳到 2028 年。
        let today = NaiveDate::from_ymd_opt(2027, 1, 15).unwrap();
        assert_eq!(
            next_lunar_occurrence(12, 23, today),
            NaiveDate::from_ymd_opt(2027, 1, 30)
        );
        // 2026-12-01 查询八月十五，应落到 2027-09-15。
        let dec = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        assert_eq!(
            next_lunar_occurrence(8, 15, dec),
            NaiveDate::from_ymd_opt(2027, 9, 15)
        );
        // 小月（29 天）设定三十时平滑落到廿九，不会返回 None。
        // 2026 腊月为小月（0x149e0 bit 5 == 0），廿九 = 2027-02-06（除夕）。
        assert_eq!(
            lunar_to_solar(2026, 12, 30),
            NaiveDate::from_ymd_opt(2027, 2, 6)
        );
    }
}
