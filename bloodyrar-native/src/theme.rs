use egui::{Color32, CornerRadius, Pos2, Rect, Stroke, StrokeKind, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BloodySkin {
    Dracula,
    Obsidian,
    Parchment,
}

impl BloodySkin {
    pub fn label(self) -> &'static str {
        match self {
            Self::Dracula => "Dracula",
            Self::Obsidian => "Obsidienne",
            Self::Parchment => "Parchemin",
        }
    }

    pub fn palette(self) -> SkinPalette {
        match self {
            Self::Dracula => SkinPalette {
                bg: Color32::from_rgb(11, 9, 12),
                surface: Color32::from_rgb(18, 14, 20),
                surface_alt: Color32::from_rgb(26, 20, 29),
                border: Color32::from_rgb(56, 36, 48),
                text: Color32::from_rgb(245, 238, 240),
                text_muted: Color32::from_rgb(168, 152, 160),
                primary: Color32::from_rgb(200, 36, 60),
                primary_hover: Color32::from_rgb(225, 48, 76),
                primary_deep: Color32::from_rgb(122, 18, 36),
                accent_soft: Color32::from_rgb(66, 20, 30),
                success: Color32::from_rgb(74, 222, 128),
                warning: Color32::from_rgb(251, 191, 36),
                danger: Color32::from_rgb(248, 113, 113),
                dark: true,
            },
            Self::Obsidian => SkinPalette {
                bg: Color32::from_rgb(8, 8, 10),
                surface: Color32::from_rgb(15, 15, 18),
                surface_alt: Color32::from_rgb(23, 23, 28),
                border: Color32::from_rgb(46, 46, 56),
                text: Color32::from_rgb(238, 238, 242),
                text_muted: Color32::from_rgb(150, 150, 164),
                primary: Color32::from_rgb(165, 34, 54),
                primary_hover: Color32::from_rgb(196, 45, 68),
                primary_deep: Color32::from_rgb(94, 22, 34),
                accent_soft: Color32::from_rgb(48, 20, 26),
                success: Color32::from_rgb(74, 222, 128),
                warning: Color32::from_rgb(251, 191, 36),
                danger: Color32::from_rgb(248, 113, 113),
                dark: true,
            },
            Self::Parchment => SkinPalette {
                bg: Color32::from_rgb(244, 238, 231),
                surface: Color32::from_rgb(236, 228, 219),
                surface_alt: Color32::from_rgb(226, 216, 206),
                border: Color32::from_rgb(196, 178, 166),
                text: Color32::from_rgb(32, 20, 24),
                text_muted: Color32::from_rgb(102, 82, 88),
                primary: Color32::from_rgb(156, 24, 44),
                primary_hover: Color32::from_rgb(184, 32, 56),
                primary_deep: Color32::from_rgb(108, 14, 28),
                accent_soft: Color32::from_rgb(238, 208, 212),
                success: Color32::from_rgb(22, 134, 68),
                warning: Color32::from_rgb(180, 112, 12),
                danger: Color32::from_rgb(190, 28, 42),
                dark: false,
            },
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SkinPalette {
    pub bg: Color32,
    pub surface: Color32,
    pub surface_alt: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text_muted: Color32,
    pub primary: Color32,
    pub primary_hover: Color32,
    pub primary_deep: Color32,
    pub accent_soft: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub dark: bool,
}

pub fn apply_skin(ctx: &egui::Context, skin: BloodySkin) {
    let p = skin.palette();
    let mut visuals = if p.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    visuals.panel_fill = p.bg;
    visuals.window_fill = p.surface;
    visuals.extreme_bg_color = p.bg;
    visuals.faint_bg_color = p.surface_alt;
    visuals.override_text_color = Some(p.text);
    visuals.window_stroke = Stroke::new(1.0, p.border);
    visuals.window_corner_radius = CornerRadius::same(10);

    visuals.selection.bg_fill = p.primary;
    visuals.selection.stroke = Stroke::new(1.0, Color32::WHITE);

    visuals.widgets.noninteractive.bg_fill = p.surface;
    visuals.widgets.noninteractive.weak_bg_fill = p.surface;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);

    visuals.widgets.inactive.bg_fill = p.surface_alt;
    visuals.widgets.inactive.weak_bg_fill = p.surface_alt;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

    visuals.widgets.hovered.bg_fill = p.accent_soft;
    visuals.widgets.hovered.weak_bg_fill = p.accent_soft;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, p.primary);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.2, p.text);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

    visuals.widgets.open = visuals.widgets.hovered;
    visuals.widgets.active.bg_fill = p.primary;
    visuals.widgets.active.weak_bg_fill = p.primary;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, p.primary_hover);
    visuals.widgets.active.fg_stroke = Stroke::new(1.2, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);

    // En thème clair, le texte sombre doit rester lisible sur la sélection, et egui peint
    // les titres en gras avec `active.fg_stroke` : du blanc les rendrait invisibles.
    if !p.dark {
        visuals.selection.bg_fill = p.accent_soft;
        visuals.selection.stroke = Stroke::new(1.0, p.primary);
        visuals.widgets.active.bg_fill = p.accent_soft;
        visuals.widgets.active.weak_bg_fill = p.accent_soft;
        visuals.widgets.active.fg_stroke = Stroke::new(1.2, p.text);
    }

    ctx.set_visuals(visuals);
}

