//! Colores, fondo de fibra de carbono y botones metálicos.

use eframe::egui::{
    Align2, Color32, ColorImage, CursorIcon, FontFamily, FontId, Mesh, Painter, Pos2, Rect, Response, Role, Sense, Stroke,
    StrokeKind, TextureHandle, TextureOptions, Ui, Vec2, WidgetInfo, pos2, vec2,
};
use std::f32::consts::{PI, TAU};

const fn c(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// Placas sobre la fibra: casi opacas, para que el texto se lea y el tejido solo se intuya.
pub const PANEL: Color32 = Color32::from_rgba_premultiplied(20, 22, 26, 236);
pub const LINEA: Color32 = c(0x3A3F47);
pub const TEXTO: Color32 = c(0xEEF0F3);
pub const SUAVE: Color32 = c(0xA9B0BA);
pub const BARRA: Color32 = c(0x545A64);
pub const REFLEJO: Color32 = c(0x7FA8E0);
const AZUL: [Color32; 2] = [c(0x16335F), c(0x4B78B8)];
const BISEL: [Color32; 2] = [c(0xA9B4C4), c(0x2F3743)];
const ACERO: [Color32; 3] = [c(0x4A4F58), c(0x30343A), c(0x5F6670)];
const SOMBRA: f32 = 0.75;

pub fn fuerte(tamaño: f32) -> FontId {
    FontId::new(tamaño, FontFamily::Name("fuerte".into()))
}

pub fn iconos(tamaño: f32) -> FontId {
    FontId::new(tamaño, FontFamily::Name("iconos".into()))
}

/// Sarga 2x2, el tejido clásico de la fibra de carbono: cada mechón pasa sobre dos y bajo dos.
pub fn tejer_fibra(ui: &Ui) -> TextureHandle {
    const MECHON: usize = 8;
    const LADO: usize = MECHON * 4;
    let mut pixeles = Vec::with_capacity(LADO * LADO);
    for y in 0..LADO {
        for x in 0..LADO {
            let paso = (x / MECHON + y / MECHON) % 4;
            let dentro = |n: usize| ((n % MECHON) as f32 + 0.5) / MECHON as f32;
            let (ancho, largo, base, brillo) =
                if paso < 2 { (dentro(x), dentro(y), 11.0, 25.0) } else { (dentro(y), dentro(x), 8.0, 15.0) };
            let curva = (PI * ancho).sin().sqrt() * (0.45 + 0.55 * (PI * ((paso % 2) as f32 + largo) / 2.0).sin());
            let luz = base + brillo * curva;
            pixeles.push(Color32::from_rgb(luz as u8, (luz * 1.04) as u8, (luz * 1.14) as u8));
        }
    }
    ui.ctx().load_texture("fibra", ColorImage::new([LADO, LADO], pixeles), TextureOptions::LINEAR_REPEAT)
}

/// Cubre la zona con la fibra, a un punto de textura por píxel para que no se vea borrosa.
pub fn fondo(ui: &Ui, fibra: &TextureHandle) {
    let zona = ui.max_rect();
    let repeticiones = zona.size() * ui.ctx().pixels_per_point() / fibra.resolution_vec2();
    ui.painter().image(fibra.id(), zona, Rect::from_min_size(Pos2::ZERO, repeticiones), Color32::WHITE);
}

/// Luz suave detrás del botón central.
pub fn halo(painter: &Painter, centro: Pos2) {
    anillos(painter, centro, &[(0.0, &|_| Color32::from_white_alpha(22)), (300.0, &|_| Color32::TRANSPARENT)]);
}

#[derive(Clone, Copy, PartialEq)]
enum Estado {
    Normal,
    Vivo,
    Pulsado,
    Foco,
}

/// Reserva el sitio de un botón y dice en qué estado está.
fn reservar(ui: &mut Ui, texto: &str, tamaño: Vec2, activo: bool) -> (Rect, Response, Estado) {
    let (rect, r) = ui.allocate_exact_size(tamaño, if activo { Sense::click() } else { Sense::hover() });
    r.widget_info(|| WidgetInfo::labeled(Role::Button, activo, texto));
    let estado = if r.is_pointer_button_down_on() {
        Estado::Pulsado
    } else if r.has_focus() {
        Estado::Foco
    } else if activo && r.hovered() {
        Estado::Vivo
    } else {
        Estado::Normal
    };
    let r = if activo { r.on_hover_cursor(CursorIcon::PointingHand) } else { r };
    (rect, r, estado)
}

/// Anillos concéntricos que funden su color con el del siguiente. Cada uno: (radio, color según el ángulo).
fn anillos(painter: &Painter, centro: Pos2, capas: &[(f32, &dyn Fn(f32) -> Color32)]) {
    const PASOS: u32 = 180;
    let mut malla = Mesh::default();
    for (radio, color) in capas {
        for paso in 0..PASOS {
            let angulo = paso as f32 / PASOS as f32 * TAU;
            malla.colored_vertex(centro + *radio * Vec2::angled(angulo), color(angulo));
        }
    }
    for capa in 1..capas.len() as u32 {
        for paso in 0..PASOS {
            let (dentro, fuera, sig) = ((capa - 1) * PASOS, capa * PASOS, (paso + 1) % PASOS);
            malla.add_triangle(dentro + paso, fuera + paso, fuera + sig);
            malla.add_triangle(dentro + paso, fuera + sig, dentro + sig);
        }
    }
    painter.add(malla);
}

/// El botón central: metal torneado con bisel de acero, reflejos que giran alrededor del centro y sombra.
pub fn disco(ui: &mut Ui, texto: &str, activo: bool) -> bool {
    let (rect, r, estado) = reservar(ui, texto, Vec2::splat(216.0), activo);
    let painter = ui.painter();
    {
        let centro = rect.center();
        let tono = |color: Color32| match estado {
            Estado::Vivo => color.lerp_to_gamma(Color32::WHITE, 0.07),
            Estado::Pulsado => color.lerp_to_gamma(Color32::BLACK, 0.25),
            _ => color,
        };
        let [oscuro, claro] = AZUL.map(tono);
        // Al pulsar, la luz del bisel se invierte y parece hundirse.
        let [luz, penumbra] = if estado == Estado::Pulsado { [BISEL[1], BISEL[0]] } else { BISEL };

        let nada = |_: f32| Color32::TRANSPARENT;
        let sombra = |_: f32| Color32::BLACK.gamma_multiply(SOMBRA);
        let caida = if estado == Estado::Pulsado { 3.0 } else { 6.0 };
        anillos(painter, centro + vec2(0.0, caida), &[(76.0, &sombra), (101.0, &nada)]);
        if estado == Estado::Foco {
            painter.circle_stroke(centro, 91.0, Stroke::new(2.5, TEXTO));
        }

        let cara = |a: f32| {
            let reflejo = |grados: f32, dureza: i32| (a - grados.to_radians()).cos().abs().powi(dureza);
            oscuro.lerp_to_gamma(claro, (reflejo(55.0, 5) + 0.45 * reflejo(140.0, 9)).min(1.0))
        };
        // El centro se oscurece para que el texto se lea bien.
        let nucleo = |_: f32| oscuro.lerp_to_gamma(claro, 0.05);
        let canto = |a: f32| penumbra.lerp_to_gamma(luz, (a.sin() + 1.0) / 2.0);
        let bisel = |a: f32| luz.lerp_to_gamma(penumbra, (a.sin() + 1.0) / 2.0);
        anillos(
            painter,
            centro,
            &[
                (0.0, &nucleo), (66.0, &cara), (78.6, &cara), (79.4, &canto), (80.6, &canto), (81.4, &bisel), (86.6, &bisel),
                (87.4, &nada),
            ],
        );
        for radio in (10..79).step_by(2) {
            let color = if radio % 4 == 0 { Color32::BLACK } else { Color32::WHITE };
            let radio = radio as f32;
            painter.circle_stroke(centro, radio, Stroke::new(0.8, color.gamma_multiply(0.07 * (radio / 66.0).min(1.0))));
        }
    }
    painter.text(rect.center(), Align2::CENTER_CENTER, texto, fuerte(21.0), Color32::WHITE);
    r.clicked()
}

/// Rectángulo de esquinas suaves con degradado vertical.
fn chapa(painter: &Painter, rect: Rect, arriba: Color32, abajo: Color32) {
    // egui no rellena con degradado: se hace un abanico de triángulos con un color por vértice.
    let mut malla = Mesh::default();
    let vertice = |malla: &mut Mesh, p: Pos2| malla.colored_vertex(p, arriba.lerp_to_gamma(abajo, (p.y - rect.top()) / rect.height()));
    vertice(&mut malla, rect.center());
    let interior = rect.shrink(RADIO);
    let esquinas = [interior.right_bottom(), interior.left_bottom(), interior.left_top(), interior.right_top()];
    const PASOS: u32 = 8;
    for (i, esquina) in esquinas.into_iter().enumerate() {
        for paso in 0..=PASOS {
            vertice(&mut malla, esquina + RADIO * Vec2::angled((i as f32 + paso as f32 / PASOS as f32) * TAU / 4.0));
        }
    }
    let total = 4 * (PASOS + 1);
    for i in 0..total {
        malla.add_triangle(0, 1 + i, 1 + (i + 1) % total);
    }
    painter.add(malla);
}

const RADIO: f32 = 6.0;

/// Botón rectangular: azul si es el principal, acero si no.
pub fn placa(ui: &mut Ui, texto: &str, ancho: f32, principal: bool, activo: bool) -> bool {
    let (rect, r, estado) = reservar(ui, texto, vec2(ancho, 34.0), activo);
    let painter = ui.painter();
    let [mut arriba, mut abajo, mut borde] = if principal && activo {
        let [oscuro, claro] = AZUL;
        [oscuro.lerp_to_gamma(claro, 0.8), oscuro, oscuro.lerp_to_gamma(Color32::BLACK, 0.35)]
    } else {
        ACERO
    };
    match estado {
        Estado::Vivo => [arriba, abajo] = [arriba, abajo].map(|x| x.lerp_to_gamma(Color32::WHITE, 0.1)),
        Estado::Pulsado => (arriba, abajo) = (abajo, arriba.lerp_to_gamma(abajo, 0.6)),
        Estado::Foco => borde = TEXTO,
        Estado::Normal => {}
    }
    painter.rect_filled(rect.translate(vec2(0.0, 1.5)).expand(0.5), RADIO + 1.0, Color32::BLACK.gamma_multiply(SOMBRA * 0.35));
    chapa(painter, rect, arriba, abajo);
    if estado != Estado::Pulsado {
        let brillo = if principal { 0.35 } else { 0.12 };
        painter.hline(rect.x_range().shrink(RADIO), rect.top() + 1.5, Stroke::new(1.0, Color32::WHITE.gamma_multiply(brillo)));
    }
    let grosor = if estado == Estado::Foco { 2.0 } else { 1.0 };
    painter.rect_stroke(rect, RADIO, Stroke::new(grosor, borde), StrokeKind::Middle);
    let color = if activo { TEXTO } else { SUAVE };
    painter.text(rect.center(), Align2::CENTER_CENTER, texto, fuerte(13.5), color);
    r.clicked()
}

/// Elemento del menú lateral. El elegido es una chapa de acero.
pub fn elemento(ui: &mut Ui, icono: char, texto: &str, elegido: bool, activo: bool) -> bool {
    let (rect, r, estado) = reservar(ui, texto, vec2(ui.available_width(), 38.0), activo);
    let painter = ui.painter();
    if elegido {
        chapa(painter, rect, ACERO[0], ACERO[1]);
        painter.rect_stroke(rect, RADIO, Stroke::new(1.0, ACERO[2]), StrokeKind::Middle);
    } else if matches!(estado, Estado::Vivo | Estado::Pulsado) {
        painter.rect_filled(rect, RADIO, Color32::from_white_alpha(if estado == Estado::Vivo { 14 } else { 6 }));
    }
    if estado == Estado::Foco {
        painter.rect_stroke(rect, RADIO, Stroke::new(2.0, TEXTO), StrokeKind::Middle);
    }
    let (tinta, dibujo) = if elegido { (TEXTO, REFLEJO) } else { (SUAVE, SUAVE) };
    painter.text(pos2(rect.left() + 24.0, rect.center().y), Align2::CENTER_CENTER, icono, iconos(16.0), dibujo);
    let hueco = Rect::from_min_max(pos2(rect.left() + 46.0, rect.top()), rect.max - vec2(8.0, 0.0));
    painter.with_clip_rect(hueco).text(hueco.left_center(), Align2::LEFT_CENTER, texto, fuerte(13.5), tinta);
    r.clicked()
}
