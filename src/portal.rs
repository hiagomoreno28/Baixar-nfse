//! Consulta à API do Portal Nacional. Detalhes em `docs/REFERENCIA.md`.

use crate::certificado::Certificado;
use crate::erro::Resultado;
use crate::modelo::Documento;

pub const PRODUCAO: &str = "https://adn.nfse.gov.br";
pub const PRODUCAO_RESTRITA: &str = "https://adn.producaorestrita.nfse.gov.br";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TipoDocumento {
    Nota,
    Evento(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentoBaixado {
    pub nsu: u64,
    pub chave: String,
    pub tipo: TipoDocumento,
    pub xml: Vec<u8>,
}

/// Permite testar o download sem rede nem certificado.
pub trait Portal {
    /// Busca um lote a partir do NSU. Lista vazia significa que não há documento novo.
    fn consultar(&self, cnpj: &Documento, nsu: u64) -> Resultado<Vec<DocumentoBaixado>>;
}

pub struct PortalNacional {
    pub endereco: &'static str,
    pub certificado: Certificado,
}

impl Portal for PortalNacional {
    fn consultar(&self, _cnpj: &Documento, _nsu: u64) -> Resultado<Vec<DocumentoBaixado>> {
        todo!("etapa 1")
    }
}

/// Separa os documentos do JSON, já com base64 e gzip desfeitos.
pub fn ler_resposta(_json: &str) -> Resultado<Vec<DocumentoBaixado>> {
    todo!("etapa 1")
}
