//! Ventana del organizador.
//!
//! Si se le pasa una carpeta (organizador.exe "C:\ruta"), la analiza al abrirse y enseña la vista
//! previa: así se puede programar en Windows sin que mueva nada hasta que lo confirmes.
#![windows_subsystem = "windows"]

mod categorias;
mod metal;
mod organizador;

use eframe::egui::{
    self, Align, CentralPanel, Event, FontData, FontDefinitions, FontFamily, FontId, Frame, Key, Label, Layout, Margin,
    Panel, Rect, RichText, ScrollArea, SystemTheme, TextureHandle, Theme, Ui, UiBuilder, Vec2, ViewportCommand, Visuals,
    collapsing_header::CollapsingState, vec2,
};
use metal::{BARRA, LINEA, PANEL, REFLEJO, SUAVE, TEXTO, disco, elemento, fuerte, iconos, placa};
use organizador::{Entrada, Movimiento, Patron, Plan, Reglas, Sesion, nombre};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;
use std::time::Duration;

/// Qué carpeta se ordena y dónde están el programa, reglas.json y el historial.
#[derive(Clone)]
struct Sitio {
    carpeta: PathBuf,
    aqui: PathBuf,
}

type Grupos = Vec<(String, Vec<String>)>;

enum Vista {
    Inicio { mensaje: String, deshacer: Option<PathBuf>, sueltos: Option<(usize, u64)> },
    /// Vista previa. `fuera` son las categorías que el usuario ha desmarcado.
    Previa { plan: Plan, fuera: BTreeSet<String> },
    /// Lista para deshacer una ordenación.
    Deshacer { ruta: PathBuf, grupos: Grupos },
    /// Lo que no se pudo hacer.
    Informe { titulo: String, grupos: Grupos },
    Historial(Vec<Sesion>),
    Categorias(Result<Reglas, String>),
}

/// Lo que el usuario acaba de pulsar.
enum Orden {
    Carpeta(PathBuf),
    Elegir,
    Ordenar,
    Alternar(String),
    Mover,
    PrepararDeshacer,
    Devolver,
    VerHistorial,
    VerCategorias,
    EditarReglas,
    Volver,
}

