//! Tipos usados pelo programa inteiro.

use std::fmt;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

/// Valor em centavos, para não haver erro de arredondamento.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Centavos(pub i64);

impl Centavos {
    /// Lê o valor como vem no XML (`1450.00`), sem passar por número de ponto flutuante.
    /// Casas além da segunda são arredondadas.
    pub fn do_xml(texto: &str) -> Option<Self> {
        let texto = texto.trim();
        let (negativo, texto) = match texto.strip_prefix('-') {
            Some(resto) => (true, resto),
            None => (false, texto),
        };
        let (inteiro, fracao) = texto.split_once('.').unwrap_or((texto, ""));
        let so_digitos = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
        if inteiro.is_empty() || !so_digitos(inteiro) || !so_digitos(fracao) {
            return None;
        }
        let casa = |i: usize| fracao.as_bytes().get(i).map_or(0, |b| i64::from(b - b'0'));
        let total = inteiro
            .parse::<i64>()
            .ok()?
            .checked_mul(100)?
            .checked_add(casa(0) * 10 + casa(1) + i64::from(casa(2) >= 5))?;
        Some(Self(if negativo { -total } else { total }))
    }
}

/// CNPJ ou CPF sem pontuação. É texto porque o CNPJ pode ter letras.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct Documento(pub String);

impl Documento {
    /// Só letras maiúsculas e números, para comparar e montar caminhos.
    pub fn normalizado(&self) -> String {
        self.0
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .map(|c| c.to_ascii_uppercase())
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Competencia {
    pub ano: i32,
    pub mes: u32,
}

/// Como aparece no nome da pasta: `2026-11`.
impl fmt::Display for Competencia {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}", self.ano, self.mes)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pessoa {
    pub documento: Documento,
    pub nome: String,
}

/// Posição da empresa consultada na nota.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tipo {
    Prestada,
    Tomada,
    Intermediada,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FiltroNotas {
    #[default]
    Ambas,
    Prestadas,
    Tomadas,
}

impl FiltroNotas {
    /// Nota em que a empresa é intermediária só entra em `Ambas`.
    pub fn inclui(self, tipo: Tipo) -> bool {
        match self {
            FiltroNotas::Ambas => true,
            FiltroNotas::Prestadas => tipo == Tipo::Prestada,
            FiltroNotas::Tomadas => tipo == Tipo::Tomada,
        }
    }
}

/// Botões "XML e PDF", "XML" e "PDF" da tela Baixar notas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Arquivos {
    #[default]
    XmlEPdf,
    Xml,
    Pdf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Situacao {
    #[default]
    Normal,
    Cancelada,
    Substituida,
}

/// Campos federais como vêm no XML. `None` é campo ausente.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TributosFederais {
    pub ret_irrf: Option<Centavos>,
    pub ret_cp: Option<Centavos>,
    pub ret_csll: Option<Centavos>,
    pub pis: Option<Centavos>,
    pub cofins: Option<Centavos>,
    /// `tpRetPisCofins`, de 0 a 9.
    pub codigo_retencao: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nota {
    pub chave: String,
    pub numero: String,
    pub emissao: NaiveDate,
    /// Vem de `dCompet`, não da emissão.
    pub competencia: Competencia,
    pub prestador: Pessoa,
    pub tomador: Option<Pessoa>,
    pub intermediario: Option<Pessoa>,
    pub descricao: String,
    pub valor_servico: Centavos,
    pub valor_iss: Option<Centavos>,
    pub iss_retido: bool,
    pub federais: TributosFederais,
    pub total_retido: Option<Centavos>,
    pub valor_liquido: Option<Centavos>,
    pub situacao: Situacao,
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn le_valores_do_xml() {
        let ler = |t| Centavos::do_xml(t).map(|c| c.0);
        assert_eq!(ler("1450.00"), Some(145_000));
        assert_eq!(ler("1450"), Some(145_000));
        assert_eq!(ler("0.5"), Some(50));
        assert_eq!(ler("9.425"), Some(943));
        assert_eq!(ler("-1.10"), Some(-110));
        assert_eq!(ler(""), None);
        assert_eq!(ler("1.450,00"), None);
    }
}
