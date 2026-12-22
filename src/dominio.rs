//! Comparação das notas tomadas com o relatório de entradas do Domínio.

use std::path::Path;

use chrono::NaiveDate;

use crate::erro::Resultado;
use crate::modelo::{Centavos, Nota};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lancamento {
    pub numero: String,
    pub prestador: String,
    pub valor: Centavos,
    pub data: Option<NaiveDate>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Comparacao {
    Confere,
    FaltaNoDominio,
    SoNoDominio,
    ValorDiferente,
    DataDiferente,
    CanceladaNoPortal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Linha {
    pub nota: Option<Nota>,
    pub lancamento: Option<Lancamento>,
    pub comparacao: Comparacao,
}

pub fn ler_relatorio(_arquivo: &Path) -> Resultado<Vec<Lancamento>> {
    todo!("etapa 5")
}

/// `2026000000041` no Portal equivale a `41` no Domínio.
pub fn mesmo_numero(_portal: &str, _dominio: &str) -> bool {
    todo!("etapa 5")
}

pub fn comparar(_notas: &[Nota], _lancamentos: &[Lancamento]) -> Vec<Linha> {
    todo!("etapa 5")
}

pub fn exportar_planilha(_linhas: &[Linha], _destino: &Path) -> Resultado<()> {
    todo!("etapa 5")
}
