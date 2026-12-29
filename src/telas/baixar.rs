//! Escolha de empresa, competência e arquivos. Imagem: `04-baixar-notas.png`.

use chrono::{Local, NaiveDateTime};
use eframe::egui::{Align2, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, vec2};

use super::filiais::Filiais;
use super::pecas::{
    ALTURA_DO_BOTAO, Botao, Celula, Icone, a_direita, botao_de_icone, cabecalho, cartao,
    cartao_da_empresa, coluna, divisor, duas_pontas, icone_solto, linha_cortada, rotulo, segmentos,
    tabela, texto,
};
use crate::app::{App, Vista};
use crate::certificado::Certificado;
use crate::config::UltimoDownload;
use crate::modelo::{Arquivos, Competencia, Documento, FiltroNotas, Pessoa};
use crate::tema::{cores, media, normal};

pub fn mostrar(app: &mut App, ui: &mut Ui) {
    cabecalho(
        ui,
        "Baixar notas",
        "Uma empresa por vez, direto do Portal Nacional da NFS-e.",
        |_| {},
    );
    empresa(app, ui);
    ui.add_space(20.0);
    escolhas(app, ui);
    ui.add_space(28.0);
    ultimos(app, ui);
}

/// Uma linha para o cartão da empresa. Com outros estabelecimentos, diz quantos são.
pub fn detalhe_do(certificado: &Certificado, outros: usize) -> String {
    let quem = match (certificado.cnpj.estabelecimento().as_deref(), outros) {
        (_, 0) => certificado.cnpj.formatado(),
        (Some("Matriz"), 1) => "Matriz e 1 filial".into(),
        (Some("Matriz"), n) => format!("Matriz e {n} filiais"),
        (_, n) => format!("{} estabelecimentos", n + 1),
    };
    format!(
        "{quem}, certificado válido até {}",
        certificado.validade.format("%d/%m/%Y")
    )
}

fn empresa(app: &mut App, ui: &mut Ui) {
    let (nome, detalhe, botao) = match &app.empresa {
        Some(certificado) => (
            certificado.pessoa().nome_com_filial(),
            detalhe_do(certificado, app.outros().len()),
            "Trocar empresa",
        ),
        None => (
            "Nenhuma empresa escolhida".into(),
            "Escolha pelo certificado da empresa.".into(),
            "Escolher empresa",
        ),
    };
    let principal = app.empresa.is_none();
    let (trocar, filiais) = cartao_da_empresa(ui, &nome, &detalhe, |ui| {
        let botao = Botao::novo(botao);
        // Sem empresa, este é o próximo passo.
        let trocar = if principal { botao.principal() } else { botao }.mostrar(ui);
        (
            trocar,
            !principal && Botao::novo("Matriz e filiais").mostrar(ui),
        )
    });
    if trocar {
        app.trocar_empresa(ui.ctx());
    }
    if filiais {
        app.filiais = Some(Filiais::default());
    }
}

fn escolhas(app: &mut App, ui: &mut Ui) {
    const ESPACO: f32 = 20.0;
    let c = cores(ui);
    cartao(ui, |ui| {
        let largura = ui.available_width();
        let da_competencia = (largura - ESPACO) * 0.435;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.vertical(|ui| {
                ui.set_width(da_competencia);
                rotulo(ui, "Competência");
                competencia(app, ui, da_competencia);
            });
            ui.add_space(ESPACO);
            ui.vertical(|ui| {
                rotulo(ui, "Quais notas");
                let opcoes = [
                    ("Ambas", FiltroNotas::Ambas),
                    ("Prestadas", FiltroNotas::Prestadas),
                    ("Tomadas", FiltroNotas::Tomadas),
                ];
                segmentos(ui, ui.available_width(), &opcoes, &mut app.filtro);
            });
        });
        ui.add_space(12.0);
        rotulo(ui, "Quais arquivos");
        ui.horizontal(|ui| {
            let opcoes = [
                ("XML e PDF", Arquivos::XmlEPdf),
                ("XML", Arquivos::Xml),
                ("PDF", Arquivos::Pdf),
            ];
            segmentos(ui, largura * 0.52, &opcoes, &mut app.arquivos);
            ui.add_space(12.0);
            let explicacao = match app.arquivos {
                Arquivos::XmlEPdf => "Salva os dois arquivos de cada nota.",
                Arquivos::Xml => "O PDF pode ser visto depois, em Notas.",
                Arquivos::Pdf => "O XML fica na pasta de controle.",
            };
            texto(ui, explicacao, normal(13.0), c.texto_secundario);
        });
        ui.add_space(14.0);
        divisor(ui);
        ui.add_space(14.0);

        let destino = match (&app.destino, &app.empresa) {
            (Some(_), _) if app.vai_procurar_filiais() => {
                "Procura também as filiais no Portal. Cada CNPJ vai para a sua pasta.".into()
            }
            (Some(_), _) if !app.outros().is_empty() => {
                "Cada CNPJ vai para a sua pasta, dentro da pasta principal.".into()
            }
            (Some(pasta), _) => pasta.display().to_string(),
            (None, Some(_)) => "Procurando a pasta da empresa".into(),
            (None, None) => "Escolha a empresa para ver a pasta de destino.".into(),
        };
        let nome = match app.arquivos {
            Arquivos::XmlEPdf => "Baixar XML e PDF",
            Arquivos::Xml => "Baixar XML",
            Arquivos::Pdf => "Baixar PDF",
        };
        let pode = app.empresa.is_some();
        let clicou = duas_pontas(
            ui,
            ALTURA_DO_BOTAO,
            |ui| {
                icone_solto(ui, Icone::Pasta, 16.0, c.texto_secundario);
                ui.add_space(4.0);
                linha_cortada(ui, destino, normal(13.5), c.texto_secundario);
            },
            |ui| {
                let botao = Botao::novo(nome).icone(Icone::Baixar).ativo(pode);
                // Só um botão verde por tela: sem empresa, é o de escolher a empresa.
                if pode { botao.principal() } else { botao }.mostrar(ui)
            },
        );
        if clicou {
            app.baixar(ui.ctx());
        }
    });
}

