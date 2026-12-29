//! Notas tomadas contra o relatório de entradas do Domínio. Imagem:
//! `10-comparar-com-dominio.png`.

use eframe::egui::{Color32, Ui};

use super::pecas::{
    ALTURA_DO_BOTAO, Botao, Celula, Icone, a_direita, cabecalho, cartao, coluna, dois_textos,
    duas_pontas, faixa, icone_solto, nota_de_rodape, numeros, tabela,
};
use crate::app::App;
use crate::dominio::{Comparacao, Linha, valor_da_nota};
use crate::telas::Tela;
use crate::tema::{Cores, cores};

pub fn mostrar(app: &mut App, ui: &mut Ui) {
    let Some(vista) = &app.vista else {
        app.ir_para(ui.ctx(), Tela::Notas);
        return;
    };
    let c = cores(ui);
    let detalhe = format!(
        "{}, notas tomadas de {}",
        vista.empresa.nome_com_filial(),
        vista.competencia.por_extenso()
    );
    let tem = app.comparacao.is_some();
    let livre = !app.ocupado();
    let (exportar, voltar) = cabecalho(ui, "Comparar com o Domínio", &detalhe, |ui| {
        let exportar = tem
            && Botao::novo("Exportar planilha")
                .principal()
                .ativo(livre)
                .mostrar(ui);
        let voltar = Botao::novo("Voltar às notas")
            .icone(Icone::Esquerda)
            .mostrar(ui);
        (exportar, voltar)
    });

    let (nome, sobre, botao) = match &app.comparacao {
        Some(comparada) => (
            comparada.arquivo.clone(),
            format!(
                "Relatório de entradas exportado do Domínio, comparado com {}",
                match comparada.tomadas {
                    1 => "1 nota tomada".to_string(),
                    n => format!("{n} notas tomadas"),
                }
            ),
            "Trocar relatório",
        ),
        None => (
            "Nenhum relatório escolhido".into(),
            "Exporte do Domínio o Acompanhamento de Entradas do mês, em Excel ou CSV.".into(),
            "Escolher relatório",
        ),
    };
    let escolhendo = app.lendo_relatorio() || app.lendo_notas();
    let trocar = cartao(ui, |ui| {
        duas_pontas(
            ui,
            ALTURA_DO_BOTAO,
            |ui| {
                icone_solto(ui, Icone::Documento, 22.0, c.texto);
                ui.add_space(4.0);
                dois_textos(ui, &nome, 14.5, &sobre);
            },
            |ui| {
                let botao = Botao::novo(botao).ativo(!escolhendo);
                if tem { botao } else { botao.principal() }.mostrar(ui)
            },
        )
    });
    ui.add_space(20.0);

    if let Some(comparada) = &app.comparacao {
        if let Some(marcadas @ 1..) = comparada.marcadas {
            let titulo = match marcadas {
                1 => "A nota que bateu está marcada como conferida".into(),
                n => format!("As {n} notas que bateram estão marcadas como conferidas"),
            };
            let detalhe = "As que têm diferença ou faltam no Domínio continuam para conferir.";
            faixa(ui, Icone::Certo, c.destaque, &titulo, detalhe, |_| {});
            ui.add_space(20.0);
        }
        linhas(ui, &comparada.linhas, c);
    }

    if trocar {
        app.escolher_relatorio(ui.ctx());
    } else if exportar {
        app.exportar(ui.ctx());
    } else if voltar {
        app.ir_para(ui.ctx(), Tela::Notas);
    }
}

fn linhas(ui: &mut Ui, todas: &[Linha], c: Cores) {
    use Comparacao::*;
    let quantas = |quais: &[Comparacao]| {
        todas
            .iter()
            .filter(|l| quais.contains(&l.comparacao))
            .count()
    };
    let conferem = quantas(&[Confere]);
    numeros(
        ui,
        &[
            (quantas(&[FaltaNoDominio]), "faltam no Domínio".into()),
            (
                quantas(&[ValorDiferente, DataDiferente, CanceladaNoPortal]),
                "com diferença".into(),
            ),
            (quantas(&[SoNoDominio]), "só no Domínio".into()),
            (conferem, "conferem".into()),
        ],
    );
    ui.add_space(20.0);

    let com_diferenca: Vec<&Linha> = todas.iter().filter(|l| l.comparacao != Confere).collect();
    let mut da_descricao = false;
    for linha in &com_diferenca {
        da_descricao |= linha.nota.as_ref().is_some_and(|n| valor_da_nota(n).1);
    }
    if !com_diferenca.is_empty() {
        let colunas = [
            coluna("Nota", 0.13),
            coluna("Prestador", 0.33),
            a_direita("Portal (R$)", 0.15),
            a_direita("Domínio (R$)", 0.16),
            coluna("Situação", 0.23),
        ];
        tabela(ui, &colunas, com_diferenca.len(), false, |i| {
            celulas(com_diferenca[i], c)
        });
        ui.add_space(14.0);
    }
    let mut rodape = match conferem {
        0 => String::new(),
        1 => "A que confere fica fora da lista. ".into(),
        n => format!("As {n} que conferem ficam fora da lista. "),
    };
    if quantas(&[SoNoDominio]) > 0 {
        rodape += "Nota só no Domínio pode ser de prefeitura que ainda não envia ao Portal \
                   Nacional. ";
    }
    if da_descricao {
        rodape += "Valor com asterisco veio da descrição, porque a nota está com o valor zerado.";
    }
    nota_de_rodape(ui, rodape.trim_end());
}

fn celulas(linha: &Linha, c: Cores) -> Vec<Celula> {
    let portal = match &linha.nota {
        Some(nota) => {
            let (valor, da_descricao) = valor_da_nota(nota);
            Celula::Mono(format!("{valor}{}", if da_descricao { "*" } else { "" }))
        }
        None => Celula::Texto("não veio".into()),
    };
    let dominio = match &linha.lancamento {
        Some(lancamento) => Celula::Mono(lancamento.valor.to_string()),
        None => Celula::Texto("não lançada".into()),
    };
    let (qual, cor): (Icone, Color32) = match linha.comparacao {
        Comparacao::FaltaNoDominio | Comparacao::ValorDiferente | Comparacao::CanceladaNoPortal => {
            (Icone::Alerta, c.erro)
        }
        // Um dia de diferença é só aviso.
        Comparacao::DataDiferente => (
            Icone::Alerta,
            if dias_de_diferenca(linha) > 1 {
                c.erro
            } else {
                c.texto_secundario
            },
        ),
        Comparacao::SoNoDominio => (Icone::Documento, c.texto_secundario),
        Comparacao::Confere => (Icone::Certo, c.destaque),
    };
    vec![
        Celula::Mono(linha.numero().into()),
        Celula::Texto(linha.prestador().into()),
        portal,
        dominio,
        Celula::Situacao(qual, cor, linha.comparacao.texto().into()),
    ]
}

fn dias_de_diferenca(linha: &Linha) -> i64 {
    let datas = linha
        .nota
        .as_ref()
        .zip(linha.lancamento.as_ref().and_then(|l| l.data));
    datas.map_or(0, |(nota, data)| (nota.emissao - data).num_days().abs())
}
