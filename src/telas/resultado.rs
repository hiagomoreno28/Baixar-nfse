//! Notas baixadas, com as que têm problema primeiro. Imagem: `07-resultado.png`.

use eframe::egui::Ui;

use super::pecas::{
    Botao, Celula, Icone, a_direita, cabecalho, coluna, faixa, nota_de_rodape, numeros, tabela,
    texto,
};
use crate::acervo::outra_parte;
use crate::app::{App, Vista};
use crate::baixador::{DaFilial, Fim};
use crate::modelo::{Arquivos, Nota, Situacao, Tipo};
use crate::telas::Tela;
use crate::tema::{cores, media, normal};
use crate::xml;

pub fn mostrar(app: &mut App, ui: &mut Ui) {
    let Some(concluido) = &app.resultado else {
        return;
    };
    let Fim::Concluido {
        notas,
        chaves_sem_pdf,
        outros_meses,
        filiais,
        nao_organizados,
    } = &concluido.fim
    else {
        return;
    };
    let pedido = &concluido.pedido;
    let c = cores(ui);
    let livre = !app.ocupado();
    let (conferir, outra, pasta) = cabecalho(
        ui,
        "Download concluído",
        &format!(
            "{}, {}",
            pedido.empresa.nome_com_filial(),
            pedido.competencia.por_extenso()
        ),
        |ui| {
            let conferir = Botao::novo("Conferir notas").principal().mostrar(ui);
            let outra = Botao::novo("Baixar outra empresa").mostrar(ui);
            let pasta = Botao::novo("Abrir pasta")
                .icone(Icone::Pasta)
                .ativo(livre)
                .mostrar(ui);
            (conferir, outra, pasta)
        },
    );

    // As que precisam de atenção primeiro; entre iguais, a mais recente.
    let mut linhas: Vec<(u8, Tipo, &Nota)> = notas
        .iter()
        .map(|nota| {
            let tipo = xml::tipo_para(nota, &pedido.empresa.documento).unwrap_or(Tipo::Tomada);
            let ordem = if chaves_sem_pdf.contains(&nota.chave) {
                0
            } else if nota.situacao != Situacao::Normal {
                1
            } else {
                2
            };
            (ordem, tipo, nota)
        })
        .collect();
    linhas.sort_by_key(|(ordem, _, nota)| (*ordem, std::cmp::Reverse(nota.emissao)));

    let quantas = |tipo| linhas.iter().filter(|(_, t, _)| *t == tipo).count();
    let mes = pedido.competencia.nome_do_mes();
    let mut itens = vec![
        (notas.len(), format!("notas de {mes}")),
        (quantas(Tipo::Prestada), "prestadas".into()),
        (quantas(Tipo::Tomada), "tomadas".into()),
    ];
    let intermediadas = quantas(Tipo::Intermediada);
    if intermediadas > 0 {
        itens.push((intermediadas, "intermediadas".into()));
    }
    let com_pdf = pedido.arquivos != Arquivos::Xml;
    itens.push(if com_pdf {
        (
            notas.len() - linhas.iter().filter(|l| l.0 == 0).count(),
            "PDFs gerados".into(),
        )
    } else {
        (notas.len(), "XMLs salvos".into())
    });
    numeros(ui, &itens);
    ui.add_space(20.0);

    let mut tentar = false;
    let sem_pdf = chaves_sem_pdf.len()
        + filiais
            .iter()
            .map(|f| f.chaves_sem_pdf.len())
            .sum::<usize>();
    if sem_pdf > 0 {
        let (titulo, detalhe) = match sem_pdf {
            1 => (
                "1 PDF não foi gerado".to_string(),
                "O XML dessa nota está salvo. Só o PDF precisa ser refeito.",
            ),
            n => (
                format!("{n} PDFs não foram gerados"),
                "Os XMLs dessas notas estão salvos. Só o PDF precisa ser refeito.",
            ),
        };
        tentar = faixa(ui, Icone::Alerta, c.texto, &titulo, detalhe, |ui| {
            Botao::novo("Tentar de novo").mostrar(ui)
        });
        ui.add_space(20.0);
    }
    if !outros_meses.is_empty() {
        let meses: Vec<String> = outros_meses
            .iter()
            .map(|(competencia, quantas)| format!("{quantas} em {}", competencia.com_barra()))
            .collect();
        faixa(
            ui,
            Icone::Pasta,
            c.texto,
            "Também chegaram notas de outros meses",
            &format!("Foram para a pasta do mês delas: {}.", meses.join(", ")),
            |_| {},
        );
        ui.add_space(20.0);
    }
    if *nao_organizados > 0 {
        faixa(
            ui,
            Icone::Alerta,
            c.erro,
            &match nao_organizados {
                1 => "1 documento não foi reconhecido".to_string(),
                n => format!("{n} documentos não foram reconhecidos"),
            },
            "Ficaram guardados na pasta de controle, sem ir para a pasta da empresa.",
            |_| {},
        );
        ui.add_space(20.0);
    }

    let filial = outros_estabelecimentos(ui, filiais);
    if linhas.is_empty() {
        let vazio = format!(
            "Nenhuma nota de {mes} no Portal até agora. A prefeitura pode ainda não ter enviado."
        );
        nota_de_rodape(ui, vazio);
    } else {
        let colunas = [
            coluna("Nota", 0.12),
            coluna("Tipo", 0.12),
            coluna("Prestador ou tomador", 0.31),
            coluna("Emissão", 0.14),
            a_direita("Valor (R$)", 0.155),
            coluna("Situação", 0.155),
        ];
        tabela(ui, &colunas, linhas.len(), false, |i| {
            let (ordem, tipo, nota) = linhas[i];
            let (qual, cor, situacao) = match (ordem, nota.situacao, pedido.arquivos) {
                (0, ..) => (Icone::Alerta, c.erro, "Falta o PDF"),
                (_, Situacao::Cancelada, _) => (Icone::Documento, c.texto_secundario, "Cancelada"),
                (_, Situacao::Substituida, _) => {
                    (Icone::Documento, c.texto_secundario, "Substituída")
                }
                (.., Arquivos::XmlEPdf) => (Icone::Certo, c.destaque, "XML e PDF"),
                (.., Arquivos::Xml) => (Icone::Certo, c.destaque, "XML"),
                (.., Arquivos::Pdf) => (Icone::Certo, c.destaque, "PDF"),
            };
            vec![
                Celula::Mono(nota.numero.clone()),
                Celula::Texto(nome_do_tipo(tipo).into()),
                Celula::Texto(outra_parte(nota, tipo).into()),
                Celula::Mono(nota.emissao.format("%d/%m/%Y").to_string()),
                Celula::Mono(nota.valor_servico.to_string()),
                Celula::Situacao(qual, cor, situacao.into()),
            ]
        });
    }

    let vista = filial.map(|f| Vista {
        empresa: f.empresa.clone(),
        competencia: pedido.competencia,
    });
    if let Some(vista) = vista {
        app.ver_notas(ui.ctx(), vista);
    } else if tentar {
        app.tentar_de_novo(ui.ctx());
    } else if conferir {
        app.ir_para(ui.ctx(), Tela::Notas);
    } else if outra {
        app.nova_escolha();
        app.trocar_empresa(ui.ctx());
    } else if pasta {
        let pedido = pedido.clone();
        app.abrir_pasta(ui.ctx(), &pedido);
    }
}

