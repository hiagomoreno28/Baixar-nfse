//! Certificados do repositório pessoal do usuário do Windows.

#[cfg(windows)]
mod windows;

use std::path::Path;

use chrono::NaiveDate;

use crate::erro::Resultado;
use crate::modelo::Documento;

#[cfg(windows)]
pub(crate) use self::windows::com_certificado;

/// Prazo, em dias, a partir do qual a tela avisa que o certificado vai vencer.
const DIAS_DE_AVISO: i64 = 30;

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
    pub fn validade_em(&self, hoje: NaiveDate) -> Validade {
        match (self.validade - hoje).num_days() {
            dias if dias < 0 => Validade::Vencido,
            dias if dias <= DIAS_DE_AVISO => Validade::VenceEm(dias),
            _ => Validade::Valido,
        }
    }
}

/// Certificados de empresa com chave privada, inclusive os vencidos.
#[cfg(windows)]
pub fn listar() -> Resultado<Vec<Certificado>> {
    self::windows::listar()
}

/// Abre a janela do Windows, sem os vencidos. `None` se a pessoa cancelar.
#[cfg(windows)]
pub fn escolher() -> Resultado<Option<Certificado>> {
    self::windows::escolher()
}

/// Lê de quem é o .pfx, sem instalar nada no Windows.
#[cfg(windows)]
pub fn conferir(arquivo: &Path, senha: &str) -> Resultado<Certificado> {
    self::windows::conferir(arquivo, senha)
}

/// Instala o .pfx com a chave não exportável e descarta a senha.
#[cfg(windows)]
pub fn importar(arquivo: &Path, senha: &str) -> Resultado<Certificado> {
    self::windows::importar(arquivo, senha)
}

#[cfg(not(windows))]
pub fn listar() -> Resultado<Vec<Certificado>> {
    Err(crate::erro::Erro::SoNoWindows)
}

#[cfg(not(windows))]
pub fn escolher() -> Resultado<Option<Certificado>> {
    Err(crate::erro::Erro::SoNoWindows)
}

#[cfg(not(windows))]
pub fn conferir(_arquivo: &Path, _senha: &str) -> Resultado<Certificado> {
    Err(crate::erro::Erro::SoNoWindows)
}

#[cfg(not(windows))]
pub fn importar(_arquivo: &Path, _senha: &str) -> Resultado<Certificado> {
    Err(crate::erro::Erro::SoNoWindows)
}

/// Separa empresa e CNPJ. O CNPJ vem do campo próprio da ICP-Brasil; na falta dele,
/// do nome do certificado, no formato `EMPRESA:CNPJ`. `None` se não for de empresa.
#[cfg_attr(not(windows), allow(dead_code))]
fn identificar(nome: &str, certificado_der: &[u8]) -> Option<(String, Documento)> {
    let (empresa, final_do_nome) = match nome.rsplit_once(':') {
        Some((empresa, resto)) => (empresa.trim(), Some(resto.trim())),
        None => (nome.trim(), None),
    };
    let cnpj = cnpj_icp_brasil(certificado_der)
        .or_else(|| final_do_nome.filter(|t| parece_cnpj(t)).map(String::from))?;
    Some((empresa.to_string(), Documento(cnpj)))
}

/// Os 12 primeiros caracteres podem ter letras; os dois dígitos finais, não.
fn parece_cnpj(texto: &str) -> bool {
    texto.len() == 14
        && texto.bytes().all(|b| b.is_ascii_alphanumeric())
        && texto.bytes().skip(12).all(|b| b.is_ascii_digit())
}

/// Procura o campo 2.16.76.1.3.3 (CNPJ do titular) no nome alternativo do certificado.
fn cnpj_icp_brasil(der: &[u8]) -> Option<String> {
    const OID: [u8; 7] = [0x06, 0x05, 0x60, 0x4c, 0x01, 0x03, 0x03];
    der.windows(OID.len())
        .enumerate()
        .filter(|(_, trecho)| *trecho == OID)
        .find_map(|(inicio, _)| {
            // Depois do OID vem [0] com um texto dentro: A0 tam, tipo, tam, conteúdo.
            let resto = &der[inicio + OID.len()..];
            let [0xa0, _, _tipo, tamanho, conteudo @ ..] = resto else {
                return None;
            };
            let texto = std::str::from_utf8(conteudo.get(..usize::from(*tamanho))?).ok()?;
            parece_cnpj(texto).then(|| texto.to_string())
        })
}

#[cfg(test)]
mod testes {
    use super::*;

    fn der_com_cnpj(cnpj: &str) -> Vec<u8> {
        let mut der = vec![0x30, 0x20, 0x06, 0x05, 0x60, 0x4c, 0x01, 0x03, 0x03];
        der.extend([0xa0, cnpj.len() as u8 + 2, 0x04, cnpj.len() as u8]);
        der.extend(cnpj.as_bytes());
        der
    }

    #[test]
    fn cnpj_vem_do_campo_da_icp_brasil() {
        let (empresa, cnpj) = identificar(
            "PADARIA MODELO LTDA:99999001000100",
            &der_com_cnpj("99999001000281"),
        )
        .unwrap();
        assert_eq!(empresa, "PADARIA MODELO LTDA");
        assert_eq!(cnpj.0, "99999001000281");
    }

    #[test]
    fn sem_o_campo_usa_o_nome() {
        let (empresa, cnpj) = identificar("OFICINA: EXEMPLO:99999002000100", &[]).unwrap();
        assert_eq!(empresa, "OFICINA: EXEMPLO");
        assert_eq!(cnpj.0, "99999002000100");
    }

    #[test]
    fn certificado_de_pessoa_fisica_nao_serve() {
        assert_eq!(identificar("FULANO DE TAL:99999999999", &[]), None);
        assert_eq!(identificar("Servidor local", &[]), None);
    }

    #[test]
    fn campo_cortado_nao_derruba_o_programa() {
        let der = der_com_cnpj("99999001000100");
        assert_eq!(cnpj_icp_brasil(&der[..der.len() - 3]), None);
    }
}
