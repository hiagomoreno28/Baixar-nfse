//! Lista de certificados e importação. Imagens: `02-certificados.png` e
//! `03-importar-certificado.png`.

use std::path::PathBuf;

use chrono::Local;
use eframe::egui::{
    Align, Color32, Context, Frame, Id, Key, Layout, Margin, Modal, Stroke, TextEdit, Ui,
    text_edit::TextEditState, vec2,
};

use super::pecas::{
    ALTURA_DO_BOTAO, Botao, Celula, Icone, cabecalho, cartao, coluna, dois_textos, duas_pontas,
    icone_solto, linha_cortada, moldura, nota_de_rodape, rotulo, tabela, texto,
};
use crate::app::App;
use crate::certificado::{Certificado, Validade};
use crate::tarefa::{Tarefa, terminou};
use crate::tema::{cores, media, normal};

pub fn mostrar(app: &mut App, ui: &mut Ui) {
    let importar = cabecalho(
        ui,
        "Certificados",
        "Encontrados no Windows deste computador.",
        |ui| {
            Botao::novo("Importar .pfx")
                .icone(Icone::Importar)
                .principal()
                .mostrar(ui)
        },
    );
    if importar {
        app.importacao = Some(Importacao::default());
    }

    let c = cores(ui);
    match &app.certificados {
        Err(e) => cartao(ui, |ui| {
            texto(ui, e.to_string(), normal(14.5), c.texto);
        }),
        Ok(lista) if lista.is_empty() => cartao(ui, |ui| {
            let vazio = "Nenhum certificado de empresa neste computador. Importe um .pfx para \
                         começar.";
            texto(ui, vazio, normal(14.5), c.texto_secundario);
        }),
        Ok(lista) => {
            let hoje = Local::now().date_naive();
            let colunas = [
                coluna("Empresa", 0.365),
                coluna("CNPJ", 0.265),
                coluna("Validade", 0.16),
                coluna("Situação", 0.21),
            ];
            tabela(ui, &colunas, lista.len(), false, |i| {
                let certificado = &lista[i];
                let (qual, cor, situacao) = match certificado.validade_em(hoje) {
                    Validade::Valido => (Icone::Certo, c.texto_secundario, "Válido".into()),
                    Validade::VenceEm(0) => (Icone::Relogio, c.texto, "Vence hoje".into()),
                    Validade::VenceEm(1) => (Icone::Relogio, c.texto, "Vence amanhã".into()),
                    Validade::VenceEm(dias) => {
                        (Icone::Relogio, c.texto, format!("Vence em {dias} dias"))
                    }
                    Validade::Vencido => (Icone::Alerta, c.erro, "Vencido".into()),
                };
                vec![
                    Celula::Nome(certificado.empresa.clone()),
                    Celula::Mono(certificado.cnpj.formatado()),
                    Celula::Mono(certificado.validade.format("%d/%m/%Y").to_string()),
                    Celula::Situacao(qual, cor, situacao),
                ]
            });
        }
    }
    ui.add_space(16.0);
    ui.horizontal(|ui| {
        icone_solto(ui, Icone::Cadeado, 15.0, c.texto_secundario);
        ui.add_space(2.0);
        nota_de_rodape(
            ui,
            "Os certificados ficam guardados no Windows deste computador, não na pasta das notas.",
        );
    });
}

/// Importação em andamento. A senha só existe enquanto a janela está aberta.
#[derive(Default)]
pub struct Importacao {
    arquivo: Option<PathBuf>,
    senha: String,
    /// De quem é o certificado, depois que a senha abriu o arquivo.
    conferido: Option<Certificado>,
    erro: Option<String>,
    escolhendo: Option<Tarefa<Option<PathBuf>>>,
    conferindo: Option<Tarefa<Certificado>>,
    importando: Option<Tarefa<Certificado>>,
}

impl Importacao {
    fn ocupada(&self) -> bool {
        self.escolhendo.is_some() || self.conferindo.is_some() || self.importando.is_some()
    }
}

impl Drop for Importacao {
    fn drop(&mut self) {
        apagar(&mut self.senha);
    }
}

/// Zera os bytes antes de soltar a memória.
fn apagar(senha: &mut String) {
    let mut bytes = std::mem::take(senha).into_bytes();
    bytes.fill(0);
    std::hint::black_box(&bytes);
}

fn campo_da_senha() -> Id {
    Id::unique("senha do certificado")
}

/// O campo de texto guarda um histórico para o Ctrl+Z, que também teria a senha.
fn esquecer_o_campo(ctx: &Context) {
    ctx.data_mut(|d| d.remove::<TextEditState>(campo_da_senha()));
}

