//! Tipos usados pelo programa inteiro.

use chrono::NaiveDate;

/// Valor em centavos, para não haver erro de arredondamento.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Centavos(pub i64);

/// CNPJ ou CPF sem pontuação. É texto porque o CNPJ pode ter letras.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct Documento(pub String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Competencia {
    pub ano: i32,
    pub mes: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pessoa {
    pub documento: Documento,
    pub nome: String,
}

/// Posição da empresa consultada na nota.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

/// Botões "XML e PDF", "XML" e "PDF" da tela Baixar notas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Arquivos {
    #[default]
    XmlEPdf,
    Xml,
    Pdf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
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
