//! Certificados do repositório pessoal do usuário do Windows.

#[cfg(windows)]
mod windows;

use std::cmp::Reverse;
use std::path::Path;

use chrono::NaiveDate;

use crate::erro::Resultado;
use crate::modelo::{Documento, Pessoa, sem_acento};

#[cfg(windows)]
pub(crate) use self::windows::com_certificado;

/// Prazo, em dias, a partir do qual a tela avisa que o certificado vai vencer.
const DIAS_DE_AVISO: i64 = 30;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Certificado {
    pub empresa: String,
    /// Do titular ou, depois de `da_filial`, da filial que vai ser consultada com ele.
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
    /// O mesmo certificado, para consultar outro estabelecimento da empresa.
    pub fn da_filial(&self, cnpj: Documento) -> Self {
        Self {
            cnpj,
            ..self.clone()
        }
    }

    pub fn pessoa(&self) -> Pessoa {
        Pessoa {
            documento: self.cnpj.clone(),
            nome: self.empresa.clone(),
        }
    }

    pub fn validade_em(&self, hoje: NaiveDate) -> Validade {
        match (self.validade - hoje).num_days() {
            dias if dias < 0 => Validade::Vencido,
            dias if dias <= DIAS_DE_AVISO => Validade::VenceEm(dias),
            _ => Validade::Valido,
        }
    }

    /// Busca por qualquer parte do nome, sem diferenciar acento, ou do CNPJ, com ou sem pontos.
    pub fn combina_com(&self, busca: &str) -> bool {
        combina(&self.empresa, &self.cnpj, busca)
    }
}

pub(crate) fn combina(nome: &str, cnpj: &Documento, busca: &str) -> bool {
    let busca = simplificar(busca.trim());
    let no_cnpj = Documento(busca.clone()).normalizado();
    simplificar(nome).contains(&busca)
        || (!no_cnpj.is_empty() && cnpj.normalizado().contains(&no_cnpj))
}

/// Junta as filiais cadastradas aos certificados, em ordem. A filial que tem certificado
/// próprio usa o dela; as outras usam o da mesma empresa que vence por último.
pub fn com_filiais<'a>(
    certificados: &[Certificado],
    filiais: impl IntoIterator<Item = &'a String>,
) -> Vec<Certificado> {
    let mut lista = certificados.to_vec();
    for cnpj in filiais {
        let cnpj = Documento(cnpj.clone());
        if certificados.iter().any(|c| c.cnpj == cnpj) {
            continue;
        }
        let da_empresa = certificados
            .iter()
            .filter(|c| cnpj.e_outro_estabelecimento_de(&c.cnpj))
            .max_by_key(|c| c.validade);
        lista.extend(da_empresa.map(|c| c.da_filial(cnpj)));
    }
    ordenar(&mut lista);
    lista
}

/// Ordem alfabética, sem diferenciar maiúscula nem acento. Na mesma empresa, o que vence
/// por último vem primeiro.
pub fn ordenar(lista: &mut [Certificado]) {
    lista.sort_by_cached_key(|c| {
        (
            simplificar(&c.empresa),
            c.cnpj.normalizado(),
            Reverse(c.validade),
        )
    });
}

/// Em minúsculas e sem acento.
pub(crate) fn simplificar(texto: &str) -> String {
    texto.to_lowercase().chars().map(sem_acento).collect()
}

/// Certificados de empresa com chave privada, inclusive os vencidos.
#[cfg(windows)]
pub fn listar() -> Resultado<Vec<Certificado>> {
    self::windows::listar()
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

    fn da_empresa(empresa: &str, cnpj: &str, ano: i32) -> Certificado {
        Certificado {
            empresa: empresa.into(),
            cnpj: Documento(cnpj.into()),
            validade: NaiveDate::from_ymd_opt(ano, 1, 1).unwrap(),
            impressao_digital: Vec::new(),
        }
    }

    #[test]
    fn ordem_alfabetica_ignora_acento_e_maiuscula() {
        let mut lista = vec![
            da_empresa("ZELADORIA TESTE", "99999001000100", 2027),
            da_empresa("Água Fictícia", "99999002000100", 2027),
            da_empresa("oficina exemplo", "99999003000100", 2027),
            da_empresa("OFICINA EXEMPLO", "99999003000100", 2028),
            da_empresa("ABACATE MODELO", "99999004000100", 2027),
        ];
        ordenar(&mut lista);
        let nomes: Vec<_> = lista.iter().map(|c| c.empresa.as_str()).collect();
        assert_eq!(
            nomes,
            [
                "ABACATE MODELO",
                "Água Fictícia",
                "OFICINA EXEMPLO",
                "oficina exemplo",
                "ZELADORIA TESTE"
            ]
        );
    }

    #[test]
    fn filial_usa_o_certificado_da_empresa() {
        let certificados = [
            da_empresa("PADARIA MODELO", "99999001000159", 2027),
            da_empresa("PADARIA MODELO", "99999001000159", 2028),
            da_empresa("PADARIA MODELO", "99999001000310", 2026),
            da_empresa("OFICINA EXEMPLO", "99999002000101", 2029),
        ];
        let filiais = ["99999001000230", "99999001000310", "99999009000274"].map(String::from);
        let lista: Vec<_> = com_filiais(&certificados, &filiais)
            .into_iter()
            .map(|c| (c.cnpj.0, c.validade.format("%Y").to_string()))
            .collect();
        let esperado = [
            ("99999002000101", "2029"),
            ("99999001000159", "2028"),
            ("99999001000159", "2027"),
            ("99999001000230", "2028"),
            ("99999001000310", "2026"),
        ];
        assert_eq!(lista, esperado.map(|(a, b)| (a.into(), b.into())));
    }

    #[test]
    fn busca_por_nome_ou_cnpj() {
        let clinica = da_empresa("CLÍNICA FICTÍCIA S/S", "99999003000100", 2027);
        for busca in ["", "clinica", "Fictícia", "99.999.003", "0001-00", " s/s "] {
            assert!(clinica.combina_com(busca), "{busca}");
        }
        for busca in ["padaria", "99.999.004", "-"] {
            assert!(!clinica.combina_com(busca), "{busca}");
        }
    }

    #[test]
    fn campo_cortado_nao_derruba_o_programa() {
        let der = der_com_cnpj("99999001000100");
        assert_eq!(cnpj_icp_brasil(&der[..der.len() - 3]), None);
    }
}