/// GPU-painted crimson lacquer fluid progress bar rendered directly via egui::Painter.
pub fn paint_crimson_liquid_bar(
    ui: &mut egui::Ui,
    progress: f32,
    time_secs: f64,
    skin: BloodySkin,
    label: &str,
) {
    let p = skin.palette();
    let clamped = progress.clamp(0.0, 1.0);
    let desired = Vec2::new(ui.available_width().max(180.0), 26.0);
    let (rect, _resp) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let painter = ui.painter_at(rect);

    // Track background
    painter.rect_filled(rect, CornerRadius::same(8), p.surface_alt);

    let fill_w = rect.width() * clamped;
    if fill_w > 1.5 {
        let fill_rect = Rect::from_min_size(rect.min, Vec2::new(fill_w, rect.height()));
        painter.rect_filled(fill_rect, CornerRadius::same(7), p.primary_deep);

        // Animated viscous crimson wave. Un maillage et non un « polygone convexe » (la vague ne
        // l'est pas), avec le bas arrondi comme le cadre.
        let fill_painter = painter.with_clip_rect(fill_rect);
        let steps = 28usize;
        let wave_amp = if clamped > 0.02 && clamped < 0.995 { 2.8 } else { 0.8 };
        let radius = 7.0_f32.min(fill_w / 2.0);
        let corner = (0..=7).map(|i| radius * i as f32 / 7.0);
        let mut offsets: Vec<f32> = (0..=steps)
            .map(|i| fill_w * i as f32 / steps as f32)
            .chain(corner.clone())
            .chain(corner.map(|d| fill_w - d))
            .collect();
        offsets.sort_by(f32::total_cmp);

        let mut mesh = egui::Mesh::default();
        for (i, dx) in offsets.into_iter().enumerate() {
            let phase = (time_secs as f32) * 3.8 + (dx / fill_w) * 9.0;
            let y_base = fill_rect.top() + fill_rect.height() * 0.28;
            let y = y_base + phase.sin() * wave_amp + (phase * 1.7).cos() * (wave_amp * 0.4);
            let inset = (radius - dx.min(fill_w - dx)).max(0.0);
            let lift = radius - (radius * radius - inset * inset).max(0.0).sqrt();
            let x = fill_rect.left() + dx;
            mesh.colored_vertex(Pos2::new(x, y), p.primary);
            mesh.colored_vertex(Pos2::new(x, fill_rect.bottom() - lift), p.primary);
            if i > 0 {
                let n = (i * 2) as u32;
                mesh.add_triangle(n - 2, n - 1, n);
                mesh.add_triangle(n - 1, n + 1, n);
            }
        }
        fill_painter.add(mesh);

        // Top specular lacquer highlight sheen
        let sheen_x = fill_rect.left()
            + (((time_secs as f32 * 0.55).fract()) * (fill_rect.width() + 90.0))
            - 45.0;
        let sheen_rect = Rect::from_min_size(
            Pos2::new(sheen_x, fill_rect.top() + 2.0),
            Vec2::new(42.0, fill_rect.height() * 0.35),
        );
        fill_painter.rect_filled(
            sheen_rect,
            CornerRadius::same(4),
            Color32::from_rgba_unmultiplied(255, 195, 205, 55),
        );
    }

    painter.rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );

    let text_color = if clamped > 0.45 || p.dark {
        Color32::WHITE
    } else {
        p.text
    };
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(12.5),
        text_color,
    );
}
