//! Windows e Portal de mentira, com empresas fictícias, para rodar as telas em qualquer
//! computador. Usado em `tests/telas.rs` e `examples/demonstracao.rs`.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use baixar_nfse::certificado::{self, Certificado};
use baixar_nfse::erro::{Erro, Resultado};
use baixar_nfse::modelo::{Competencia, Documento};
use baixar_nfse::portal::{DocumentoBaixado, Portal, TipoDocumento};
use baixar_nfse::servicos::Servicos;
use chrono::{Days, Local};

const NOTA: &str = include_str!("../exemplos/nota.xml");
const CANCELAMENTO: &str = include_str!("../exemplos/cancelamento.xml");
const CHAVE: &str = "99999991299999006000100000000000051226110000005120";
const PADARIA: &str = "99999001000100";
const FILIAL: &str = "99999001000230";

/// Senha que abre o .pfx de mentira.
pub const SENHA: &str = "teste";

pub struct Ficticio {
    pub base: PathBuf,
    /// Demora de cada consulta, para dar tempo de ver a tela Baixando.
    pub demora: Duration,
    pub quantas: u32,
    /// Notas tomadas pela filial, que vêm na consulta da matriz.
    pub da_filial: u32,
    /// A filial 0002 tem notas próprias, que só vêm na consulta pelo CNPJ dela.
    pub tem_filial: bool,
    pub abertos: Mutex<Vec<PathBuf>>,
}

impl Ficticio {
    pub fn em(base: &Path) -> Self {
        Self {
            base: base.into(),
            demora: Duration::ZERO,
            quantas: 12,
            da_filial: 0,
            tem_filial: false,
            abertos: Mutex::default(),
        }
    }

    pub fn principal(&self) -> PathBuf {
        self.base.join("NFS-e")
    }
}

fn certificado(empresa: &str, cnpj: &str, dias: i64) -> Certificado {
    let hoje = Local::now().date_naive();
    let distancia = Days::new(dias.unsigned_abs());
    Certificado {
        empresa: empresa.into(),
        cnpj: Documento(cnpj.into()),
        validade: if dias < 0 {
            hoje - distancia
        } else {
            hoje + distancia
        },
        impressao_digital: cnpj.into(),
    }
}

impl Servicos for Ficticio {
    fn config(&self) -> PathBuf {
        self.base.join("config.json")
    }

    fn listar_certificados(&self) -> Resultado<Vec<Certificado>> {
        let mut lista = vec![
            certificado("Padaria Modelo Ltda", PADARIA, 235),
            certificado("Oficina Exemplo Ltda", "99999002000100", 70),
            certificado("Clínica Fictícia S/S", "99999003000100", 18),
            certificado("Transportes Teste ME", "99999004000100", -22),
        ];
        certificado::ordenar(&mut lista);
        Ok(lista)
    }

    fn conferir_certificado(&self, _: &Path, senha: &str) -> Resultado<Certificado> {
        if senha != SENHA {
            return Err(Erro::SenhaIncorreta);
        }
        Ok(certificado("Oficina Exemplo Ltda", "99999002000100", 70))
    }

    fn importar_certificado(&self, arquivo: &Path, senha: &str) -> Resultado<Certificado> {
        self.conferir_certificado(arquivo, senha)
    }

    fn portal(&self, _: Certificado) -> Box<dyn Portal> {
        Box::new(PortalFicticio {
            documentos: documentos(self.quantas, self.da_filial),
            da_filial: if self.tem_filial {
                documentos(0, 5)
            } else {
                vec![]
            },
            demora: self.demora,
        })
    }

    fn escolher_pasta(&self) -> Option<PathBuf> {
        std::fs::create_dir_all(self.principal()).unwrap();
        Some(self.principal())
    }

    fn escolher_arquivo(&self, _: &str, extensoes: &[&str]) -> Option<PathBuf> {
        if extensoes.contains(&"pfx") {
            return Some(self.base.join("oficina-exemplo.pfx"));
        }
        let arquivo = self.base.join("acompanhamento-entradas.csv");
        std::fs::write(&arquivo, relatorio()).unwrap();
        Some(arquivo)
    }

    fn salvar_planilha(&self, nome: &str) -> Option<PathBuf> {
        Some(self.base.join(nome))
    }

    fn abrir(&self, caminho: &Path) -> Resultado<()> {
        assert!(caminho.exists());
        self.abertos.lock().unwrap().push(caminho.into());
        Ok(())
    }
}

/// O mês que a tela sugere.
pub fn competencia() -> Competencia {
    Competencia::de(Local::now().date_naive()).anterior()
}

struct PortalFicticio {
    documentos: Vec<DocumentoBaixado>,
    /// O que vem quando a consulta é pelo CNPJ da filial.
    da_filial: Vec<DocumentoBaixado>,
    demora: Duration,
}