struct Ventana {
    sitio: Sitio,
    /// Descargas, Escritorio, Documentos e Imágenes, si existen.
    habituales: Vec<(char, &'static str, PathBuf)>,
    vista: Vista,
    tarea: Option<(&'static str, JoinHandle<Vista>)>,
    fibra: Option<TextureHandle>,
}

fn cuantos(n: usize) -> String {
    format!("{n} archivo{}", if n == 1 { "" } else { "s" })
}

fn peso(bytes: u64) -> String {
    let (mut valor, mut unidad) = (bytes as f64, "bytes");
    for siguiente in ["KB", "MB", "GB", "TB"] {
        if valor < 1000.0 {
            break;
        }
        (valor, unidad) = (valor / 1024.0, siguiente);
    }
    let decimales = usize::from(unidad != "bytes" && valor < 10.0);
    format!("{valor:.decimales$} {unidad}").replace('.', ",")
}

impl Sitio {
    fn historial(&self) -> PathBuf {
        self.aqui.join("historial")
    }

    fn reglas(&self) -> PathBuf {
        self.aqui.join("reglas.json")
    }

    fn inicio(&self, mensaje: impl Into<String>) -> Vista {
        Vista::Inicio {
            mensaje: mensaje.into(),
            deshacer: organizador::ultima_ordenacion(&self.historial()),
            sueltos: organizador::contar(&self.carpeta).ok(),
        }
    }

    fn analizar(&self) -> Result<Vista, String> {
        let carpeta = organizador::validar_carpeta(&self.carpeta, &self.aqui)?;
        let reglas = organizador::cargar_reglas(&self.reglas())?;
        let plan = organizador::planear(&carpeta, &reglas).map_err(|e| format!("No se pudo analizar: {e}"))?;
        Ok(self.vista_previa(plan))
    }

    fn vista_previa(&self, plan: Plan) -> Vista {
        if plan.movimientos.is_empty() {
            return self.inicio("No hay archivos sueltos que ordenar.");
        }
        Vista::Previa { plan, fuera: BTreeSet::new() }
    }

    fn mover(&self, movimientos: &[Movimiento]) -> Result<Vista, String> {
        let fallos = organizador::aplicar(movimientos, &self.historial())
            .map_err(|e| format!("No se ha movido nada, falla el historial: {e}"))?;
        let hechos = cuantos(movimientos.len() - fallos.len());
        Ok(if fallos.is_empty() {
            self.inicio(format!("{hechos} en su sitio."))
        } else {
            Vista::Informe { titulo: format!("{hechos} en su sitio"), grupos: vec![("No se pudieron mover".into(), fallos)] }
        })
    }

    fn preparar_deshacer(&self) -> Result<Vista, String> {
        let ruta = organizador::ultima_ordenacion(&self.historial()).ok_or("No hay nada que deshacer.")?;
        let mut grupos: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for entrada in organizador::leer_historial(&ruta).map_err(|e| format!("No se puede leer el historial: {e}"))? {
            if let Entrada::Archivo { origen, .. } = entrada {
                let carpeta = origen.parent().unwrap_or(&origen);
                grupos.entry(format!("Vuelven a {}", carpeta.display())).or_default().push(nombre(&origen));
            }
        }
        Ok(Vista::Deshacer { ruta, grupos: grupos.into_iter().collect() })
    }

    fn devolver(&self, ruta: &Path) -> Result<Vista, String> {
        let d = organizador::deshacer(ruta).map_err(|e| format!("No se pudo completar: {e}"))?;
        let mensaje = format!("{} de vuelta", cuantos(d.restaurados));
        let mut grupos: Grupos = vec![
            ("No se pudieron devolver. Arregla la causa y pulsa Deshacer otra vez".into(), d.fallos),
            ("Ya no estaban donde se dejaron".into(), d.desaparecidos),
        ];
        grupos.retain(|(_, lineas)| !lineas.is_empty());
        Ok(if grupos.is_empty() { self.inicio(mensaje + ".") } else { Vista::Informe { titulo: mensaje, grupos } })
    }

    /// Abre reglas.json en el Bloc de notas; si no existe, lo crea con un ejemplo.
    fn editar_reglas(&self) -> Result<(), String> {
        let ruta = self.reglas();
        if !ruta.exists() {
            std::fs::write(&ruta, "{\n  \"Facturas y recibos\": [\"factura\", \"invoice\"]\n}\n")
                .map_err(|e| format!("No se puede crear reglas.json: {e}"))?;
        }
        let abierto = std::process::Command::new("notepad.exe").arg(ruta).spawn();
        abierto.map(|_| ()).map_err(|e| format!("No se puede abrir el Bloc de notas: {e}"))
    }
}

impl Ventana {
    fn nueva(carpeta: PathBuf, aqui: PathBuf) -> Self {
        let sitio = Sitio { carpeta, aqui };
        let habituales = [
            ('\u{E896}', "Descargas", dirs::download_dir()),
            ('\u{E7F4}', "Escritorio", dirs::desktop_dir()),
            ('\u{E8A5}', "Documentos", dirs::document_dir()),
            ('\u{E8B9}', "Imágenes", dirs::picture_dir()),
        ];
        Self {
            vista: sitio.inicio(""),
            habituales: habituales.into_iter().filter_map(|(i, n, ruta)| Some((i, n, ruta.filter(|r| r.is_dir())?))).collect(),
            sitio,
            tarea: None,
            fibra: None,
        }
    }

    /// Trabaja en otro hilo para no congelar la ventana.
    fn en_segundo_plano(&mut self, cartel: &'static str, tarea: impl FnOnce(&Sitio) -> Result<Vista, String> + Send + 'static) {
        let sitio = self.sitio.clone();
        self.vista = Vista::Inicio { mensaje: String::new(), deshacer: None, sueltos: None };
        self.tarea = Some((cartel, std::thread::spawn(move || tarea(&sitio).unwrap_or_else(|error| sitio.inicio(error)))));
    }

    fn ordenar(&mut self) {
        self.en_segundo_plano("Analizando…", Sitio::analizar);
    }

    /// Devuelve true si hay que abrir el selector de carpetas.
    fn pintar(&mut self, ui: &mut Ui) -> bool {
        if self.tarea.as_ref().is_some_and(|(_, hilo)| hilo.is_finished())
            && let Some((_, hilo)) = self.tarea.take()
        {
            self.vista = hilo.join().unwrap_or_else(|_| self.sitio.inicio("Error inesperado. Puedes volver a intentarlo."));
        }
        if self.tarea.is_some() {
            ui.request_repaint_after(Duration::from_millis(50));
        } else if ui.input(|i| i.events.contains(&Event::WindowFocused(true))) {
            // Al volver a la ventana, los archivos o las reglas pueden haber cambiado.
            match &self.vista {
                Vista::Inicio { mensaje, .. } => self.vista = self.sitio.inicio(mensaje.clone()),
                Vista::Categorias(_) => self.vista = Vista::Categorias(organizador::cargar_reglas(&self.sitio.reglas())),
                _ => {}
            }
        }

        metal::fondo(ui, self.fibra.get_or_insert_with(|| metal::tejer_fibra(ui)));
        let lateral = self.pintar_lateral(ui);
        let ocupado = self.tarea.as_ref().map(|(cartel, _)| *cartel);
        let central = match &self.vista {
            Vista::Inicio { mensaje, deshacer, sueltos } => {
                pintar_inicio(ui, &self.nombre_carpeta(), &self.sitio.carpeta, mensaje, deshacer.is_some(), *sueltos, ocupado)
            }
            Vista::Previa { plan, fuera } => pintar_previa(ui, plan, fuera),
            Vista::Deshacer { grupos, .. } => {
                let accion = format!("Devolver {}", cuantos(grupos.iter().map(|(_, lineas)| lineas.len()).sum()));
                pintar_lista(ui, "Deshacer la última ordenación", grupos, Some(&accion))
            }
            Vista::Informe { titulo, grupos } => pintar_lista(ui, titulo, grupos, None),
            Vista::Historial(sesiones) => pintar_historial(ui, sesiones),
            Vista::Categorias(reglas) => pintar_categorias(ui, reglas),
        };
        let orden = lateral.or(central);
        // Al cambiar de pantalla se suelta el foco: con el teclado, un Enter de más no debe confirmar la siguiente.
        if orden.as_ref().is_some_and(|o| !matches!(o, Orden::Alternar(_))) {
            ui.memory_mut(|m| if let Some(id) = m.focused() { m.surrender_focus(id) });
        }
        match orden {
            Some(Orden::Elegir) => return true,
            Some(orden) => self.obedecer(orden),
            None => {}
        }
        false
    }

    fn obedecer(&mut self, orden: Orden) {
        match orden {
            Orden::Elegir => {}
            Orden::Carpeta(ruta) => {
                self.sitio.carpeta = ruta;
                self.vista = self.sitio.inicio("");
            }
            Orden::Ordenar => self.ordenar(),
            Orden::Volver => self.vista = self.sitio.inicio(""),
            Orden::VerHistorial => self.vista = Vista::Historial(organizador::sesiones(&self.sitio.historial())),
            Orden::VerCategorias => self.vista = Vista::Categorias(organizador::cargar_reglas(&self.sitio.reglas())),
            Orden::EditarReglas => {
                if let Err(error) = self.sitio.editar_reglas() {
                    self.vista = self.sitio.inicio(error);
                }
            }
            Orden::PrepararDeshacer => {
                self.vista = self.sitio.preparar_deshacer().unwrap_or_else(|error| self.sitio.inicio(error));
            }
            Orden::Alternar(categoria) => {
                if let Vista::Previa { fuera, .. } = &mut self.vista
                    && !fuera.remove(&categoria)
                {
                    fuera.insert(categoria);
                }
            }
            Orden::Mover => {
                if let Vista::Previa { plan, fuera } = &mut self.vista {
                    let mut movimientos = std::mem::take(&mut plan.movimientos);
                    movimientos.retain(|m| !fuera.contains(&m.categoria));
                    self.en_segundo_plano("Moviendo…", move |sitio| sitio.mover(&movimientos));
                }
            }
            Orden::Devolver => {
                if let Vista::Deshacer { ruta, .. } = &self.vista {
                    let ruta = ruta.clone();
                    self.en_segundo_plano("Devolviendo…", move |sitio| sitio.devolver(&ruta));
                }
            }
        }
    }

    fn nombre_carpeta(&self) -> String {
        let habitual = self.habituales.iter().find(|(_, _, ruta)| *ruta == self.sitio.carpeta);
        habitual.map_or_else(|| nombre(&self.sitio.carpeta), |(_, n, _)| (*n).to_owned())
    }

    fn pintar_lateral(&self, ui: &mut Ui) -> Option<Orden> {
        let libre = self.tarea.is_none();
        let en_carpeta = !matches!(self.vista, Vista::Historial(_) | Vista::Categorias(_));
        let mut orden = None;
        let marco = Frame::new().fill(PANEL).inner_margin(Margin::symmetric(12, 16));
        Panel::left("lateral").resizable(false).exact_size(208.0).frame(marco).show(ui, |ui| {
            for (icono, n, ruta) in &self.habituales {
                if elemento(ui, *icono, n, en_carpeta && *ruta == self.sitio.carpeta, libre) {
                    orden = Some(Orden::Carpeta(ruta.clone()));
                }
            }
            if !self.habituales.iter().any(|(_, _, ruta)| *ruta == self.sitio.carpeta)
                && elemento(ui, '\u{E8B7}', &nombre(&self.sitio.carpeta), en_carpeta, libre)
            {
                orden = Some(Orden::Volver);
            }
            if elemento(ui, '\u{E838}', "Otra carpeta…", false, libre) {
                orden = Some(Orden::Elegir);
            }
            ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                if elemento(ui, '\u{E8EC}', "Categorías", matches!(self.vista, Vista::Categorias(_)), libre) {
                    orden = Some(Orden::VerCategorias);
                }
                if elemento(ui, '\u{E81C}', "Historial", matches!(self.vista, Vista::Historial(_)), libre) {
                    orden = Some(Orden::VerHistorial);
                }
            });
        });
        orden
    }
}

