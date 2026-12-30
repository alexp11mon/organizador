//! Catálogo de categorías: primero se mira de qué trata el nombre del archivo y, si no dice nada, su tipo.

pub const REVISAR: &str = "Revisar duplicados";
pub const OTROS: &str = "Otros archivos";

pub struct Categoria {
    pub nombre: &'static str,
    /// Símbolo de la letra de iconos de Windows (Segoe Fluent Icons).
    pub icono: char,
    /// Palabras o frases completas, o extensiones, según la lista en que esté.
    pub claves: &'static [&'static str],
}

const fn cat(nombre: &'static str, icono: char, claves: &'static [&'static str]) -> Categoria {
    Categoria { nombre, icono, claves }
}

/// Por las palabras del nombre, en minúsculas y sin acentos. Gana la primera categoría que coincida.
pub const POR_NOMBRE: &[Categoria] = &[
    cat("Currículums", '\u{E779}', &[
        "cv", "cvs", "curriculum", "curriculums", "curriculo", "resume", "carta de presentacion", "cover letter",
    ]),
    cat("Exámenes y calificaciones", '\u{E7BE}', &[
        "examen", "examenes", "exam", "exams", "parcial", "parciales", "calificacion", "calificaciones", "boletin de notas",
        "notas finales", "expediente academico", "selectividad", "ebau", "evau", "pau",
    ]),
    cat("Nóminas", '\u{E8C7}', &["nomina", "nominas", "payslip", "payroll"]),
    cat("Facturas y recibos", '\u{E9F9}', &[
        "factura", "facturas", "facturacion", "invoice", "invoices", "recibo", "recibos", "receipt", "receipts", "albaran",
        "albaranes", "ticket de compra", "justificante de pago", "comprobante", "comprobantes",
    ]),
    cat("Tarifas y presupuestos", '\u{E8EF}', &[
        "tarifa", "tarifas", "presupuesto", "presupuestos", "precio", "precios", "cotizacion", "cotizaciones", "quotation",
        "price list", "pricing", "catalogo", "catalogos",
    ]),
    cat("Contratos", '\u{E70F}', &[
        "contrato", "contratos", "contract", "contracts", "acuerdo", "acuerdos", "agreement", "nda", "arrendamiento",
    ]),
    cat("Bancos e impuestos", '\u{E825}', &[
        "extracto", "extractos", "banco", "transferencia", "transferencias", "hipoteca", "prestamo", "impuesto", "impuestos",
        "renta", "irpf", "iva", "hacienda", "aeat", "bank statement", "tax", "taxes",
    ]),
    cat("Seguros", '\u{EA18}', &["seguro", "seguros", "poliza", "polizas", "insurance"]),
    cat("Salud", '\u{EB51}', &[
        "analitica", "analiticas", "receta medica", "medico", "medica", "medicos", "vacuna", "vacunas", "vacunacion",
        "radiografia", "clinica", "hospital", "diagnostico",
    ]),
    cat("Documentos personales", '\u{E77B}', &[
        "dni", "nie", "nif", "pasaporte", "passport", "padron", "empadronamiento", "libro de familia",
        "partida de nacimiento", "carnet", "carne de conducir", "licencia de conducir", "vida laboral",
    ]),
    cat("Certificados y diplomas", '\u{EB95}', &[
        "certificado", "certificados", "certificate", "certificates", "certificacion", "diploma", "diplomas", "titulacion",
    ]),
    cat("Viajes y entradas", '\u{E709}', &[
        "billete", "billetes", "tarjeta de embarque", "boarding pass", "reserva", "reservas", "booking", "vuelo", "vuelos",
        "flight", "hotel", "itinerario", "entrada", "entradas", "ticket", "tickets",
    ]),
    cat("Apuntes y trabajos", '\u{E8F1}', &[
        "apuntes", "tarea", "tareas", "deberes", "ejercicio", "ejercicios", "practica", "practicas", "tema", "temario",
        "asignatura", "tfg", "tfm", "trabajo de clase", "homework", "assignment", "syllabus",
    ]),
    cat("Manuales y guías", '\u{E897}', &[
        "manual", "manuales", "guia", "guias", "guide", "instrucciones", "instructions", "tutorial", "tutoriales",
        "datasheet", "ficha tecnica",
    ]),
    cat("Formularios y solicitudes", '\u{E9D5}', &["formulario", "formularios", "solicitud", "solicitudes", "application form"]),
    cat("Informes y actas", '\u{E9D2}', &["informe", "informes", "report", "reports", "acta", "actas", "memoria anual"]),
    cat("Recetas de cocina", '\u{ED56}', &["receta", "recetas", "recipe", "recipes"]),
    cat("Capturas de pantalla", '\u{E722}', &[
        "captura", "capturas", "screenshot", "screenshots", "screen shot", "pantallazo", "pantallazos",
    ]),
    cat("WhatsApp", '\u{E8BD}', &["whatsapp", "whats app"]),
];

/// Por extensión. Las marcadas en `CON_TEMA` son las que además se clasifican por su nombre.
pub const POR_TIPO: &[Categoria] = &[
    cat("Documentos", '\u{E8A5}', &["pdf", "doc", "docx", "odt", "rtf", "txt", "md", "tex", "pages", "wps", "xps"]),
    cat("Hojas de cálculo", '\u{E80A}', &["xls", "xlsx", "xlsm", "xlsb", "ods", "csv", "tsv", "numbers"]),
    cat("Presentaciones", '\u{E786}', &["ppt", "pptx", "pptm", "pps", "ppsx", "odp"]),
    cat("Fotos e imágenes", '\u{E8B9}', &[
        "jpg", "jpeg", "jfif", "png", "gif", "bmp", "webp", "avif", "heic", "heif", "tif", "tiff", "ico", "raw", "cr2", "cr3",
        "nef", "arw", "dng", "orf", "rw2",
    ]),
    cat("Comprimidos", '\u{E7B8}', &["zip", "rar", "7z", "tar", "gz", "tgz", "bz2", "xz", "zst", "cab"]),
    cat("Libros electrónicos", '\u{E736}', &["epub", "mobi", "azw", "azw3", "fb2", "cbr", "cbz", "djvu"]),
    cat("Diseño gráfico", '\u{E790}', &[
        "psd", "psb", "ai", "eps", "svg", "indd", "idml", "xd", "fig", "sketch", "afdesign", "afphoto", "afpub", "cdr", "xcf",
        "kra", "procreate",
    ]),
    cat("Vídeos", '\u{E714}', &[
        "mp4", "mov", "avi", "mkv", "wmv", "webm", "m4v", "mpg", "mpeg", "3gp", "flv", "vob", "m2ts", "ogv", "srt", "vtt",
    ]),
    cat("Música y audio", '\u{E8D6}', &[
        "mp3", "wav", "flac", "m4a", "aac", "ogg", "opus", "wma", "aif", "aiff", "amr", "ape",
    ]),
    cat("Proyectos de audio", '\u{E9E9}', &[
        "flp", "als", "cpr", "ptx", "rpp", "mid", "midi", "sf2", "sfz", "fxp", "fxb", "vstpreset",
    ]),
    cat("Proyectos de vídeo", '\u{E8B2}', &["prproj", "aep", "drp", "veg", "fcpxml", "mogrt", "cube"]),
    cat("Modelos 3D y planos", '\u{F158}', &[
        "stl", "obj", "fbx", "blend", "3mf", "gltf", "glb", "step", "stp", "iges", "dwg", "dxf", "skp", "ply", "gcode",
    ]),
    cat("Instaladores", '\u{E896}', &["exe", "msi", "msix", "appx", "msixbundle", "appxbundle", "apk", "xapk"]),
    cat("Imágenes de disco", '\u{E958}', &["iso", "img", "vhd", "vhdx", "vmdk", "ova", "dmg"]),
    cat("Código y datos", '\u{E943}', &[
        "py", "ipynb", "js", "ts", "jsx", "tsx", "html", "htm", "css", "java", "c", "cpp", "h", "hpp", "cs", "rs", "go", "php",
        "rb", "swift", "kt", "lua", "sh", "ps1", "bat", "cmd", "sql", "json", "xml", "yaml", "yml", "toml", "ini", "db",
        "sqlite", "mdb", "accdb",
    ]),
    cat("Fuentes de letra", '\u{E8D2}', &["ttf", "otf", "ttc", "woff", "woff2"]),
    cat("Correos y contactos", '\u{E715}', &["eml", "msg", "pst", "ics", "vcf"]),
    cat("Torrents", '\u{E774}', &["torrent"]),
];
/// Cuántas de POR_TIPO, desde el principio, pueden contener un documento con tema: "examen.pdf" o "dni.jpg"
/// sí, pero "Invoice Setup.exe" es un instalador y "El contrato.mkv" una película.
const CON_TEMA: usize = 5;

/// Minúsculas, sin acentos y separado en palabras: "CVJuan_Pérez2024" -> cv, juan, perez, 2024.
pub fn palabras(texto: &str) -> Vec<String> {
    let letras: Vec<char> = texto.chars().filter(|c| !('\u{300}'..='\u{36F}').contains(c)).collect();
    let mut lista = vec![String::new()];
    for (i, &c) in letras.iter().enumerate() {
        let anterior = if i > 0 { letras[i - 1] } else { ' ' };
        let corte = !c.is_alphanumeric()
            || c.is_numeric() != anterior.is_numeric()
            || (c.is_uppercase()
                && (anterior.is_lowercase() || letras.get(i + 1).is_some_and(|s| s.is_lowercase()) && anterior.is_uppercase()));
        if corte {
            lista.push(String::new());
        }
        if c.is_alphanumeric()
            && let Some(ultima) = lista.last_mut()
        {
            ultima.extend(c.to_lowercase().map(|c| match c {
                'á' | 'à' | 'ä' | 'â' | 'ã' => 'a',
                'é' | 'è' | 'ë' | 'ê' => 'e',
                'í' | 'ì' | 'ï' | 'î' => 'i',
                'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
                'ú' | 'ù' | 'ü' | 'û' => 'u',
                'ñ' => 'n',
                'ç' => 'c',
                otra => otra,
            }));
        }
    }
    lista.retain(|p| !p.is_empty());
    lista
}

pub fn contiene(nombre: &[String], frase: &[String]) -> bool {
    !frase.is_empty() && nombre.windows(frase.len()).any(|trozo| trozo == frase)
}

/// `nombre` sin extensión, ya separado en palabras; `extension` en minúsculas.
pub fn clasificar(nombre: &[String], extension: &str) -> &'static str {
    let tipo = POR_TIPO.iter().position(|c| c.claves.contains(&extension));
    if tipo.is_some_and(|t| t < CON_TEMA)
        && let Some(tema) = POR_NOMBRE.iter().find(|c| c.claves.iter().any(|clave| contiene(nombre, &palabras(clave))))
    {
        return tema.nombre;
    }
    tipo.map_or(OTROS, |t| POR_TIPO[t].nombre)
}

