//! Escolha entre matriz e filiais da empresa. O Portal só entrega as notas do CNPJ
//! consultado, então cada filial tem a própria consulta, com o certificado da empresa.
//! Imagem: `11-filiais.png`.

use eframe::egui::{
    Align, Color32, Id, Key, Layout, Margin, Modal, ScrollArea, TextEdit, Ui, vec2,
};

use super::pecas::{
    ALTURA_DO_BOTAO, Botao, Celula, a_direita, coluna, moldura, nota_de_rodape, rotulo, tabela,
    texto,
};
use crate::app::App;
use crate::tema::{cores, media, normal};

/// Acima disso, a lista rola.
const ALTURA_DA_LISTA: f32 = 270.0;

/// Janela aberta.
#[derive(Default)]
pub struct Filiais {
    digitado: String,
    erro: Option<&'static str>,
    ja_abriu: bool,
}

/// Janela por cima da tela, se estiver aberta.
pub fn mostrar(app: &mut App, ui: &mut Ui) {
    if app.filiais.is_none() {
        return;
    }
    let da_empresa = app.da_mesma_empresa();
    let (Some(janela), Some(atual)) = (&mut app.filiais, &app.empresa) else {
        return;
    };
    let c = cores(ui);
    let cadastrada = app.config.filiais.contains(&atual.cnpj.normalizado());
    let (mut escolhido, mut incluida) = (None, None);
    let (mut retirar, mut fechar) = (false, false);
    let modal = Modal::new(Id::unique("matriz e filiais"))
        .backdrop_color(Color32::from_black_alpha(150))
        .frame(moldura(ui).inner_margin(Margin::same(26)))
        .show(ui.ctx(), |ui| {
            ui.set_width(600.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            texto(ui, "Matriz e filiais", media(23.0), c.texto);
            let detalhe = "O Portal entrega as notas de um CNPJ por vez. Escolha qual consultar.";
            texto(ui, detalhe, normal(13.0), c.texto_secundario);
            ui.add_space(12.0);

            let colunas = [
                coluna("Estabelecimento", 0.38),
                coluna("CNPJ", 0.38),
                a_direita("", 0.24),
            ];
            let clicado = ScrollArea::vertical()
                .max_height(ALTURA_DA_LISTA)
                .show(ui, |ui| {
                    tabela(ui, &colunas, da_empresa.len(), true, |i| {
                        let cnpj = &da_empresa[i].cnpj;
                        let marca = if *cnpj == atual.cnpj { "Escolhida" } else { "" };
                        vec![
                            Celula::Nome(cnpj.estabelecimento().unwrap_or_default()),
                            Celula::Mono(cnpj.formatado()),
                            Celula::Texto(marca.into()),
                        ]
                    })
                })
                .inner;
            escolhido = clicado.map(|i| da_empresa[i].clone());

            ui.add_space(12.0);
            rotulo(ui, "Incluir filial");
            let enter = ui
                .allocate_ui_with_layout(
                    vec2(ui.available_width(), ALTURA_DO_BOTAO),
                    Layout::right_to_left(Align::Center),
                    |ui| campo(ui, janela),
                )
                .inner;
            if enter {
                match atual.cnpj.filial(&janela.digitado) {
                    Ok(cnpj) => incluida = Some(cnpj),
                    Err(erro) => {
                        janela.erro = Some(erro);
                        // De volta ao campo, para corrigir.
                        janela.ja_abriu = false;
                    }
                }
            }
            match janela.erro {
                Some(erro) => {
                    texto(ui, erro, normal(13.0), c.erro);
                }
                None => nota_de_rodape(ui, "A consulta usa o mesmo certificado da empresa."),
            }
            ui.add_space(12.0);
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), ALTURA_DO_BOTAO),
                Layout::right_to_left(Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    fechar = Botao::novo("Fechar").mostrar(ui);
                    if cadastrada {
                        let qual = atual.cnpj.estabelecimento().unwrap_or_default();
                        let nome = format!("Retirar {}", qual.to_lowercase());
                        retirar = Botao::novo(&nome).mostrar(ui);
                    }
                },
            );
        });
    if let Some(certificado) = escolhido {
        app.escolheu_empresa(ui.ctx(), certificado);
    } else if let Some(cnpj) = incluida {
        app.incluir_filial(ui.ctx(), cnpj);
    } else if retirar {
        app.retirar_filial(ui.ctx());
    } else if fechar || modal.should_close() {
        app.filiais = None;
    }
}

/// Verdadeiro se a pessoa mandou incluir, pelo botão ou com Enter.
fn campo(ui: &mut Ui, janela: &mut Filiais) -> bool {
    ui.spacing_mut().item_spacing.x = 10.0;
    let clicou = Botao::novo("Incluir").mostrar(ui);
    let campo = ui.add(
        TextEdit::singleline(&mut janela.digitado)
            .hint_text("Número, como 0002, ou CNPJ da filial")
            .font(normal(15.0))
            .margin(Margin::symmetric(12, 12))
            .desired_width(f32::INFINITY),
    );
    if !janela.ja_abriu {
        janela.ja_abriu = true;
        campo.request_focus();
    }
    if campo.changed() {
        janela.erro = None;
    }
    clicou || (campo.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
}