impl eframe::App for Ventana {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        if self.pintar(ui)
            && let Some(elegida) = rfd::FileDialog::new()
                .set_title("Carpeta que quieres ordenar")
                .set_directory(&self.sitio.carpeta)
                .set_parent(frame)
                .pick_folder()
        {
            self.obedecer(Orden::Carpeta(elegida));
        }
    }
}

impl Drop for Ventana {
    /// Al cerrar a mitad de un movimiento, se espera a que termine.
    fn drop(&mut self) {
        if let Some((_, hilo)) = self.tarea.take() {
            _ = hilo.join();
        }
    }
}

// --- pantallas -------------------------------------------------------------

fn escrito(texto: impl Into<String>) -> RichText {
    RichText::new(texto).color(SUAVE)
}

fn destacado(texto: impl Into<String>, tamaño: f32) -> RichText {
    RichText::new(texto).font(fuerte(tamaño)).color(TEXTO)
}

/// Cabecera con título y una línea de detalle.
fn cabecera(ui: &mut Ui, titulo: &str, detalle: &str) {
    let marco = Frame::new().fill(PANEL).inner_margin(Margin::symmetric(24, 14));
    Panel::top("cabecera").exact_size(76.0).frame(marco).show(ui, |ui| {
        ui.add(Label::new(destacado(titulo, 19.0)).truncate());
        ui.add(Label::new(escrito(detalle)).truncate());
    });
}

