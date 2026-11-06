use crate::error::{AppError, Result};

fn invalid() -> AppError {
    AppError::bad_request("Quota Nextcloud invalide ou hors des limites LiteCloud.")
}

pub(super) fn fallback(gib: Option<u64>) -> Result<Option<u64>> {
    gib.map(|value| {
        value
            .checked_mul(1 << 30)
            .filter(|bytes| *bytes > 0 && *bytes <= i64::MAX as u64)
            .ok_or_else(invalid)
    })
    .transpose()
}

pub(super) fn resolve(value: Option<&str>, fallback: Option<u64>) -> Result<(u64, bool)> {
    let value = value.unwrap_or("none").trim();
    if matches!(value, "none" | "default" | "-3") {
        return fallback.map(|bytes| (bytes, true)).ok_or_else(|| AppError::bad_request(
            "Un quota Nextcloud est illimité ou absent. Précisez --fallback-quota-gib pour choisir explicitement un plafond LiteCloud.",
        ));
    }
    let end = value
        .find(|character: char| !character.is_ascii_digit() && character != '.')
        .unwrap_or(value.len());
    let unit = value[end..].trim().to_ascii_lowercase();
    let multiplier: u128 = match unit.as_str() {
        "" | "b" => 1,
        "k" | "kb" | "kib" => 1 << 10,
        "m" | "mb" | "mib" => 1 << 20,
        "g" | "gb" | "gib" => 1 << 30,
        "t" | "tb" | "tib" => 1 << 40,
        _ => return Err(invalid()),
    };
    let (whole, fraction) = value[..end].split_once('.').unwrap_or((&value[..end], ""));
    if whole.is_empty() || fraction.len() > 9 || !fraction.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(invalid());
    }
    let whole: u128 = whole.parse().map_err(|_| invalid())?;
    let denominator = 10u128.pow(fraction.len() as u32);
    let fraction: u128 = if fraction.is_empty() {
        0
    } else {
        fraction.parse().map_err(|_| invalid())?
    };
    let bytes = whole
        .checked_mul(denominator)
        .and_then(|value| value.checked_add(fraction))
        .and_then(|value| value.checked_mul(multiplier))
        .ok_or_else(invalid)?
        / denominator;
    if bytes == 0 || bytes > i64::MAX as u128 {
        return Err(invalid());
    }
    Ok((bytes as u64, false))
}

#[cfg(test)]
mod tests {
    use super::{fallback, resolve};

    #[test]
    fn test_quota_should_preserve_nextcloud_binary_units_and_decimal_precision() {
        assert_eq!(
            resolve(Some("1.5 GB"), None).expect("decimal quota"),
            (1_610_612_736, false)
        );
        assert_eq!(
            resolve(Some("5368709120"), None).expect("byte quota"),
            (5_368_709_120, false)
        );
        assert_eq!(
            resolve(Some("2 TiB"), None).expect("binary unit"),
            (2 << 40, false)
        );
    }

    #[test]
    fn test_quota_should_require_an_explicit_limit_for_unlimited_accounts() {
        let error = resolve(Some("none"), None).expect_err("no hidden default");
        assert!(error.message.contains("--fallback-quota-gib"));
        assert_eq!(
            resolve(None, fallback(Some(100)).expect("valid fallback")).expect("chosen limit"),
            (100 << 30, true)
        );
        assert!(fallback(Some(0)).is_err());
        assert!(fallback(Some(u64::MAX)).is_err());
        for value in [
            "0",
            "garbage",
            "1e30",
            "9.9.9 GB",
            "18446744073709551616 TB",
            "-1",
        ] {
            assert!(
                resolve(Some(value), Some(100)).is_err(),
                "invalid quotas must not use the fallback"
            );
        }
    }
}
