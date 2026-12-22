//! Junta consulta, gravação e PDF. Roda em outra thread e avisa a tela por um canal.

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Sender;

use chrono::{DateTime, Local};

use crate::erro::Resultado;
use crate::modelo::{Arquivos, Competencia, FiltroNotas, Nota, Pessoa};
use crate::portal::Portal;

#[derive(Debug, Clone)]
pub struct Pedido {
    pub pasta_principal: PathBuf,
    pub empresa: Pessoa,
    pub competencia: Competencia,
    pub notas: FiltroNotas,
    pub arquivos: Arquivos,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Andamento {
    Conectado,
    NotasBaixadas { total: usize, da_competencia: usize },
    XmlsGuardados,
    GerandoPdf { feitos: usize, total: usize },
}

#[derive(Debug, Clone)]
pub enum Fim {
    Concluido {
        notas: Vec<Nota>,
        chaves_sem_pdf: Vec<String>,
    },
    NenhumaNotaNova {
        liberado_em: DateTime<Local>,
    },
    Parado,
}

/// O NSU só avança depois que todos os XMLs do lote estão gravados.
pub fn baixar(
    _portal: &dyn Portal,
    _pedido: &Pedido,
    _andamento: &Sender<Andamento>,
    _parar: &AtomicBool,
) -> Resultado<Fim> {
    todo!("etapa 2")
}
