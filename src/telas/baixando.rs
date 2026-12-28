//! Etapas do download e botão Parar. Imagem: `06-baixando.png`.

use eframe::egui::{Align, Layout, Rect, Sense, Ui, vec2};

use super::baixar::detalhe_do;
use super::pecas::{
    Botao, Icone, cabecalho, cartao, cartao_da_empresa, icone_solto, linha_cortada, texto,
};
use crate::app::{App, Download, Guardados};
use crate::modelo::{Arquivos, FiltroNotas};
use crate::telas::Tela;
use crate::tema::{cores, media, normal};

pub fn mostrar(app: &mut App, ui: &mut Ui) {
    let Some(download) = &app.download else {
        return;
    };
    let parando = download.parando();
    let (ver, parar) = cabecalho(
        ui,
        "Baixando notas",
        "Pode deixar a janela minimizada. Se parar no meio, o programa continua de onde estava.",
        |ui| {
            let ver = Botao::novo("Ver notas já baixadas").principal().mostrar(ui);
            let nome = if parando { "Parando" } else { "Parar" };
            (ver, Botao::novo(nome).ativo(!parando).mostrar(ui))
        },
    );
    let certificado = &download.certificado;
    cartao_da_empresa(
        ui,
        &certificado.pessoa().nome_com_filial(),
        &detalhe_do(certificado, download.outros.len()),
        |_| {},
    );
    ui.add_space(20.0);
    andamento(ui, download);
    if parar {
        app.parar();
    }
    if ver {
        app.ir_para(ui.ctx(), Tela::Notas);
    }
}

fn andamento(ui: &mut Ui, download: &Download) {
    let c = cores(ui);
    let pedido = &download.pedido;
    let filtro = match pedido.notas {
        FiltroNotas::Ambas => "prestadas e tomadas",
        FiltroNotas::Prestadas => "prestadas",
        FiltroNotas::Tomadas => "tomadas",
    };
    let com_pdf = pedido.arquivos != Arquivos::Xml;
    let (feitos, total) = download
        .pdfs
        .as_ref()
        .map_or((0, 0), |&(feitos, total, _)| (feitos, total));
    cartao(ui, |ui| {
        ui.add_space(6.0);
        // Antes dos PDFs, o que anda é a quantidade de notas que chegaram.
        let (numero, de, legenda) = if total > 0 {
            (feitos, format!("de {total}"), "PDFs gerados")
        } else {
            let novas = download.baixadas.map_or(0, |(novas, _)| novas);
            (novas, String::new(), "Notas novas")
        };
        ui.horizontal_top(|ui| {
            texto(ui, numero.to_string(), media(54.0), c.texto);
            ui.vertical(|ui| {
                ui.add_space(27.0);
                texto(ui, de, normal(23.0), c.texto_secundario);
            });
        });
        ui.horizontal(|ui| {
            texto(ui, legenda, media(14.5), c.texto);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mes = pedido.competencia.titulo();
                let resumo = format!("{mes}, {filtro}");
                texto(ui, resumo, normal(13.0), c.texto_secundario);
            });
        });
        ui.add_space(10.0);
        if com_pdf {
            blocos(ui, feitos, total);
            ui.add_space(14.0);
        }
        etapas(ui, download, com_pdf);
    });
}

/// Um bloco por PDF, ou por grupo de PDFs quando são muitos.
fn blocos(ui: &mut Ui, feitos: usize, total: usize) {
    const QUANTOS: usize = 38;
    const ESPACO: f32 = 4.0;
    let c = cores(ui);
    let quantos = if total == 0 {
        QUANTOS
    } else {
        total.min(QUANTOS)
    };
    let (onde, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::hover());
    let cada = (onde.width() - ESPACO * (quantos - 1) as f32) / quantos as f32;
    let cheios = (feitos * quantos).checked_div(total).unwrap_or(0);
    for i in 0..quantos {
        let canto = onde.min + vec2((cada + ESPACO) * i as f32, 0.0);
        let bloco = Rect::from_min_size(canto, vec2(cada, onde.height()));
        let cor = if i < cheios { c.destaque } else { c.elevado };
        ui.painter().rect_filled(bloco, 4, cor);
    }
}

fn etapas(ui: &mut Ui, download: &Download, com_pdf: bool) {
    let plural = |n: usize, um: &str, varios: &str| match n {
        1 => format!("1 {um}"),
        n => format!("{n} {varios}"),
    };
    let mes = download.pedido.competencia.nome_do_mes();
    let baixou = download.guardados.is_some();

    let conexao = match (&download.espera, download.conectado || baixou) {
        (Some(espera), _) => format!(
            "O Portal pediu para esperar. Nova tentativa em {} segundos",
            espera.as_secs().max(1)
        ),
        (None, true) => "Certificado aceito".into(),
        (None, false) => "Conectando".into(),
    };
    let baixadas = match download.baixadas {
        Some((total, do_mes)) => {
            let novas = plural(total, "XML novo", "XMLs novos");
            format!("{novas}, {do_mes} de {mes}")
        }
        None if baixou => "Nenhuma nova. Usando as que já estavam guardadas".into(),
        None => "Procurando notas novas".into(),
    };
    let baixadas = match &download.consultando {
        Some(empresa) if !baixou => {
            let qual = empresa.documento.estabelecimento().unwrap_or_default();
            format!("{baixadas}. Consultando: {}", qual.to_lowercase())
        }
        _ => baixadas,
    };
    let guardados = download.guardados.map_or("Aguardando".into(), |g| {
        let Guardados {
            prestadas,
            tomadas,
            intermediadas,
            outros_meses,
        } = g;
        let mut texto = format!(
            "{} e {}",
            plural(prestadas, "prestada", "prestadas"),
            plural(tomadas, "tomada", "tomadas")
        );
        if intermediadas > 0 {
            let mais = plural(intermediadas, "intermediada", "intermediadas");
            texto = format!("{texto}, mais {mais}");
        }
        match outros_meses {
            0 => texto,
            1 => format!("{texto}; outra foi para a pasta do mês dela"),
            n => format!("{texto}; outras {n} foram para a pasta do mês delas"),
        }
    });
    let pdfs = match &download.pdfs {
        Some((feitos, total, _)) if feitos == total => "Prontos".into(),
        Some((_, _, nome)) => nome.clone(),
        None => "Aguardando".into(),
    };
    let conectou = download.conectado || baixou;
    let mut lista = vec![
        ("Conectado ao Portal Nacional", conexao, conectou),
        ("Notas baixadas", baixadas, baixou),
        ("XMLs guardados nas pastas", guardados, baixou),
    ];
    if com_pdf {
        let prontos = matches!(&download.pdfs, Some((feitos, total, _)) if feitos == total);
        lista.push(("Gerando os PDFs", pdfs, prontos));
    }

    let c = cores(ui);
    for (titulo, detalhe, feita) in lista {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let (qual, cor) = if feita {
                (Icone::Certo, c.destaque)
            } else {
                (Icone::Relogio, c.texto_secundario)
            };
            icone_solto(ui, qual, 18.0, cor);
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                texto(ui, titulo, media(14.5), c.texto);
                linha_cortada(ui, detalhe, normal(13.0), c.texto_secundario);
            });
        });
    }
}
