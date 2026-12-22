//! Configuração inicial e Ajustes. Imagem: `01-configuracao.png`.

use std::path::PathBuf;

use eframe::egui::{Align, Context, Layout, Ui, vec2};

use super::Tela;
use super::certificados::Importacao;
use super::pecas::{
    ALTURA_DO_BOTAO, Botao, Icone, cabecalho, cartao, cortado, duas_pontas, icone, icone_solto,
    linha_cortada, segmentos, texto,
};
use crate::app::App;
use crate::tema::{Aparencia, cores, media, normal};

const COLUNA: f32 = 380.0;

pub fn mostrar(app: &mut App, ui: &mut Ui) {
    let comecando = app.primeira_vez() || app.configurando;
    let (titulo, detalhe) = if comecando {
        (
            "Vamos deixar tudo pronto",
            "Só na primeira vez. Depois dá para mudar em Ajustes.",
        )
    } else {
        ("Ajustes", "Valem só para você, neste computador.")
    };
    cabecalho(ui, titulo, detalhe, |_| {});

    item(
        ui,
        "1. Pasta principal",
        "Tudo o que o programa baixar fica aqui dentro. As pastas de empresa e de mês são \
         criadas sozinhas, só quando houver nota.",
        |ui| pasta(app, ui),
    );
    item(
        ui,
        "2. Certificados",
        "O programa usa os certificados que já estão no Windows. Só importe o que estiver \
         faltando.",
        |ui| certificados(app, ui),
    );
    item(
        ui,
        "3. Aparência",
        "O programa abre no escuro. Quem preferir pode trocar para o claro.",
        |ui| {
            let mut aparencia = app.config.aparencia;
            let opcoes = [("Escuro", Aparencia::Escuro), ("Claro", Aparencia::Claro)];
            if segmentos(ui, 320.0, &opcoes, &mut aparencia) {
                app.trocar_aparencia(ui.ctx(), aparencia);
            }
        },
    );

    if comecando {
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            let pronto = Botao::novo("Salvar e começar")
                .principal()
                .ativo(!app.primeira_vez());
            if pronto.mostrar(ui) {
                app.configurando = false;
                app.ir_para(ui.ctx(), Tela::Baixar);
            }
        });
    }
}

/// Explicação à esquerda e o que se escolhe à direita.
fn item(ui: &mut Ui, titulo: &str, explicacao: &str, direita: impl FnOnce(&mut Ui)) {
    let c = cores(ui);
    cartao(ui, |ui| {
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(vec2(COLUNA, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(COLUNA);
                ui.spacing_mut().item_spacing.y = 5.0;
                texto(ui, titulo, media(14.5), c.texto);
                texto(ui, explicacao, normal(13.0), c.texto_secundario);
            });
            ui.add_space(12.0);
            ui.vertical(direita);
        });
    });
    ui.add_space(20.0);
}

fn pasta(app: &mut App, ui: &mut Ui) {
    let c = cores(ui);
    let escolhida = app
        .config
        .pasta_principal
        .as_ref()
        .map(|p| p.display().to_string());
    let clicou = duas_pontas(
        ui,
        ALTURA_DO_BOTAO,
        |ui| {
            let onde = ui.max_rect();
            ui.painter().rect(
                onde,
                11,
                c.campo,
                eframe::egui::Stroke::new(1.0, c.borda),
                eframe::egui::StrokeKind::Inside,
            );
            ui.add_space(12.0);
            icone_solto(ui, Icone::Pasta, 16.0, c.texto_secundario);
            let (nome, cor) = match &escolhida {
                Some(pasta) => (pasta.as_str(), c.texto),
                None => ("Nenhuma pasta escolhida", c.texto_secundario),
            };
            linha_cortada(ui, nome, normal(14.5), cor);
        },
        |ui| Botao::novo("Escolher pasta").mostrar(ui),
    );
    if clicou {
        app.escolher_pasta(ui.ctx());
    }
    ui.add_space(8.0);
    exemplo(ui, escolhida.as_deref().unwrap_or("Pasta principal"));
}

/// Como as pastas ficam, com uma empresa fictícia.
fn exemplo(ui: &mut Ui, principal: &str) {
    let c = cores(ui);
    let linhas = [
        (0, Icone::Pasta, principal),
        (1, Icone::Pasta, "Padaria Modelo Ltda - 99999001000100"),
        (2, Icone::Pasta, "2026-11"),
        (3, Icone::Pasta, "Prestadas"),
        (3, Icone::Pasta, "Tomadas"),
        (4, Icone::Documento, "NFSe 418 - Oficina Exemplo.xml"),
        (4, Icone::Documento, "NFSe 418 - Oficina Exemplo.pdf"),
    ];
    const ALTURA: f32 = 27.0;
    let tamanho = vec2(ui.available_width(), ALTURA * linhas.len() as f32 + 20.0);
    let (onde, _) = ui.allocate_exact_size(tamanho, eframe::egui::Sense::hover());
    ui.painter().rect_filled(onde, 11, c.campo);
    for (i, (nivel, qual, nome)) in linhas.into_iter().enumerate() {
        let canto = onde.min + vec2(14.0 + 22.0 * nivel as f32, 10.0 + ALTURA * i as f32);
        let meio = canto + vec2(7.0, ALTURA / 2.0);
        icone(ui.painter(), qual, meio, 15.0, c.texto_secundario);
        let sobra = onde.max.x - canto.x - 36.0;
        let galley = cortado(ui, nome, normal(13.5), c.texto, sobra);
        let y = meio.y - galley.size().y / 2.0;
        ui.painter()
            .galley(eframe::egui::pos2(canto.x + 23.0, y), galley, c.texto);
    }
}

fn certificados(app: &mut App, ui: &mut Ui) {
    let c = cores(ui);
    let (qual, cor, resumo) = match &app.certificados {
        Ok(lista) => {
            let resumo = match lista.len() {
                0 => "Nenhum certificado de empresa neste computador".to_string(),
                1 => "1 certificado encontrado neste computador".to_string(),
                n => format!("{n} certificados encontrados neste computador"),
            };
            let tem = !lista.is_empty();
            let qual = if tem { Icone::Certo } else { Icone::Alerta };
            (
                qual,
                if tem { c.destaque } else { c.texto_secundario },
                resumo,
            )
        }
        Err(e) => (Icone::Alerta, c.erro, e.to_string()),
    };
    let (importar, lista) = duas_pontas(
        ui,
        ALTURA_DO_BOTAO,
        |ui| {
            icone_solto(ui, qual, 16.0, cor);
            ui.add_space(4.0);
            linha_cortada(ui, resumo, normal(14.5), c.texto);
        },
        |ui| {
            let importar = Botao::novo("Importar .pfx")
                .icone(Icone::Importar)
                .mostrar(ui);
            (importar, Botao::novo("Ver lista").mostrar(ui))
        },
    );
    if importar {
        app.importacao = Some(Importacao::default());
    }
    if lista {
        app.ir_para(ui.ctx(), Tela::Certificados);
    }
}

/// A pessoa escolheu a pasta na janela do Windows.
pub fn escolheu(app: &mut App, ctx: &Context, pasta: PathBuf) {
    // Continua no começo até clicar em Salvar, para dar tempo de ver o resto da tela.
    app.configurando |= app.primeira_vez();
    app.config.pasta_principal = Some(pasta);
    app.salvar_config();
    app.mudou_a_pasta(ctx);
}
