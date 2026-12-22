//! Junta consulta, gravação e PDF. Roda em outra thread e avisa a tela por um canal.
//!
//! O download tem duas fases. A primeira guarda tudo o que o Portal mandou na pasta de
//! controle e avança o NSU. A segunda leva as notas pedidas para a pasta da empresa. Se o
//! programa cair entre as duas, a próxima execução termina o que ficou pendente.

use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::time::Duration;

use chrono::{DateTime, Local, TimeDelta};

use crate::controle::{self, Controle, Gravada};
use crate::danfse;
use crate::erro::{Erro, Resultado};
use crate::modelo::{Arquivos, Competencia, FiltroNotas, Nota, Pessoa, Situacao, Tipo};
use crate::pastas::{self, gravar};
use crate::portal::{DocumentoBaixado, Portal, TipoDocumento};
use crate::xml;

const TENTATIVAS: u32 = 6;
/// Pedido de espera maior que este encerra o download, em vez de deixar a pessoa olhando.
const MAIOR_ESPERA: Duration = Duration::from_secs(15 * 60);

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
    /// O Portal não respondeu ou pediu pausa. O download continua depois da espera.
    Aguardando {
        espera: Duration,
    },
    NotasBaixadas {
        total: usize,
        da_competencia: usize,
    },
    /// Notas da competência na pasta da empresa, e quantas novas foram para outros meses.
    XmlsGuardados {
        prestadas: usize,
        tomadas: usize,
        intermediadas: usize,
        outros_meses: usize,
    },
    GerandoPdf {
        feitos: usize,
        total: usize,
        /// `NFSe 418 - Oficina Exemplo`, a que está sendo feita.
        nome: String,
    },
}

#[derive(Debug, Clone)]
pub enum Fim {
    Concluido {
        /// Notas da competência e do tipo pedidos, inclusive as de downloads anteriores.
        notas: Vec<Nota>,
        chaves_sem_pdf: Vec<String>,
        /// Notas novas que foram para a pasta de outros meses.
        outros_meses: Vec<(Competencia, usize)>,
        /// Documentos que ficaram só na pasta de controle, porque o programa não os entendeu
        /// ou porque a empresa não aparece neles.
        nao_organizados: usize,
    },
    NenhumaNotaNova {
        liberado_em: DateTime<Local>,
    },
    Parado,
}

type GerarPdf<'a> = &'a dyn Fn(&[u8], Situacao) -> Resultado<Vec<u8>>;

/// O que os testes trocam para não esperar nem depender do PDF.
struct Meios<'a> {
    gerar_pdf: GerarPdf<'a>,
    entre_consultas: Duration,
    /// Multiplicada pelo número da tentativa.
    espera: Duration,
}

/// O NSU só avança depois que todos os XMLs do lote estão gravados.
pub fn baixar(
    portal: &dyn Portal,
    pedido: &Pedido,
    andamento: &Sender<Andamento>,
    parar: &AtomicBool,
) -> Resultado<Fim> {
    let meios = Meios {
        gerar_pdf: &danfse::gerar,
        entre_consultas: Duration::from_millis(1500),
        espera: Duration::from_secs(10),
    };
    baixar_com(&meios, portal, pedido, andamento, parar)
}

fn baixar_com(
    meios: &Meios<'_>,
    portal: &dyn Portal,
    pedido: &Pedido,
    andamento: &Sender<Andamento>,
    parar: &AtomicBool,
) -> Resultado<Fim> {
    if !pedido.pasta_principal.is_dir() {
        return Err(Erro::PastaInacessivel);
    }
    let cnpj = &pedido.empresa.documento;
    let _trava = controle::travar(&pedido.pasta_principal, cnpj)?;
    let controle = controle::carregar(&pedido.pasta_principal, cnpj)?;
    Download {
        meios,
        portal,
        pedido,
        andamento,
        parar,
        controle,
        recebeu: false,
        nao_organizados: 0,
    }
    .executar()
}

struct Download<'a> {
    meios: &'a Meios<'a>,
    portal: &'a dyn Portal,
    pedido: &'a Pedido,
    andamento: &'a Sender<Andamento>,
    parar: &'a AtomicBool,
    controle: Controle,
    recebeu: bool,
    nao_organizados: usize,
}

/// Nota lida da pasta de controle, pronta para ir para a pasta da empresa.
struct Leitura {
    nota: Nota,
    xml: Vec<u8>,
    tipo: Tipo,
    pedida: bool,
}