pub fn icono(nombre: &str) -> char {
    match POR_NOMBRE.iter().chain(POR_TIPO).find(|c| c.nombre == nombre) {
        Some(c) => c.icono,
        None if nombre == REVISAR => '\u{E8C8}',
        None if nombre == OTROS => '\u{E7C3}',
        None => '\u{E8EC}', // regla propia
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn separa_en_palabras() {
        for (texto, esperado) in [
            ("CVJuan_Pérez2024", "cv juan perez 2024"),
            ("ExamenMates-final (2)", "examen mates final 2"),
            ("CALIFICACIÓN.1ºESO", "calificacion 1 º eso"),
            ("Nómina ENE2026", "nomina ene 2026"),
            ("man\u{303}ana", "manana"), // ñ descompuesta, como la guarda un Mac
        ] {
            assert_eq!(palabras(texto).join(" "), esperado);
        }
    }

    #[test]
    fn clasifica_por_nombre_y_por_tipo() {
        for (nombre, extension, esperado) in [
            ("CV_Alex_2026", "pdf", "Currículums"),
            ("Curriculum vitae", "docx", "Currículums"),
            ("Carta de presentación", "docx", "Currículums"),
            ("Tarifas 2026", "xlsx", "Tarifas y presupuestos"),
            ("calificaciones 2º trimestre", "pdf", "Exámenes y calificaciones"),
            ("ExamenFinal", "pdf", "Exámenes y calificaciones"),
            ("Invoice-0042", "pdf", "Facturas y recibos"),
            ("dni_reverso", "jpg", "Documentos personales"),
            ("receta médica", "pdf", "Salud"),
            ("receta lentejas", "pdf", "Recetas de cocina"),
            ("Captura de pantalla 2026-01-03", "png", "Capturas de pantalla"),
            ("WhatsApp Image 2026-01-03", "jpeg", "WhatsApp"),
            ("Tema 3", "pptx", "Apuntes y trabajos"),
            // La palabra tiene que estar entera.
            ("recvbuffer", "txt", "Documentos"),
            ("privado", "pdf", "Documentos"),
            // Un programa, una película o un libro no se clasifican por su título.
            ("Invoice Setup", "exe", "Instaladores"),
            ("El contrato", "mkv", "Vídeos"),
            ("El contrato social", "epub", "Libros electrónicos"),
            ("pieza", "stl", "Modelos 3D y planos"),
            ("algo", "xyz", OTROS),
            ("factura", "", OTROS),
        ] {
            assert_eq!(clasificar(&palabras(nombre), extension), esperado, "{nombre}.{extension}");
        }
    }

    #[test]
    fn catalogo_coherente() {
        let mut nombres = HashSet::from([REVISAR, OTROS]);
        let mut claves = HashSet::new();
        for c in POR_NOMBRE.iter().chain(POR_TIPO) {
            assert!(nombres.insert(c.nombre), "nombre repetido: {}", c.nombre);
            assert!(!c.nombre.contains(['<', '>', ':', '"', '/', '\\', '|', '?', '*']) && !c.nombre.ends_with(['.', ' ']));
            for clave in c.claves {
                assert!(claves.insert(clave), "clave repetida: {clave}");
            }
        }
        for clave in POR_NOMBRE.iter().flat_map(|c| c.claves) {
            assert_eq!(palabras(clave).join(" "), *clave, "escríbela en minúsculas y sin acentos");
        }
        assert_eq!(POR_TIPO[CON_TEMA].nombre, "Libros electrónicos", "si cambia el orden, revisa CON_TEMA");
    }
}
