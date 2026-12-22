//! O que cada etapa precisa cumprir. Tire o `#[ignore]` ao implementar.
//! Todas as empresas são fictícias.

use std::path::Path;

use baixar_nfse::certificado::{Certificado, Validade};
use baixar_nfse::modelo::*;
use baixar_nfse::retencoes::{self, Contribuicoes};
use baixar_nfse::{dominio, pastas, xml};
use chrono::NaiveDate;

fn dia(ano: i32, mes: u32, dia: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(ano, mes, dia).unwrap()
}

fn pessoa(nome: &str, documento: &str) -> Pessoa {
    Pessoa {
        documento: Documento(documento.into()),
        nome: nome.into(),
    }
}

/// Nota tomada pela Padaria Modelo, com CSLL, PIS e Cofins somados no XML.
fn nota() -> Nota {
    Nota {
        chave: "0".repeat(50),
        numero: "512".into(),
        emissao: dia(2026, 11, 10),
        competencia: Competencia { ano: 2026, mes: 11 },
        prestador: pessoa("Contábil Amostra S/S", "99999006000100"),
        tomador: Some(pessoa("Padaria Modelo Ltda", "99999001000100")),
        intermediario: None,
        descricao: "Honorários contábeis de novembro".into(),
        valor_servico: Centavos(145_000),
        valor_iss: Some(Centavos(2_900)),
        iss_retido: false,
        federais: TributosFederais {
            ret_irrf: Some(Centavos(2_175)),
            ret_csll: Some(Centavos(6_743)),
            pis: Some(Centavos(943)),
            cofins: Some(Centavos(4_350)),
            codigo_retencao: Some(3),
            ..Default::default()
        },
        total_retido: Some(Centavos(8_918)),
        valor_liquido: Some(Centavos(136_082)),
        situacao: Situacao::Normal,
    }
}

#[test]
#[ignore = "etapa 1"]
fn avisa_certificado_a_30_dias_de_vencer() {
    let certificado = Certificado {
        empresa: "Clínica Fictícia S/S".into(),
        cnpj: Documento("99999003000100".into()),
        validade: dia(2027, 1, 9),
        impressao_digital: vec![],
    };
    assert_eq!(
        certificado.validade_em(dia(2026, 12, 22)),
        Validade::VenceEm(18)
    );
    assert_eq!(certificado.validade_em(dia(2026, 11, 1)), Validade::Valido);
    assert_eq!(certificado.validade_em(dia(2027, 1, 10)), Validade::Vencido);
}

#[test]
#[ignore = "etapa 2"]
fn tipo_depende_da_posicao_da_empresa() {
    let nota = nota();
    let tipo = |cnpj: &str| xml::tipo_para(&nota, &Documento(cnpj.into()));
    assert_eq!(tipo("99999001000100"), Some(Tipo::Tomada));
    assert_eq!(tipo("99999006000100"), Some(Tipo::Prestada));
    assert_eq!(tipo("99999009000100"), None);
}

#[test]
#[ignore = "etapa 2"]
fn nota_vai_para_a_pasta_do_mes_e_do_tipo() {
    let empresa = Path::new("Padaria Modelo Ltda - 99999001000100");
    let nota = nota();
    assert_eq!(
        pastas::pasta_da_nota(empresa, nota.competencia, Tipo::Tomada),
        empresa.join("2026-11").join("Tomadas")
    );
}

#[test]
#[ignore = "etapa 2"]
fn nome_do_arquivo_nao_tem_caractere_proibido() {
    let nome = pastas::nome_do_arquivo(&nota(), &Documento("99999001000100".into()));
    assert!(nome.starts_with("NFSe 512 - Contábil Amostra"));
    assert!(!nome.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']));
}

#[test]
#[ignore = "etapa 5"]
fn separa_contribuicoes_que_vieram_somadas() {
    let retencoes = retencoes::da_nota(&nota());
    assert_eq!(retencoes.iss, None);
    assert_eq!(
        retencoes.contribuicoes,
        Contribuicoes::Separadas {
            csll: Some(Centavos(1_450)),
            pis: Some(Centavos(943)),
            cofins: Some(Centavos(4_350)),
            calculadas: true,
        }
    );
}

#[test]
#[ignore = "etapa 5"]
fn mostra_a_soma_quando_as_aliquotas_nao_batem() {
    let mut nota = nota();
    nota.federais.ret_csll = Some(Centavos(5_000));
    assert_eq!(
        retencoes::da_nota(&nota).contribuicoes,
        Contribuicoes::Somadas(Centavos(5_000))
    );
}

#[test]
#[ignore = "etapa 5"]
fn numero_com_ano_equivale_ao_sequencial() {
    assert!(dominio::mesmo_numero("2026000000041", "41"));
    assert!(dominio::mesmo_numero("000512", "512"));
    assert!(!dominio::mesmo_numero("512", "12"));
}