impl Download<'_> {
    fn executar(mut self) -> Resultado<Fim> {
        // Dentro da 1 hora não consulta, mas ainda organiza o que já está guardado.
        if self.liberado_em().is_none() && !self.consultar_tudo()? {
            return Ok(Fim::Parado);
        }
        self.organizar()
    }

    /// `Some` enquanto o Portal não aceita nova consulta.
    fn liberado_em(&self) -> Option<DateTime<Local>> {
        let agora = Local::now();
        let ultima = self.controle.sem_novidade_em?;
        let liberado = ultima + TimeDelta::hours(1);
        // Data no futuro é relógio que foi acertado: não prende a empresa.
        (ultima <= agora && agora < liberado).then_some(liberado)
    }

    /// Devolve falso se a pessoa mandou parar.
    fn consultar_tudo(&mut self) -> Resultado<bool> {
        let (mut total, mut da_competencia) = (0, 0);
        let mut conectado = false;
        loop {
            let ultimo = self.controle.ultimo_nsu;
            let Some(lote) = self.consultar(ultimo + 1)? else {
                return Ok(false);
            };
            if !conectado {
                self.avisar(Andamento::Conectado);
                conectado = true;
            }
            if lote.is_empty() {
                self.controle.sem_novidade_em = Some(Local::now());
                self.salvar()?;
                return Ok(true);
            }

            let mut maior = ultimo;
            for documento in lote.iter().filter(|d| d.nsu > ultimo) {
                maior = maior.max(documento.nsu);
                if let Some(competencia) = self.guardar(documento)? {
                    total += 1;
                    da_competencia += usize::from(competencia == self.pedido.competencia);
                }
            }
            if maior == ultimo {
                // Sem isto, a consulta se repetiria para sempre.
                return Err(Erro::Portal {
                    codigo: "resposta inesperada".into(),
                    mensagem: "o lote não traz documento depois do último baixado".into(),
                });
            }
            self.controle.ultimo_nsu = maior;
            self.salvar()?;
            self.recebeu = true;
            self.avisar(Andamento::NotasBaixadas {
                total,
                da_competencia,
            });
            if !self.esperar(self.meios.entre_consultas) {
                return Ok(false);
            }
        }
    }

    /// Repete enquanto o Portal estiver fora do ar. `None` se a pessoa mandou parar.
    fn consultar(&self, nsu: u64) -> Resultado<Option<Vec<DocumentoBaixado>>> {
        for tentativa in 1..=TENTATIVAS {
            if self.parou() {
                return Ok(None);
            }
            let erro = match self.portal.consultar(&self.pedido.empresa.documento, nsu) {
                Ok(lote) => return Ok(Some(lote)),
                Err(erro) => erro,
            };
            let pedida = match erro {
                Erro::PortalPediuPausa(pedida) => pedida,
                Erro::PortalForaDoAr | Erro::SemConexao(_) => None,
                outro => return Err(outro),
            };
            let espera = pedida.unwrap_or(self.meios.espera * tentativa);
            if tentativa == TENTATIVAS || espera > MAIOR_ESPERA {
                return Err(erro);
            }
            self.avisar(Andamento::Aguardando { espera });
            if !self.esperar(espera) {
                return Ok(None);
            }
        }
        Err(Erro::PortalForaDoAr)
    }

    /// Grava o documento na pasta de controle. Devolve a competência se for nota.
    fn guardar(&mut self, documento: &DocumentoBaixado) -> Resultado<Option<Competencia>> {
        let pasta = controle::pasta(&self.pedido.pasta_principal, &self.pedido.empresa.documento);
        let arquivo = format!("{}.xml", documento.nsu);
        match documento.tipo {
            TipoDocumento::Nota => {
                if let Ok(nota) = xml::ler_nota(&documento.xml) {
                    gravar(
                        &self.guardado(nota.competencia, &nota.chave),
                        &documento.xml,
                    )?;
                    self.controle.pendentes.insert(nota.chave, nota.competencia);
                    return Ok(Some(nota.competencia));
                }
            }
            TipoDocumento::Evento(_) => {
                if let Ok(evento) = xml::ler_evento(&documento.xml) {
                    gravar(&pasta.join("eventos").join(&arquivo), &documento.xml)?;
                    self.aplicar(evento);
                    return Ok(None);
                }
            }
        }
        gravar(&pasta.join("nao-lidos").join(&arquivo), &documento.xml)?;
        self.nao_organizados += 1;
        Ok(None)
    }

    fn aplicar(&mut self, evento: xml::Evento) {
        if evento.situacao == Situacao::Normal {
            return;
        }
        let atual = self
            .controle
            .situacoes
            .entry(evento.chave_nota.clone())
            .or_default();
        // Substituída também é cancelada, e diz mais.
        if *atual != Situacao::Substituida {
            *atual = evento.situacao;
        }
        if let Some(gravada) = self.controle.gravadas.get(&evento.chave_nota) {
            self.controle
                .pendentes
                .insert(evento.chave_nota, gravada.competencia);
        }
    }

    fn organizar(mut self) -> Resultado<Fim> {
        let empresa = pastas::pasta_da_empresa(&self.pedido.pasta_principal, &self.pedido.empresa)?;
        let mut leituras = Vec::new();
        for (chave, competencia) in self.a_organizar()? {
            match self.ler(&chave, competencia)? {
                Some(leitura) => leituras.push(leitura),
                None => {
                    self.controle.pendentes.remove(&chave);
                    self.nao_organizados += 1;
                }
            }
        }

        let mut criou = false;
        let mut outros_meses = BTreeMap::<Competencia, usize>::new();
        let (mut prestadas, mut tomadas, mut intermediadas) = (0, 0, 0);
        let mut sem_pdf_ainda = Vec::new();
        for leitura in &leituras {
            let chave = &leitura.nota.chave;
            if !leitura.pedida && !self.controle.gravadas.contains_key(chave) {
                self.controle.pendentes.remove(chave);
                continue;
            }
            if leitura.nota.competencia == self.pedido.competencia {
                match leitura.tipo {
                    Tipo::Prestada => prestadas += 1,
                    Tipo::Tomada => tomadas += 1,
                    Tipo::Intermediada => intermediadas += 1,
                }
            } else if !self.controle.gravadas.contains_key(chave) {
                *outros_meses.entry(leitura.nota.competencia).or_default() += 1;
            }
            let caminho = self.caminho(&empresa, leitura);
            if leitura.pedida && self.pedido.arquivos != Arquivos::Pdf {
                criou |= gravar_se_mudou(&com_extensao(&caminho, "xml"), &leitura.xml)?;
            }
            let pdf = com_extensao(&caminho, "pdf");
            if self.falta_pdf(leitura, &pdf) {
                sem_pdf_ainda.push((leitura, pdf));
            } else {
                self.controle.pendentes.remove(chave);
            }
        }
        // Os nomes escolhidos ficam anotados antes da parte demorada.
        self.salvar()?;
        self.avisar(Andamento::XmlsGuardados {
            prestadas,
            tomadas,
            intermediadas,
            outros_meses: outros_meses.values().sum(),
        });

        let total = sem_pdf_ainda.len();
        let mut chaves_sem_pdf = Vec::new();
        for (feitos, (leitura, destino)) in sem_pdf_ainda.into_iter().enumerate() {
            if self.parou() {
                self.salvar()?;
                return Ok(Fim::Parado);
            }
            let nome = destino.file_stem().unwrap_or_default();
            self.avisar(Andamento::GerandoPdf {
                feitos,
                total,
                nome: nome.to_string_lossy().into_owned(),
            });
            let situacao = leitura.nota.situacao;
            let gerado = (self.meios.gerar_pdf)(&leitura.xml, situacao)
                .and_then(|pdf| gravar(&destino, &pdf));
            let chave = &leitura.nota.chave;
            if gerado.is_ok() {
                criou = true;
                self.controle.pendentes.remove(chave);
                if let Some(gravada) = self.controle.gravadas.get_mut(chave) {
                    gravada.pdf = Some(situacao);
                }
            } else {
                // Continua pendente: a próxima execução tenta de novo.
                chaves_sem_pdf.push(chave.clone());
            }
        }
        if total > 0 {
            self.avisar(Andamento::GerandoPdf {
                feitos: total,
                total,
                nome: String::new(),
            });
        }
        self.salvar()?;

        if !self.recebeu
            && !criou
            && chaves_sem_pdf.is_empty()
            && let Some(liberado_em) = self.liberado_em()
        {
            return Ok(Fim::NenhumaNotaNova { liberado_em });
        }
        Ok(Fim::Concluido {
            notas: leituras
                .into_iter()
                .filter(|l| l.pedida && l.nota.competencia == self.pedido.competencia)
                .map(|l| l.nota)
                .collect(),
            chaves_sem_pdf,
            outros_meses: outros_meses.into_iter().collect(),
            nao_organizados: self.nao_organizados,
        })
    }

    /// As pendentes de qualquer mês e todas as guardadas da competência pedida.
    fn a_organizar(&self) -> Resultado<BTreeMap<String, Competencia>> {
        let mut chaves = self.controle.pendentes.clone();
        let Pedido {
            pasta_principal,
            empresa,
            competencia,
            ..
        } = self.pedido;
        for caminho in controle::xmls_guardados(pasta_principal, &empresa.documento, *competencia)?
        {
            if let Some(chave) = caminho.file_stem().and_then(|n| n.to_str()) {
                chaves.insert(chave.to_string(), *competencia);
            }
        }
        Ok(chaves)
    }

    /// `None` se a empresa não aparece na nota ou se o arquivo guardado foi estragado.
    fn ler(&self, chave: &str, competencia: Competencia) -> Resultado<Option<Leitura>> {
        let xml = match fs::read(self.guardado(competencia, chave)) {
            Ok(xml) => xml,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let Ok(mut nota) = xml::ler_nota(&xml) else {
            return Ok(None);
        };
        nota.situacao = self
            .controle
            .situacoes
            .get(&nota.chave)
            .copied()
            .unwrap_or_default();
        Ok(
            xml::tipo_para(&nota, &self.pedido.empresa.documento).map(|tipo| Leitura {
                pedida: self.pedido.notas.inclui(tipo),
                nota,
                xml,
                tipo,
            }),
        )
    }

    /// Caminho sem extensão. Na primeira vez, escolhe um nome que não esteja em uso.
    fn caminho(&mut self, empresa: &Path, leitura: &Leitura) -> PathBuf {
        let Leitura { nota, tipo, .. } = leitura;
        let pasta = pastas::pasta_da_nota(empresa, nota.competencia, *tipo);
        if let Some(gravada) = self.controle.gravadas.get(&nota.chave) {
            return pasta.join(&gravada.nome);
        }
        let mut nome = pastas::nome_do_arquivo(nota, &self.pedido.empresa.documento);
        if self.em_uso(&pasta, &nome, leitura) {
            let inicio = nota.chave.len().saturating_sub(8);
            nome = format!("{nome} - {}", &nota.chave[inicio..]);
        }
        let caminho = pasta.join(&nome);
        self.controle.gravadas.insert(
            nota.chave.clone(),
            Gravada {
                competencia: nota.competencia,
                tipo: *tipo,
                nome,
                pdf: None,
            },
        );
        caminho
    }

    fn em_uso(&self, pasta: &Path, nome: &str, leitura: &Leitura) -> bool {
        // O Windows não diferencia maiúsculas de minúsculas.
        let nome_minusculo = nome.to_lowercase();
        let anotado = self.controle.gravadas.values().any(|g| {
            g.competencia == leitura.nota.competencia
                && g.tipo == leitura.tipo
                && g.nome.to_lowercase() == nome_minusculo
        });
        // Também não passa por cima de nota que o controle não conhece.
        anotado
            || fs::read(com_extensao(&pasta.join(nome), "xml"))
                .ok()
                .and_then(|xml| xml::ler_nota(&xml).ok())
                .is_some_and(|outra| outra.chave != leitura.nota.chave)
    }

    fn falta_pdf(&self, leitura: &Leitura, destino: &Path) -> bool {
        let existe = destino.exists();
        let feito = self
            .controle
            .gravadas
            .get(&leitura.nota.chave)
            .and_then(|g| g.pdf);
        let desatualizado = feito != Some(leitura.nota.situacao);
        let quer = leitura.pedida && self.pedido.arquivos != Arquivos::Xml;
        // Nota cancelada depois refaz o PDF que já existe, mesmo que agora só peçam o XML.
        (quer && (!existe || desatualizado)) || (existe && feito.is_some() && desatualizado)
    }

    fn guardado(&self, competencia: Competencia, chave: &str) -> PathBuf {
        controle::xml_guardado(
            &self.pedido.pasta_principal,
            &self.pedido.empresa.documento,
            competencia,
            chave,
        )
    }

    fn salvar(&self) -> Resultado<()> {
        controle::salvar(
            &self.pedido.pasta_principal,
            &self.pedido.empresa.documento,
            &self.controle,
        )
    }

    fn avisar(&self, andamento: Andamento) {
        // Tela fechada não interrompe a gravação.
        let _ = self.andamento.send(andamento);
    }

    fn parou(&self) -> bool {
        self.parar.load(Ordering::Relaxed)
    }

    /// Espera em pedaços curtos. Devolve falso se a pessoa mandou parar.
    fn esperar(&self, quanto: Duration) -> bool {
        const PEDACO: Duration = Duration::from_millis(100);
        let mut falta = quanto;
        while !falta.is_zero() && !self.parou() {
            let agora = falta.min(PEDACO);
            std::thread::sleep(agora);
            falta -= agora;
        }
        !self.parou()
    }
}

/// Não usa `Path::with_extension`, que cortaria nomes com ponto, como `Exemplo S.A`.
fn com_extensao(caminho: &Path, extensao: &str) -> PathBuf {
    let mut completo = caminho.as_os_str().to_os_string();
    completo.push(".");
    completo.push(extensao);
    completo.into()
}

fn gravar_se_mudou(destino: &Path, conteudo: &[u8]) -> Resultado<bool> {
    if fs::read(destino).is_ok_and(|atual| atual == conteudo) {
        return Ok(false);
    }
    gravar(destino, conteudo)?;
    Ok(true)
}

#[cfg(test)]
mod testes;