/// Pie: `derecha` se coloca primero, al borde, y el resto queda para `izquierda`.
fn pie(ui: &mut Ui, derecha: impl FnOnce(&mut Ui), izquierda: impl FnOnce(&mut Ui)) {
    let marco = Frame::new().fill(PANEL).inner_margin(Margin::symmetric(24, 0));
    Panel::bottom("pie").exact_size(66.0).frame(marco).show(ui, |ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            derecha(ui);
            ui.add_space(12.0);
            ui.with_layout(Layout::left_to_right(Align::Center), izquierda);
        });
    });
}

/// Zona central con desplazamiento sobre una placa oscura.
fn hoja(ui: &mut Ui, contenido: impl FnOnce(&mut Ui)) {
    CentralPanel::default().frame(Frame::new().inner_margin(20)).show(ui, |ui| {
        let marco = Frame::new().fill(PANEL).stroke((1.0, LINEA)).corner_radius(6);
        marco.inner_margin(Margin { left: 18, right: 8, top: 8, bottom: 8 }).show(ui, |ui| {
            ScrollArea::vertical().auto_shrink(false).show(ui, contenido);
        });
    });
}

fn escape(ui: &Ui) -> Option<Orden> {
    ui.input(|i| i.key_pressed(Key::Escape)).then_some(Orden::Volver)
}

