//! Comparação das notas tomadas com o relatório de entradas do Domínio.

use std::fs;
use std::path::Path;

use calamine::{Data, DataType, Reader, open_workbook_auto};
use chrono::NaiveDate;
use rust_xlsxwriter::{Color, Format, Workbook};

use crate::erro::{Erro, Resultado};
use crate::modelo::{Centavos, Nota, Situacao, sem_acento};

/// O cabeçalho do relatório aparece depois do nome da empresa e do período.
const LINHAS_ATE_O_CABECALHO: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lancamento {
    pub numero: String,
    pub prestador: String,
    pub valor: Centavos,
    pub data: Option<NaiveDate>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Comparacao {
    Confere,
    FaltaNoDominio,
    SoNoDominio,
    ValorDiferente,
    DataDiferente,
    CanceladaNoPortal,
}

impl Comparacao {
    pub fn texto(self) -> &'static str {
        match self {
            Comparacao::Confere => "Confere",
            Comparacao::FaltaNoDominio => "Falta no Domínio",
            Comparacao::SoNoDominio => "Só no Domínio",
            Comparacao::ValorDiferente => "Valor diferente",
            Comparacao::DataDiferente => "Data diferente",
            Comparacao::CanceladaNoPortal => "Cancelada no Portal",
        }
    }

    /// Ordem na tela: o que exige ação vem primeiro.
    fn ordem(self) -> u8 {
        match self {
            Comparacao::FaltaNoDominio => 0,
            Comparacao::CanceladaNoPortal => 1,
            Comparacao::ValorDiferente => 2,
            Comparacao::DataDiferente => 3,
            Comparacao::SoNoDominio => 4,
            Comparacao::Confere => 5,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Linha {
    pub nota: Option<Nota>,
    pub lancamento: Option<Lancamento>,
    pub comparacao: Comparacao,
}

impl Linha {
    pub fn numero(&self) -> &str {
        match (&self.nota, &self.lancamento) {
            (Some(nota), _) => &nota.numero,
            (None, Some(lancamento)) => &lancamento.numero,
            (None, None) => "",
        }
    }

    /// Chave da nota que está igual nos dois lados. Cancelada que não foi lançada também está
    /// certa, mas ninguém a encontrou no relatório.
    pub fn chave_que_bateu(&self) -> Option<&str> {
        let bateu = self.comparacao == Comparacao::Confere && self.lancamento.is_some();
        (self.nota.as_ref())
            .filter(|_| bateu)
            .map(|nota| nota.chave.as_str())
    }

    pub fn prestador(&self) -> &str {
        match (&self.nota, &self.lancamento) {
            (Some(nota), _) => &nota.prestador.nome,
            (None, Some(lancamento)) => &lancamento.prestador,
            (None, None) => "",
        }
    }
}

/// Valor usado na comparação. Verdadeiro se veio da descrição, porque a nota está com o
/// valor do serviço zerado: a tela precisa avisar.
pub fn valor_da_nota(nota: &Nota) -> (Centavos, bool) {
    if nota.valor_servico.0 != 0 {
        return (nota.valor_servico, false);
    }
    let maior = nota
        .descricao
        .split(|c: char| !c.is_ascii_digit() && c != '.' && c != ',')
        .map(|trecho| trecho.trim_matches(['.', ',']))
        .filter(|trecho| {
            // Sem os centavos, o número pode ser de contrato, de telefone ou de parcela.
            trecho
                .rsplit_once(',')
                .is_some_and(|(_, centavos)| centavos.len() == 2)
        })
        .filter_map(ler_valor)
        .max();
    match maior {
        Some(valor) if valor.0 > 0 => (valor, true),
        _ => (nota.valor_servico, false),
    }
}

/// Lê o Acompanhamento de Entradas em Excel ou CSV e devolve só as notas de serviço.
pub fn ler_relatorio(arquivo: &Path) -> Resultado<Vec<Lancamento>> {
    let extensao = arquivo
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_lowercase();
    if extensao == "csv" || extensao == "txt" {
        return lancamentos(&ler_csv(&fs::read(arquivo)?));
    }
    let ilegivel = || Erro::RelatorioInvalido("não é uma planilha que o programa consiga abrir");
    let mut planilha = open_workbook_auto(arquivo).map_err(|_| ilegivel())?;
    let mut problema = ilegivel();
    for aba in planilha.sheet_names() {
        let Ok(dados) = planilha.worksheet_range(&aba) else {
            continue;
        };
        let linhas: Vec<Vec<Data>> = dados.rows().map(<[Data]>::to_vec).collect();
        match lancamentos(&linhas) {
            Ok(lancamentos) => return Ok(lancamentos),
            Err(e) => problema = e,
        }
    }
    Err(problema)
}

/// UTF-8 ou Windows-1252, separado por ponto e vírgula ou vírgula.
fn ler_csv(conteudo: &[u8]) -> Vec<Vec<Data>> {
    let texto = match std::str::from_utf8(conteudo) {
        Ok(texto) => texto.trim_start_matches('\u{feff}').to_string(),
        // Nos caracteres do português, o Windows-1252 é igual ao Latin-1.
        Err(_) => conteudo.iter().map(|&b| char::from(b)).collect(),
    };
    let separador = if texto.contains(';') { ';' } else { ',' };
    let mut linhas = Vec::new();
    let (mut linha, mut campo, mut entre_aspas) = (Vec::new(), String::new(), false);
    let mut letras = texto.chars().peekable();
    while let Some(letra) = letras.next() {
        match letra {
            '"' if entre_aspas && letras.peek() == Some(&'"') => {
                letras.next();
                campo.push('"');
            }
            '"' => entre_aspas = !entre_aspas,
            '\n' if !entre_aspas => {
                linha.push(Data::String(std::mem::take(&mut campo)));
                linhas.push(std::mem::take(&mut linha));
            }
            '\r' if !entre_aspas => {}
            c if c == separador && !entre_aspas => {
                linha.push(Data::String(std::mem::take(&mut campo)));
            }
            c => campo.push(c),
        }
    }
    linha.push(Data::String(campo));
    linhas.push(linha);
    linhas
}

#[derive(Debug, Default, Clone, Copy)]
struct Colunas {
    numero: Option<usize>,
    prestador: Option<usize>,
    valor: Option<usize>,
    data: Option<usize>,
    especie: Option<usize>,
    cfop: Option<usize>,
}

impl Colunas {
    /// `None` se a linha não for o cabeçalho.
    fn achar(linha: &[Data]) -> Option<Self> {
        let titulos: Vec<String> = linha.iter().map(|c| simplificar(&texto(c))).collect();
        // Os nomes mais certos vêm primeiro.
        let achar = |nomes: &[&str]| {
            nomes
                .iter()
                .find_map(|nome| titulos.iter().position(|t| t == nome))
                .or_else(|| {
                    nomes
                        .iter()
                        .find_map(|nome| titulos.iter().position(|t| t.starts_with(nome)))
                })
        };
        let colunas = Self {
            numero: achar(&[
                "NUMERO",
                "NUMERONOTA",
                "NOTA",
                "NF",
                "DOCUMENTO",
                "NDOCUMENTO",
                "NNOTA",
                "N",
            ]),
            prestador: achar(&["PRESTADOR", "FORNECEDOR", "RAZAOSOCIAL", "NOME", "CLIENTE"]),
            valor: achar(&["VALORCONTABIL", "VLCONTABIL", "VLRCONTABIL", "VALOR", "VLR"]),
            data: achar(&["EMISSAO", "DATAEMISSAO", "DATADOCUMENTO", "DATA", "DT"]),
            especie: achar(&["ESPECIE", "ESP"]),
            cfop: achar(&["CFOP"]),
        };
        (colunas.numero.is_some()
            && colunas.valor.is_some()
            && (colunas.data.is_some() || colunas.prestador.is_some())
            && colunas.numero != colunas.valor)
            .then_some(colunas)
    }
}

fn lancamentos(linhas: &[Vec<Data>]) -> Resultado<Vec<Lancamento>> {
    let (cabecalho, colunas) = linhas
        .iter()
        .take(LINHAS_ATE_O_CABECALHO)
        .enumerate()
        .find_map(|(i, linha)| Some((i, Colunas::achar(linha)?)))
        .ok_or(Erro::RelatorioInvalido(
            "faltam as colunas de número, valor e data da nota",
        ))?;
    Ok(linhas[cabecalho + 1..]
        .iter()
        .filter_map(|linha| lancamento(linha, colunas))
        .collect())
}

/// `None` se a linha não for de nota de serviço, como total, título repetido ou mercadoria.
fn lancamento(linha: &[Data], colunas: Colunas) -> Option<Lancamento> {
    let celula = |coluna: Option<usize>| coluna.and_then(|c| linha.get(c));
    let escrito = |coluna| celula(coluna).map(texto).unwrap_or_default();

    let numero = escrito(colunas.numero);
    if !numero.bytes().any(|b| b.is_ascii_digit()) {
        return None;
    }
    let valor = match celula(colunas.valor)? {
        Data::Float(v) => Centavos((v * 100.0).round() as i64),
        Data::Int(v) => Centavos(v.checked_mul(100)?),
        outro => ler_valor(&texto(outro))?,
    };
    if valor.0 == 0 {
        return None;
    }
    if colunas.especie.is_some() || colunas.cfop.is_some() {
        let especie = escrito(colunas.especie);
        let cfop: String = escrito(colunas.cfop)
            .chars()
            .filter(char::is_ascii_digit)
            .collect();
        let servico =
            especie.split_whitespace().next() == Some("39") || cfop == "1933" || cfop == "2933";
        if !servico {
            return None;
        }
    }
    Some(Lancamento {
        numero,
        prestador: escrito(colunas.prestador),
        valor,
        data: celula(colunas.data).and_then(ler_data),
    })
}

fn texto(celula: &Data) -> String {
    match celula {
        Data::Float(v) if v.fract() == 0.0 => format!("{v:.0}"),
        outra => outra.to_string().trim().to_string(),
    }
}

fn ler_data(celula: &Data) -> Option<NaiveDate> {
    if let Data::String(texto) = celula {
        let dia = texto.split_whitespace().next()?;
        return ["%d/%m/%y", "%d/%m/%Y", "%Y-%m-%d"]
            .iter()
            .find_map(|formato| NaiveDate::parse_from_str(dia, formato).ok());
    }
    celula.as_date()
}

/// `1.450,00`, `R$ 1.450,00`, `1450.00` ou `1450`.
fn ler_valor(texto: &str) -> Option<Centavos> {
    let texto = texto.trim().trim_start_matches("R$").trim();
    if texto.contains(',') {
        Centavos::do_xml(&texto.replace('.', "").replace(',', "."))
    } else {
        Centavos::do_xml(texto)
    }
}

/// Sem acento, espaço e pontuação, em maiúsculas.
fn simplificar(texto: &str) -> String {
    texto
        .chars()
        .flat_map(char::to_lowercase)
        .map(sem_acento)
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

fn sem_zeros(numero: &str) -> &str {
    numero.trim().trim_start_matches('0')
}

/// `41` em `2026000000041`: ano mais sequencial, com 11 dígitos ou mais.
fn sequencial(numero: &str) -> Option<&str> {
    let numero = sem_zeros(numero);
    let (ano, resto) = numero.split_at_checked(4)?;
    let valido = numero.len() >= 11
        && numero.bytes().all(|b| b.is_ascii_digit())
        && (2000..2100).contains(&ano.parse::<u32>().ok()?);
    valido.then(|| sem_zeros(resto)).filter(|n| !n.is_empty())
}

/// `2026000000041` no Portal equivale a `41` no Domínio.
pub fn mesmo_numero(portal: &str, dominio: &str) -> bool {
    igual(portal, dominio) || sequencial(portal) == Some(sem_zeros(dominio))
}

fn igual(portal: &str, dominio: &str) -> bool {
    !sem_zeros(portal).is_empty() && sem_zeros(portal) == sem_zeros(dominio)
}

/// O Domínio corta nomes compridos e nem sempre traz o LTDA.
fn nome_parecido(portal: &str, dominio: &str) -> bool {
    const SEM_IMPORTANCIA: [&str; 7] = ["LTDA", "EIRELI", "ME", "EPP", "SA", "SS", "SLU"];
    let nucleo = |nome: &str| {
        let mut palavras: Vec<String> = nome
            .split_whitespace()
            .map(simplificar)
            .filter(|p| !p.is_empty())
            .collect();
        while palavras.len() > 1
            && palavras
                .last()
                .is_some_and(|p| SEM_IMPORTANCIA.contains(&p.as_str()))
        {
            palavras.pop();
        }
        palavras.concat()
    };
    let (a, b) = (nucleo(portal), nucleo(dominio));
    let menor = a.len().min(b.len());
    a == b && menor > 0
        || menor >= 5 && (a.starts_with(&b) || b.starts_with(&a))
        || semelhanca(&a, &b) >= 0.8
}

/// De 0 a 1, pelos pares de letras em comum.
fn semelhanca(a: &str, b: &str) -> f32 {
    let pares = |t: &str| {
        t.as_bytes()
            .windows(2)
            .map(<[u8]>::to_vec)
            .collect::<Vec<_>>()
    };
    let (da_primeira, mut da_segunda) = (pares(a), pares(b));
    let total = da_primeira.len() + da_segunda.len();
    if total == 0 {
        return 0.0;
    }
    let mut comuns = 0;
    for par in da_primeira {
        if let Some(onde) = da_segunda.iter().position(|p| *p == par) {
            da_segunda.swap_remove(onde);
            comuns += 1;
        }
    }
    2.0 * comuns as f32 / total as f32
}

/// Junta cada nota tomada com o lançamento dela. O relatório não traz CNPJ, então vale o
/// número com o nome do prestador ou, se o nome não bater, com o valor.
pub fn comparar(notas: &[Nota], lancamentos: &[Lancamento]) -> Vec<Linha> {
    type Criterio = fn(&Nota, &Lancamento) -> bool;
    // Do mais certo para o menos certo. O número inteiro vale antes do sequencial.
    const CRITERIOS: [Criterio; 4] = [
        |n, l| igual(&n.numero, &l.numero) && nome_parecido(&n.prestador.nome, &l.prestador),
        |n, l| mesmo_numero(&n.numero, &l.numero) && nome_parecido(&n.prestador.nome, &l.prestador),
        |n, l| mesmo_numero(&n.numero, &l.numero) && mesmo_valor(n, l),
        |n, l| igual(&n.numero, &l.numero) && l.prestador.is_empty(),
    ];
    let mut livres: Vec<Option<&Lancamento>> = lancamentos.iter().map(Some).collect();
    let mut pares: Vec<Option<&Lancamento>> = vec![None; notas.len()];
    for criterio in CRITERIOS {
        for (nota, par) in notas.iter().zip(&mut pares) {
            if par.is_some() {
                continue;
            }
            let serve = |l: &Option<&Lancamento>| l.is_some_and(|l| criterio(nota, l));
            // Entre dois lançamentos com o mesmo número, prefere o de mesmo valor.
            let onde = livres
                .iter()
                .position(|l| serve(l) && l.is_some_and(|l| mesmo_valor(nota, l)))
                .or_else(|| livres.iter().position(serve));
            *par = onde.and_then(|i| livres[i].take());
        }
    }

    let mut linhas: Vec<Linha> = notas
        .iter()
        .zip(pares)
        .map(|(nota, par)| Linha {
            comparacao: situacao(nota, par),
            nota: Some(nota.clone()),
            lancamento: par.cloned(),
        })
        .chain(livres.into_iter().flatten().map(|lancamento| Linha {
            nota: None,
            lancamento: Some(lancamento.clone()),
            comparacao: Comparacao::SoNoDominio,
        }))
        .collect();
    linhas.sort_by_key(|l| l.comparacao.ordem());
    linhas
}

/// Diferença de 1 centavo é arredondamento.
fn mesmo_valor(nota: &Nota, lancamento: &Lancamento) -> bool {
    (valor_da_nota(nota).0.0 - lancamento.valor.0).abs() <= 1
}

/// O lançamento pode estar pela emissão ou pela competência: vale a data mais próxima.
/// Zero também se o relatório não traz a data.
pub fn dias_de_diferenca(nota: &Nota, lancamento: &Lancamento) -> u64 {
    let Some(data) = lancamento.data else {
        return 0;
    };
    let ate = |dia: NaiveDate| (dia - data).num_days().unsigned_abs();
    ate(nota.emissao).min(ate(nota.dia_da_competencia))
}

fn situacao(nota: &Nota, lancamento: Option<&Lancamento>) -> Comparacao {
    match (nota.situacao, lancamento) {
        (Situacao::Normal, None) => Comparacao::FaltaNoDominio,
        // Cancelada e não lançada está certo.
        (_, None) => Comparacao::Confere,
        (Situacao::Cancelada | Situacao::Substituida, Some(_)) => Comparacao::CanceladaNoPortal,
        (Situacao::Normal, Some(l)) if !mesmo_valor(nota, l) => Comparacao::ValorDiferente,
        (Situacao::Normal, Some(l)) if dias_de_diferenca(nota, l) > 0 => Comparacao::DataDiferente,
        (Situacao::Normal, Some(_)) => Comparacao::Confere,
    }
}

pub fn exportar_planilha(linhas: &[Linha], destino: &Path) -> Resultado<()> {
    let mut planilha = Workbook::new();
    let titulo = Format::new()
        .set_bold()
        .set_background_color(Color::RGB(0xEF_EFEC));
    let valor = Format::new().set_num_format("#,##0.00");
    let data = Format::new().set_num_format("dd/mm/yyyy");
    let aba = planilha.add_worksheet();
    let montar = |aba: &mut rust_xlsxwriter::Worksheet| -> Result<(), rust_xlsxwriter::XlsxError> {
        aba.set_name("Comparação")?;
        let titulos = [
            ("Nota", 16.0),
            ("Prestador", 44.0),
            ("Emissão no Portal", 18.0),
            ("Competência no Portal", 21.0),
            ("Data no Domínio", 18.0),
            ("Valor no Portal (R$)", 20.0),
            ("Valor no Domínio (R$)", 20.0),
            ("Situação", 22.0),
            ("Observação", 40.0),
        ];
        for (coluna, (texto, largura)) in (0u16..).zip(titulos) {
            aba.write_with_format(0, coluna, texto, &titulo)?;
            aba.set_column_width(coluna, largura)?;
        }
        for (i, linha) in (1u32..).zip(linhas) {
            aba.write(i, 0, linha.numero())?;
            aba.write(i, 1, linha.prestador())?;
            if let Some(nota) = &linha.nota {
                let (do_portal, da_descricao) = valor_da_nota(nota);
                aba.write_datetime_with_format(i, 2, nota.emissao, &data)?;
                aba.write_datetime_with_format(i, 3, nota.dia_da_competencia, &data)?;
                aba.write_with_format(i, 5, do_portal.0 as f64 / 100.0, &valor)?;
                if da_descricao {
                    aba.write(i, 8, "Valor tirado da descrição da nota")?;
                }
            }
            if let Some(lancamento) = &linha.lancamento {
                if let Some(dia) = lancamento.data {
                    aba.write_datetime_with_format(i, 4, dia, &data)?;
                }
                aba.write_with_format(i, 6, lancamento.valor.0 as f64 / 100.0, &valor)?;
            }
            aba.write(i, 7, linha.comparacao.texto())?;
        }
        aba.set_freeze_panes(1, 0)?;
        if let Ok(ultima @ 1..) = u32::try_from(linhas.len()) {
            aba.autofilter(0, 0, ultima, 8)?;
        }
        Ok(())
    };
    let gravado = montar(aba).and_then(|()| planilha.save(destino));
    gravado.map_err(|e| Erro::Arquivo(std::io::Error::other(e)))
}

#[cfg(test)]
mod testes;
