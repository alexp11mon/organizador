//! Ordena los archivos sueltos de una carpeta por categoría, año y mes.
//!
//! Nunca entra a reorganizar subcarpetas, nunca borra archivos y nunca sobrescribe.
//! Las copias idénticas van a "Revisar duplicados". Las reglas propias están en reglas.json.

use crate::categorias::{self, OTROS, POR_NOMBRE, POR_TIPO, REVISAR};
use chrono::{DateTime, Datelike, Local, NaiveDateTime};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs::{self, File, Metadata, OpenOptions};
use std::io::{self, ErrorKind, Read, Write};
use std::os::windows::{ffi::OsStrExt, fs::MetadataExt};
use std::path::{Path, PathBuf};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_SYSTEM,
    MoveFileExW,
};

const MESES: [&str; 12] = [
    "Enero", "Febrero", "Marzo", "Abril", "Mayo", "Junio", "Julio", "Agosto", "Septiembre", "Octubre", "Noviembre",
    "Diciembre",
];
/// Accesos directos y descargas a medias: moverlos los estropea.
const EXT_INTOCABLES: [&str; 8] = ["lnk", "url", "crdownload", "part", "partial", "download", "opdownload", "tmp"];
/// RECALL marca archivos que solo están en la nube: leerlos los descargaría.
const ATRIBUTOS_INTOCABLES: u32 = FILE_ATTRIBUTE_HIDDEN
    | FILE_ATTRIBUTE_SYSTEM
    | FILE_ATTRIBUTE_OFFLINE
    | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS;

/// Una regla de reglas.json: palabras completas o, si lleva * o ?, un patrón sobre el nombre entero.
pub enum Patron {
    Frase(Vec<String>),
    Comodin(glob::Pattern),
}

pub type Reglas = Vec<(String, Vec<Patron>)>;

pub struct Movimiento {
    pub origen: PathBuf,
    pub destino: PathBuf,
    pub copia_de: Option<PathBuf>,
    pub categoria: String,
    pub bytes: u64,
}

pub struct Plan {
    pub movimientos: Vec<Movimiento>,
    pub omitidos: Vec<PathBuf>,
}

/// Una línea del historial.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
pub enum Entrada {
    Carpeta { carpeta: PathBuf },
    Archivo { origen: PathBuf, destino: PathBuf },
}

/// Una ordenación anterior.
pub struct Sesion {
    pub fecha: String,
    pub carpeta: String,
    pub archivos: usize,
    pub deshecha: bool,
}

#[derive(Default)]
pub struct Deshecho {
    pub restaurados: usize,
    pub desaparecidos: Vec<String>,
    pub fallos: Vec<String>,
}

pub fn nombre(ruta: &Path) -> String {
    ruta.file_name().unwrap_or(ruta.as_os_str()).to_string_lossy().into_owned()
}

fn extension(ruta: &Path) -> String {
    ruta.extension().unwrap_or_default().to_string_lossy().to_lowercase()
}

/// Devuelve la ruta real de la carpeta, o por qué no se debe tocar. `aqui` es la carpeta de este programa.
pub fn validar_carpeta(carpeta: &Path, aqui: &Path) -> Result<PathBuf, String> {
    let real = dunce::canonicalize(carpeta)
        .ok()
        .filter(|c| c.is_dir())
        .ok_or_else(|| format!("No existe la carpeta: {}", carpeta.display()))?;
    let variables = [
        "SystemRoot", "ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "ProgramData", "APPDATA", "LOCALAPPDATA",
    ];
    let sistema = variables
        .iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .chain(std::env::home_dir().map(|casa| casa.join("AppData")))
        .filter_map(|ruta| dunce::canonicalize(ruta).ok());
    // También se rechazan las que contienen una de sistema: C:\, C:\Users, la carpeta del usuario.
    if sistema.into_iter().any(|s| real.starts_with(&s) || s.starts_with(&real)) {
        return Err(format!("Carpeta protegida (sistema o programas): {}", real.display()));
    }
    if dunce::canonicalize(aqui).is_ok_and(|a| real.starts_with(a)) || real.join(".git").exists() {
        return Err(format!("Es la carpeta de un proyecto de programación, no se toca: {}", real.display()));
    }
    Ok(real)
}