fn pintar_inicio(
    ui: &mut Ui, carpeta: &str, ruta: &Path, mensaje: &str, deshacer: bool, sueltos: Option<(usize, u64)>, ocupado: Option<&str>,
) -> Option<Orden> {
    let mut orden = None;
    cabecera(ui, carpeta, &ruta.display().to_string());
    pie(
        ui,
        |ui| if deshacer && placa(ui, "Deshacer", 96.0, false, true) { orden = Some(Orden::PrepararDeshacer) },
        |ui| _ = ui.add(Label::new(escrito(mensaje)).wrap()),
    );
    CentralPanel::default().frame(Frame::NONE).show(ui, |ui| {
        let centro = ui.max_rect().center() - vec2(0.0, 18.0);
        metal::halo(ui.painter(), centro);
        ui.scope_builder(UiBuilder::new().max_rect(Rect::from_center_size(centro, Vec2::splat(216.0))), |ui| {
            if disco(ui, ocupado.unwrap_or("Ordenar"), ocupado.is_none()) {
                orden = Some(Orden::Ordenar);
            }
        });
        let resumen = match sueltos {
            Some((0, _)) => "Sin archivos sueltos: todo en orden".to_owned(),
            Some((n, bytes)) => format!("{} por ordenar, {}", cuantos(n), peso(bytes)),
            None => String::new(),
        };
        let debajo = Rect::from_center_size(centro + vec2(0.0, 138.0), vec2(ui.max_rect().width() - 40.0, 24.0));
        ui.put(debajo, Label::new(destacado(resumen, 14.0)));
    });
    orden
}

fn pintar_previa(ui: &mut Ui, plan: &Plan, fuera: &BTreeSet<String>) -> Option<Orden> {
    let mut orden = escape(ui);
    let mut grupos: BTreeMap<&str, Vec<&Movimiento>> = BTreeMap::new();
    for m in &plan.movimientos {
        grupos.entry(&m.categoria).or_default().push(m);
    }
    let dentro: Vec<_> = plan.movimientos.iter().filter(|m| !fuera.contains(&m.categoria)).collect();
    let bytes = dentro.iter().map(|m| m.bytes).sum();
    let n = grupos.len() - fuera.len();
    let detalle = format!("{} ({}) en {n} categoría{}. Todavía no se ha movido nada.", cuantos(dentro.len()), peso(bytes), if n == 1 { "" } else { "s" });
    cabecera(ui, "Así quedará", &detalle);
    let mut volver = false;
    pie(
        ui,
        |ui| {
            if placa(ui, &format!("Mover {}", cuantos(dentro.len())), 190.0, true, !dentro.is_empty()) {
                orden = Some(Orden::Mover);
            }
        },
        |ui| volver = placa(ui, "Cancelar", 96.0, false, true),
    );
    if volver {
        orden = Some(Orden::Volver);
    }
    hoja(ui, |ui| {
        if organizador::parece_programa(&plan.movimientos) {
            ui.add_space(6.0);
            ui.label(destacado("Hay .exe y .dll juntos. Si es la carpeta de un programa, cancela: dejaría de funcionar.", 13.5));
        }
        let pocos = plan.movimientos.len() <= 40;
        for (categoria, movimientos) in grupos {
            ui.add_space(6.0);
            let id = ui.make_persistent_id(categoria);
            let cabeza = CollapsingState::load_with_default_open(ui.ctx(), id, pocos).show_header(ui, |ui| {
                let mut marcada = !fuera.contains(categoria);
                let color = if marcada { REFLEJO } else { SUAVE };
                ui.label(RichText::new(categorias::icono(categoria)).font(iconos(16.0)).color(color));
                if ui.checkbox(&mut marcada, destacado(categoria, 14.0)).changed() {
                    orden = Some(Orden::Alternar(categoria.to_owned()));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(12.0);
                    let bytes = movimientos.iter().map(|m| m.bytes).sum();
                    ui.label(escrito(format!("{}, {}", cuantos(movimientos.len()), peso(bytes))));
                });
            });
            cabeza.body(|ui| {
                for m in movimientos {
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.add_space(12.0);
                            ui.label(escrito(detalle_destino(m)));
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                ui.add(Label::new(escrito(nombre(&m.origen))).truncate());
                            });
                        });
                    });
                }
            });
        }
        if !plan.omitidos.is_empty() {
            ui.add_space(12.0);
            ui.label(destacado("No se tocan", 14.0));
            for ruta in &plan.omitidos {
                ui.add(Label::new(escrito(nombre(ruta))).truncate());
            }
        }
        ui.add_space(8.0);
    });
    orden
}

