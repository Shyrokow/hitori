//! Zero-dependency Windows-1251 (CP1251) ↔ UTF-8 codec for legacy `.int` stream, utility, and zone names.

const CP1251_HIGH: [char; 128] = [
    '\u{0402}', '\u{0403}', '\u{201A}', '\u{0453}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{20AC}', '\u{2030}', '\u{0409}', '\u{2039}', '\u{040A}', '\u{040C}', '\u{040B}', '\u{040F}',
    '\u{0452}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{FFFD}', '\u{2122}', '\u{0459}', '\u{203A}', '\u{045A}', '\u{045C}', '\u{045B}', '\u{045F}',
    '\u{00A0}', '\u{040E}', '\u{045E}', '\u{0408}', '\u{00A4}', '\u{0490}', '\u{00A6}', '\u{00A7}',
    '\u{0401}', '\u{00A9}', '\u{0404}', '\u{00AB}', '\u{00AC}', '\u{00AD}', '\u{00AE}', '\u{0407}',
    '\u{00B0}', '\u{00B1}', '\u{0406}', '\u{0456}', '\u{0491}', '\u{00B5}', '\u{00B6}', '\u{00B7}',
    '\u{0451}', '\u{2116}', '\u{0454}', '\u{00BB}', '\u{0458}', '\u{0405}', '\u{0455}', '\u{0457}',
    'А', 'Б', 'В', 'Г', 'Д', 'Е', 'Ж', 'З', 'И', 'Й', 'К', 'Л', 'М', 'Н', 'О', 'П',
    'Р', 'С', 'Т', 'У', 'Ф', 'Х', 'Ц', 'Ч', 'Ш', 'Щ', 'Ъ', 'Ы', 'Ь', 'Э', 'Ю', 'Я',
    'а', 'б', 'в', 'г', 'д', 'е', 'ж', 'з', 'и', 'й', 'к', 'л', 'м', 'н', 'о', 'п',
    'р', 'с', 'т', 'у', 'ф', 'х', 'ц', 'ч', 'ш', 'щ', 'ъ', 'ы', 'ь', 'э', 'ю', 'я',
];

/// Decodes a Windows-1251 byte slice into a UTF-8 `String`.
pub fn decode_cp1251(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    for &b in bytes {
        if b < 0x80 {
            out.push(b as char);
        } else {
            out.push(CP1251_HIGH[(b - 0x80) as usize]);
        }
    }
    out
}

/// Encodes a UTF-8 string into Windows-1251 bytes (unrepresentable characters map to `b'?'`).
pub fn encode_cp1251(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    for ch in s.chars() {
        let code = ch as u32;
        if code < 0x80 {
            out.push(code as u8);
        } else if let Some(pos) = CP1251_HIGH.iter().position(|&c| c == ch) {
            out.push((pos + 0x80) as u8);
        } else {
            out.push(b'?');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_ukrainian_and_russian_cp1251() {
        // "Київ / Пар" in CP1251: К(CA) и(E8) ї(BF) в(E2) ' '(20) /(2F) ' '(20) П(CF) а(E0) р(F0)
        let raw = [0xCA, 0xE8, 0xBF, 0xE2, 0x20, 0x2F, 0x20, 0xCF, 0xE0, 0xF0];
        assert_eq!(decode_cp1251(&raw), "Київ / Пар");
    }

    #[test]
    fn round_trips_cyrillic_and_engineering_symbols() {
        let text = "Київ / Пар №1 — 120°C ± 0.5";
        let encoded = encode_cp1251(text);
        assert_eq!(decode_cp1251(&encoded), text);
    }
}
