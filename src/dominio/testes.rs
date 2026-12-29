use super::*;
use crate::xml;

fn dia(d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, d).unwrap()
}

fn nota(numero: &str, prestador: &str, valor: i64) -> Nota {
    let mut nota = xml::ler_nota(include_bytes!("../../tests/exemplos/nota.xml")).unwrap();
    nota.numero = numero.into();
    nota.prestador.nome = prestador.into();
    nota.valor_servico = Centavos(valor);
    nota.emissao = dia(10);
    nota
}

fn lancado(numero: &str, prestador: &str, valor: i64, data: u32) -> Lancamento {
    Lancamento {
        numero: numero.into(),
        prestador: prestador.into(),
        valor: Centavos(valor),
        data: Some(dia(data)),
    }
}

fn situacoes(linhas: &[Linha]) -> Vec<(&str, Comparacao)> {
    linhas.iter().map(|l| (l.numero(), l.comparacao)).collect()
}

#[test]
fn separa_o_que_falta_e_o_que_difere() {
    let mut cancelada = nota("90", "Hotel Simulado Ltda", 10_000);
    cancelada.situacao = Situacao::Cancelada;
    let mut cancelada_sem_lancar = nota("91", "Hotel Simulado Ltda", 10_000);
    cancelada_sem_lancar.situacao = Situacao::Cancelada;
    let notas = [
        nota("733", "Gráfica Amostra Ltda", 128_000),
        nota("512", "Contábil Amostra S/S", 145_000),
        nota("418", "Oficina Exemplo Ltda", 89_000),
        nota("2026000000041", "Limpeza Teste ME", 64_000),
        cancelada,
        cancelada_sem_lancar,
    ];
    let lancamentos = [
        lancado("000512", "CONTABIL AMOSTRA", 154_000, 10),
        lancado("418", "OFICINA EXEMPLO LTDA", 89_001, 11),
        lancado("41", "LIMPEZA TESTE", 64_001, 10),
        lancado("61", "FRETE HIPOTETICO ME", 32_000, 10),
        lancado("90", "HOTEL SIMULADO", 10_000, 10),
    ];
    use Comparacao::*;
    assert_eq!(
        situacoes(&comparar(&notas, &lancamentos)),
        [
            ("733", FaltaNoDominio),
            ("90", CanceladaNoPortal),
            ("512", ValorDiferente),
            ("418", DataDiferente),
            ("61", SoNoDominio),
            ("2026000000041", Confere),
            ("91", Confere),
        ]
    );
    // A cancelada que não foi lançada confere, mas não bateu com nenhuma linha do relatório.
    let linhas = comparar(&notas, &lancamentos);
    let bateram: Vec<&str> = linhas
        .iter()
        .filter(|l| l.chave_que_bateu().is_some())
        .map(Linha::numero)
        .collect();
    assert_eq!(bateram, ["2026000000041"]);
}

#[test]
fn lancada_pela_emissao_ou_pela_competencia_confere() {
    let mut nota = nota("512", "Contábil Amostra S/S", 145_000);
    nota.emissao = NaiveDate::from_ymd_opt(2026, 12, 4).unwrap();
    nota.dia_da_competencia = dia(30);
    let com_data = |data| Lancamento {
        data: Some(data),
        ..lancado("512", "CONTABIL AMOSTRA", 145_000, 1)
    };
    let situacao = |data| comparar(&[nota.clone()], &[com_data(data)])[0].comparacao;
    assert_eq!(situacao(nota.emissao), Comparacao::Confere);
    assert_eq!(situacao(dia(30)), Comparacao::Confere);
    // Nem uma data nem a outra, mesmo que no meio das duas.
    let no_meio = NaiveDate::from_ymd_opt(2026, 12, 2).unwrap();
    assert_eq!(situacao(no_meio), Comparacao::DataDiferente);
    assert_eq!(dias_de_diferenca(&nota, &com_data(dia(29))), 1);
}

#[test]
fn mesmo_numero_de_prestadores_diferentes_nao_se_mistura() {
    let notas = [
        nota("5", "Gráfica Amostra Ltda", 100),
        nota("5", "Software Ensaio S/A", 200),
    ];
    let lancamentos = [
        lancado("5", "SOFTWARE ENSAIO", 200, 10),
        lancado("5", "GRAFICA AMOSTRA", 100, 10),
    ];
    let linhas = comparar(&notas, &lancamentos);
    assert!(linhas.iter().all(|l| l.comparacao == Comparacao::Confere));
    // Número igual por acaso, com outro nome e outro valor, não junta.
    let linhas = comparar(&notas[..1], &[lancado("5", "FRETE HIPOTETICO", 999, 10)]);
    assert_eq!(linhas.len(), 2);
}

#[test]
fn valor_zerado_usa_a_descricao() {
    let mut nota = nota("7", "Oficina Exemplo Ltda", 0);
    nota.descricao = "Contrato 20.265, parcela 2/12. Peças R$ 100,00, total R$ 1.450,00.".into();
    assert_eq!(valor_da_nota(&nota), (Centavos(145_000), true));
    nota.descricao = "Contrato 20265".into();
    assert_eq!(valor_da_nota(&nota), (Centavos(0), false));
}

#[test]
fn le_csv_do_windows_so_com_servicos() {
    let csv = "Empresa: Padaria Modelo Ltda;;;;;\r\n\
        Data;Nota;Esp\u{e9}cie;Fornecedor;CFOP;Valor Cont\u{e1}bil\r\n\
        10/11/2026;000512;39;\"Cont\u{e1}bil; Amostra\";1933;1.450,00\r\n\
        10/11/2026;9;36;Mercado Fict\u{ed}cio;1102;50,00\r\n\
        11/11/26;10;1;Frete Hipot\u{e9}tico;2.933;320,00\r\n\
        11/11/2026;11;39;Zerada;1933;0,00\r\n\
        ;Total;;;;1.820,00\r\n";
    let latin: Vec<u8> = csv.chars().map(|c| c as u8).collect();
    let pasta = tempfile::tempdir().unwrap();
    let arquivo = pasta.path().join("entradas.csv");
    fs::write(&arquivo, latin).unwrap();
    assert_eq!(
        ler_relatorio(&arquivo).unwrap(),
        [
            lancado("000512", "Contábil; Amostra", 145_000, 10),
            lancado("10", "Frete Hipotético", 32_000, 11),
        ]
    );
    fs::write(&arquivo, "outra;coisa\n1;2").unwrap();
    assert!(matches!(
        ler_relatorio(&arquivo),
        Err(Erro::RelatorioInvalido(_))
    ));
}

#[test]
fn planilha_exportada_abre_e_tem_as_linhas() {
    let linhas = comparar(
        &[nota("512", "Contábil Amostra S/S", 145_000)],
        &[lancado("512", "CONTABIL AMOSTRA", 145_000, 9)],
    );
    let pasta = tempfile::tempdir().unwrap();
    let arquivo = pasta.path().join("comparacao.xlsx");
    exportar_planilha(&linhas, &arquivo).unwrap();
    // A própria leitura serve de conferência: acha número, prestador, valor e data.
    assert_eq!(
        ler_relatorio(&arquivo).unwrap(),
        [lancado("512", "Contábil Amostra S/S", 145_000, 10)]
    );
}
