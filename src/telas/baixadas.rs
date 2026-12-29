//! Escolha da empresa, do estabelecimento e do mês entre o que já foi baixado, dentro da tela
//! Notas. Não consulta o Portal nem precisa de certificado. Imagem: `13-escolher-baixada.png`.

use eframe::egui::{
    Align, Color32, Id, Key, Layout, Margin, Modal, Popup, Rect, Response, Role, ScrollArea, Sense,
    Stroke, StrokeKind, TextEdit, Ui, pos2, vec2,
};

use super::pecas::{
    ALTURA_DO_BOTAO, Botao, Celula, Icone, clicavel, coluna, cortado, descrever, foco, icone,
    moldura, tabela, texto,
};
use crate::acervo::Baixada;
use crate::app::App;
use crate::certificado;
use crate::tema::{cores, media, normal};

/// Fixa, para a janela não mudar de tamanho enquanto a pessoa digita.
const ALTURA_DA_LISTA: f32 = 400.0;
/// O que a janela ocupa além da lista. Em tela baixa, a lista é que diminui.
const RESTO_DA_JANELA: f32 = 300.0;

/// Janela de escolha da empresa, aberta.
#[derive(Default)]
pub struct EscolhaBaixada {
    busca: String,
    ja_abriu: bool,
}

/// Os três campos no alto da tela Notas.
pub fn campos(app: &mut App, ui: &mut Ui) {
    const ESPACO: f32 = 12.0;
    let vista = app.vista.clone();
    let da_empresa = vista
        .as_ref()
        .map_or_else(Vec::new, |v| app.baixadas_da_empresa(&v.empresa.documento));
    let atual = vista.as_ref().and_then(|v| {
        let cnpj = v.empresa.documento.normalizado();
        (da_empresa.iter()).find(|b| b.empresa.documento.normalizado() == cnpj)
    });
    let meses = atual.map_or(&[][..], |b| &b.meses);

    let largura = ui.available_width() - 2.0 * ESPACO;
    let mut olhar = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = ESPACO;
        let nome = vista.as_ref().map_or("Escolher", |v| &v.empresa.nome);
        if campo(ui, largura * 0.5, "Empresa", nome, true).clicked() {
            app.escolha_baixada = Some(EscolhaBaixada::default());
        }

        let qual = (vista.as_ref()).and_then(|v| v.empresa.documento.estabelecimento());
        let qual = qual.unwrap_or_else(|| "-".into());
        let ha_outros = da_empresa.len() > 1 || (atual.is_none() && !da_empresa.is_empty());
        let resposta = campo(ui, largura * 0.22, "Estabelecimento", &qual, ha_outros);
        let opcoes = da_empresa.iter().map(|b| {
            let cnpj = &b.empresa.documento;
            let nome = cnpj.estabelecimento().unwrap_or_default();
            (format!("{nome}, {}", cnpj.formatado()), nome == qual)
        });
        if let Some(i) = lista(&resposta, 290.0, opcoes) {
            olhar = Some((da_empresa[i].clone(), None));
        }

        let competencia = vista.as_ref().map(|v| v.competencia);
        let mes = competencia.map_or("-".into(), |c| c.titulo());
        let ha_outros = meses.iter().any(|m| Some(*m) != competencia);
        let resposta = campo(ui, largura * 0.28, "Competência", &mes, ha_outros);
        let opcoes = meses.iter().map(|m| (m.titulo(), Some(*m) == competencia));
        if let (Some(i), Some(atual)) = (lista(&resposta, resposta.rect.width(), opcoes), atual) {
            olhar = Some((atual.clone(), Some(meses[i])));
        }
    });
    if let Some((baixada, mes)) = olhar {
        app.olhar(ui.ctx(), &baixada, mes);
    }
}

/// Caixa com o valor escolhido e uma seta, que abre a lista ou a janela.
fn campo(ui: &mut Ui, largura: f32, nome: &str, valor: &str, ativo: bool) -> Response {
    const RAIO: u8 = 11;
    let c = cores(ui);
    ui.add_enabled_ui(ativo, |ui| {
        let tamanho = vec2(largura, ALTURA_DO_BOTAO);
        let (onde, resposta) = ui.allocate_exact_size(tamanho, Sense::click());
        let rotulo = format!("{nome}: {valor}");
        descrever(&resposta, Role::ComboBox, ativo, None, &rotulo);
        let fundo = if resposta.hovered() {
            c.elevado
        } else {
            c.campo
        };
        let borda = Stroke::new(1.0, c.borda);
        ui.painter()
            .rect(onde, RAIO, fundo, borda, StrokeKind::Inside);
        foco(ui, &resposta, onde, RAIO, c);
        let seta = if ativo { 40.0 } else { 16.0 };
        let galley = cortado(ui, valor, media(14.0), c.texto, largura - 16.0 - seta);
        let y = onde.center().y - galley.size().y / 2.0;
        ui.painter()
            .galley(pos2(onde.min.x + 16.0, y), galley, c.texto);
        if ativo {
            let centro = pos2(onde.max.x - 22.0, onde.center().y);
            icone(ui.painter(), Icone::Baixo, centro, 14.0, c.texto_secundario);
        }
        clicavel(resposta)
    })
    .inner
}

