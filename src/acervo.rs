//! Notas já baixadas: o que as telas de conferência leem, sem consultar o Portal.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::controle;
use crate::danfse;
use crate::erro::{Erro, Resultado};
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

/// Estabelecimento com pasta na pasta principal e os meses que ele tem, do mais recente para o
/// mais antigo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Baixada {
    /// O nome é o da pasta, que troca os caracteres que o Windows não aceita.
    pub empresa: Pessoa,
    pub meses: Vec<Competencia>,
}

/// O que já foi baixado, pelo nome das pastas. Não abre nenhum arquivo.
pub fn baixadas(principal: &Path) -> Resultado<Vec<Baixada>> {
    let mut achadas: BTreeMap<String, Baixada> = BTreeMap::new();
    for item in fs::read_dir(principal).map_err(|_| Erro::PastaInacessivel)? {
        let item = item.map_err(|_| Erro::PastaInacessivel)?;
        let nome = item.file_name().to_string_lossy().into_owned();
        let Some(empresa) = pastas::empresa_da_pasta(&nome) else {
            continue;
        };
        // Um arquivo solto com nome parecido, ou uma pasta sem permissão, não é empresa.
        let Ok(dentro) = fs::read_dir(item.path()) else {
            continue;
        };
        let meses = dentro
            .flatten()
            .filter(|mes| mes.path().is_dir())
            .filter_map(|mes| Competencia::da_pasta(&mes.file_name().to_string_lossy()));
        let cnpj = empresa.documento.normalizado();
        let baixada = achadas.entry(cnpj).or_insert_with(|| Baixada {
            empresa,
            meses: Vec::new(),
        });
        baixada.meses.extend(meses);
    }
    let mut lista: Vec<Baixada> = achadas.into_values().collect();
    lista.retain_mut(|baixada| {
        baixada.meses.sort_by(|a, b| b.cmp(a));
        baixada.meses.dedup();
        !baixada.meses.is_empty()
    });
    Ok(lista)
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

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn acha_o_que_ja_foi_baixado_pelas_pastas() {
        let principal = tempfile::tempdir().unwrap();
        for pasta in [
            "Padaria - Modelo Ltda - 99999001000100/2026-09/Tomadas",
            "Padaria - Modelo Ltda - 99999001000100/2026-11/Tomadas",
            "Padaria - Modelo Ltda - 99999001000100/rascunho",
            "99999001000230/2026-10/Prestadas",
            "Sem nota - 99999002000100",
            "Outra coisa/2026-11",
            "_controle/99999003000100/notas/2026-11",
        ] {
            fs::create_dir_all(principal.path().join(pasta)).unwrap();
        }
        fs::write(principal.path().join("Arquivo - 99999004000100"), "").unwrap();
        let lista = baixadas(principal.path()).unwrap();
        let resumo: Vec<_> = lista
            .iter()
            .map(|b| {
                let meses: Vec<_> = b.meses.iter().map(|m| m.to_string()).collect();
                (b.empresa.nome.as_str(), meses.join(" "))
            })
            .collect();
        assert_eq!(
            resumo,
            [
                ("Padaria - Modelo Ltda", "2026-11 2026-09".to_string()),
                ("99.999.001/0002-30", "2026-10".to_string()),
            ]
        );
    }
}
