//! Hora em que o Portal libera nova consulta. Imagem: `08-nenhuma-nota-nova.png`.

use eframe::egui::Ui;

pub fn mostrar(ui: &mut Ui) {
    super::a_fazer(ui, "Nenhuma nota nova");
}
