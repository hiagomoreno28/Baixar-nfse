//! Escolha da empresa pelo certificado, em ordem alfabética e com busca. Substitui a janela
//! do Windows, que não deixa escolher a ordem da lista. Imagem: `05-escolher-empresa.png`.

use chrono::{Local, NaiveDate};
use eframe::egui::{
    Align, Color32, Id, Key, Layout, Margin, Modal, ScrollArea, TextEdit, Ui, vec2,
};

use super::pecas::{
    ALTURA_DO_BOTAO, Botao, Celula, coluna, moldura, nota_de_rodape, tabela, texto,
};
use crate::app::App;
use crate::certificado::{Certificado, Validade};
use crate::erro::Resultado;
use crate::tema::{cores, media, normal};

/// Fixa, para a janela não mudar de tamanho enquanto a pessoa digita.
const ALTURA_DA_LISTA: f32 = 400.0;
/// O que a janela ocupa além da lista. Em tela baixa, a lista é que diminui.
const RESTO_DA_JANELA: f32 = 300.0;

/// Janela de escolha aberta.
#[derive(Default)]
pub struct Escolha {
    busca: String,
    ja_abriu: bool,
}

/// Janela por cima da tela, se a escolha estiver aberta.
pub fn mostrar(app: &mut App, ui: &mut Ui) {
    if app.escolha.is_none() {
        return;
    }
    let todos = match &app.certificados {
        Ok(_) => Ok(app.estabelecimentos()),
        Err(e) => Err(e.to_string()),
    };
    let Some(escolha) = &mut app.escolha else {
        return;
    };
    let c = cores(ui);
    let hoje = Local::now().date_naive();
    let mut escolhido = None;
    let mut fechar = false;
    let janela = Modal::new(Id::unique("escolher empresa"))
        .backdrop_color(Color32::from_black_alpha(150))
        .frame(moldura(ui).inner_margin(Margin::same(26)))
        .show(ui.ctx(), |ui| {
            ui.set_width(720.0_f32.min(ui.ctx().content_rect().width() - 120.0));
            ui.spacing_mut().item_spacing.y = 6.0;
            texto(ui, "Escolher empresa", media(23.0), c.texto);
            let detalhe = "Certificados deste computador, em ordem alfabética.";
            texto(ui, detalhe, normal(13.0), c.texto_secundario);
            ui.add_space(12.0);

            let campo = ui.add(
                TextEdit::singleline(&mut escolha.busca)
                    .hint_text("Buscar por nome ou CNPJ")
                    .font(normal(15.0))
                    .margin(Margin::symmetric(12, 12))
                    .desired_width(f32::INFINITY),
            );
            if !escolha.ja_abriu {
                escolha.ja_abriu = true;
                campo.request_focus();
            }
            let enter = campo.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            ui.add_space(8.0);

            let altura = ALTURA_DA_LISTA.min(ui.ctx().content_rect().height() - RESTO_DA_JANELA);
            ui.allocate_ui(vec2(ui.available_width(), altura), |ui| {
                ui.set_min_height(altura);
                let todos = match &todos {
                    Ok(todos) => todos,
                    Err(e) => {
                        texto(ui, e, normal(14.5), c.erro);
                        return;
                    }
                };
                let servem: Vec<&Certificado> = todos
                    .iter()
                    .filter(|x| x.validade_em(hoje) != Validade::Vencido)
                    .collect();
                let achados: Vec<&Certificado> = servem
                    .iter()
                    .copied()
                    .filter(|x| x.combina_com(&escolha.busca))
                    .collect();
                if achados.is_empty() {
                    let vazio = if servem.is_empty() {
                        "Nenhum certificado válido neste computador. Importe um .pfx em \
                         Certificados."
                    } else {
                        "Nenhuma empresa com esse nome ou CNPJ."
                    };
                    texto(ui, vazio, normal(14.5), c.texto_secundario);
                    return;
                }
                let colunas = [
                    coluna("Empresa", 0.53),
                    coluna("CNPJ", 0.29),
                    coluna("Válido até", 0.18),
                ];
                let clicado = ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        tabela(ui, &colunas, achados.len(), true, |i| {
                            vec![
                                Celula::Nome(achados[i].pessoa().nome_com_filial()),
                                Celula::Mono(achados[i].cnpj.formatado()),
                                Celula::Mono(achados[i].validade.format("%d/%m/%Y").to_string()),
                            ]
                        })
                    })
                    .inner;
                // Enter só escolhe quando não há dúvida de qual é.
                let unico = (enter && achados.len() == 1).then_some(0);
                escolhido = clicado.or(unico).map(|i| achados[i].clone());
            });
            if ha_vencidos(&app.certificados, hoje) {
                nota_de_rodape(ui, "Os certificados vencidos não aparecem aqui.");
            }
            ui.add_space(6.0);
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), ALTURA_DO_BOTAO),
                Layout::right_to_left(Align::Center),
                |ui| fechar = Botao::novo("Cancelar").mostrar(ui),
            );
        });
    if let Some(certificado) = escolhido {
        app.escolheu_empresa(ui.ctx(), certificado);
    } else if fechar || janela.should_close() {
        app.escolha = None;
    }
}

fn ha_vencidos(certificados: &Resultado<Vec<Certificado>>, hoje: NaiveDate) -> bool {
    certificados.as_ref().is_ok_and(|lista| {
        lista
            .iter()
            .any(|x| x.validade_em(hoje) == Validade::Vencido)
    })
}
