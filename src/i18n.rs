//! i18n.rs - Traducciones. Lee los catálogos gettext (.mo) originales de
//! Comix 4.0.4, embebidos en el binario, para conservar sus 15 idiomas.

use std::collections::HashMap;
use std::sync::OnceLock;

static CATALOG: OnceLock<HashMap<String, String>> = OnceLock::new();

const CATALOGS: &[(&str, &[u8])] = &[
    ("ca", include_bytes!("../assets/locale/ca.mo")),
    ("cs", include_bytes!("../assets/locale/cs.mo")),
    ("es", include_bytes!("../assets/locale/es.mo")),
    ("fr", include_bytes!("../assets/locale/fr.mo")),
    ("hr", include_bytes!("../assets/locale/hr.mo")),
    ("hu", include_bytes!("../assets/locale/hu.mo")),
    ("id", include_bytes!("../assets/locale/id.mo")),
    ("ja", include_bytes!("../assets/locale/ja.mo")),
    ("ko", include_bytes!("../assets/locale/ko.mo")),
    ("pl", include_bytes!("../assets/locale/pl.mo")),
    ("pt_BR", include_bytes!("../assets/locale/pt_BR.mo")),
    ("ru", include_bytes!("../assets/locale/ru.mo")),
    ("sv", include_bytes!("../assets/locale/sv.mo")),
    ("zh_CN", include_bytes!("../assets/locale/zh_CN.mo")),
    ("zh_TW", include_bytes!("../assets/locale/zh_TW.mo")),
];

/// Strings added by the revival (not present in the 2009 catalogs).
const EXTRA_ES: &[(&str, &str)] = &[
    ("7z archive", "Archivo 7z"),
    ("Rust port", "Port a Rust"),
    ("Revival, Rust port and maintenance", "Resurrección, port a Rust y mantenimiento"),
    ("Original author (2005-2009)", "Autor original (2005-2009)"),
    ("Language", "Idioma"),
    ("Automatic", "Automático"),
    ("Restart Comix to apply the language change.", "Reinicia Comix para aplicar el cambio de idioma."),
    ("Move up", "Subir"),
    ("Move down", "Bajar"),
    ("Clear recent files", "Limpiar archivos recientes"),
    ("All images", "Todas las imágenes"),
    ("7z archives", "Archivos 7z"),
    ("The RAR archive could not be read.", "No se pudo leer el archivo RAR."),
    ("No program able to read RAR archives was found (bsdtar, unrar or 7z).", "No se encontró ningún programa para leer archivos RAR (bsdtar, unrar o 7z)."),
    ("Rotation", "Rotación"),
    ("Automatically rotate images according to their metadata.", "Rotar automáticamente las imágenes según sus metadatos."),
    (
        "Automatically rotate images when an orientation is specified in the image metadata, such as in an Exif tag.",
        "Rota automáticamente las imágenes cuando sus metadatos indican una orientación, por ejemplo en una etiqueta Exif.",
    ),
    ("%d files could not be read and will be left out.", "%d archivos no se pudieron leer y quedarán fuera."),
];

/// Button texts GTK itself used to translate: Yes, No, Cancel, Remove, Save As, Stop.
const STOCK: &[(&str, [&str; 6])] = &[
    ("ca", ["Sí", "No", "Cancel·la", "Suprimeix", "Anomena i desa", "Atura"]),
    ("cs", ["Ano", "Ne", "Zrušit", "Odstranit", "Uložit jako", "Zastavit"]),
    ("es", ["Sí", "No", "Cancelar", "Quitar", "Guardar como", "Detener"]),
    ("fr", ["Oui", "Non", "Annuler", "Supprimer", "Enregistrer sous", "Arrêter"]),
    ("hr", ["Da", "Ne", "Odustani", "Ukloni", "Spremi kao", "Zaustavi"]),
    ("hu", ["Igen", "Nem", "Mégse", "Eltávolítás", "Mentés másként", "Leállítás"]),
    ("id", ["Ya", "Tidak", "Batal", "Hapus", "Simpan Sebagai", "Hentikan"]),
    ("ja", ["はい", "いいえ", "キャンセル", "削除", "名前を付けて保存", "停止"]),
    ("ko", ["예", "아니요", "취소", "제거", "다른 이름으로 저장", "중지"]),
    ("pl", ["Tak", "Nie", "Anuluj", "Usuń", "Zapisz jako", "Zatrzymaj"]),
    ("pt_BR", ["Sim", "Não", "Cancelar", "Remover", "Salvar como", "Parar"]),
    ("ru", ["Да", "Нет", "Отмена", "Удалить", "Сохранить как", "Остановить"]),
    ("sv", ["Ja", "Nej", "Avbryt", "Ta bort", "Spara som", "Stoppa"]),
    ("zh_CN", ["是", "否", "取消", "移除", "另存为", "停止"]),
    ("zh_TW", ["是", "否", "取消", "移除", "另存新檔", "停止"]),
];