/// Lo que hay que saber de un archivo además de su categoría: de qué es copia, su nombre nuevo o su mes.
fn detalle_destino(m: &Movimiento) -> String {
    let mes = m.destino.parent().map(nombre).unwrap_or_default();
    let año = m.destino.parent().and_then(Path::parent).map(nombre).unwrap_or_default();
    let mut texto = match &m.copia_de {
        Some(original) => format!("igual que {}", nombre(original)),
        None => format!("{} {año}", mes.trim_start_matches(|c: char| c.is_numeric() || c == ' ')),
    };
    if m.destino.file_name() != m.origen.file_name() {
        texto = format!("se llamará {}, {texto}", nombre(&m.destino));
    }
    // Que un nombre larguísimo no se coma la fila.
    if texto.chars().count() > 48 { texto.chars().take(47).chain(['…']).collect() } else { texto }
}

fn pintar_lista(ui: &mut Ui, titulo: &str, grupos: &Grupos, accion: Option<&str>) -> Option<Orden> {
    let mut orden = escape(ui);
    let detalle = if accion.is_some() { "Los archivos vuelven a donde estaban. Todavía no se ha movido nada." } else { "" };
    cabecera(ui, titulo, detalle);
    let mut volver = false;
    pie(
        ui,
        |ui| if let Some(texto) = accion && placa(ui, texto, 190.0, true, true) { orden = Some(Orden::Devolver) },
        |ui| volver = placa(ui, if accion.is_some() { "Cancelar" } else { "Volver" }, 96.0, false, true),
    );
    if volver {
        orden = Some(Orden::Volver);
    }
    hoja(ui, |ui| {
        for (grupo, lineas) in grupos {
            ui.add_space(8.0);
            ui.label(destacado(grupo, 14.0));
            for linea in lineas {
                ui.label(escrito(linea));
            }
        }
        ui.add_space(8.0);
    });
    orden
}

fn pintar_historial(ui: &mut Ui, sesiones: &[Sesion]) -> Option<Orden> {
    let mut orden = escape(ui);
    cabecera(ui, "Historial", "Se deshace siempre la más reciente; si repites, las anteriores.");
    let pendiente = sesiones.iter().any(|s| !s.deshecha);
    pie(
        ui,
        |ui| if placa(ui, "Deshacer la última", 160.0, false, pendiente) { orden = Some(Orden::PrepararDeshacer) },
        |_| {},
    );
    hoja(ui, |ui| {
        if sesiones.is_empty() {
            ui.add_space(8.0);
            ui.label(escrito("Aquí aparecerá cada ordenación que hagas, para poder deshacerla."));
        }
        for s in sesiones {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(destacado(&s.fecha, 14.0));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(12.0);
                    ui.label(escrito(format!("{}{}", cuantos(s.archivos), if s.deshecha { ", deshecha" } else { "" })));
                });
            });
            ui.add(Label::new(escrito(&s.carpeta)).truncate());
        }
        ui.add_space(8.0);
    });
    orden
}

