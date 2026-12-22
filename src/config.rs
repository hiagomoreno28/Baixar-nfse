//! Preferências da pessoa, salvas no perfil do Windows dela.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::erro::Resultado;
use crate::tema::Aparencia;

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// `None` na primeira vez: abre a tela de configuração inicial.
    pub pasta_principal: Option<PathBuf>,
    pub aparencia: Aparencia,
}

impl Config {
    /// Lê de `%APPDATA%\baixar-nfse\config.json`. Sem arquivo, devolve o padrão.
    pub fn carregar() -> Resultado<Self> {
        todo!("etapa 4")
    }

    pub fn salvar(&self) -> Resultado<()> {
        todo!("etapa 4")
    }
}
