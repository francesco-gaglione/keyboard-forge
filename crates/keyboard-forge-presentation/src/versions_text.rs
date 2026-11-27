//! Testi della pagina «Versioni» (dal catalogo) e logica pura (data, conferma).

use crate::i18n::{msg, Lang, Msg};

pub fn layers(count: usize, lang: Lang) -> String {
    msg(&Msg::Layers { count }, lang)
}

/// Avviso prima di sostituire una bozza con modifiche.
pub fn confirm_text(edited: usize, lang: Lang) -> String {
    msg(&Msg::ReplaceDraft { count: edited }, lang)
}

/// «16/11/2026 22:14» da secondi UTC e scarto dell'ora locale in secondi.
/// Senza scarto noto: ora UTC con l'indicazione «UTC».
pub fn format_when(unix: u64, offset_secs: Option<i64>) -> String {
    let local = unix as i64 + offset_secs.unwrap_or(0);
    let days = local.div_euclid(86_400);
    let rem = local.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    let text = format!("{d:02}/{m:02}/{y} {:02}:{:02}", rem / 3600, rem % 3600 / 60);
    if offset_secs.is_some() { text } else { format!("{text} UTC") }
}

/// Giorni dal 1970-01-01 a (anno, mese, giorno), calendario gregoriano.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// Scarto dell'ora locale da UTC, in secondi, a quell'istante.
pub fn local_offset(unix: u64) -> Option<i64> {
    let t = unix as libc::time_t;
    // SAFETY: `tm` e' un valore C da azzerare; `localtime_r` scrive solo in `tm`.
    unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&t, &mut tm).is_null() { None } else { Some(tm.tm_gmtoff) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_utc_and_offset() {
        // 2026-11-16 22:14:00 UTC
        let t = 1_794_867_240;
        assert_eq!(format_when(t, None), "16/11/2026 22:14 UTC");
        assert_eq!(format_when(t, Some(3600)), "16/11/2026 23:14");
        assert_eq!(format_when(t, Some(2 * 3600)), "17/11/2026 00:14");
        assert_eq!(format_when(0, Some(0)), "01/01/1970 00:00");
    }

    #[test]
    fn leap_day() {
        // 2028-02-29 12:00:00 UTC
        assert_eq!(format_when(1_835_438_400, Some(0)), "29/02/2028 12:00");
    }

    #[test]
    fn confirm_wording() {
        assert_eq!(confirm_text(3, Lang::It), "La bozza ha 3 modifiche: verranno sostituite");
        assert_eq!(confirm_text(1, Lang::It), "La bozza ha 1 modifica: verrà sostituita");
        assert_eq!(layers(1, Lang::It), "1 layer");
        assert_eq!(layers(4, Lang::It), "4 layer");
        assert_eq!(layers(4, Lang::En), "4 layers");
    }
}