fn pintar_categorias(ui: &mut Ui, reglas: &Result<Reglas, String>) -> Option<Orden> {
    let mut orden = escape(ui);
    cabecera(ui, "Categorías", "Primero mandan tus reglas, luego las palabras del nombre y por último el tipo de archivo.");
    pie(
        ui,
        |ui| if placa(ui, "Editar mis reglas", 150.0, false, true) { orden = Some(Orden::EditarReglas) },
        |ui| _ = ui.add(Label::new(escrito("Una regla es una carpeta y las palabras que la eligen.")).wrap()),
    );
    let fila = |ui: &mut Ui, n: &str, claves: String| {
        ui.add_space(6.0);
        ui.horizontal_top(|ui| {
            ui.label(RichText::new(categorias::icono(n)).font(iconos(16.0)).color(REFLEJO));
            ui.vertical(|ui| {
                ui.label(destacado(n, 14.0));
                ui.label(escrito(claves));
            });
        });
    };
    hoja(ui, |ui| {
        ui.add_space(6.0);
        ui.label(destacado("Mis reglas", 16.0));
        match reglas {
            Err(error) => _ = ui.label(destacado(error, 13.5)),
            Ok(reglas) if reglas.is_empty() => _ = ui.label(escrito("Todavía no tienes ninguna.")),
            Ok(reglas) => {
                for (carpeta, patrones) in reglas {
                    let textos: Vec<_> = patrones
                        .iter()
                        .map(|p| match p {
                            Patron::Frase(frase) => frase.join(" "),
                            Patron::Comodin(patron) => patron.to_string(),
                        })
                        .collect();
                    fila(ui, carpeta, textos.join(", "));
                }
            }
        }
        for (titulo, lista) in [("Por el nombre del archivo", categorias::POR_NOMBRE), ("Por el tipo de archivo", categorias::POR_TIPO)] {
            ui.add_space(18.0);
            ui.label(destacado(titulo, 16.0));
            for c in lista {
                fila(ui, c.nombre, c.claves.join(", "));
            }
        }
        ui.add_space(8.0);
    });
    orden
}

fn preparar_estilo(ctx: &egui::Context) {
    let mut fuentes = FontDefinitions::default();
    let carpeta = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("Fonts");
    let respaldo = fuentes.families[&FontFamily::Proportional].clone();
    let familias = [
        (FontFamily::Proportional, ["segoeui.ttf", "segoeui.ttf"]),
        (FontFamily::Name("fuerte".into()), ["seguisb.ttf", "segoeui.ttf"]),
        // La de Windows 11 y la de Windows 10, con los mismos símbolos.
        (FontFamily::Name("iconos".into()), ["SegoeIcons.ttf", "segmdl2.ttf"]),
    ];
    for (familia, archivos) in familias {
        let mut lista = respaldo.clone();
        // Si faltaran las letras de Windows, se usan las que trae egui.
        if let Some((archivo, datos)) = archivos.iter().find_map(|a| Some((*a, std::fs::read(carpeta.join(a)).ok()?))) {
            fuentes.font_data.insert(archivo.into(), FontData::from_owned(datos).into());
            lista.insert(0, archivo.into());
        }
        fuentes.families.insert(familia, lista);
    }
    ctx.set_fonts(fuentes);

    ctx.set_theme(Theme::Dark);
    ctx.send_viewport_cmd(ViewportCommand::SetTheme(SystemTheme::Dark)); // la barra de título
    let mut v = Visuals::dark();
    v.panel_fill = PANEL;
    v.widgets.noninteractive.bg_stroke.color = LINEA;
    v.extreme_bg_color = PANEL;
    // Barra de desplazamiento y casillas.
    v.widgets.inactive.bg_fill = BARRA;
    v.widgets.hovered.bg_fill = SUAVE;
    v.widgets.active.bg_fill = SUAVE;
    ctx.set_visuals_of(Theme::Dark, v);
    ctx.all_styles_mut(|estilo| {
        estilo.interaction.selectable_labels = false;
        estilo.spacing.item_spacing = vec2(8.0, 4.0);
        estilo.spacing.scroll.foreground_color = false;
        estilo.spacing.scroll.dormant_handle_opacity = 1.0; // siempre visible, no solo al pasar el ratón
        estilo.text_styles.insert(egui::TextStyle::Body, FontId::proportional(13.5));
    });
}