impl Portal for PortalFicticio {
    fn intervalo(&self) -> Duration {
        Duration::ZERO
    }

    fn consultar(&self, cnpj: &Documento, nsu: u64) -> Resultado<Vec<DocumentoBaixado>> {
        let documentos = match cnpj.0.as_str() {
            PADARIA => &self.documentos,
            FILIAL => &self.da_filial,
            // Na procura de filiais são muitas seguidas.
            _ => {
                std::thread::sleep(self.demora / 6);
                return Ok(vec![]);
            }
        };
        std::thread::sleep(self.demora);
        let novos = documentos.iter().filter(|d| d.nsu >= nsu);
        Ok(novos.take(50).cloned().collect())
    }
}

const OUTRAS: [(&str, &str, &str); 6] = [
    ("Contábil Amostra S/S", "99999006000100", "1450.00"),
    ("Oficina Exemplo Ltda", "99999002000100", "890.00"),
    ("Gráfica Amostra Ltda", "99999007000100", "1280.00"),
    ("Hotel Simulado Ltda", "99999008000100", "2300.00"),
    ("Software Ensaio S/A", "99999009000100", "459.90"),
    ("Limpeza Teste ME", "99999010000100", "640.00"),
];

/// A cada três notas, uma é prestada pela Padaria. A quarta foi cancelada.
fn documentos(quantas: u32, da_filial: u32) -> Vec<DocumentoBaixado> {
    let mes = competencia();
    let mut lista: Vec<DocumentoBaixado> = (0..quantas)
        .map(|i| {
            let (nome, cnpj, valor) = OUTRAS[i as usize % OUTRAS.len()];
            let mut xml = NOTA
                .replace(CHAVE, &chave(i))
                .replace("<nNFSe>512<", &format!("<nNFSe>{}<", 512 + i))
                .replace("2026-11-30", &format!("{mes}-{:02}", i % 27 + 1))
                .replace("2026-12-02T", &format!("{mes}-{:02}T", i % 27 + 1));
            if i > 0 {
                xml = xml
                    .replace("<vServ>1450.00<", &format!("<vServ>{valor}<"))
                    .replace("<vRetCSLL>67.43<", "<vRetCSLL>0.00<")
                    .replace("Contábil Amostra S/S", nome)
                    .replace("99999006000100</CNPJ>", &format!("{cnpj}</CNPJ>"));
            }
            if i % 3 == 2 {
                xml = xml
                    .replace(&format!("{cnpj}</CNPJ>"), "troca</CNPJ>")
                    .replace(&format!("{PADARIA}</CNPJ>"), &format!("{cnpj}</CNPJ>"))
                    .replace("troca</CNPJ>", &format!("{PADARIA}</CNPJ>"))
                    .replace(&format!("<xNome>{nome}<"), "<xNome>troca<")
                    .replace("Padaria Modelo Ltda", nome)
                    .replace("<xNome>troca<", "<xNome>Padaria Modelo Ltda<");
            }
            documento(u64::from(i) + 1, i, TipoDocumento::Nota, xml)
        })
        .collect();
    lista.push(documento(
        u64::from(quantas) + 1,
        3,
        TipoDocumento::Evento("CANCELAMENTO".into()),
        CANCELAMENTO.replace(CHAVE, &chave(3)),
    ));
    for i in quantas..quantas + da_filial {
        let xml = NOTA
            .replace(CHAVE, &chave(i))
            .replace("<nNFSe>512<", &format!("<nNFSe>{}<", 512 + i))
            .replace("2026-11-30", &format!("{mes}-15"))
            .replace("2026-12-02T", &format!("{mes}-15T"))
            .replace(PADARIA, FILIAL);
        lista.push(documento(u64::from(i) + 2, i, TipoDocumento::Nota, xml));
    }
    lista
}

fn chave(i: u32) -> String {
    format!("{}{i:03}", &CHAVE[..47])
}

fn documento(nsu: u64, i: u32, tipo: TipoDocumento, xml: String) -> DocumentoBaixado {
    DocumentoBaixado {
        nsu,
        chave: chave(i),
        tipo,
        xml: xml.into_bytes(),
    }
}

/// A 512 confere, a 513 está com outro valor e a 61 só existe no Domínio.
fn relatorio() -> String {
    let mes = competencia().com_barra();
    format!(
        "Data;Nota;Espécie;Fornecedor;Valor Contábil\n\
         01/{mes};512;39;CONTABIL AMOSTRA;1.450,00\n\
         02/{mes};513;39;OFICINA EXEMPLO;980,00\n\
         05/{mes};61;39;FRETE HIPOTETICO;320,00\n"
    )
}