fn competencia(app: &mut App, ui: &mut Ui, largura: f32) {
    let c = cores(ui);
    let (onde, _) = ui.allocate_exact_size(vec2(largura, 48.0), Sense::hover());
    let borda = Stroke::new(1.0, c.borda);
    ui.painter()
        .rect(onde, 11, c.campo, borda, StrokeKind::Inside);
    let nome = app.competencia.titulo();
    let centro = onde.center();
    ui.painter()
        .text(centro, Align2::CENTER_CENTER, nome, media(14.0), c.texto);

    let atual = Competencia::de(Local::now().date_naive());
    let setas = [
        (Icone::Esquerda, "Mês anterior", onde.min.x + 24.0, true),
        (
            Icone::Direita,
            "Mês seguinte",
            onde.max.x - 24.0,
            app.competencia < atual,
        ),
    ];
    for (qual, nome, x, ativo) in setas {
        let area = Rect::from_center_size(eframe::egui::pos2(x, centro.y), vec2(36.0, 36.0));
        let mut canto = ui.new_child(UiBuilder::new().id_salt(nome).max_rect(area));
        if botao_de_icone(&mut canto, qual, nome, ativo) {
            let nova = match qual {
                Icone::Esquerda => app.competencia.anterior(),
                _ => app.competencia.seguinte(),
            };
            app.mudar_competencia(ui.ctx(), nova);
        }
    }
}

fn ultimos(app: &mut App, ui: &mut Ui) {
    if app.config.ultimos.is_empty() {
        return;
    }
    let c = cores(ui);
    texto(ui, "Últimos downloads", media(15.0), c.texto);
    ui.add_space(6.0);
    let agora = Local::now().naive_local();
    let colunas = [
        coluna("Empresa", 0.345),
        coluna("Competência", 0.2),
        a_direita("Notas", 0.1),
        coluna("Quando", 0.205),
        coluna("", 0.15),
    ];
    let lista = &app.config.ultimos;
    let clicada = tabela(ui, &colunas, lista.len(), true, |i| {
        let ultimo = &lista[i];
        let (qual, cor, situacao) = match ultimo.avisos {
            0 => (Icone::Certo, c.texto_secundario, "Completo".into()),
            1 => (Icone::Alerta, c.erro, "1 aviso".into()),
            n => (Icone::Alerta, c.erro, format!("{n} avisos")),
        };
        vec![
            Celula::Nome(da_linha(ultimo).nome_com_filial()),
            Celula::Mono(ultimo.competencia.com_barra()),
            Celula::Mono(ultimo.notas.to_string()),
            Celula::Texto(quando(ultimo.quando, agora)),
            Celula::Situacao(qual, cor, situacao),
        ]
    });
    if let Some(ultimo) = clicada.and_then(|i| lista.get(i)) {
        let vista = Vista {
            empresa: da_linha(ultimo),
            competencia: ultimo.competencia,
        };
        app.ver_notas(ui.ctx(), vista);
    }
}

fn da_linha(ultimo: &UltimoDownload) -> Pessoa {
    Pessoa {
        documento: Documento(ultimo.cnpj.clone()),
        nome: ultimo.empresa.clone(),
    }
}

fn quando(momento: NaiveDateTime, agora: NaiveDateTime) -> String {
    match (agora.date() - momento.date()).num_days() {
        0 => momento.format("Hoje, %H:%M").to_string(),
        1 => momento.format("Ontem, %H:%M").to_string(),
        _ => momento.format("%d/%m/%Y").to_string(),
    }
}