fn leer_patron(texto: &str) -> Result<Patron, String> {
    if texto.contains(['*', '?']) {
        return glob::Pattern::new(&texto.to_lowercase()).map(Patron::Comodin).map_err(|e| e.to_string());
    }
    let frase = categorias::palabras(texto);
    if frase.is_empty() { Err("no tiene ninguna palabra".into()) } else { Ok(Patron::Frase(frase)) }
}

/// Lee {"Carpeta": ["palabra", "*patrón*", ...]}. Gana la primera regla que coincida. Sin archivo, no hay reglas.
pub fn cargar_reglas(ruta: &Path) -> Result<Reglas, String> {
    let texto = match fs::read_to_string(ruta) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(vec![]),
        otro => otro.map_err(|e| format!("No se puede leer reglas.json: {e}"))?,
    };
    let json: serde_json::Map<String, serde_json::Value> = serde_json::from_str(texto.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("reglas.json no tiene la forma {{\"Carpeta\": [\"palabra\"]}}: {e}"))?;
    json.into_iter()
        .map(|(carpeta, patrones)| {
            if carpeta.trim().is_empty()
                || carpeta.ends_with(['.', ' '])
                || carpeta.contains(['<', '>', ':', '"', '/', '\\', '|', '?', '*'])
                || carpeta.to_lowercase() == REVISAR.to_lowercase()
            {
                return Err(format!("reglas.json: nombre de carpeta no permitido: \"{carpeta}\""));
            }
            let patrones = serde_json::from_value::<Vec<String>>(patrones)
                .map_err(|_| format!("reglas.json: los patrones de \"{carpeta}\" deben ser una lista de textos"))?
                .iter()
                .map(|p| leer_patron(p).map_err(|e| format!("reglas.json: patrón \"{p}\": {e}")))
                .collect::<Result<_, _>>()?;
            Ok((carpeta, patrones))
        })
        .collect()
}

fn intocable(ruta: &Path, meta: &Metadata) -> bool {
    meta.is_symlink()
        || nombre(ruta).starts_with('.')
        || EXT_INTOCABLES.contains(&extension(ruta).as_str())
        || meta.file_attributes() & ATRIBUTOS_INTOCABLES != 0
}

/// Primero las reglas propias, después el catálogo.
fn categoria<'a>(ruta: &Path, reglas: &'a Reglas) -> &'a str {
    let entero = nombre(ruta).to_lowercase();
    let palabras = categorias::palabras(&ruta.file_stem().unwrap_or_default().to_string_lossy());
    let coincide = |p: &Patron| match p {
        Patron::Frase(frase) => categorias::contiene(&palabras, frase),
        Patron::Comodin(patron) => patron.matches(&entero),
    };
    match reglas.iter().find(|(_, patrones)| patrones.iter().any(coincide)) {
        Some((carpeta, _)) => carpeta,
        None => categorias::clasificar(&palabras, &extension(ruta)),
    }
}

fn huella(ruta: &Path) -> io::Result<[u8; 32]> {
    let (mut archivo, mut sha, mut bloque) = (File::open(ruta)?, Sha256::new(), vec![0; 1 << 20]);
    loop {
        match archivo.read(&mut bloque)? {
            0 => return Ok(sha.finalize().into()),
            n => sha.update(&bloque[..n]),
        }
    }
}

/// Archivos ya ordenados antes. Lo que no se pueda leer se ignora: solo sirve para comparar.
fn recorrer(carpeta: &Path, encontrados: &mut Vec<(PathBuf, Metadata)>) {
    for entrada in fs::read_dir(carpeta).into_iter().flatten().flatten() {
        let (ruta, Ok(meta)) = (entrada.path(), entrada.metadata()) else { continue };
        if meta.is_dir() {
            recorrer(&ruta, encontrados);
        } else if !intocable(&ruta, &meta) {
            encontrados.push((ruta, meta));
        }
    }
}

