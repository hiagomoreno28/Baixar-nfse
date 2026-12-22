//! Lista de retenções mostrada ao lado do PDF. Regra por `tpRetPisCofins` na especificação.

use crate::modelo::{Centavos, Nota};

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

pub fn da_nota(_nota: &Nota) -> Retencoes {
    todo!("etapa 5")
}
