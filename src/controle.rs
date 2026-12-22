//! Pasta de controle, dentro da pasta principal: último NSU, XMLs guardados,
//! notas conferidas e trava da empresa.

use std::path::Path;

use chrono::{DateTime, Local};

use crate::erro::Resultado;
use crate::modelo::Documento;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Controle {
    pub ultimo_nsu: u64,
    /// Última consulta sem nota nova. A próxima só depois de 1 hora.
    pub sem_novidade_em: Option<DateTime<Local>>,
    pub chaves_conferidas: Vec<String>,
}

pub fn carregar(_principal: &Path, _cnpj: &Documento) -> Resultado<Controle> {
    todo!("etapa 2")
}

/// Grava em arquivo temporário e renomeia, para uma queda não corromper o controle.
pub fn salvar(_principal: &Path, _cnpj: &Documento, _controle: &Controle) -> Resultado<()> {
    todo!("etapa 2")
}

/// Enquanto existir, ninguém mais baixa a mesma empresa nesta pasta.
#[derive(Debug)]
pub struct Trava;

pub fn travar(_principal: &Path, _cnpj: &Documento) -> Resultado<Trava> {
    todo!("etapa 2")
}
