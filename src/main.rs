#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use baixar_nfse::app::App;
use eframe::egui;

fn main() -> eframe::Result {
    let icone = eframe::icon_data::from_png_bytes(include_bytes!("../icone/notas-de-servico.png"))
        .expect("o ícone do programa é um PNG válido");
    let opcoes = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(icone)
            .with_inner_size([1200.0, 840.0])
            .with_min_inner_size([900.0, 640.0])
            // A barra de título é do programa, com o menu dentro.
            .with_decorations(false),
        ..Default::default()
    };
    eframe::run_native(
        "Notas de serviço",
        opcoes,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}