/// Lista que abre embaixo do campo. Devolve a opção clicada.
fn lista(
    campo: &Response,
    largura: f32,
    opcoes: impl Iterator<Item = (String, bool)>,
) -> Option<usize> {
    const LINHA: f32 = 38.0;
    let mut clicada = None;
    Popup::menu(campo).gap(6.0).show(|ui| {
        let c = cores(ui);
        ui.set_width(largura - 14.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
            for (i, (nome, marcada)) in opcoes.enumerate() {
                let tamanho = vec2(ui.available_width(), LINHA);
                let (onde, resposta) = ui.allocate_exact_size(tamanho, Sense::click());
                descrever(&resposta, Role::MenuItem, true, Some(marcada), &nome);
                if marcada || resposta.hovered() {
                    ui.painter().rect_filled(onde, 8, c.elevado);
                }
                foco(ui, &resposta, onde.shrink(3.0), 8, c);
                let dentro = Rect::from_min_max(onde.min + vec2(10.0, 0.0), onde.max);
                let galley = cortado(ui, nome, normal(14.0), c.texto, dentro.width() - 10.0);
                let y = onde.center().y - galley.size().y / 2.0;
                ui.painter().galley(pos2(dentro.min.x, y), galley, c.texto);
                if clicavel(resposta).clicked() {
                    clicada = Some(i);
                }
            }
        });
    });
    clicada
}

/// Uma linha por empresa, com matriz e filiais juntas.
struct Empresa {
    estabelecimentos: Vec<Baixada>,
}

impl Empresa {
    fn combina_com(&self, busca: &str) -> bool {
        (self.estabelecimentos.iter())
            .any(|b| certificado::combina(&b.empresa.nome, &b.empresa.documento, busca))
    }

    fn quais(&self) -> String {
        let primeiro = &self.estabelecimentos[0].empresa.documento;
        match (primeiro.e_matriz(), self.estabelecimentos.len()) {
            (_, 1) => primeiro.estabelecimento().unwrap_or_default(),
            (true, 2) => "Matriz e 1 filial".into(),
            (true, n) => format!("Matriz e {} filiais", n - 1),
            (false, n) => format!("{n} filiais"),
        }
    }
}

/// Janela por cima da tela, se a escolha da empresa estiver aberta.
pub fn mostrar(app: &mut App, ui: &mut Ui) {
    if app.escolha_baixada.is_none() {
        return;
    }
    let mut empresas: Vec<Empresa> = Vec::new();
    for baixada in app.baixadas_com_nome() {
        let raiz = baixada.empresa.documento.raiz();
        let mesma = empresas
            .iter_mut()
            .find(|e| raiz.is_some() && e.estabelecimentos[0].empresa.documento.raiz() == raiz);
        match mesma {
            Some(empresa) => empresa.estabelecimentos.push(baixada),
            None => empresas.push(Empresa {
                estabelecimentos: vec![baixada],
            }),
        }
    }
    let Some(escolha) = &mut app.escolha_baixada else {
        return;
    };
    let c = cores(ui);
    let mut escolhida = None;
    let mut fechar = false;
    let janela = Modal::new(Id::unique("escolher empresa baixada"))
        .backdrop_color(Color32::from_black_alpha(150))
        .frame(moldura(ui).inner_margin(Margin::same(26)))
        .show(ui.ctx(), |ui| {
            ui.set_width(720.0_f32.min(ui.ctx().content_rect().width() - 120.0));
            ui.spacing_mut().item_spacing.y = 6.0;
            texto(ui, "Ver notas de outra empresa", media(23.0), c.texto);
            let detalhe = "Empresas com notas já baixadas na pasta principal.";
            texto(ui, detalhe, normal(13.0), c.texto_secundario);
            ui.add_space(12.0);
            let busca = ui.add(
                TextEdit::singleline(&mut escolha.busca)
                    .hint_text("Buscar por nome ou CNPJ")
                    .font(normal(15.0))
                    .margin(Margin::symmetric(12, 12))
                    .desired_width(f32::INFINITY),
            );
            if !escolha.ja_abriu {
                escolha.ja_abriu = true;
                busca.request_focus();
            }
            let enter = busca.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            ui.add_space(8.0);

            let altura = ALTURA_DA_LISTA.min(ui.ctx().content_rect().height() - RESTO_DA_JANELA);
            ui.allocate_ui(vec2(ui.available_width(), altura), |ui| {
                ui.set_min_height(altura);
                empresas.retain(|e| e.combina_com(&escolha.busca));
                if empresas.is_empty() {
                    let vazio = "Nenhuma empresa baixada com esse nome ou CNPJ.";
                    texto(ui, vazio, normal(14.5), c.texto_secundario);
                    return;
                }
                let colunas = [
                    coluna("Empresa", 0.48),
                    coluna("CNPJ", 0.28),
                    coluna("Baixados", 0.24),
                ];
                let clicada = ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        tabela(ui, &colunas, empresas.len(), true, |i| {
                            let primeira = &empresas[i].estabelecimentos[0].empresa;
                            vec![
                                Celula::Nome(primeira.nome.clone()),
                                Celula::Mono(primeira.documento.formatado()),
                                Celula::Texto(empresas[i].quais()),
                            ]
                        })
                    })
                    .inner;
                // Enter só escolhe quando não há dúvida de qual é.
                let unica = (enter && empresas.len() == 1).then_some(0);
                escolhida = clicada
                    .or(unica)
                    .map(|i| empresas[i].estabelecimentos[0].clone());
            });
            ui.add_space(6.0);
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), ALTURA_DO_BOTAO),
                Layout::right_to_left(Align::Center),
                |ui| fechar = Botao::novo("Cancelar").mostrar(ui),
            );
        });
    if let Some(baixada) = escolhida {
        app.escolha_baixada = None;
        app.olhar(ui.ctx(), &baixada, None);
    } else if fechar || janela.should_close() {
        app.escolha_baixada = None;
    }
}