/// Devuelve {archivo suelto: original idéntico}. Se conserva el ya ordenado o, si no, el más antiguo.
fn buscar_copias(sueltos: &[(PathBuf, Metadata)], ordenados: &[(PathBuf, Metadata)]) -> HashMap<PathBuf, PathBuf> {
    let mut candidatos: Vec<_> = sueltos.iter().map(|s| (s, true)).collect();
    candidatos.sort_by_key(|((ruta, meta), _)| (meta.last_write_time(), nombre(ruta).chars().count(), ruta.clone()));
    let mut por_tamaño: HashMap<u64, Vec<(&Path, bool)>> = HashMap::new();
    for ((ruta, meta), suelto) in ordenados.iter().map(|o| (o, false)).chain(candidatos) {
        por_tamaño.entry(meta.len()).or_default().push((ruta, suelto));
    }
    let mut copias = HashMap::new();
    for (tamaño, grupo) in por_tamaño {
        // Los archivos vacíos son todos "iguales", pero no son copias de nada.
        if tamaño == 0 || grupo.len() < 2 || !grupo.iter().any(|(_, suelto)| *suelto) {
            continue;
        }
        let mut vistos: HashMap<[u8; 32], &Path> = HashMap::new();
        for (ruta, suelto) in grupo {
            // En uso o sin permiso: no se puede afirmar que sea copia.
            let Ok(h) = huella(ruta) else { continue };
            match vistos.get(&h) {
                Some(original) if suelto => {
                    copias.insert(ruta.to_owned(), original.to_path_buf());
                }
                Some(_) => {}
                None => {
                    vistos.insert(h, ruta);
                }
            }
        }
    }
    copias
}

/// Añade (2), (3)... hasta no coincidir con nada existente ni ya planeado.
fn nombre_libre(destino: PathBuf, ocupados: &mut HashSet<String>) -> PathBuf {
    let (mut candidato, mut n) = (destino.clone(), 2);
    while candidato.symlink_metadata().is_ok() || !ocupados.insert(candidato.to_string_lossy().to_lowercase()) {
        let mut nuevo = destino.file_stem().unwrap_or_default().to_owned();
        nuevo.push(format!(" ({n})"));
        if let Some(ext) = destino.extension() {
            nuevo.push(".");
            nuevo.push(ext);
        }
        candidato = destino.with_file_name(nuevo);
        n += 1;
    }
    candidato
}

type Encontrados = Vec<(PathBuf, Metadata)>;

/// Los archivos sueltos de la carpeta y los que no se deben tocar.
fn separar(carpeta: &Path) -> io::Result<(Encontrados, Vec<PathBuf>)> {
    let (mut sueltos, mut omitidos) = (vec![], vec![]);
    for entrada in fs::read_dir(carpeta)? {
        let entrada = entrada?;
        let (ruta, meta) = (entrada.path(), entrada.metadata()?);
        if meta.is_dir() || (meta.is_symlink() && ruta.is_dir()) {
            continue;
        } else if intocable(&ruta, &meta) {
            omitidos.push(ruta);
        } else {
            sueltos.push((ruta, meta));
        }
    }
    Ok((sueltos, omitidos))
}

/// Cuántos archivos sueltos hay y cuánto ocupan.
pub fn contar(carpeta: &Path) -> io::Result<(usize, u64)> {
    let (sueltos, _) = separar(carpeta)?;
    Ok((sueltos.len(), sueltos.iter().map(|(_, meta)| meta.len()).sum()))
}

/// Decide qué iría a dónde. Solo lee.
pub fn planear(carpeta: &Path, reglas: &Reglas) -> io::Result<Plan> {
    let (mut sueltos, mut omitidos) = separar(carpeta)?;
    omitidos.sort_by_key(|ruta| nombre(ruta).to_lowercase());
    sueltos.sort_by_key(|(ruta, _)| nombre(ruta).to_lowercase());

    let mut ordenados = vec![];
    let del_catalogo = POR_NOMBRE.iter().chain(POR_TIPO).map(|c| c.nombre).chain([OTROS]);
    let propias: BTreeSet<&str> = del_catalogo.chain(reglas.iter().map(|(r, _)| r.as_str())).collect();
    for propia in propias {
        recorrer(&carpeta.join(propia), &mut ordenados);
    }

    let mut copias = buscar_copias(&sueltos, &ordenados);
    let mut ocupados = HashSet::new();
    let mut movimientos = vec![];
    for (origen, meta) in sueltos {
        let copia_de = copias.remove(&origen);
        let (categoria, destino) = if copia_de.is_some() {
            (REVISAR, carpeta.join(REVISAR))
        } else {
            // shortcut: fecha de modificación, no la de captura (EXIF); si las fotos caen en meses erróneos, leer EXIF
            let fecha: DateTime<Local> = meta.modified()?.into();
            let mes = format!("{:02} {}", fecha.month(), MESES[fecha.month0() as usize]);
            let categoria = categoria(&origen, reglas);
            (categoria, carpeta.join(categoria).join(fecha.year().to_string()).join(mes))
        };
        let destino = nombre_libre(destino.join(origen.file_name().unwrap_or_default()), &mut ocupados);
        movimientos.push(Movimiento { origen, destino, copia_de, categoria: categoria.to_owned(), bytes: meta.len() });
    }
    Ok(Plan { movimientos, omitidos })
}

