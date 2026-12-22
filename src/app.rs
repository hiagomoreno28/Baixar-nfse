//! Janela principal: menu e troca de telas.

use eframe::egui;

use crate::telas::{self, Tela};
use crate::tema::Aparencia;

#[derive(Default)]
pub struct App {
    tela: Tela,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        // Na etapa 4, vem de `Config::carregar`.
        Aparencia::default().aplicar(&cc.egui_ctx);
        Self::default()
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.horizontal(|ui| {
                for (rotulo, destino) in telas::MENU {
                    let ativa = self.tela.aba() == destino;
                    if ui.selectable_label(ativa, rotulo).clicked() {
                        self.tela = destino;
                    }
                }
            });
            ui.add_space(24.0);
            telas::mostrar(self.tela, ui);
        });
    }
}
