//! Uma tela por arquivo. As imagens estão em `docs/telas/`.

mod baixando;
mod baixar;
mod certificados;
mod comparar;
mod configuracao;
mod notas;
mod resultado;
mod sem_novidade;

use eframe::egui::{RichText, Ui};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tela {
    Configuracao,
    Certificados,
    #[default]
    Baixar,
    Baixando,
    Resultado,
    SemNovidade,
    Notas,
    Comparar,
}

pub const MENU: [(&str, Tela); 4] = [
    ("Baixar", Tela::Baixar),
    ("Notas", Tela::Notas),
    ("Certificados", Tela::Certificados),
    ("Ajustes", Tela::Configuracao),
];

impl Tela {
    /// Item do menu que fica marcado enquanto esta tela está aberta.
    pub fn aba(self) -> Tela {
        match self {
            Tela::Baixando | Tela::Resultado | Tela::SemNovidade => Tela::Baixar,
            Tela::Comparar => Tela::Notas,
            outra => outra,
        }
    }
}

pub fn mostrar(tela: Tela, ui: &mut Ui) {
    match tela {
        Tela::Configuracao => configuracao::mostrar(ui),
        Tela::Certificados => certificados::mostrar(ui),
        Tela::Baixar => baixar::mostrar(ui),
        Tela::Baixando => baixando::mostrar(ui),
        Tela::Resultado => resultado::mostrar(ui),
        Tela::SemNovidade => sem_novidade::mostrar(ui),
        Tela::Notas => notas::mostrar(ui),
        Tela::Comparar => comparar::mostrar(ui),
    }
}

/// Provisório: sai quando as telas forem feitas, na etapa 4.
fn a_fazer(ui: &mut Ui, titulo: &str) {
    ui.label(RichText::new(titulo).size(26.0));
    ui.label("Tela ainda não implementada.");
}
