//! Caminhos dentro da pasta principal:
//! `Empresa - CNPJ\2026-11\Tomadas\NFSe 418 - Prestador.xml`

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::erro::{Erro, Resultado};
use crate::modelo::{Competencia, Documento, Nota, Pessoa, Tipo};
use crate::xml;

/// O Windows costuma recusar caminhos com mais de 260 caracteres, então os nomes são cortados.
const TAMANHO_DO_NOME: usize = 60;

/// Acha a pasta pelo CNPJ, mesmo que a razão social tenha mudado, ou monta uma nova.
/// Não cria a pasta.
pub fn pasta_da_empresa(principal: &Path, empresa: &Pessoa) -> Resultado<PathBuf> {
    let cnpj = empresa.documento.normalizado();
    let final_do_nome = format!(" - {cnpj}");
    let mut existentes = Vec::new();
    for item in fs::read_dir(principal).map_err(|_| Erro::PastaInacessivel)? {
        let item = item.map_err(|_| Erro::PastaInacessivel)?;
        let nome = item.file_name().to_string_lossy().into_owned();
        if (nome == cnpj || nome.ends_with(&final_do_nome)) && item.path().is_dir() {
            existentes.push(item.path());
        }
    }
    // Se alguém criou duas para o mesmo CNPJ, usa sempre a mesma.
    existentes.sort();
    Ok(existentes.into_iter().next().unwrap_or_else(|| {
        principal.join(match limpar(&empresa.nome) {
            nome if nome.is_empty() => cnpj,
            nome => nome + &final_do_nome,
        })
    }))
}

/// O contrário de `pasta_da_empresa`: de quem é a pasta com esse nome.
pub fn empresa_da_pasta(pasta: &str) -> Option<Pessoa> {
    let (nome, documento) = pasta.rsplit_once(" - ").unwrap_or(("", pasta));
    let documento = Documento(documento.into());
    let puro = documento.normalizado();
    let e_documento = matches!(puro.len(), 11 | 14) && puro == documento.0;
    // Os dígitos verificadores são números mesmo no CNPJ com letras.
    if !e_documento || !puro.ends_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let nome = if nome.is_empty() {
        documento.formatado()
    } else {
        nome.into()
    };
    Some(Pessoa { documento, nome })
}

pub fn pasta_da_nota(empresa: &Path, competencia: Competencia, tipo: Tipo) -> PathBuf {
    empresa.join(competencia.to_string()).join(match tipo {
        Tipo::Prestada => "Prestadas",
        Tipo::Tomada => "Tomadas",
        Tipo::Intermediada => "Intermediadas",
    })
}

/// Nome sem extensão, sem caracteres proibidos no Windows. `empresa` é quem consulta;
/// o nome usado é o da outra parte.
pub fn nome_do_arquivo(nota: &Nota, empresa: &Documento) -> String {
    let outra_parte = match xml::tipo_para(nota, empresa) {
        Some(Tipo::Prestada) => nota.tomador.as_ref(),
        _ => Some(&nota.prestador),
    };
    let numero = limpar(&nota.numero);
    match outra_parte.map(|p| limpar(&p.nome)) {
        Some(nome) if !nome.is_empty() => format!("NFSe {numero} - {nome}"),
        _ => format!("NFSe {numero}"),
    }
}

fn limpar(nome: &str) -> String {
    let trocado: String = nome
        .chars()
        .map(|c| match c {
            '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '-',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    let junto = trocado.split_whitespace().collect::<Vec<_>>().join(" ");
    let cortado: String = junto.chars().take(TAMANHO_DO_NOME).collect();
    // O Windows ignora ponto e espaço no fim do nome.
    cortado.trim_matches(['.', ' ']).to_string()
}

/// Grava em arquivo temporário e renomeia: uma queda no meio não deixa arquivo pela metade.
pub(crate) fn gravar(destino: &Path, conteudo: &[u8]) -> Resultado<()> {
    let pasta = destino.parent().ok_or(Erro::PastaInacessivel)?;
    fs::create_dir_all(pasta)?;
    let mut nome = destino.file_name().unwrap_or_default().to_os_string();
    nome.push(".parcial");
    let temporario = pasta.join(nome);
    let gravado = File::create(&temporario)
        .and_then(|mut arquivo| {
            arquivo.write_all(conteudo)?;
            arquivo.sync_all()
        })
        .and_then(|()| fs::rename(&temporario, destino));
    if gravado.is_err() {
        let _ = fs::remove_file(&temporario);
    }
    Ok(gravado?)
}

#[cfg(test)]
mod testes {
    use super::*;

    fn empresa(nome: &str) -> Pessoa {
        Pessoa {
            documento: Documento("99999001000100".into()),
            nome: nome.into(),
        }
    }

    #[test]
    fn mudanca_de_razao_social_usa_a_mesma_pasta() {
        let principal = tempfile::tempdir().unwrap();
        let antes = pasta_da_empresa(principal.path(), &empresa("Padaria Modelo Ltda")).unwrap();
        assert_eq!(
            antes,
            principal
                .path()
                .join("Padaria Modelo Ltda - 99999001000100")
        );
        fs::create_dir(&antes).unwrap();
        let depois = pasta_da_empresa(principal.path(), &empresa("Padaria Nova S/A")).unwrap();
        assert_eq!(depois, antes);
    }

    #[test]
    fn pasta_principal_inexistente_da_erro() {
        let principal = tempfile::tempdir().unwrap();
        assert!(matches!(
            pasta_da_empresa(&principal.path().join("nao existe"), &empresa("X")),
            Err(Erro::PastaInacessivel)
        ));
    }

    #[test]
    fn limpa_nomes_dificeis() {
        assert_eq!(limpar("  A/B:  C\n D. "), "A-B- C D");
        assert_eq!(limpar("..\\..\\x"), "-..-x");
        assert_eq!(limpar(&"ç".repeat(200)).chars().count(), TAMANHO_DO_NOME);
    }

    #[test]
    fn gravar_substitui_e_nao_deixa_resto() {
        let pasta = tempfile::tempdir().unwrap();
        let destino = pasta.path().join("a").join("b.xml");
        gravar(&destino, b"1").unwrap();
        gravar(&destino, b"2").unwrap();
        assert_eq!(fs::read(&destino).unwrap(), b"2");
        assert_eq!(fs::read_dir(destino.parent().unwrap()).unwrap().count(), 1);
    }
}