pub fn parece_programa(movimientos: &[Movimiento]) -> bool {
    ["exe", "dll"].iter().all(|e| movimientos.iter().any(|m| extension(&m.origen) == *e))
}

/// std::fs::rename SOBRESCRIBE en Windows. MoveFileExW sin opciones falla si el destino ya existe.
fn mover(origen: &Path, destino: &Path) -> io::Result<()> {
    let ancha = |ruta: &Path| -> Vec<u16> {
        // El prefijo admite rutas de más de 260 caracteres.
        let prefijo = if ruta.as_os_str().to_string_lossy().starts_with(r"\\") { "" } else { r"\\?\" };
        prefijo.encode_utf16().chain(ruta.as_os_str().encode_wide()).chain([0]).collect()
    };
    let (de, a) = (ancha(origen), ancha(destino));
    // SAFETY: ambos punteros son textos UTF-16 acabados en cero que viven hasta el final de la llamada.
    if unsafe { MoveFileExW(de.as_ptr(), a.as_ptr(), 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Mueve y devuelve los fallos. Cada paso se anota ANTES de hacerlo, para poder deshacer tras un corte.
pub fn aplicar(movimientos: &[Movimiento], historial: &Path) -> io::Result<Vec<String>> {
    fs::create_dir_all(historial)?;
    let ruta = historial.join(Local::now().format("%Y-%m-%d_%H%M%S_%6f.jsonl").to_string());
    let mut registro = OpenOptions::new().write(true).create_new(true).open(ruta)?;
    let mut anotar = |entrada: Entrada| registro.write_all((serde_json::to_string(&entrada)? + "\n").as_bytes());

    let mut uno = |m: &Movimiento| -> io::Result<()> {
        let nuevas: Vec<_> = m.destino.ancestors().skip(1).take_while(|p| !p.exists()).collect();
        for carpeta in nuevas.into_iter().rev() {
            anotar(Entrada::Carpeta { carpeta: carpeta.to_owned() })?;
            fs::create_dir(carpeta)?;
        }
        anotar(Entrada::Archivo { origen: m.origen.clone(), destino: m.destino.clone() })?;
        mover(&m.origen, &m.destino)
    };
    Ok(movimientos
        .iter()
        .filter_map(|m| uno(m).err().map(|e| format!("{}: {e}", nombre(&m.origen))))
        .collect())
}

pub fn ultima_ordenacion(historial: &Path) -> Option<PathBuf> {
    fs::read_dir(historial).ok()?.flatten().map(|e| e.path()).filter(|r| extension(r) == "jsonl").max()
}

pub fn leer_historial(ruta: &Path) -> io::Result<Vec<Entrada>> {
    // Una línea ilegible es un corte de luz a medio anotar: ese movimiento no llegó a hacerse.
    Ok(fs::read(ruta)?.split(|b| *b == b'\n').filter_map(|linea| serde_json::from_slice(linea).ok()).collect())
}

/// Todas las ordenaciones, la más reciente primero.
pub fn sesiones(historial: &Path) -> Vec<Sesion> {
    let mut rutas: Vec<_> = fs::read_dir(historial).into_iter().flatten().flatten().map(|e| e.path()).collect();
    rutas.sort();
    rutas
        .iter()
        .rev()
        .filter(|ruta| ["jsonl", "deshecho"].contains(&extension(ruta).as_str()))
        .filter_map(|ruta| {
            let origenes: Vec<PathBuf> = leer_historial(ruta)
                .ok()?
                .into_iter()
                .filter_map(|e| if let Entrada::Archivo { origen, .. } = e { Some(origen) } else { None })
                .collect();
            let sello = ruta.file_stem()?.to_string_lossy().into_owned();
            let fecha = NaiveDateTime::parse_from_str(&sello, "%Y-%m-%d_%H%M%S_%6f").map(|f| f.format("%d/%m/%Y, %H:%M").to_string());
            Some(Sesion {
                fecha: fecha.unwrap_or(sello),
                carpeta: origenes.first().and_then(|o| o.parent()).map(|c| c.display().to_string()).unwrap_or_default(),
                archivos: origenes.len(),
                deshecha: extension(ruta) == "deshecho",
            })
        })
        .collect()
}

/// Con fallos, la ordenación queda pendiente y se puede reintentar.
pub fn deshacer(ruta: &Path) -> io::Result<Deshecho> {
    let mut d = Deshecho::default();
    for entrada in leer_historial(ruta)?.into_iter().rev() {
        match entrada {
            // Solo quita carpetas vacías que creó el programa; si tiene algo dentro, falla y se queda.
            Entrada::Carpeta { carpeta } => _ = fs::remove_dir(carpeta),
            Entrada::Archivo { origen, destino } => match destino.symlink_metadata() {
                Ok(_) => match mover(&destino, &origen) {
                    Ok(()) => d.restaurados += 1,
                    Err(e) => d.fallos.push(format!("{}: {e}", destino.display())),
                },
                // Sin el disco (un USB desconectado) no se sabe si falta: no se puede dar por deshecho.
                Err(e) if e.kind() != ErrorKind::NotFound || !destino.ancestors().last().is_some_and(Path::exists) => {
                    d.fallos.push(format!("{}: {e}", destino.display()));
                }
                Err(_) if !origen.exists() => d.desaparecidos.push(destino.display().to_string()),
                Err(_) => {} // no llegó a moverse o ya se devolvió
            },
        }
    }
    if d.fallos.is_empty() {
        mover(ruta, &ruta.with_extension("deshecho"))?;
    }
    Ok(d)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::collections::BTreeMap;
    use std::time::{Duration, SystemTime};

    /// Mediodía del 15 de marzo de 2024.
    fn marzo() -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_710_504_000)
    }

    struct Banco {
        _tmp: tempfile::TempDir,
        base: PathBuf,
        historial: PathBuf,
    }

    impl Banco {
        fn nuevo() -> Self {
            let tmp = tempfile::tempdir().unwrap();
            let base = tmp.path().join("Descargas");
            fs::create_dir(&base).unwrap();
            Self { historial: tmp.path().join("historial"), base, _tmp: tmp }
        }

        fn crear_con_fecha(&self, relativa: &str, contenido: &str, fecha: SystemTime) -> PathBuf {
            let ruta = self.base.join(relativa.replace('/', "\\"));
            fs::create_dir_all(ruta.parent().unwrap()).unwrap();
            fs::write(&ruta, contenido).unwrap();
            File::options().write(true).open(&ruta).unwrap().set_modified(fecha).unwrap();
            ruta
        }

        fn crear(&self, relativa: &str, contenido: &str) -> PathBuf {
            self.crear_con_fecha(relativa, contenido, marzo())
        }

        /// Estado completo de la carpeta; las subcarpetas aparecen sin contenido.
        fn foto(&self) -> BTreeMap<String, Option<String>> {
            fn entrar(base: &Path, carpeta: &Path, foto: &mut BTreeMap<String, Option<String>>) {
                for e in fs::read_dir(carpeta).unwrap() {
                    let ruta = e.unwrap().path();
                    let clave = ruta.strip_prefix(base).unwrap().to_str().unwrap().replace('\\', "/");
                    foto.insert(clave, fs::read_to_string(&ruta).ok());
                    if ruta.is_dir() {
                        entrar(base, &ruta, foto);
                    }
                }
            }
            let mut foto = BTreeMap::new();
            entrar(&self.base, &self.base, &mut foto);
            foto
        }

        fn planear(&self) -> Plan {
            planear(&self.base, &vec![]).unwrap()
        }

        fn ordenar(&self) -> Vec<String> {
            aplicar(&self.planear().movimientos, &self.historial).unwrap()
        }

        fn deshacer(&self) -> Deshecho {
            deshacer(&ultima_ordenacion(&self.historial).unwrap()).unwrap()
        }
    }

    #[test]
    fn ordena_y_deshacer_deja_todo_igual() {
        let b = Banco::nuevo();
        b.crear("carta.PDF", "a");
        b.crear("foto.jpg", "b");
        b.crear("raro.xyz", "c");
        b.crear("Factura_luz.pdf", "d");
        b.crear_con_fecha("copia.jpg", "b", marzo() + Duration::from_secs(60));
        b.crear("subcarpeta/dentro.pdf", "e");
        let antes = b.foto();

        let reglas = vec![("Facturas".to_owned(), vec![leer_patron("*factura*").unwrap()])];
        let plan = planear(&b.base, &reglas).unwrap();
        assert_eq!(b.foto(), antes, "la vista previa no debe tocar nada");

        assert!(aplicar(&plan.movimientos, &b.historial).unwrap().is_empty());
        let archivos: Vec<_> = b.foto().into_iter().filter_map(|(k, v)| Some((k, v?))).collect();
        let esperado = [
            ("Documentos/2024/03 Marzo/carta.PDF", "a"),
            ("Facturas/2024/03 Marzo/Factura_luz.pdf", "d"),
            ("Fotos e imágenes/2024/03 Marzo/foto.jpg", "b"),
            ("Otros archivos/2024/03 Marzo/raro.xyz", "c"),
            ("Revisar duplicados/copia.jpg", "b"),
            ("subcarpeta/dentro.pdf", "e"),
        ];
        assert_eq!(archivos, esperado.map(|(k, v)| (k.to_owned(), v.to_owned())));

        let d = b.deshacer();
        assert_eq!((d.restaurados, d.desaparecidos.len(), d.fallos.len()), (5, 0, 0));
        assert_eq!(b.foto(), antes);

        let sesiones = sesiones(&b.historial);
        assert_eq!((sesiones.len(), sesiones[0].archivos, sesiones[0].deshecha), (1, 5, true));
        assert_eq!(sesiones[0].carpeta, b.base.display().to_string());
        assert!(sesiones[0].fecha.contains('/'), "la fecha sale del nombre del historial: {}", sesiones[0].fecha);
    }

    #[test]
    fn no_sobrescribe() {
        let b = Banco::nuevo();
        let viejo = b.crear("Documentos/2024/03 Marzo/a.pdf", "viejo");
        b.crear("a.pdf", "nuevo");
        assert!(b.ordenar().is_empty());
        assert_eq!(fs::read_to_string(&viejo).unwrap(), "viejo");
        assert_eq!(fs::read_to_string(viejo.with_file_name("a (2).pdf")).unwrap(), "nuevo");
    }

    #[test]
    fn destino_ocupado_despues_de_la_vista_previa() {
        let b = Banco::nuevo();
        let nuevo = b.crear("a.pdf", "nuevo");
        let plan = b.planear();
        let aparecido = b.crear("Documentos/2024/03 Marzo/a.pdf", "aparecido");
        assert_eq!(aplicar(&plan.movimientos, &b.historial).unwrap().len(), 1);
        assert_eq!(fs::read_to_string(nuevo).unwrap(), "nuevo");
        assert_eq!(fs::read_to_string(aparecido).unwrap(), "aparecido");
    }

    #[test]
    fn duplicados_por_contenido() {
        let b = Banco::nuevo();
        let ordenado = b.crear("Salud/2020/01 Enero/original.pdf", "igual");
        let otra_vez = b.crear("otra vez.pdf", "igual");
        b.crear("mismo tamaño.pdf", "laugi");
        b.crear("vacio1.txt", "");
        b.crear("vacio2.txt", "");
        let copias: Vec<_> =
            b.planear().movimientos.into_iter().filter_map(|m| Some((m.origen, m.copia_de?))).collect();
        assert_eq!(copias, [(otra_vez, ordenado)]);
    }

    #[test]
    fn deshacer_no_pisa_y_se_puede_reintentar() {
        let b = Banco::nuevo();
        let original = b.crear("a.pdf", "primero");
        b.ordenar();
        b.crear("a.pdf", "llegó después");
        assert_eq!(b.deshacer().fallos.len(), 1);
        assert_eq!(fs::read_to_string(&original).unwrap(), "llegó después");
        fs::rename(&original, b.base.join("b.pdf")).unwrap();
        assert_eq!(b.deshacer().restaurados, 1);
        assert_eq!(fs::read_to_string(&original).unwrap(), "primero");
        assert_eq!(ultima_ordenacion(&b.historial), None);
    }

    #[test]
    fn deshacer_con_el_disco_desconectado_queda_pendiente() {
        let b = Banco::nuevo();
        let Some(letra) = ('D'..='Z').find(|l| !Path::new(&format!("{l}:\\")).exists()) else { return };
        fs::create_dir(&b.historial).unwrap();
        let ruta = b.historial.join("2024-01-01.jsonl");
        // Segunda línea cortada: no debe impedir leer la primera.
        fs::write(&ruta, format!("{{\"origen\": \"{letra}:\\\\a.pdf\", \"destino\": \"{letra}:\\\\x\\\\a.pdf\"}}\n{{\"ori"))
            .unwrap();
        assert_eq!(b.deshacer().fallos.len(), 1);
        assert!(ruta.exists());
    }

    #[test]
    fn omite_accesos_directos_y_descargas_a_medias() {
        let b = Banco::nuevo();
        for nombre in ["juego.lnk", "peli.mp4.crdownload", ".env"] {
            b.crear(nombre, nombre);
        }
        let plan = b.planear();
        assert_eq!((plan.movimientos.len(), plan.omitidos.len()), (0, 3));
    }

    #[test]
    fn carpetas_protegidas() {
        let casa = std::env::home_dir().unwrap();
        let aqui = Path::new(env!("CARGO_MANIFEST_DIR"));
        for ruta in ["C:\\", "C:\\Windows\\System32", "c:\\program files"].map(PathBuf::from).into_iter().chain([
            casa.clone(),
            casa.join("AppData"),
            aqui.to_owned(),
            aqui.join("src"),
            casa.join("no existe"),
        ]) {
            assert!(validar_carpeta(&ruta, aqui).is_err(), "{}", ruta.display());
        }
        assert!(validar_carpeta(&casa.join("Downloads"), aqui).is_ok());
    }

    #[test]
    fn reglas_invalidas() {
        let b = Banco::nuevo();
        let ruta = b.base.join("reglas.json");
        for texto in [
            "{", "[]", r#"{"../fuera": ["*"]}"#, r#"{"..": ["*"]}"#, r#"{"revisar duplicados": ["*"]}"#, r#"{"A": "*x*"}"#,
            r#"{"A": ["*["]}"#,
            r#"{"A": ["--"]}"#,
        ] {
            fs::write(&ruta, texto).unwrap();
            assert!(cargar_reglas(&ruta).is_err(), "{texto}");
        }
        fs::write(&ruta, "\u{feff}{\"Z\": [\"*x*\"], \"A\": [\"*\"]}").unwrap();
        let reglas = cargar_reglas(&ruta).unwrap();
        assert_eq!(categoria(Path::new("aXa.pdf"), &reglas), "Z", "gana la primera regla escrita");
        fs::write(&ruta, "{\"Banda\": [\"Ensayo general\"], \"Fact\": [\"invoice\"]}").unwrap();
        let reglas = cargar_reglas(&ruta).unwrap();
        for (archivo, esperado) in [
            ("ensayoGeneral_2.mp3", "Banda"),
            ("Invoice.pdf", "Fact"), // las propias mandan sobre el catálogo
            ("ensayo.mp3", "Música y audio"),
        ] {
            assert_eq!(categoria(Path::new(archivo), &reglas), esperado);
        }
        assert!(cargar_reglas(&b.base.join("no existe.json")).unwrap().is_empty());
        let del_proyecto = Path::new(env!("CARGO_MANIFEST_DIR")).join("reglas.json");
        assert_eq!(cargar_reglas(&del_proyecto).unwrap()[0].0, "Facturas y recibos");
    }
}
