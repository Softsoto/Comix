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
    // Added in 5.1.
    ("LHA archive", "Archivo LHA"),
    ("Xz compressed tar archive", "Archivo tar comprimido con xz"),
    ("PDF document", "Documento PDF"),
    ("Kindle book (AZW3/MOBI)", "Libro de Kindle (AZW3/MOBI)"),
    ("Encrypted RAR archives need unrar or 7-Zip.", "Los archivos RAR cifrados necesitan unrar o 7-Zip."),
    ("The PDF document could not be read.", "No se pudo leer el documento PDF."),
    ("The book could not be read.", "No se pudo leer el libro."),
    ("This book is protected with DRM and cannot be read.", "Este libro está protegido con DRM y no se puede leer."),
    ("The command is empty.", "La orden está vacía."),
    ("Recent", "Recientes"),
    ("Resolution", "Resolución"),
    ("%s is protected with a password.", "%s está protegido con contraseña."),
    ("%s was moved to the trash.", "%s se movió a la papelera."),
    ("%f is the image file, %a the archive and %d its folder. Without any of them the image is added at the end.", "%f es el archivo de la imagen, %a el archivo comprimido y %d su carpeta. Si no pones ninguno, la imagen se añade al final."),
    ("Add command", "Añadir orden"),
    ("Add folder...", "Añadir carpeta..."),
    ("Add opened archives to the \"Recent\" collection.", "Añadir los archivos abiertos a la colección «Recientes»."),
    ("Adding %d new book(s)...", "Añadiendo %d libro(s) nuevo(s)..."),
    ("Animations", "Animaciones"),
    ("Automatically open the next directory.", "Abrir automáticamente la carpeta siguiente."),
    ("Back ten pages", "Retroceder diez páginas"),
    ("Change...", "Cambiar..."),
    ("Close Comix with Escape when it is not in fullscreen.", "Cerrar Comix con Escape cuando no está en pantalla completa."),
    ("Command", "Orden"),
    ("Command %d", "Orden %d"),
    ("Commands to open the current page with other programs. They are in the \"Open with\" menu and run with the keys 1 to 9.", "Órdenes para abrir la página actual con otros programas. Están en el menú «Abrir con» y se ejecutan con las teclas 1 a 9."),
    ("Continue reading an archive at the page where it was left the last time.", "Seguir leyendo cada archivo en la página donde se dejó la última vez."),
    ("Continuing at page %d.", "Continuando en la página %d."),
    ("Could not run %s", "No se pudo ejecutar %s"),
    ("Could not save %s", "No se pudo guardar %s"),
    ("Date added", "Fecha de alta"),
    ("Date modified", "Fecha de modificación"),
    ("Descending", "Descendente"),
    ("Double click an action to give it another key.", "Haz doble clic en una acción para asignarle otra tecla."),
    ("Edit commands...", "Editar órdenes..."),
    ("Enter the password", "Escribe la contraseña"),
    ("File name", "Nombre del archivo"),
    ("File size", "Tamaño del archivo"),
    ("Fit to _size mode", "Ajustar a _tamaño fijo"),
    ("Fit to size mode", "Ajustar a tamaño fijo"),
    ("Folders whose new books are added to the library automatically.", "Carpetas cuyos libros nuevos se añaden solos a la biblioteca."),
    ("Forward ten pages", "Avanzar diez páginas"),
    ("Height in fit to size mode (in pixels)", "Alto en el modo de tamaño fijo (en píxeles)"),
    ("Include subfolders", "Incluir subcarpetas"),
    ("Invert colours.", "Invertir los colores."),
    ("Keyboard", "Teclado"),
    ("Kindle books", "Libros de Kindle"),
    ("LHA archives", "Archivos LHA"),
    ("Move %s to the trash?", "¿Mover %s a la papelera?"),
    ("Move to _trash...", "Mover a la _papelera..."),
    ("Never", "Nunca"),
    ("New books in these folders are added to the library when it opens, or with \"Scan now\".", "Los libros nuevos de estas carpetas se añaden a la biblioteca al abrirla, o con «Buscar ahora»."),
    ("Next archive", "Archivo siguiente"),
    ("Next directory", "Carpeta siguiente"),
    ("Open _with", "Abrir _con"),
    ("Open with", "Abrir con"),
    ("PDF documents", "Documentos PDF"),
    ("Page number", "Número de página"),
    ("Pages are scaled to this height in fit to size mode, unless a width is set.", "En el modo de tamaño fijo las páginas se ajustan a este alto, salvo que se indique un ancho."),
    ("Pages are scaled to this width in fit to size mode. With 0 the height above is used.", "En el modo de tamaño fijo las páginas se ajustan a este ancho. Con 0 se usa el alto de arriba."),
    ("Path", "Ruta"),
    ("Play animated GIF, WebP and PNG images. Otherwise only their first frame is shown.", "Reproducir las imágenes GIF, WebP y PNG animadas. Si no, solo se muestra su primer fotograma."),
    ("Play animated images.", "Reproducir las imágenes animadas."),
    ("Press a key...", "Pulsa una tecla..."),
    ("Previous archive", "Archivo anterior"),
    ("Previous directory", "Carpeta anterior"),
    ("Put every archive opened in the \"Recent\" collection of the library, adding it to the library if it is not there.", "Poner cada archivo abierto en la colección «Recientes» de la biblioteca, y añadirlo a la biblioteca si no está."),
    ("Quit Comix with the Escape key.", "Salir de Comix con la tecla Escape."),
    ("Remember the last page of each archive.", "Recordar la última página de cada archivo."),
    ("Reset all", "Restablecer todo"),
    ("Rotate by page size", "Girar según el tamaño de la página"),
    ("Run command 1", "Ejecutar la orden 1"),
    ("Run command 2", "Ejecutar la orden 2"),
    ("Run command 3", "Ejecutar la orden 3"),
    ("Run command 4", "Ejecutar la orden 4"),
    ("Run command 5", "Ejecutar la orden 5"),
    ("Run command 6", "Ejecutar la orden 6"),
    ("Run command 7", "Ejecutar la orden 7"),
    ("Run command 8", "Ejecutar la orden 8"),
    ("Run command 9", "Ejecutar la orden 9"),
    ("Running %s", "Ejecutando %s"),
    ("Save page as", "Guardar la página como"),
    ("_Save page as...", "_Guardar la página como..."),
    ("Saved %s", "Guardado %s"),
    ("Scan now", "Buscar ahora"),
    ("Shortcuts", "Atajos"),
    ("Show page information", "Mostrar datos de la página"),
    ("Show the cover alone, so the following pages are paired like in the printed book.", "Mostrar sola la portada, para que las páginas siguientes queden emparejadas como en el libro impreso."),
    ("Show the first page alone in double page mode.", "Mostrar sola la primera página en el modo de doble página."),
    ("Show the negative of the image (useful to read white text on black at night).", "Mostrar el negativo de la imagen (útil para leer de noche con texto blanco sobre negro)."),
    ("Sort by", "Ordenar por"),
    ("Sort files by", "Ordenar los archivos por"),
    ("Sort in descending order.", "Ordenar de forma descendente."),
    ("Sort pages in archives literally.", "Ordenar las páginas de los archivos de forma literal."),
    ("Sort the pages of archives character by character (page10 before page2) instead of by their numbers.", "Ordenar las páginas de los archivos carácter por carácter (pagina10 antes que pagina2) en vez de por sus números."),
    ("Sorting", "Orden"),
    ("Space between the two pages (in pixels)", "Espacio entre las dos páginas (en píxeles)"),
    ("Tall pages 90 degrees CCW", "Páginas altas 90 grados a la izquierda"),
    ("Tall pages 90 degrees CW", "Páginas altas 90 grados a la derecha"),
    ("The file could not be moved to the trash", "No se pudo mover el archivo a la papelera"),
    ("The file will be moved to the trash of the system, where it can be restored.", "El archivo irá a la papelera del sistema, desde donde se puede recuperar."),
    ("The key was taken from \"%s\".", "La tecla se le quitó a «%s»."),
    ("The page could not be copied to the clipboard.", "No se pudo copiar la página al portapapeles."),
    ("The page was copied to the clipboard.", "La página se copió al portapapeles."),
    ("The password is not correct. Try again.", "La contraseña no es correcta. Inténtalo de nuevo."),
    ("There are no new books in the watched folders.", "No hay libros nuevos en las carpetas vigiladas."),
    ("Watched folders", "Carpetas vigiladas"),
    ("Watched folders...", "Carpetas vigiladas..."),
    ("When there are no more archives or images, go on with the first one of the next directory (or the last one of the previous directory).", "Cuando no quedan más archivos ni imágenes, seguir con el primero de la carpeta siguiente (o el último de la carpeta anterior)."),
    ("Wide pages 90 degrees CCW", "Páginas anchas 90 grados a la izquierda"),
    ("Wide pages 90 degrees CW", "Páginas anchas 90 grados a la derecha"),
    ("Width in fit to size mode (0 = use the height)", "Ancho en el modo de tamaño fijo (0 = usar el alto)"),
    ("_Invert colours", "_Invertir colores"),
    ("with subfolders", "con subcarpetas"),
    ("_Copy page", "_Copiar página"),
    ("Re_fresh", "Re_cargar"),
    ("Mi_nimize", "Mi_nimizar"),
    ("_Save and quit", "Guardar _y salir"),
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
    // Added in 5.2 (requests sent to MComix).
    ("A double click on the page switches fullscreen on or off. A single click then turns the page a moment later, once it cannot be a double click.", "Un doble clic sobre la página activa o quita la pantalla completa. Entonces un clic simple pasa la página un instante después, cuando ya no puede ser un doble clic."),
    ("Double click to enter or leave fullscreen.", "Doble clic para entrar o salir de pantalla completa."),
    ("Colour", "Color"),
    ("Use the colour profiles of the images.", "Usar los perfiles de color de las imágenes."),
    ("Convert pages that carry a colour profile (ICC), and CMYK scans made for printing, to the colours of the screen.", "Convierte a los colores de la pantalla las páginas que traen un perfil de color (ICC) y los escaneos CMYK hechos para imprenta."),
    ("Comic", "Cómic"),
    ("Read from right to left (manga)", "Se lee de derecha a izquierda (manga)"),
    ("Series", "Serie"),
    ("Number", "Número"),
    ("Volume", "Volumen"),
    ("Title", "Título"),
    ("Writer", "Guion"),
    ("Penciller", "Dibujo"),
    ("Inker", "Entintado"),
    ("Colorist", "Color"),
    ("Letterer", "Rotulación"),
    ("Cover artist", "Portada"),
    ("Editor", "Edición"),
    ("Publisher", "Editorial"),
    ("Imprint", "Sello"),
    ("Genre", "Género"),
    ("Web", "Web"),
    ("Folder for temporary files", "Carpeta para archivos temporales"),
    ("Where pages of RAR archives and pages given to other programs are written for a while. Empty: the folder of the system.", "Donde se escriben por un rato las páginas de los archivos RAR y las que se pasan a otros programas. Vacío: la carpeta del sistema."),
    ("Forget the saved passwords (%d)", "Olvidar las contraseñas guardadas (%d)"),
    ("Remember the password", "Recordar la contraseña"),
    ("Window", "Ventana"),
    ("Open files in the Comix window already open.", "Abrir los archivos en la ventana de Comix que ya está abierta."),
    ("Opening a file while Comix is running shows it in that window instead of starting another Comix.", "Al abrir un archivo con Comix ya en marcha, se muestra en esa ventana en lugar de abrir otro Comix."),
    ("Minimize to the notification area.", "Minimizar al área de notificación."),
    ("When Comix is minimized, its window is hidden and an icon stays in the notification area; a click on the icon shows it again.", "Al minimizar Comix, su ventana se oculta y queda un icono en el área de notificación; un clic en el icono la vuelve a mostrar."),
    ("Show Comix", "Mostrar Comix"),
    ("Note", "Nota"),
    ("Go to page", "Ir a la página"),
    ("_Go to page...", "_Ir a la página..."),
    ("Go", "Ir"),
    ("of %d", "de %d"),
    ("_Random page", "Página al _azar"),
    ("_Print page...", "Im_primir la página..."),
    ("The page was sent to the printer.", "La página se envió a la impresora."),
    ("The page could not be printed", "No se pudo imprimir la página"),
    ("_Continuous mode (webtoon)", "Modo _continuo (webtoon)"),
    ("Use continuous mode by default.", "Usar el modo continuo por defecto."),
    ("Advanced", "Avanzado"),
    ("Theme", "Tema"),
    ("HERE", "AQUÍ"),
    ("Images", "Imágenes"),
    ("DejaVu Sans", "DejaVu Sans"),
    ("Skin editor", "Editor de pieles"),
    ("Skin", "Piel"),
    ("Name", "Nombre"),
    ("Author", "Autor"),
    ("Style", "Estilo"),
    ("Drawing", "Dibujo"),
    ("Typeface", "Letra"),
    ("Icons", "Iconos"),
    ("Shape", "Forma"),
    ("Colours", "Colores"),
    ("GTK+ 2 (Clearlooks)", "GTK+ 2 (Clearlooks)"),
    ("Flat", "Plano"),
    ("Comic book", "Cómic"),
    ("Line", "Línea"),
    ("Comic Neue and Bangers", "Comic Neue y Bangers"),
    ("Corners", "Esquinas"),
    ("Line width", "Grosor de línea"),
    ("Relief", "Relieve"),
    ("Shadow", "Sombra"),
    ("Text size", "Tamaño de letra"),
    ("Halftone dots", "Trama de puntos"),
    ("Window background", "Fondo de las ventanas"),
    ("Text", "Texto"),
    ("Fields", "Campos"),
    ("Text in fields", "Texto de los campos"),
    ("Selection", "Selección"),
    ("Text in selection", "Texto seleccionado"),
    ("Lines", "Líneas"),
    ("Accent", "Acento"),
    ("Text on accent", "Texto sobre el acento"),
    ("Information box", "Recuadro de información"),
    ("Border of the box", "Borde del recuadro"),
    ("Tooltips", "Ayudas emergentes"),
    ("Behind the pages", "Detrás de las páginas"),
    ("Save skin", "Guardar piel"),
    ("Create skin...", "Crear piel..."),
    ("Edit skin...", "Editar piel..."),
    ("Import...", "Importar..."),
    ("Export...", "Exportar..."),
    ("Delete", "Borrar"),
    ("mine", "mía"),
    ("%s is not a skin of Comix.", "%s no es una piel de Comix."),
    ("READ", "LEÍDO"),
    ("PSST!", "¡PSST!"),
    ("WATCH OUT!", "¡OJO!"),
    ("CRASH!", "¡CRASH!"),
    ("HUH?", "¿EH?"),
    ("Space between pages in continuous mode (in pixels)", "Espacio entre páginas en el modo continuo (en píxeles)"),];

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
