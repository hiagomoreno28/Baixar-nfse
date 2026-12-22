//! Caminhos dentro da pasta principal:
//! `Empresa - CNPJ\2026-11\Tomadas\NFSe 418 - Prestador.xml`

use std::path::{Path, PathBuf};

use crate::erro::Resultado;
use crate::modelo::{Competencia, Documento, Nota, Pessoa, Tipo};

/// Acha a pasta pelo CNPJ, mesmo que a razão social tenha mudado, ou monta uma nova.
pub fn pasta_da_empresa(_principal: &Path, _empresa: &Pessoa) -> Resultado<PathBuf> {
    todo!("etapa 2")
}

pub fn pasta_da_nota(_empresa: &Path, _competencia: Competencia, _tipo: Tipo) -> PathBuf {
    todo!("etapa 2")
}

/// Nome sem extensão, sem caracteres proibidos no Windows. `empresa` é quem consulta;
/// o nome usado é o da outra parte.
pub fn nome_do_arquivo(_nota: &Nota, _empresa: &Documento) -> String {
    todo!("etapa 2")
}