/// Tabela das filiais que vieram na mesma consulta. Devolve a que foi clicada.
fn outros_estabelecimentos<'a>(ui: &mut Ui, filiais: &'a [DaFilial]) -> Option<&'a DaFilial> {
    if filiais.is_empty() {
        return None;
    }
    let c = cores(ui);
    texto(ui, "Outros estabelecimentos", media(15.0), c.texto);
    let detalhe = "Vieram na mesma consulta. Cada um tem a sua pasta. Clique para ver as notas.";
    texto(ui, detalhe, normal(13.0), c.texto_secundario);
    ui.add_space(6.0);
    let colunas = [
        coluna("Estabelecimento", 0.3),
        coluna("CNPJ", 0.31),
        a_direita("Notas", 0.13),
        a_direita("Prestadas", 0.13),
        a_direita("Tomadas", 0.13),
    ];
    let clicada = tabela(ui, &colunas, filiais.len(), true, |i| {
        let DaFilial { empresa, notas, .. } = &filiais[i];
        let quantas = |tipo| {
            let do_tipo = |n: &&Nota| xml::tipo_para(n, &empresa.documento) == Some(tipo);
            notas.iter().filter(do_tipo).count().to_string()
        };
        vec![
            Celula::Nome(empresa.documento.estabelecimento().unwrap_or_default()),
            Celula::Mono(empresa.documento.formatado()),
            Celula::Mono(notas.len().to_string()),
            Celula::Mono(quantas(Tipo::Prestada)),
            Celula::Mono(quantas(Tipo::Tomada)),
        ]
    });
    ui.add_space(20.0);
    clicada.map(|i| &filiais[i])
}

pub fn nome_do_tipo(tipo: Tipo) -> &'static str {
    match tipo {
        Tipo::Prestada => "Prestada",
        Tipo::Tomada => "Tomada",
        Tipo::Intermediada => "Intermediada",
    }
}
