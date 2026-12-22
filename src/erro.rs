use std::fmt;

/// Erros que a pessoa vê. As mensagens nunca trazem senha nem caminho de certificado.
#[derive(Debug)]
pub enum Erro {
    /// E2210 a E2213.
    CertificadoInvalido,
    /// E2245.
    SemProcuracao,
    SenhaIncorreta,
    PastaInacessivel,
    /// Outra pessoa está baixando a mesma empresa nesta pasta.
    EmpresaEmUso,
    PortalForaDoAr,
    Portal {
        codigo: String,
        mensagem: String,
    },
    XmlInvalido(String),
    Arquivo(std::io::Error),
}

pub type Resultado<T> = Result<T, Erro>;

impl fmt::Display for Erro {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Erro::CertificadoInvalido => write!(f, "O certificado está vencido ou não é válido."),
            Erro::SemProcuracao => write!(
                f,
                "O certificado não é desta empresa nem tem procuração para ela."
            ),
            Erro::SenhaIncorreta => write!(f, "A senha do certificado não confere."),
            Erro::PastaInacessivel => write!(f, "Não foi possível acessar a pasta principal."),
            Erro::EmpresaEmUso => write!(f, "Outra pessoa está baixando esta empresa agora."),
            Erro::PortalForaDoAr => write!(f, "O Portal Nacional não respondeu."),
            Erro::Portal { codigo, mensagem } => {
                write!(f, "O Portal respondeu {codigo}: {mensagem}")
            }
            Erro::XmlInvalido(motivo) => write!(f, "Não foi possível ler o XML: {motivo}"),
            Erro::Arquivo(e) => write!(f, "Erro ao gravar ou ler arquivo: {e}"),
        }
    }
}

impl std::error::Error for Erro {}

impl From<std::io::Error> for Erro {
    fn from(e: std::io::Error) -> Self {
        Erro::Arquivo(e)
    }
}
