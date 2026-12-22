//! Notas já baixadas: o que as telas de conferência leem, sem consultar o Portal.

use std::collections::BTreeSet;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::controle;
use crate::danfse;
use crate::erro::Resultado;
use crate::modelo::{Competencia, Documento, Nota, Pessoa, Tipo};
use crate::pastas::{self, gravar};
use crate::xml;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guardada {
    pub nota: Nota,
    pub tipo: Tipo,
    pub conferida: bool,
    /// Falso se a nota ficou só na pasta de controle, porque o tipo dela não foi pedido.
    pub na_pasta: bool,
    pub xml: PathBuf,
    /// PDF na pasta da empresa, se existir.
    pub pdf: Option<PathBuf>,
}

impl Guardada {
    /// Quem aparece ao lado da empresa consultada: o tomador da prestada, o prestador da tomada.
    pub fn outra_parte(&self) -> &str {
        outra_parte(&self.nota, self.tipo)
    }
}

pub fn outra_parte(nota: &Nota, tipo: Tipo) -> &str {
    match tipo {
        Tipo::Prestada => nota
            .tomador
            .as_ref()
            .map_or("Tomador não informado", |t| &t.nome),
        _ => &nota.prestador.nome,
    }
}

/// Notas da competência, da mais recente para a mais antiga.
pub fn listar(
    principal: &Path,
    empresa: &Pessoa,
    competencia: Competencia,
) -> Resultado<Vec<Guardada>> {
    let cnpj = &empresa.documento;
    let controle = controle::carregar(principal, cnpj)?;
    let conferidas = conferidas(principal, cnpj)?;
    let da_empresa = pastas::pasta_da_empresa(principal, empresa)?;
    let mut notas = Vec::new();
    for arquivo in controle::xmls_guardados(principal, cnpj, competencia)? {
        let Ok(mut nota) = xml::ler_nota(&fs::read(&arquivo)?) else {
            continue;
        };
        let Some(tipo) = xml::tipo_para(&nota, cnpj) else {
            continue;
        };
        nota.situacao = controle
            .situacoes
            .get(&nota.chave)
            .copied()
            .unwrap_or_default();
        let gravada = controle.gravadas.get(&nota.chave);
        let pdf = gravada
            .map(|g| {
                pastas::pasta_da_nota(&da_empresa, competencia, tipo)
                    .join(format!("{}.pdf", g.nome))
            })
            .filter(|pdf| pdf.is_file());
        notas.push(Guardada {
            conferida: conferidas.contains(&nota.chave),
            na_pasta: gravada.is_some(),
            xml: arquivo,
            tipo,
            pdf,
            nota,
        });
    }
    notas.sort_by(|a, b| {
        let ordem = |g: &Guardada| (g.nota.emissao, g.nota.numero.clone());
        ordem(b).cmp(&ordem(a))
    });
    Ok(notas)
}

/// Um arquivo vazio por nota conferida. Assim, marcar durante um download ou em dois
/// computadores ao mesmo tempo não apaga a marcação de ninguém.
fn pasta_das_conferidas(principal: &Path, cnpj: &Documento) -> PathBuf {
    controle::pasta(principal, cnpj).join("conferidas")
}

fn conferidas(principal: &Path, cnpj: &Documento) -> Resultado<BTreeSet<String>> {
    match fs::read_dir(pasta_das_conferidas(principal, cnpj)) {
        Ok(itens) => Ok(itens
            .flatten()
            .filter_map(|item| item.file_name().into_string().ok())
            .collect()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(BTreeSet::new()),
        Err(e) => Err(e.into()),
    }
}

pub fn marcar_conferida(
    principal: &Path,
    cnpj: &Documento,
    chave: &str,
    conferida: bool,
) -> Resultado<()> {
    let pasta = pasta_das_conferidas(principal, cnpj);
    if conferida {
        fs::create_dir_all(&pasta)?;
        fs::write(pasta.join(chave), "")?;
        return Ok(());
    }
    match fs::remove_file(pasta.join(chave)) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

/// Caminho de um PDF para abrir fora do programa. Se a pessoa salvou só o XML, gera uma
/// cópia na pasta de controle.
pub fn pdf_para_abrir(
    principal: &Path,
    cnpj: &Documento,
    guardada: &Guardada,
) -> Resultado<PathBuf> {
    if let Some(pdf) = &guardada.pdf {
        return Ok(pdf.clone());
    }
    let destino = controle::pasta(principal, cnpj)
        .join("pdfs")
        .join(format!("{}.pdf", guardada.nota.chave));
    let pdf = danfse::gerar(&fs::read(&guardada.xml)?, guardada.nota.situacao)?;
    gravar(&destino, &pdf)?;
    Ok(destino)
}
