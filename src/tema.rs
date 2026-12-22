//! Cores e letras das telas.

use std::sync::Arc;

use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId, Stroke};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Aparencia {
    #[default]
    Escuro,
    Claro,
}

#[derive(Debug, Clone, Copy)]
pub struct Cores {
    pub fundo: Color32,
    pub cartao: Color32,
    pub elevado: Color32,
    /// Campos e a parte de trás dos botões de escolha.
    pub campo: Color32,
    pub borda: Color32,
    pub texto: Color32,
    pub texto_secundario: Color32,
    pub destaque: Color32,
    pub texto_no_destaque: Color32,
    pub erro: Color32,
}

impl Aparencia {
    pub fn cores(self) -> Cores {
        let c = Color32::from_rgb;
        match self {
            Aparencia::Escuro => Cores {
                fundo: c(0x14, 0x14, 0x15),
                cartao: c(0x19, 0x19, 0x1b),
                elevado: c(0x23, 0x23, 0x25),
                campo: c(0x12, 0x12, 0x13),
                borda: c(0x2b, 0x2b, 0x2e),
                texto: c(0xed, 0xed, 0xed),
                texto_secundario: c(0xa1, 0xa1, 0xa6),
                destaque: c(0x5e, 0xc4, 0xa6),
                texto_no_destaque: c(0x0f, 0x2a, 0x22),
                erro: c(0xe5, 0x48, 0x4d),
            },
            Aparencia::Claro => Cores {
                fundo: c(0xf6, 0xf6, 0xf4),
                cartao: c(0xff, 0xff, 0xff),
                elevado: c(0xef, 0xef, 0xec),
                campo: c(0xfa, 0xfa, 0xf8),
                borda: c(0xdd, 0xdd, 0xd9),
                texto: c(0x17, 0x17, 0x17),
                texto_secundario: c(0x52, 0x52, 0x52),
                destaque: c(0x1f, 0x7a, 0x63),
                texto_no_destaque: c(0xff, 0xff, 0xff),
                erro: c(0xc9, 0x2a, 0x2f),
            },
        }
    }

    pub fn aplicar(self, ctx: &egui::Context) {
        let cores = self.cores();
        let (tema, mut visual) = match self {
            Aparencia::Escuro => (egui::Theme::Dark, egui::Visuals::dark()),
            Aparencia::Claro => (egui::Theme::Light, egui::Visuals::light()),
        };
        visual.panel_fill = cores.fundo;
        visual.window_fill = cores.cartao;
        visual.window_stroke = Stroke::new(1.0, cores.borda);
        visual.override_text_color = Some(cores.texto);
        visual.extreme_bg_color = cores.campo;
        visual.selection.bg_fill = cores.destaque.gamma_multiply(0.35);
        visual.selection.stroke.color = cores.texto;
        // Contorno dos campos de texto.
        visual.widgets.inactive.bg_stroke = Stroke::new(1.0, cores.borda);
        visual.widgets.hovered.bg_stroke = Stroke::new(1.0, cores.texto_secundario);
        visual.widgets.inactive.corner_radius = 11.into();
        visual.widgets.hovered.corner_radius = 11.into();
        visual.widgets.active.corner_radius = 11.into();
        ctx.set_theme(tema);
        ctx.set_visuals_of(tema, visual);
    }
}

/// Cores da aparência em uso.
pub fn cores(ui: &egui::Ui) -> Cores {
    if ui.visuals().dark_mode {
        Aparencia::Escuro.cores()
    } else {
        Aparencia::Claro.cores()
    }
}

const MEDIA: &str = "Geist Medium";

pub fn normal(tamanho: f32) -> FontId {
    FontId::proportional(tamanho)
}

/// Títulos, botões e nomes.
pub fn media(tamanho: f32) -> FontId {
    FontId::new(tamanho, FontFamily::Name(MEDIA.into()))
}

/// Valores, datas e CNPJ nas tabelas.
pub fn mono(tamanho: f32) -> FontId {
    FontId::monospace(tamanho)
}

/// Letras Geist, com licença em `fontes/OFL-Geist.txt`. As do egui ficam de reserva, para
/// um nome com caractere que a Geist não tem.
pub fn instalar_letras(ctx: &egui::Context) {
    let mut fontes = FontDefinitions::default();
    let reserva = fontes
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let arquivos: [(&str, &'static [u8], FontFamily); 3] = [
        (
            "Geist",
            include_bytes!("fontes/Geist-Regular.ttf"),
            FontFamily::Proportional,
        ),
        (
            MEDIA,
            include_bytes!("fontes/Geist-Medium.ttf"),
            FontFamily::Name(MEDIA.into()),
        ),
        (
            "Geist Mono",
            include_bytes!("fontes/GeistMono-Medium.ttf"),
            FontFamily::Monospace,
        ),
    ];
    for (nome, conteudo, familia) in arquivos {
        fontes
            .font_data
            .insert(nome.into(), Arc::new(FontData::from_static(conteudo)));
        let lista = fontes
            .families
            .entry(familia)
            .or_insert_with(|| reserva.clone());
        lista.insert(0, nome.into());
    }
    ctx.set_fonts(fontes);
}
