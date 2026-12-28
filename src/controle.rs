//! Pasta de controle, dentro da pasta principal: último NSU, XMLs guardados,
//! notas conferidas e trava da empresa.
//!
//! ```text
//! _controle
//! └─ 99999001000100
//!    ├─ controle.json
//!    ├─ trava
//!    ├─ conferidas\{chave}
//!    ├─ pdfs\{chave}.pdf
//!    ├─ notas\2026-11\{chave}.xml
//!    ├─ eventos\{nsu}.xml
//!    └─ nao-lidos\{nsu}.xml
//! ```

use std::collections::BTreeMap;
use std::fs::{self, File, TryLockError};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};

use crate::erro::{Erro, Resultado};
use crate::modelo::{Competencia, Documento, Situacao, Tipo};
use crate::pastas::gravar;

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Controle {
    pub ultimo_nsu: u64,
    /// Última consulta sem nota nova. A próxima só depois de 1 hora.
    #[serde(with = "data_e_hora")]
    pub sem_novidade_em: Option<DateTime<Local>>,
    /// Notas canceladas ou substituídas, pela chave. O evento pode chegar antes da nota.
    pub situacoes: BTreeMap<String, Situacao>,
    /// Notas que já foram para a pasta da empresa, pela chave.
    pub gravadas: BTreeMap<String, Gravada>,
    /// Notas guardadas que ainda faltam na pasta da empresa, ou que faltam atualizar.
    pub pendentes: BTreeMap<String, Competencia>,
    /// Outros estabelecimentos que já vieram na consulta deste, pelo CNPJ, com o nome.
    /// Cada um tem a sua própria pasta de controle.
    pub filiais: BTreeMap<String, String>,
}

/// Onde a nota está na pasta da empresa.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gravada {
    pub competencia: Competencia,
    pub tipo: Tipo,
    /// Sem extensão. Fica anotado para baixar de novo não mudar o nome.
    pub nome: String,
    /// Situação com que o PDF foi gerado. `None` se não há PDF.
    pub pdf: Option<Situacao>,
}

/// Pasta de controle da empresa.
pub fn pasta(principal: &Path, cnpj: &Documento) -> PathBuf {
    principal.join("_controle").join(cnpj.normalizado())
}

/// Onde o XML original da nota fica guardado, qualquer que seja a escolha de arquivos.
pub fn xml_guardado(
    principal: &Path,
    cnpj: &Documento,
    competencia: Competencia,
    chave: &str,
) -> PathBuf {
    pasta(principal, cnpj)
        .join("notas")
        .join(competencia.to_string())
        .join(format!("{chave}.xml"))
}

/// XMLs guardados da competência, em ordem de chave.
pub fn xmls_guardados(
    principal: &Path,
    cnpj: &Documento,
    competencia: Competencia,
) -> Resultado<Vec<PathBuf>> {
    let pasta = pasta(principal, cnpj)
        .join("notas")
        .join(competencia.to_string());
    let itens = match fs::read_dir(pasta) {
        Ok(itens) => itens,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.into()),
    };
    let mut arquivos = Vec::new();
    for item in itens {
        let caminho = item?.path();
        if caminho.extension().is_some_and(|e| e == "xml") {
            arquivos.push(caminho);
        }
    }
    arquivos.sort();
    Ok(arquivos)
}

/// Sem arquivo, devolve o controle vazio. Arquivo ilegível é erro, para não recomeçar do zero.
pub fn carregar(principal: &Path, cnpj: &Documento) -> Resultado<Controle> {
    match fs::read(pasta(principal, cnpj).join("controle.json")) {
        Ok(json) => serde_json::from_slice(&json)
            .map_err(|e| Erro::Arquivo(std::io::Error::new(ErrorKind::InvalidData, e))),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Controle::default()),
        Err(e) => Err(e.into()),
    }
}

/// Grava em arquivo temporário e renomeia, para uma queda não corromper o controle.
pub fn salvar(principal: &Path, cnpj: &Documento, controle: &Controle) -> Resultado<()> {
    let json =
        serde_json::to_vec_pretty(controle).map_err(|e| Erro::Arquivo(std::io::Error::other(e)))?;
    gravar(&pasta(principal, cnpj).join("controle.json"), &json)
}

/// Enquanto existir, ninguém mais baixa a mesma empresa nesta pasta.
/// Quem solta é o sistema, então uma queda do programa não deixa a empresa presa.
#[derive(Debug)]
pub struct Trava {
    _arquivo: File,
}

pub fn travar(principal: &Path, cnpj: &Documento) -> Resultado<Trava> {
    let pasta = pasta(principal, cnpj);
    fs::create_dir_all(&pasta).map_err(|_| Erro::PastaInacessivel)?;
    let arquivo = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(pasta.join("trava"))?;
    match arquivo.try_lock() {
        Ok(()) => Ok(Trava { _arquivo: arquivo }),
        Err(TryLockError::WouldBlock) => Err(Erro::EmpresaEmUso),
        Err(TryLockError::Error(e)) => Err(e.into()),
    }
}

/// Data e hora em texto, com fuso.
mod data_e_hora {
    use chrono::{DateTime, Local, SecondsFormat};
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(
        quando: &Option<DateTime<Local>>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        match quando {
            Some(q) => s.serialize_some(&q.to_rfc3339_opts(SecondsFormat::Nanos, false)),
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Option<DateTime<Local>>, D::Error> {
        Option::<String>::deserialize(d)?
            .map(|texto| DateTime::parse_from_rfc3339(&texto).map(|q| q.with_timezone(&Local)))
            .transpose()
            .map_err(D::Error::custom)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn cnpj() -> Documento {
        Documento("99999001000100".into())
    }

    #[test]
    fn salva_e_carrega() {
        let principal = tempfile::tempdir().unwrap();
        assert_eq!(
            carregar(principal.path(), &cnpj()).unwrap(),
            Controle::default()
        );
        let controle = Controle {
            ultimo_nsu: 42,
            sem_novidade_em: Some(Local::now()),
            situacoes: [("123".into(), Situacao::Cancelada)].into(),
            ..Default::default()
        };
        salvar(principal.path(), &cnpj(), &controle).unwrap();
        assert_eq!(carregar(principal.path(), &cnpj()).unwrap(), controle);
    }

    #[test]
    fn controle_ilegivel_nao_recomeca_do_zero() {
        let principal = tempfile::tempdir().unwrap();
        let pasta = pasta(principal.path(), &cnpj());
        fs::create_dir_all(&pasta).unwrap();
        fs::write(pasta.join("controle.json"), "{").unwrap();
        assert!(carregar(principal.path(), &cnpj()).is_err());
    }

    #[test]
    fn trava_so_a_mesma_empresa() {
        let principal = tempfile::tempdir().unwrap();
        let trava = travar(principal.path(), &cnpj()).unwrap();
        assert!(matches!(
            travar(principal.path(), &cnpj()),
            Err(Erro::EmpresaEmUso)
        ));
        travar(principal.path(), &Documento("99999002000100".into())).unwrap();
        drop(trava);
        travar(principal.path(), &cnpj()).unwrap();
    }
}