/// Lista de idiomas disponibles (código, nombre nativo).
pub const LANGUAGES: &[(&str, &str)] = &[
    ("en", "English"),
    ("ca", "Català"),
    ("cs", "Čeština"),
    ("es", "Español"),
    ("fr", "Français"),
    ("hr", "Hrvatski"),
    ("hu", "Magyar"),
    ("id", "Bahasa Indonesia"),
    ("ja", "日本語"),
    ("ko", "한국어"),
    ("pl", "Polski"),
    ("pt_BR", "Português (Brasil)"),
    ("ru", "Русский"),
    ("sv", "Svenska"),
    ("zh_CN", "简体中文"),
    ("zh_TW", "繁體中文"),
];

/// Parse a GNU gettext .mo file into a msgid -> msgstr map.
pub fn parse_mo(data: &[u8]) -> Option<HashMap<String, String>> {
    if data.len() < 28 {
        return None;
    }
    let magic = u32::from_le_bytes(data[0..4].try_into().ok()?);
    let le = match magic {
        0x950412de => true,
        0xde120495 => false,
        _ => return None,
    };
    let rd = |off: usize| -> Option<u32> {
        let b: [u8; 4] = data.get(off..off + 4)?.try_into().ok()?;
        Some(if le { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) })
    };
    let n = rd(8)? as usize;
    let orig = rd(12)? as usize;
    let trans = rd(16)? as usize;
    let mut map = HashMap::with_capacity(n);
    for i in 0..n {
        let ol = rd(orig + i * 8)? as usize;
        let oo = rd(orig + i * 8 + 4)? as usize;
        let tl = rd(trans + i * 8)? as usize;
        let to = rd(trans + i * 8 + 4)? as usize;
        let k = String::from_utf8_lossy(data.get(oo..oo + ol)?).into_owned();
        let v = String::from_utf8_lossy(data.get(to..to + tl)?).into_owned();
        if k.is_empty() || v.is_empty() {
            continue;
        }
        // Plural entries are separated by NUL; keep the singular form.
        let k = k.split('\0').next().unwrap_or("").to_string();
        let v = v.split('\0').next().unwrap_or("").to_string();
        map.insert(k, v);
    }
    Some(map)
}

/// Determine which catalog to use. `pref` is "auto" or a language code.
pub fn resolve_language(pref: &str) -> String {
    if pref != "auto" && !pref.is_empty() {
        return pref.to_string();
    }
    let sys = std::env::var("LANGUAGE")
        .ok()
        .or_else(|| std::env::var("LC_ALL").ok())
        .or_else(|| std::env::var("LC_MESSAGES").ok())
        .or_else(|| std::env::var("LANG").ok())
        .filter(|s| !s.is_empty() && s != "C" && s != "POSIX")
        .or_else(sys_locale::get_locale)
        .unwrap_or_else(|| "en".into());
    let sys = sys.split([':', '.', '@']).next().unwrap_or("en").replace('-', "_");
    // Exact match first (pt_BR, zh_CN, ...), then the bare language.
    for (code, _) in CATALOGS {
        if sys.eq_ignore_ascii_case(code) {
            return code.to_string();
        }
    }
    let base = sys.split('_').next().unwrap_or("en").to_lowercase();
    if base == "zh" {
        return if sys.to_uppercase().contains("TW") || sys.to_uppercase().contains("HK") {
            "zh_TW".into()
        } else {
            "zh_CN".into()
        };
    }
    if base == "pt" {
        return "pt_BR".into();
    }
    for (code, _) in CATALOGS {
        if *code == base {
            return base;
        }
    }
    "en".into()
}

