//! Abre o programa com empresas fictícias, sem certificado nem Portal:
//! `cargo run --example demonstracao`.
//!
//! Com `FILIAL=1`, a consulta traz também notas de uma filial.
//!
//! Com `TELAS=pasta`, percorre as telas, grava uma imagem de cada e fecha.

#[path = "../tests/ficticio/mod.rs"]
mod ficticio;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use baixar_nfse::app::App;
use eframe::egui::{
    self, Event, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2, ViewportCommand, pos2,
};
use ficticio::Ficticio;

enum Passo {
    Clicar(Pos2),
    Digitar(&'static str),
    Teclar(Key),
    Rolar(f32),
    Esperar(u64),
    Foto(&'static str),
}

/// Posições na janela de 1200 por 840.
fn roteiro() -> Vec<Passo> {
    use Passo::*;
    let (baixar, notas) = (pos2(465.0, 44.0), pos2(565.0, 44.0));
    let (certificados, ajustes) = (pos2(690.0, 44.0), pos2(815.0, 44.0));
    vec![
        Esperar(400),
        Foto("01-inicio"),
        Clicar(pos2(1040.0, 217.0)),
        Esperar(300),
        Foto("01-configuracao"),
        Clicar(pos2(1060.0, 767.0)),
        Clicar(certificados),
        Esperar(300),
        Foto("02-certificados"),
        Clicar(pos2(1065.0, 127.0)),
        Esperar(200),
        Clicar(pos2(778.0, 371.0)),
        Esperar(300),
        Digitar(ficticio::SENHA),
        Foto("03-importar-senha"),
        Clicar(pos2(781.0, 549.0)),
        Esperar(300),
        Foto("03-importar-certificado"),
        Clicar(pos2(781.0, 588.0)),
        Esperar(300),
        Clicar(baixar),
        Foto("04-sem-empresa"),
        Clicar(pos2(1050.0, 217.0)),
        Esperar(300),
        Foto("05-escolher-empresa"),
        Clicar(pos2(500.0, 398.0)),
        Esperar(300),
        Foto("04-baixar-notas"),
        Clicar(pos2(880.0, 217.0)),
        Esperar(300),
        Foto("11-antes-de-procurar"),
        Teclar(Key::Escape),
        Esperar(300),
        Clicar(pos2(1030.0, 527.0)),
        Esperar(300),
        Foto("12-quantas-filiais"),
        Digitar("1"),
        Teclar(Key::Enter),
        Esperar(300),
        Foto("06-conectando"),
        Esperar(2600),
        Foto("06-baixando"),
        Esperar(14000),
        Foto("07-resultado"),
        Clicar(notas),
        Esperar(1500),
        Foto("09-notas-baixadas"),
        Clicar(pos2(300.0, 196.0)),
        Esperar(300),
        Foto("13-escolher-baixada"),
        Teclar(Key::Escape),
        Esperar(300),
        Clicar(pos2(700.0, 196.0)),
        Esperar(300),
        Foto("13-filiais-baixadas"),
        Teclar(Key::Escape),
        Esperar(300),
        Clicar(pos2(1040.0, 256.0)),
        Esperar(1500),
        Foto("09-marcada"),
        Clicar(pos2(1020.0, 127.0)),
        Esperar(200),
        Foto("10-sem-relatorio"),
        Clicar(pos2(1040.0, 217.0)),
        Esperar(300),
        Foto("10-comparar-com-dominio"),
        Clicar(baixar),
        Esperar(200),
        Rolar(-2000.0),
        Esperar(300),
        Foto("07-fim-da-lista"),
        Rolar(2000.0),
        Esperar(400),
        Clicar(pos2(835.0, 127.0)),
        Esperar(300),
        Clicar(pos2(500.0, 398.0)),
        Esperar(400),
        Foto("04-com-ultimos"),
        Clicar(pos2(880.0, 217.0)),
        Esperar(300),
        Foto("11-filiais"),
        Teclar(Key::Escape),
        Esperar(300),
        Clicar(pos2(1030.0, 527.0)),
        Esperar(1500),
        Foto("08-nenhuma-nota-nova"),
        Clicar(ajustes),
        Esperar(300),
        Clicar(pos2(720.0, 667.0)),
        Foto("01-claro"),
        Clicar(notas),
        Esperar(1500),
        Foto("09-claro"),
    ]
}

struct Demonstracao {
    app: App,
    passos: std::vec::IntoIter<Passo>,
    pasta: Option<PathBuf>,
    espera: Instant,
    fotografando: Arc<AtomicBool>,
}

impl eframe::App for Demonstracao {
    fn raw_input_hook(&mut self, ctx: &egui::Context, entrada: &mut egui::RawInput) {
        let Some(pasta) = self.pasta.clone() else {
            return;
        };
        if Instant::now() < self.espera || self.fotografando.load(Ordering::Relaxed) {
            return;
        }
        self.espera = Instant::now() + Duration::from_millis(120);
        match self.passos.next() {
            Some(Passo::Clicar(onde)) => {
                entrada.events.push(Event::PointerMoved(onde));
                for pressed in [true, false] {
                    entrada.events.push(Event::PointerButton {
                        pos: onde,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    });
                }
            }
            Some(Passo::Digitar(texto)) => entrada.events.push(Event::Text(texto.into())),
            Some(Passo::Teclar(key)) => {
                for pressed in [true, false] {
                    entrada.events.push(Event::Key {
                        key,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers: Modifiers::NONE,
                    });
                }
            }
            Some(Passo::Rolar(quanto)) => {
                entrada.events.push(Event::PointerMoved(pos2(600.0, 500.0)));
                entrada.events.push(Event::MouseWheel {
                    unit: MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, quanto),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                    modifiers: Modifiers::NONE,
                });
            }
            Some(Passo::Esperar(tempo)) => {
                self.espera = Instant::now() + Duration::from_millis(tempo);
            }
            Some(Passo::Foto(nome)) => {
                self.fotografando.store(true, Ordering::Relaxed);
                let pronta = self.fotografando.clone();
                let guardar = egui::ScreenshotCallback::new(move |imagem| {
                    gravar(&pasta.join(format!("{nome}.ppm")), &imagem);
                    pronta.store(false, Ordering::Relaxed);
                });
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(guardar));
            }
            None => ctx.send_viewport_cmd(ViewportCommand::Close),
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        self.app.desenhar(ui);
        if self.pasta.is_some() {
            ui.ctx().request_repaint();
        }
    }
}

/// PPM: imagem sem compressão, que dispensa outra biblioteca.
fn gravar(arquivo: &std::path::Path, imagem: &egui::ColorImage) {
    let [largura, altura] = imagem.resolution();
    let mut conteudo = format!("P6 {largura} {altura} 255\n").into_bytes();
    conteudo.extend(imagem.pixels().iter().flat_map(|p| [p.r(), p.g(), p.b()]));
    std::fs::write(arquivo, conteudo).unwrap();
}

fn main() -> eframe::Result {
    let base = std::env::temp_dir().join("baixar-nfse-demonstracao");
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let mut servicos = Ficticio::em(&base);
    servicos.demora = Duration::from_millis(900);
    servicos.quantas = 38;
    servicos.tem_filial = true;
    servicos.da_filial = std::env::var_os("FILIAL").map_or(0, |_| 9);
    let opcoes = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1200.0, 840.0])
            .with_min_inner_size([900.0, 640.0])
            .with_decorations(false),
        ..Default::default()
    };
    eframe::run_native(
        "Notas de serviço",
        opcoes,
        Box::new(move |cc| {
            Ok(Box::new(Demonstracao {
                app: App::com(&cc.egui_ctx, Arc::new(servicos)),
                passos: roteiro().into_iter(),
                pasta: std::env::var_os("TELAS").map(PathBuf::from),
                espera: Instant::now(),
                fotografando: Arc::default(),
            }))
        }),
    )
}
