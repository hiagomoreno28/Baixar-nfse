//! O que o programa pede ao Windows. Separado das telas para elas rodarem, nos testes e na
//! demonstração, com empresas fictícias.

use std::path::{Path, PathBuf};

use crate::certificado::{self, Certificado};
use crate::config;
use crate::erro::Resultado;
use crate::portal::{PRODUCAO, Portal, PortalNacional};

pub trait Servicos: Send + Sync {
    fn config(&self) -> PathBuf;
    fn listar_certificados(&self) -> Resultado<Vec<Certificado>>;
    fn escolher_certificado(&self) -> Resultado<Option<Certificado>>;
    fn conferir_certificado(&self, arquivo: &Path, senha: &str) -> Resultado<Certificado>;
    fn importar_certificado(&self, arquivo: &Path, senha: &str) -> Resultado<Certificado>;
    fn portal(&self, certificado: Certificado) -> Box<dyn Portal>;
    fn escolher_pasta(&self) -> Option<PathBuf>;
    fn escolher_arquivo(&self, tipo: &str, extensoes: &[&str]) -> Option<PathBuf>;
    fn salvar_planilha(&self, nome: &str) -> Option<PathBuf>;
    /// Abre a pasta ou o arquivo no programa padrão.
    fn abrir(&self, caminho: &Path) -> Resultado<()>;
}

pub struct DoWindows;

impl Servicos for DoWindows {
    fn config(&self) -> PathBuf {
        config::caminho()
    }

    fn listar_certificados(&self) -> Resultado<Vec<Certificado>> {
        certificado::listar()
    }

    fn escolher_certificado(&self) -> Resultado<Option<Certificado>> {
        certificado::escolher()
    }

    fn conferir_certificado(&self, arquivo: &Path, senha: &str) -> Resultado<Certificado> {
        certificado::conferir(arquivo, senha)
    }

    fn importar_certificado(&self, arquivo: &Path, senha: &str) -> Resultado<Certificado> {
        certificado::importar(arquivo, senha)
    }

    fn portal(&self, certificado: Certificado) -> Box<dyn Portal> {
        Box::new(PortalNacional {
            endereco: PRODUCAO,
            certificado,
        })
    }

    fn escolher_pasta(&self) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .set_title("Escolher a pasta principal")
            .pick_folder()
    }

    fn escolher_arquivo(&self, tipo: &str, extensoes: &[&str]) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .add_filter(tipo, extensoes)
            .pick_file()
    }

    fn salvar_planilha(&self, nome: &str) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .add_filter("Planilha do Excel", &["xlsx"])
            .set_file_name(nome)
            .save_file()
    }

    fn abrir(&self, caminho: &Path) -> Resultado<()> {
        Ok(open::that_detached(caminho)?)
    }
}
