//! Lista de retenções mostrada ao lado do PDF. Regra por `tpRetPisCofins` na especificação.

use crate::modelo::{Centavos, Nota};

/// Diferença aceita entre a soma do XML e a calculada pelas alíquotas.
const TOLERANCIA: i64 = 2;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Retencoes {
    pub iss: Option<Centavos>,
    pub irrf: Option<Centavos>,
    pub inss: Option<Centavos>,
    pub contribuicoes: Contribuicoes,
    pub total: Option<Centavos>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Contribuicoes {
    #[default]
    Nenhuma,
    Separadas {
        csll: Option<Centavos>,
        pis: Option<Centavos>,
        cofins: Option<Centavos>,
        /// Verdadeiro se o programa separou pelas alíquotas: a tela precisa avisar.
        calculadas: bool,
    },
    /// O XML trouxe a soma e ela não bateu com as alíquotas.
    Somadas(Centavos),
}

pub fn da_nota(nota: &Nota) -> Retencoes {
    let federais = &nota.federais;
    Retencoes {
        iss: positivo(nota.valor_iss.filter(|_| nota.iss_retido)),
        irrf: positivo(federais.ret_irrf),
        inss: positivo(federais.ret_cp),
        contribuicoes: contribuicoes(nota),
        total: positivo(nota.total_retido),
    }
}

/// Zero no XML é o mesmo que não retido.
fn positivo(valor: Option<Centavos>) -> Option<Centavos> {
    valor.filter(|v| v.0 != 0)
}

fn contribuicoes(nota: &Nota) -> Contribuicoes {
    let federais = &nota.federais;
    let retido = positivo(federais.ret_csll);
    let do_xml = |csll: Option<Centavos>, pis: Option<Centavos>, cofins: Option<Centavos>| {
        if csll.is_none() && pis.is_none() && cofins.is_none() {
            return Contribuicoes::Nenhuma;
        }
        Contribuicoes::Separadas {
            csll,
            pis,
            cofins,
            calculadas: false,
        }
    };
    // Quais das três estão dentro da soma: CSLL, PIS e Cofins.
    let somadas = match federais.codigo_retencao {
        Some(0) => return Contribuicoes::Nenhuma,
        Some(1) => {
            return do_xml(retido, positivo(federais.pis), positivo(federais.cofins));
        }
        // Sem o código, o campo só pode ser lido pelo nome dele.
        None | Some(2 | 8) => return do_xml(retido, None, None),
        Some(5) => return do_xml(None, retido, None),
        Some(6) => return do_xml(None, None, retido),
        Some(3) => (true, true, true),
        Some(4) => (false, true, true),
        Some(7) => (true, false, true),
        Some(9) => (true, true, false),
        Some(_) => return retido.map_or(Contribuicoes::Nenhuma, Contribuicoes::Somadas),
    };
    let Some(soma) = retido else {
        return Contribuicoes::Nenhuma;
    };
    let parte = |entra: bool, centesimos: i64| {
        entra.then(|| Centavos((nota.valor_servico.0 * centesimos + 5_000) / 10_000))
    };
    let (csll, pis, cofins) = (
        parte(somadas.0, 100),
        parte(somadas.1, 65),
        parte(somadas.2, 300),
    );
    let calculada: i64 = [csll, pis, cofins].into_iter().flatten().map(|v| v.0).sum();
    if (calculada - soma.0).abs() > TOLERANCIA {
        return Contribuicoes::Somadas(soma);
    }
    Contribuicoes::Separadas {
        csll,
        pis,
        cofins,
        calculadas: true,
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::xml;

    fn com(codigo: Option<u8>, retido: i64) -> Contribuicoes {
        let mut nota = xml::ler_nota(include_bytes!("../tests/exemplos/nota.xml")).unwrap();
        nota.federais.codigo_retencao = codigo;
        nota.federais.ret_csll = Some(Centavos(retido));
        da_nota(&nota).contribuicoes
    }

    fn separadas(csll: i64, pis: i64, cofins: i64, calculadas: bool) -> Contribuicoes {
        let valor = |v| (v != 0).then_some(Centavos(v));
        Contribuicoes::Separadas {
            csll: valor(csll),
            pis: valor(pis),
            cofins: valor(cofins),
            calculadas,
        }
    }

    /// Nota de R$ 1.450,00 com débito próprio de PIS 9,43 e Cofins 43,50.
    #[test]
    fn cada_codigo_da_tabela() {
        assert_eq!(com(Some(0), 1_450), Contribuicoes::Nenhuma);
        assert_eq!(com(Some(1), 1_450), separadas(1_450, 943, 4_350, false));
        assert_eq!(com(Some(2), 1_450), separadas(1_450, 0, 0, false));
        assert_eq!(com(Some(3), 6_743), separadas(1_450, 943, 4_350, true));
        assert_eq!(com(Some(4), 5_293), separadas(0, 943, 4_350, true));
        assert_eq!(com(Some(5), 943), separadas(0, 943, 0, false));
        assert_eq!(com(Some(6), 4_350), separadas(0, 0, 4_350, false));
        assert_eq!(com(Some(7), 5_800), separadas(1_450, 0, 4_350, true));
        assert_eq!(com(Some(8), 1_450), separadas(1_450, 0, 0, false));
        assert_eq!(com(Some(9), 2_393), separadas(1_450, 943, 0, true));
        assert_eq!(com(None, 0), Contribuicoes::Nenhuma);
    }

    #[test]
    fn tolera_dois_centavos_e_nao_tres() {
        assert_eq!(com(Some(3), 6_745), separadas(1_450, 943, 4_350, true));
        assert_eq!(com(Some(3), 6_746), Contribuicoes::Somadas(Centavos(6_746)));
    }
}
