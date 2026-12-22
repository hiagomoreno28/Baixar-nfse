use std::fmt;
use std::time::Duration;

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
    /// A conexão falhou, com o código do Windows, que ajuda a achar a causa.
    SemConexao(u32),
    /// 429 ou 5xx, com o tempo que o Portal pediu, se pediu.
    PortalPediuPausa(Option<Duration>),
    Portal {
        codigo: String,
        mensagem: String,
    },
    XmlInvalido(String),
    Arquivo(std::io::Error),
    /// O PDF usa Arial e Microsoft Sans Serif, que vêm com o Windows.
    SemFontes,
    PdfNaoGerado,
    /// O relatório do Domínio, com o motivo.
    RelatorioInvalido(&'static str),
    /// Um erro do programa, não da pessoa nem do Portal.
    Interno,
    /// Certificado e consulta usam o Windows.
    SoNoWindows,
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
            Erro::SemConexao(codigo) => {
                write!(
                    f,
                    "Não foi possível conectar ao Portal Nacional (código {codigo})."
                )
            }
            Erro::PortalPediuPausa(_) => {
                write!(f, "O Portal Nacional pediu para tentar mais tarde.")
            }
            Erro::Portal { codigo, mensagem } => {
                write!(f, "O Portal respondeu {codigo}: {mensagem}")
            }
            Erro::XmlInvalido(motivo) => write!(f, "Não foi possível ler o XML: {motivo}"),
            Erro::Arquivo(e) => write!(f, "Erro ao gravar ou ler arquivo: {e}"),
            Erro::SemFontes => write!(f, "Faltam as fontes Arial ou Microsoft Sans Serif."),
            Erro::PdfNaoGerado => write!(f, "Não foi possível montar o PDF."),
            Erro::RelatorioInvalido(motivo) => {
                write!(f, "Não foi possível ler o relatório: {motivo}.")
            }
            Erro::Interno => write!(f, "O programa falhou nesta tarefa. Tente de novo."),
            Erro::SoNoWindows => write!(f, "Esta função só existe no Windows."),
        }
    }
}

impl std::error::Error for Erro {}

impl From<std::io::Error> for Erro {
    fn from(e: std::io::Error) -> Self {
        Erro::Arquivo(e)
    }
}