fn main() -> eframe::Result {
    let aqui = std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_owned)).unwrap_or_default();
    // El .ico lleva dentro un PNG, detrás de 22 bytes de cabecera.
    let icono = eframe::icon_data::from_png_bytes(&include_bytes!("../icono.ico")[22..]).unwrap_or_default();
    let opciones = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([860.0, 600.0]).with_min_inner_size([720.0, 500.0]).with_icon(icono),
        multisampling: 4,
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        "Organizador",
        opciones,
        Box::new(|cc| {
            preparar_estilo(&cc.egui_ctx);
            Ok(Box::new(match std::env::args_os().nth(1) {
                Some(carpeta) => {
                    let mut v = Ventana::nueva(carpeta.into(), aqui);
                    v.ordenar();
                    v
                }
                None => Ventana::nueva(dirs::download_dir().unwrap_or_default(), aqui),
            }))
        }),
    )
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable};
    use std::fs;

    /// Espera a que aparezca el botón y lo pulsa.
    fn pulsar(ventana: &mut Harness<Ventana>, texto: &str) {
        for _ in 0..500 {
            ventana.step();
            if let Some(boton) = ventana.query_by_label(texto) {
                boton.click();
                ventana.step();
                ventana.step();
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("no aparece el botón {texto:?}");
    }

    #[test]
    fn pesos() {
        assert_eq!([0, 999, 1500, 20 << 20, 1288490189].map(peso), ["0 bytes", "999 bytes", "1,5 KB", "20 MB", "1,2 GB"]);
    }

    #[test]
    fn mueve_solo_lo_marcado_al_confirmar_y_deshace() {
        let tmp = tempfile::tempdir().unwrap();
        let (base, aqui) = (tmp.path().join("Prueba"), tmp.path().join("programa"));
        fs::create_dir(&base).unwrap();
        fs::create_dir(&aqui).unwrap();
        for archivo in ["cv.pdf", "b.jpg", "c.mp3"] {
            fs::write(base.join(archivo), archivo).unwrap();
        }
        let hay = |n: usize| assert_eq!(fs::read_dir(&base).unwrap().filter(|e| e.as_ref().unwrap().path().is_file()).count(), n);

        // La carpeta temporal está en AppData, que está protegida: se entra directamente en la vista previa.
        let mut estado = Ventana::nueva(base.clone(), aqui);
        let previa = |v: &mut Ventana| v.vista = v.sitio.vista_previa(organizador::planear(&base, &vec![]).unwrap());
        previa(&mut estado);
        let mut con_estilo = false;
        let mut ventana = Harness::builder().with_size([860.0, 600.0]).build_ui_state(
            move |ui, v: &mut Ventana| {
                // Las letras se cargan en el fotograma siguiente.
                if std::mem::replace(&mut con_estilo, true) { _ = v.pintar(ui) } else { preparar_estilo(ui.ctx()) }
            },
            estado,
        );

        pulsar(&mut ventana, "Cancelar");
        assert!(ventana.query_by_label("Deshacer").is_none());
        assert!(ventana.query_by_label_contains("3 archivos por ordenar").is_some());
        hay(3);

        pulsar(&mut ventana, "Ordenar");
        while ventana.state().tarea.is_some() {
            ventana.step();
        }
        assert!(matches!(&ventana.state().vista, Vista::Inicio { mensaje, .. } if mensaje.contains("protegida")));

        previa(ventana.state_mut());
        pulsar(&mut ventana, "Música y audio"); // desmarcar
        pulsar(&mut ventana, "Mover 2 archivos");
        pulsar(&mut ventana, "Deshacer");
        assert!(ventana.ctx.memory(|m| m.focused()).is_none(), "Enter no debe confirmar por accidente");
        hay(1);
        assert!(base.join("c.mp3").exists() && base.join("Currículums").is_dir());
        pulsar(&mut ventana, "Devolver 2 archivos");
        pulsar(&mut ventana, "Ordenar");
        hay(3);
        assert_eq!(fs::read_dir(&base).unwrap().count(), 3, "no deben quedar carpetas vacías");

        while ventana.state().tarea.is_some() {
            ventana.step();
        }
        pulsar(&mut ventana, "Historial");
        assert!(ventana.query_by_label("2 archivos, deshecha").is_some());
        pulsar(&mut ventana, "Categorías");
        assert!(ventana.query_by_label("Todavía no tienes ninguna.").is_some());
        pulsar(&mut ventana, "Prueba");
        assert!(matches!(ventana.state().vista, Vista::Inicio { .. }));
    }
}
