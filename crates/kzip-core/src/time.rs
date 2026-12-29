//! Conversions de dates. Tout est ramené en secondes UTC depuis 1970.

use chrono::{Datelike, Local, NaiveDate, TimeZone, Timelike};

/// Date « murale » (DOS, sans fuseau) vers UTC, dans le fuseau de la machine.
pub fn local_to_unix(date: (i32, u32, u32), time: (u32, u32, u32)) -> Option<i64> {
    let naive = NaiveDate::from_ymd_opt(date.0, date.1, date.2)?
        .and_hms_opt(time.0, time.1, time.2.min(59))?;
    Local.from_local_datetime(&naive).earliest().map(|d| d.timestamp())
}

pub type Wall = ((u16, u8, u8), (u8, u8, u8));

/// UTC vers date « murale », pour écrire les champs DOS du format ZIP.
pub fn unix_to_local(seconds: i64) -> Option<Wall> {
    let d = Local.timestamp_opt(seconds, 0).single()?;
    Some((
        (u16::try_from(d.year()).ok()?, d.month() as u8, d.day() as u8),
        (d.hour() as u8, d.minute() as u8, d.second() as u8),
    ))
}

const NT_EPOCH_OFFSET: i64 = 11_644_473_600;

/// FILETIME de Windows (100 ns depuis 1601) vers secondes UTC.
pub fn filetime_to_unix(filetime: u64) -> i64 {
    i64::try_from(filetime / 10_000_000).unwrap_or(i64::MAX) - NT_EPOCH_OFFSET
}

pub fn unix_to_filetime(seconds: i64) -> Option<u64> {
    let shifted = seconds.checked_add(NT_EPOCH_OFFSET)?;
    u64::try_from(shifted).ok()?.checked_mul(10_000_000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filetime_aller_retour() {
        let s = 1_767_000_000;
        assert_eq!(filetime_to_unix(unix_to_filetime(s).unwrap()), s);
    }

    #[test]
    fn heure_murale_aller_retour() {
        let s = 1_767_000_000;
        let ((y, mo, d), (h, mi, se)) = unix_to_local(s).unwrap();
        let back = local_to_unix(
            (i32::from(y), u32::from(mo), u32::from(d)),
            (u32::from(h), u32::from(mi), u32::from(se)),
        );
        assert_eq!(back, Some(s));
    }
}
