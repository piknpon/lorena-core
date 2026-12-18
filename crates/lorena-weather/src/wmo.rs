/// Mapeo WMO (Open-Meteo) -> iconos Nerd Font monocromáticos.
pub fn weather_icon(code: i32, is_day: bool) -> &'static str {
    match code {
        0 => {
            if is_day {
                "󰖙"
            } else {
                "󰖔"
            }
        }
        1 | 2 => {
            if is_day {
                "󰖕"
            } else {
                "󰼱"
            }
        }
        3 => "󰖐",
        45 | 48 => "󰖑",
        51..=57 => "󰖗",
        61..=67 | 80..=82 => "󰖖",
        71..=77 | 85 | 86 => "󰖘",
        c if c >= 95 => "󰖓",
        _ => "󰖐",
    }
}

/// Mapeo WMO -> descripción corta en español.
pub fn weather_description(code: i32) -> &'static str {
    match code {
        0 => "Despejado",
        1 => "Mayormente despejado",
        2 => "Parcialmente nublado",
        3 => "Nublado",
        45 | 48 => "Niebla",
        51..=55 => "Llovizna",
        56 | 57 => "Llovizna helada",
        61 => "Lluvia ligera",
        63 => "Lluvia moderada",
        65 => "Lluvia fuerte",
        66 | 67 => "Lluvia helada",
        71..=75 => "Nieve",
        77 => "Granizo fino",
        80..=82 => "Chubascos",
        85 | 86 => "Chubascos de nieve",
        95 => "Tormenta eléctrica",
        c if c >= 96 => "Tormenta con granizo",
        _ => "Sin datos",
    }
}

pub fn format_temp(temp_c: f64, unit: &str) -> String {
    let val = if unit == "F" { ((temp_c * 9.0 / 5.0) + 32.0).round() as i64 } else { temp_c.round() as i64 };
    format!("{val}°{unit}")
}

pub fn format_temp_short(temp_c: f64, unit: &str) -> String {
    let val = if unit == "F" { ((temp_c * 9.0 / 5.0) + 32.0).round() as i64 } else { temp_c.round() as i64 };
    format!("{val}°")
}

/// Detecta coordenadas manuales en formato `"lat, lon"` (ej. `"4.711, -74.072"`).
pub fn parse_coordinates(query: &str) -> Option<(f64, f64)> {
    let mut parts = query.split(',');
    let lat_str = parts.next()?.trim();
    let lon_str = parts.next()?.trim();
    if parts.next().is_some() {
        return None;
    }
    let lat: f64 = lat_str.parse().ok()?;
    let lon: f64 = lon_str.parse().ok()?;
    if (-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon) {
        Some((lat, lon))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_wmo_codes() {
        assert_eq!(weather_icon(0, true), "󰖙");
        assert_eq!(weather_icon(0, false), "󰖔");
        assert_eq!(weather_description(95), "Tormenta eléctrica");
        assert_eq!(weather_description(61), "Lluvia ligera");
    }

    #[test]
    fn formats_celsius_and_fahrenheit() {
        assert_eq!(format_temp(20.4, "C"), "20°C");
        assert_eq!(format_temp(20.0, "F"), "68°F");
        assert_eq!(format_temp_short(0.0, "F"), "32°");
    }

    #[test]
    fn parses_manual_coordinates() {
        assert_eq!(parse_coordinates("4.711, -74.072"), Some((4.711, -74.072)));
        assert_eq!(parse_coordinates("95.0, 10.0"), None);
        assert_eq!(parse_coordinates("Bogotá"), None);
    }
}
