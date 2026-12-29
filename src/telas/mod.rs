//! Uma tela por arquivo. As imagens estão em `docs/telas/`.

pub(crate) mod baixadas;
mod baixando;
mod baixar;
pub(crate) mod certificados;
mod comparar;
pub(crate) mod configuracao;
pub(crate) mod escolher;
pub(crate) mod filiais;
pub(crate) mod notas;
mod pecas;
mod resultado;
mod sem_novidade;

use eframe::egui::{
    self, CentralPanel, CursorIcon, Frame, Margin, Rect, ResizeDirection, Role, ScrollArea, Sense,
    Stroke, StrokeKind, Ui, UiBuilder, Vec2, ViewportCommand, pos2, vec2,
};

use crate::app::App;
use crate::tema::{cores, media};
use pecas::{Icone, clicavel, descrever, faixa, foco, icone};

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

const MENU: [(&str, Icone, Tela); 4] = [
    ("Baixar", Icone::Baixar, Tela::Baixar),
    ("Notas", Icone::Documento, Tela::Notas),
    ("Certificados", Icone::Chave, Tela::Certificados),
    ("Ajustes", Icone::Ajustes, Tela::Configuracao),
];

const ALTURA_DO_TOPO: f32 = 88.0;
const MARGEM: i8 = 60;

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

/// A janela inteira: barra de título com o menu e a tela aberta.
pub fn janela(app: &mut App, ui: &mut Ui) {
    let fundo = cores(ui).fundo;
    CentralPanel::default()
        .frame(Frame::new().fill(fundo))
        .show(ui, |ui| {
            let tudo = ui.max_rect();
            let topo = Rect::from_min_size(tudo.min, vec2(tudo.width(), ALTURA_DO_TOPO));
            // A importação e a escolha ficam por cima de tudo e não deixam usar o resto.
            let livre = app.importacao.is_none()
                && app.escolha.is_none()
                && app.filiais.is_none()
                && app.pergunta.is_none()
                && app.escolha_baixada.is_none();
            let mut do_topo = ui.new_child(UiBuilder::new().id_salt("topo").max_rect(topo));
            barra(app, &mut do_topo, topo, livre);

            let corpo = Rect::from_min_max(pos2(tudo.min.x, topo.max.y), tudo.max);
            let mut do_corpo = ui.new_child(UiBuilder::new().id_salt("corpo").max_rect(corpo));
            do_corpo.add_enabled_ui(livre, |ui| pagina(app, ui));

            certificados::importar(app, ui);
            escolher::mostrar(app, ui);
            filiais::mostrar(app, ui);
            filiais::perguntar(app, ui);
            baixadas::mostrar(app, ui);
            bordas(ui, tudo);
        });
}

fn pagina(app: &mut App, ui: &mut Ui) {
    let margem = Margin {
        left: MARGEM,
        right: MARGEM,
        top: 12,
        bottom: 24,
    };
    // Notas baixadas usa a altura toda e rola por partes.
    if app.tela == Tela::Notas {
        Frame::new().inner_margin(margem).show(ui, |ui| {
            avisar(app, ui);
            notas::mostrar(app, ui);
        });
        return;
    }
    ScrollArea::vertical()
        .id_salt(app.tela as u8)
        .auto_shrink(false)
        .show(ui, |ui| {
            Frame::new().inner_margin(margem).show(ui, |ui| {
                ui.set_width(ui.available_width());
                avisar(app, ui);
                match app.tela {
                    Tela::Configuracao => configuracao::mostrar(app, ui),
                    Tela::Certificados => certificados::mostrar(app, ui),
                    Tela::Baixar => baixar::mostrar(app, ui),
                    Tela::Baixando => baixando::mostrar(app, ui),
                    Tela::Resultado => resultado::mostrar(app, ui),
                    Tela::SemNovidade => sem_novidade::mostrar(app, ui),
                    Tela::Comparar => comparar::mostrar(app, ui),
                    Tela::Notas => {}
                }
            });
        });
}

/// Erro ou recado da última ação, acima da tela.
fn avisar(app: &mut App, ui: &mut Ui) {
    let Some(aviso) = &app.aviso else {
        return;
    };
    let c = cores(ui);
    let cor = if aviso.erro { c.erro } else { c.texto };
    let fechar = faixa(
        ui,
        Icone::Alerta,
        cor,
        &aviso.titulo,
        &aviso.detalhe,
        |ui| pecas::botao_de_icone(ui, Icone::Fechar, "Fechar aviso", true),
    );
    ui.add_space(16.0);
    if fechar {
        app.aviso = None;
    }
}