/// Janela por cima da tela, se houver importação aberta.
pub fn importar(app: &mut App, ui: &mut Ui) {
    let Some(importacao) = &mut app.importacao else {
        return;
    };
    let c = cores(ui);
    let ctx = ui.ctx().clone();
    let mut fechar = false;
    let janela = Modal::new(Id::unique("importar certificado"))
        .backdrop_color(Color32::from_black_alpha(150))
        .frame(moldura(ui).inner_margin(Margin::same(26)))
        .show(&ctx, |ui| {
            ui.set_width(468.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            texto(ui, "Importar certificado", media(23.0), c.texto);
            let detalhe = "O certificado será instalado no Windows deste computador.";
            texto(ui, detalhe, normal(13.0), c.texto_secundario);
            ui.add_space(12.0);

            if escolha_do_arquivo(ui, importacao) {
                let servicos = app.servicos.clone();
                importacao.escolhendo = Some(Tarefa::nova(&ctx, move || {
                    Ok(servicos.escolher_arquivo("Certificado A1", &["pfx", "p12"]))
                }));
            }
            ui.add_space(12.0);
            let enter = senha(ui, importacao);

            if let Some(certificado) = &importacao.conferido {
                ui.add_space(10.0);
                de_quem_e(ui, certificado);
            }
            if let Some(erro) = &importacao.erro {
                ui.add_space(6.0);
                texto(ui, erro, normal(13.5), c.erro);
            }
            ui.add_space(12.0);
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), ALTURA_DO_BOTAO),
                Layout::right_to_left(Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let pode = importacao.arquivo.is_some() && !importacao.ocupada();
                    let conferido = importacao.conferido.is_some();
                    // Primeiro mostra de quem é, depois instala.
                    let nome = if conferido { "Importar" } else { "Continuar" };
                    let clicou = Botao::novo(nome).principal().ativo(pode).mostrar(ui);
                    if pode && (clicou || enter) {
                        importacao.erro = None;
                        let servicos = app.servicos.clone();
                        let arquivo = importacao.arquivo.clone().unwrap_or_default();
                        let senha = Senha(importacao.senha.clone());
                        if conferido {
                            importacao.importando = Some(Tarefa::nova(&ctx, move || {
                                servicos.importar_certificado(&arquivo, &senha.0)
                            }));
                        } else {
                            importacao.conferindo = Some(Tarefa::nova(&ctx, move || {
                                servicos.conferir_certificado(&arquivo, &senha.0)
                            }));
                        }
                    }
                    fechar = Botao::novo("Cancelar")
                        .ativo(importacao.importando.is_none())
                        .mostrar(ui);
                },
            );
        });
    if fechar || (janela.should_close() && !importacao.ocupada()) {
        app.importacao = None;
        esquecer_o_campo(&ctx);
    }
}

/// Cópia da senha entregue à outra thread, apagada quando ela termina.
struct Senha(String);

impl Drop for Senha {
    fn drop(&mut self) {
        apagar(&mut self.0);
    }
}

fn escolha_do_arquivo(ui: &mut Ui, importacao: &Importacao) -> bool {
    let c = cores(ui);
    let nome = importacao
        .arquivo
        .as_ref()
        .and_then(|a| a.file_name())
        .map(|n| n.to_string_lossy().into_owned());
    Frame::new()
        .fill(c.campo)
        .stroke(Stroke::new(1.0, c.borda))
        .corner_radius(11)
        .inner_margin(Margin {
            left: 14,
            right: 6,
            top: 6,
            bottom: 6,
        })
        .show(ui, |ui| {
            duas_pontas(
                ui,
                ALTURA_DO_BOTAO,
                |ui| {
                    icone_solto(ui, Icone::Documento, 16.0, c.texto_secundario);
                    ui.add_space(4.0);
                    let (nome, cor) = match &nome {
                        Some(nome) => (nome.as_str(), c.texto),
                        None => ("Nenhum arquivo escolhido", c.texto_secundario),
                    };
                    linha_cortada(ui, nome, normal(14.0), cor);
                },
                |ui| {
                    let rotulo = if nome.is_some() { "Trocar" } else { "Escolher" };
                    Botao::novo(rotulo).ativo(!importacao.ocupada()).mostrar(ui)
                },
            )
        })
        .inner
}

/// Verdadeiro se a pessoa apertou Enter no campo.
fn senha(ui: &mut Ui, importacao: &mut Importacao) -> bool {
    rotulo(ui, "Senha do certificado");
    let livre = !importacao.ocupada();
    let campo = TextEdit::singleline(&mut importacao.senha)
        .id(campo_da_senha())
        .password(true)
        .font(normal(15.0))
        .margin(Margin::symmetric(12, 12))
        .desired_width(f32::INFINITY);
    let resposta = ui.add_enabled(livre, campo);
    if resposta.changed() {
        importacao.conferido = None;
        importacao.erro = None;
    }
    let cor = cores(ui).texto_secundario;
    let promessa = "Pedida só agora. O programa não guarda a senha.";
    texto(ui, promessa, normal(13.0), cor);
    resposta.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
}

fn de_quem_e(ui: &mut Ui, certificado: &Certificado) {
    let c = cores(ui);
    let detalhe = format!(
        "{}, válido até {}",
        certificado.cnpj.formatado(),
        certificado.validade.format("%d/%m/%Y")
    );
    Frame::new()
        .fill(c.elevado)
        .corner_radius(11)
        .inner_margin(Margin::symmetric(16, 10))
        .show(ui, |ui| {
            duas_pontas(
                ui,
                ALTURA_DO_BOTAO,
                |ui| {
                    icone_solto(ui, Icone::Empresa, 22.0, c.texto);
                    ui.add_space(4.0);
                    dois_textos(ui, &certificado.empresa, 14.5, &detalhe);
                },
                |_| {},
            );
        });
}

/// Recebe o que as threads da importação entregaram.
pub fn atualizar(app: &mut App, ctx: &Context) {
    let Some(importacao) = &mut app.importacao else {
        return;
    };
    if let Some(Ok(Some(arquivo))) = terminou(&mut importacao.escolhendo) {
        importacao.arquivo = Some(arquivo);
        importacao.conferido = None;
        importacao.erro = None;
        ctx.memory_mut(|m| m.request_focus(campo_da_senha()));
    }
    match terminou(&mut importacao.conferindo) {
        Some(Ok(certificado)) => importacao.conferido = Some(certificado),
        Some(Err(e)) => importacao.erro = Some(e.to_string()),
        None => {}
    }
    match terminou(&mut importacao.importando) {
        Some(Ok(_)) => {
            app.importacao = None;
            esquecer_o_campo(ctx);
            app.ler_certificados(ctx);
        }
        Some(Err(e)) => importacao.erro = Some(e.to_string()),
        None => {}
    }
}