pub fn init(pref: &str) -> String {
    let lang = resolve_language(pref);
    let mut map = HashMap::new();
    if let Some((_, data)) = CATALOGS.iter().find(|(c, _)| *c == lang) {
        if let Some(m) = parse_mo(data) {
            map = m;
        }
    }
    if let Some((_, s)) = STOCK.iter().find(|s| s.0 == lang) {
        for (k, v) in ["Yes", "No", "Cancel", "Remove", "Save As", "Stop"].iter().zip(s) {
            map.entry(k.to_string()).or_insert_with(|| v.to_string());
        }
    }
    if lang == "es" {
        for (k, v) in EXTRA_ES {
            map.entry((*k).to_string()).or_insert_with(|| (*v).to_string());
        }
    }
    let _ = CATALOG.set(map);
    lang
}

#[cfg(test)]
pub fn is_translated(msgid: &str) -> bool {
    CATALOG.get().is_some_and(|m| m.contains_key(msgid))
}

/// Translate (gettext `_()`).
pub fn tr(msgid: &str) -> String {
    CATALOG
        .get()
        .and_then(|m| m.get(msgid).cloned())
        .unwrap_or_else(|| msgid.to_string())
}

/// Translate and remove GTK mnemonic underscores ("_File" -> "File").
pub fn trm(msgid: &str) -> String {
    strip_mnemonic(&tr(msgid))
}

pub fn strip_mnemonic(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '_' {
            if chars.peek() == Some(&'_') {
                out.push('_');
                chars.next();
            }
            continue;
        }
        out.push(c);
    }
    out
}

/// Minimal Python %-formatting: `%s`, `%d`, `%.1f` (positional) and
/// `%(name)s` / `%(name)d` (named).
pub fn pyfmt(template: &str, pos: &[&dyn std::fmt::Display], named: &[(&str, &dyn std::fmt::Display)]) -> String {
    let mut out = String::new();
    let bytes: Vec<char> = template.chars().collect();
    let mut i = 0;
    let mut p = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if c != '%' {
            out.push(c);
            i += 1;
            continue;
        }
        if i + 1 < bytes.len() && bytes[i + 1] == '%' {
            out.push('%');
            i += 2;
            continue;
        }
        if i + 1 < bytes.len() && bytes[i + 1] == '(' {
            if let Some(end) = bytes[i + 2..].iter().position(|&c| c == ')') {
                let name: String = bytes[i + 2..i + 2 + end].iter().collect();
                let mut j = i + 2 + end + 1;
                while j < bytes.len() && !bytes[j].is_ascii_alphabetic() {
                    j += 1;
                }
                if let Some((_, v)) = named.iter().find(|(n, _)| *n == name) {
                    out.push_str(&v.to_string());
                }
                i = j + 1;
                continue;
            }
        }
        // Positional spec: skip flags/width/precision until a letter.
        let mut j = i + 1;
        let mut spec = String::new();
        while j < bytes.len() && !bytes[j].is_ascii_alphabetic() {
            spec.push(bytes[j]);
            j += 1;
        }
        if p < pos.len() {
            out.push_str(&pos[p].to_string());
            p += 1;
        }
        i = j + 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fmt() {
        assert_eq!(pyfmt("%d pages", &[&5], &[]), "5 pages");
        assert_eq!(
            pyfmt("Removed %(num)d book(s) from '%(collection)s'.", &[], &[("num", &2), ("collection", &"X")]),
            "Removed 2 book(s) from 'X'."
        );
        assert_eq!(strip_mnemonic("_File"), "File");
    }
    #[test]
    fn spanish_catalog() {
        let m = parse_mo(CATALOGS.iter().find(|c| c.0 == "es").unwrap().1).unwrap();
        assert!(m.len() > 100);
        assert!(m.contains_key("_File"));
    }
}
