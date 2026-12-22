//! Certificados do repositório pessoal do usuário do Windows.

use std::path::Path;

use chrono::NaiveDate;

use crate::erro::Resultado;
use crate::modelo::Documento;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Certificado {
    pub empresa: String,
    pub cnpj: Documento,
    pub validade: NaiveDate,
    /// Localiza o certificado no Windows sem guardar chave nem arquivo.
    pub impressao_digital: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Validade {
    Valido,
    /// Faltam 30 dias ou menos.
    VenceEm(i64),
    Vencido,
}

impl Certificado {
    pub fn validade_em(&self, _hoje: NaiveDate) -> Validade {
        todo!("etapa 1")
    }
}

pub fn listar() -> Resultado<Vec<Certificado>> {
    todo!("etapa 1")
}

/// Abre a janela do Windows, sem os vencidos. `None` se a pessoa cancelar.
pub fn escolher() -> Resultado<Option<Certificado>> {
    todo!("etapa 1")
}

/// Instala o .pfx com a chave não exportável e descarta a senha.
pub fn importar(_arquivo: &Path, _senha: &str) -> Resultado<Certificado> {
    todo!("etapa 1")
}
