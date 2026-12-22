//! Leitura do XML da nota e dos eventos. Campos em `docs/REFERENCIA.md`.

use crate::erro::Resultado;
use crate::modelo::{Documento, Nota, Situacao, Tipo};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evento {
    pub chave_nota: String,
    pub situacao: Situacao,
}

pub fn ler_nota(_xml: &[u8]) -> Resultado<Nota> {
    todo!("etapa 2")
}

pub fn ler_evento(_xml: &[u8]) -> Resultado<Evento> {
    todo!("etapa 2")
}

/// `None` se a empresa não aparecer na nota.
pub fn tipo_para(_nota: &Nota, _empresa: &Documento) -> Option<Tipo> {
    todo!("etapa 2")
}