/// Nome do programa, menu e botões da janela. A barra também serve para arrastar.
fn barra(app: &mut App, ui: &mut Ui, onde: Rect, livre: bool) {
    let c = cores(ui);
    let arrastar = ui.interact(
        onde,
        ui.scope_id().with("arrastar"),
        Sense::click_and_drag(),
    );
    if arrastar.double_clicked() {
        alternar_maximizada(ui);
    } else if arrastar.drag_started() {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
    let meio = onde.min.y + 44.0;
    let nome = ui
        .painter()
        .layout_no_wrap("Notas de serviço".into(), media(14.5), c.texto);
    // Em janela estreita, o menu tem prioridade.
    let cabe_o_nome = onde.width() >= 960.0;
    if cabe_o_nome {
        let canto = pos2(onde.min.x + 20.0, meio - nome.size().y / 2.0);
        ui.painter().galley(canto, nome, c.texto);
    }

    const RECUO: f32 = 18.0;
    let textos: Vec<_> = MENU
        .iter()
        .map(|(nome, ..)| {
            ui.painter()
                .layout_no_wrap((*nome).into(), media(14.5), egui::Color32::PLACEHOLDER)
        })
        .collect();
    let larguras: Vec<f32> = textos
        .iter()
        .map(|t| t.size().x + 25.0 + 2.0 * RECUO)
        .collect();
    let total: f32 = larguras.iter().sum::<f32>() + 14.0;
    let capsula = Rect::from_center_size(pos2(onde.center().x, meio), vec2(total, 58.0));
    ui.painter().rect(
        capsula,
        29,
        c.cartao,
        Stroke::new(1.0, c.borda),
        StrokeKind::Inside,
    );
    let mut x = capsula.min.x + 7.0;
    for (((nome, qual, destino), texto), largura) in MENU.iter().zip(textos).zip(larguras) {
        let item = Rect::from_min_size(pos2(x, capsula.min.y + 7.0), vec2(largura, 44.0));
        x += largura;
        let sentido = if livre {
            Sense::click()
        } else {
            Sense::hover()
        };
        let resposta = ui.interact(item, ui.scope_id().with(("menu", *nome)), sentido);
        let aberta = app.tela.aba() == *destino;
        descrever(&resposta, Role::Tab, livre, Some(aberta), nome);
        if aberta {
            ui.painter().rect_filled(item, 22, c.elevado);
        }
        foco(ui, &resposta, item.shrink(2.0), 20, c);
        let cor = if aberta || resposta.hovered() {
            c.texto
        } else {
            c.texto_secundario
        };
        let do_icone = if aberta { c.destaque } else { cor };
        let centro = pos2(item.min.x + RECUO + 8.0, meio);
        icone(ui.painter(), *qual, centro, 17.0, do_icone);
        let canto = pos2(item.min.x + RECUO + 25.0, meio - texto.size().y / 2.0);
        ui.painter().galley(canto, texto, cor);
        if livre && clicavel(resposta).clicked() {
            app.ir_para(ui.ctx(), *destino);
        }
    }

    // Por último, para ficar na frente da área de arrastar.
    let botoes = [
        (Icone::Fechar, "Fechar"),
        (Icone::Maximizar, "Maximizar"),
        (Icone::Minimizar, "Minimizar"),
    ];
    let mut centro = pos2(onde.max.x - 28.0, meio);
    for (qual, nome) in botoes {
        let area = Rect::from_center_size(centro, Vec2::splat(32.0));
        centro.x -= 32.0;
        let resposta = ui.interact(area, ui.scope_id().with(("janela", nome)), Sense::click());
        descrever(&resposta, Role::Button, true, None, nome);
        let sobre = resposta.hovered();
        if sobre {
            let fundo = if qual == Icone::Fechar {
                c.erro
            } else {
                c.elevado
            };
            ui.painter().rect_filled(area, 8, fundo);
        }
        let cor = match (sobre, qual) {
            (true, Icone::Fechar) => egui::Color32::WHITE,
            (true, _) => c.texto,
            (false, _) => c.texto_secundario,
        };
        icone(ui.painter(), qual, area.center(), 14.0, cor);
        if resposta.clicked() {
            match qual {
                Icone::Fechar => ui.ctx().send_viewport_cmd(ViewportCommand::Close),
                Icone::Minimizar => ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true)),
                _ => alternar_maximizada(ui),
            }
        }
    }
}

fn maximizada(ui: &Ui) -> bool {
    ui.input(|i| i.viewport().maximized.unwrap_or(false))
}

fn alternar_maximizada(ui: &Ui) {
    let maximizar = !maximizada(ui);
    ui.ctx()
        .send_viewport_cmd(ViewportCommand::Maximized(maximizar));
}

/// A janela não tem a moldura do Windows, então o próprio programa trata o redimensionar.
fn bordas(ui: &mut Ui, tudo: Rect) {
    const LARGURA: f32 = 5.0;
    if maximizada(ui) {
        return;
    }
    let cor = cores(ui).borda;
    ui.painter()
        .rect_stroke(tudo, 0, Stroke::new(1.0, cor), StrokeKind::Inside);
    let Some(mouse) = ui.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    use ResizeDirection as R;
    let esquerda = mouse.x < tudo.min.x + LARGURA;
    let direita = mouse.x > tudo.max.x - LARGURA;
    let cima = mouse.y < tudo.min.y + LARGURA;
    let baixo = mouse.y > tudo.max.y - LARGURA;
    let (lado, cursor) = match (esquerda, direita, cima, baixo) {
        (true, _, true, _) => (R::NorthWest, CursorIcon::ResizeNorthWest),
        (true, _, _, true) => (R::SouthWest, CursorIcon::ResizeSouthWest),
        (_, true, true, _) => (R::NorthEast, CursorIcon::ResizeNorthEast),
        (_, true, _, true) => (R::SouthEast, CursorIcon::ResizeSouthEast),
        (true, ..) => (R::West, CursorIcon::ResizeWest),
        (_, true, ..) => (R::East, CursorIcon::ResizeEast),
        (_, _, true, _) => (R::North, CursorIcon::ResizeNorth),
        (_, _, _, true) => (R::South, CursorIcon::ResizeSouth),
        _ => return,
    };
    ui.ctx().set_cursor_icon(cursor);
    if ui.input(|i| i.pointer.primary_pressed()) {
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::BeginResize(lado));
    }
}
