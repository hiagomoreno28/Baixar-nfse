//! Cores das telas. Falta incluir as letras Geist e Geist Mono (etapa 4).

use eframe::egui::{self, Color32};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Aparencia {
    #[default]
    Escuro,
    Claro,
}

pub struct Cores {
    pub fundo: Color32,
    pub cartao: Color32,
    pub elevado: Color32,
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
                texto: c(0x17, 0x17, 0x17),
                texto_secundario: c(0x52, 0x52, 0x52),
                destaque: c(0x1f, 0x7a, 0x63),
                texto_no_destaque: c(0xff, 0xff, 0xff),
                erro: c(0xe5, 0x48, 0x4d),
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
        visual.override_text_color = Some(cores.texto);
        visual.selection.bg_fill = cores.elevado;
        visual.selection.stroke.color = cores.texto;
        ctx.set_theme(tema);
        ctx.set_visuals_of(tema, visual);
    }
}
