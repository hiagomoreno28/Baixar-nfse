//! Junta consulta, gravação e PDF. Roda em outra thread e avisa a tela por um canal.
//!
//! O download tem duas fases. A primeira guarda tudo o que o Portal mandou na pasta de
//! controle e avança o NSU. A segunda leva as notas pedidas para a pasta da empresa. Se o
//! programa cair entre as duas, a próxima execução termina o que ficou pendente.
//!
//! A consulta de um CNPJ pode trazer notas de outros estabelecimentos da mesma empresa. Entre
//! as duas fases, cada nota vai para o controle do estabelecimento que aparece nela, e a
//! segunda fase roda para cada um, como se ele tivesse sido baixado sozinho.
//!
//! Quem quer matriz e filiais juntas manda as filiais em `baixar`. Cada uma é consultada
//! pelo CNPJ dela, uma depois da outra, e a que falhar não impede as outras.
//!
//! O Portal não informa quais filiais existem. Com `procurar_filiais`, o programa pergunta por
//! um número depois do outro e baixa as que tiverem nota. Se a pessoa disse quantas são, para
//! assim que achar todas.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::time::Duration;

use chrono::{DateTime, Local, TimeDelta};

use crate::controle::{self, Controle, Gravada, Trava};
use crate::danfse;
use crate::erro::{Erro, Resultado};
use crate::modelo::{Arquivos, Competencia, Documento, FiltroNotas, Nota, Pessoa, Situacao, Tipo};
use crate::pastas::{self, gravar};
use crate::portal::{DocumentoBaixado, Portal, TipoDocumento};
use crate::xml;

const TENTATIVAS: u32 = 6;
/// Quantos números seguidos sem nota encerram a procura de filiais.
const SEM_FILIAL: u32 = 15;
/// Pedido de espera maior que este encerra o download, em vez de deixar a pessoa olhando.
const MAIOR_ESPERA: Duration = Duration::from_secs(15 * 60);

#[derive(Debug, Clone)]
pub struct Pedido {
    pub pasta_principal: PathBuf,
    pub empresa: Pessoa,
    pub competencia: Competencia,
    pub notas: FiltroNotas,
    pub arquivos: Arquivos,
    pub procurar_filiais: Procurar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Procurar {
    Nao,
    /// Até passar por vários números seguidos sem nota.
    Todas,
    /// Quantas a empresa tem, sem contar a matriz.
    Quantas(u32),
}

/// Outro estabelecimento a consultar no mesmo download.
pub struct Outro {
    pub empresa: Pessoa,
    pub portal: Box<dyn Portal>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Andamento {
    /// Só quando há mais de um estabelecimento.
    Consultando(Pessoa),
    ProcurandoFilial(Documento),
    FilialAchada(Documento),
    /// Passou por todos os números, tendo achado ou não.
    ProcuraConcluida,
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
        /// Outros estabelecimentos: os que foram pedidos e os que têm notas da competência.
        filiais: Vec<DaFilial>,
        /// Estabelecimentos pedidos que não puderam ser consultados, com o motivo.
        falhas: Vec<(Pessoa, String)>,
        /// Por que a procura de filiais não terminou.
        falha_da_procura: Option<String>,
        /// Documentos que ficaram só na pasta de controle, porque o programa não os entendeu
        /// ou porque a empresa não aparece neles.
        nao_organizados: usize,
    },
    NenhumaNotaNova {
        liberado_em: DateTime<Local>,
    },
    Parado,
}

/// O que foi para a pasta de outro estabelecimento da empresa consultada.
#[derive(Debug, Clone)]
pub struct DaFilial {
    pub empresa: Pessoa,
    pub notas: Vec<Nota>,
    pub chaves_sem_pdf: Vec<String>,
}

type GerarPdf<'a> = &'a dyn Fn(&[u8], Situacao) -> Resultado<Vec<u8>>;

/// O que os testes trocam para não esperar nem depender do PDF.
struct Meios<'a> {
    gerar_pdf: GerarPdf<'a>,
    /// Multiplicada pelo número da tentativa.
    espera: Duration,
}

/// O NSU só avança depois que todos os XMLs do lote estão gravados.
pub fn baixar(
    portal: &dyn Portal,
    pedido: &Pedido,
    outros: &[Outro],
    andamento: &Sender<Andamento>,
    parar: &AtomicBool,
) -> Resultado<Fim> {
    let meios = Meios {
        gerar_pdf: &danfse::gerar,
        espera: Duration::from_secs(10),
    };
    baixar_com(&meios, portal, pedido, outros, andamento, parar)
}

fn baixar_com(
    meios: &Meios<'_>,
    portal: &dyn Portal,
    pedido: &Pedido,
    outros: &[Outro],
    andamento: &Sender<Andamento>,
    parar: &AtomicBool,
) -> Resultado<Fim> {
    if !pedido.pasta_principal.is_dir() {
        return Err(Erro::PastaInacessivel);
    }
    Download::abrir(meios, portal, pedido.clone(), andamento, parar)?.executar(outros)
}

/// Um estabelecimento, travado enquanto o download dura.
struct Download<'a> {
    meios: &'a Meios<'a>,
    portal: &'a dyn Portal,
    pedido: Pedido,
    andamento: &'a Sender<Andamento>,
    parar: &'a AtomicBool,
    _trava: Trava,
    controle: Controle,
    recebeu: bool,
    /// A pessoa pediu este estabelecimento, então ele aparece no resultado mesmo sem nota.
    escolhido: bool,
    nao_organizados: usize,
}

/// Filiais com nota no Portal que ainda não eram conhecidas.
#[derive(Default)]
struct Procura {
    achadas: Vec<Documento>,
    falha: Option<String>,
}

/// Notas novas, somando os estabelecimentos.
#[derive(Default)]
struct Baixadas {
    total: usize,
    da_competencia: usize,
}

/// XMLs que já estão na pasta da empresa e o que falta fazer com eles.
struct Preparo {
    leituras: Vec<Leitura>,
    /// Posição em `leituras` e caminho do PDF.
    sem_pdf: Vec<(usize, PathBuf)>,
    outros_meses: BTreeMap<Competencia, usize>,
    criou: bool,
    chaves_sem_pdf: Vec<String>,
}

/// Nota lida da pasta de controle, pronta para ir para a pasta da empresa.
struct Leitura {
    nota: Nota,
    xml: Vec<u8>,
    tipo: Tipo,
    pedida: bool,
}

/// Segunda fase, para a empresa consultada e os outros estabelecimentos dela.
fn organizar(
    consultada: Download<'_>,
    filiais: Vec<Download<'_>>,
    falhas: Vec<(Pessoa, String)>,
    falha_da_procura: Option<String>,
) -> Resultado<Fim> {
    let mut todos = vec![consultada];
    todos.extend(filiais);
    let mut preparos = Vec::new();
    for download in &mut todos {
        preparos.push(download.gravar_xmls()?);
    }

    let pedidas = || {
        todos
            .iter()
            .zip(&preparos)
            .flat_map(|(d, p)| d.pedidas(&p.leituras))
    };
    let quantas = |tipo| pedidas().filter(|l| l.tipo == tipo).count();
    let outros_meses = preparos.iter().flat_map(|p| &p.outros_meses).fold(
        BTreeMap::<Competencia, usize>::new(),
        |mut soma, (competencia, quantas)| {
            *soma.entry(*competencia).or_default() += quantas;
            soma
        },
    );
    todos[0].avisar(Andamento::XmlsGuardados {
        prestadas: quantas(Tipo::Prestada),
        tomadas: quantas(Tipo::Tomada),
        intermediadas: quantas(Tipo::Intermediada),
        outros_meses: outros_meses.values().sum(),
    });

    let total = preparos.iter().map(|p| p.sem_pdf.len()).sum();
    let mut feitos = 0;
    for (download, preparo) in todos.iter_mut().zip(&mut preparos) {
        if !download.gerar_pdfs(preparo, &mut feitos, total)? {
            return Ok(Fim::Parado);
        }
    }
    if total > 0 {
        todos[0].avisar(Andamento::GerandoPdf {
            feitos: total,
            total,
            nome: String::new(),
        });
    }

    let nada_novo = falhas.is_empty()
        && falha_da_procura.is_none()
        && !todos.iter().any(|d| d.recebeu)
        && !preparos
            .iter()
            .any(|p| p.criou || !p.chaves_sem_pdf.is_empty());
    if nada_novo && let Some(liberado_em) = todos[0].liberado_em() {
        return Ok(Fim::NenhumaNotaNova { liberado_em });
    }
    let nao_organizados = todos.iter().map(|d| d.nao_organizados).sum();
    let mut cada_um = todos.iter().zip(preparos).map(|(download, preparo)| {
        let estabelecimento = DaFilial {
            empresa: download.pedido.empresa.clone(),
            notas: download
                .pedidas(&preparo.leituras)
                .map(|l| l.nota.clone())
                .collect(),
            chaves_sem_pdf: preparo.chaves_sem_pdf,
        };
        (estabelecimento, download.escolhido)
    });
    let Some((
        DaFilial {
            notas,
            chaves_sem_pdf,
            ..
        },
        _,
    )) = cada_um.next()
    else {
        unreachable!("a empresa consultada é sempre a primeira")
    };
    Ok(Fim::Concluido {
        notas,
        chaves_sem_pdf,
        outros_meses: outros_meses.into_iter().collect(),
        filiais: cada_um
            .filter(|(f, escolhido)| {
                let falhou = falhas.iter().any(|(e, _)| *e == f.empresa);
                *escolhido && !falhou || !f.notas.is_empty() || !f.chaves_sem_pdf.is_empty()
            })
            .map(|(f, _)| f)
            .collect(),
        falhas,
        falha_da_procura,
        nao_organizados,
    })
}

impl<'a> Download<'a> {
    fn abrir(
        meios: &'a Meios<'a>,
        portal: &'a dyn Portal,
        pedido: Pedido,
        andamento: &'a Sender<Andamento>,
        parar: &'a AtomicBool,
    ) -> Resultado<Self> {
        let cnpj = &pedido.empresa.documento;
        let trava = controle::travar(&pedido.pasta_principal, cnpj)?;
        let controle = controle::carregar(&pedido.pasta_principal, cnpj)?;
        Ok(Self {
            meios,
            portal,
            pedido,
            andamento,
            parar,
            _trava: trava,
            controle,
            recebeu: false,
            escolhido: false,
            nao_organizados: 0,
        })
    }

    fn executar(mut self, outros: &'a [Outro]) -> Resultado<Fim> {
        let mut baixadas = Baixadas::default();
        let mut lista: Vec<(Pessoa, &'a dyn Portal)> = outros
            .iter()
            .map(|o| (o.empresa.clone(), &*o.portal))
            .collect();
        if !lista.is_empty() || self.pedido.procurar_filiais != Procurar::Nao {
            self.avisar(Andamento::Consultando(self.pedido.empresa.clone()));
        }
        if !self.consultar_se_puder(&mut baixadas)? {
            return Ok(Fim::Parado);
        }

        let mut falha_da_procura = None;
        if self.pedido.procurar_filiais != Procurar::Nao {
            let Some(procura) = self.procurar_filiais(&lista) else {
                return Ok(Fim::Parado);
            };
            let nome = &self.pedido.empresa.nome;
            lista.extend(procura.achadas.into_iter().map(|documento| {
                let nome = nome.clone();
                (Pessoa { documento, nome }, self.portal)
            }));
            falha_da_procura = procura.falha;
        }

        let mut abertas = BTreeMap::new();
        let mut falhas = Vec::new();
        for (empresa, portal) in lista {
            self.avisar(Andamento::Consultando(empresa.clone()));
            let mut filial = self.filial(empresa.clone())?;
            filial.portal = portal;
            filial.escolhido = true;
            match filial.consultar_se_puder(&mut baixadas) {
                Ok(true) => {}
                Ok(false) => return Ok(Fim::Parado),
                // O que já estava guardado dela ainda vai para a pasta.
                Err(erro) => falhas.push((empresa.clone(), erro.to_string())),
            }
            abertas.insert(empresa.documento.normalizado(), filial);
        }

        let filiais = self.separar_filiais(abertas)?;
        organizar(self, filiais, falhas, falha_da_procura)
    }

    /// Pergunta ao Portal pelos números de filial, a partir do 0001. `None` se a pessoa mandou
    /// parar.
    fn procurar_filiais(&self, conhecidas: &[(Pessoa, &dyn Portal)]) -> Option<Procura> {
        let mut procura = Procura::default();
        let (mut sem_nota, mut respondeu) = (0, false);
        let mut recusa = None;
        let desta = &self.pedido.empresa.documento;
        let conhecidas_agora = conhecidas.iter().map(|(e, _)| &e.documento).chain([desta]);
        let mut filiais = conhecidas_agora.filter(|cnpj| !cnpj.e_matriz()).count();
        for ordem in 1..=9999 {
            // A matriz é sempre conferida, porque o certificado pode ser de uma filial.
            let achou_todas = ordem > 1
                && matches!(self.pedido.procurar_filiais, Procurar::Quantas(n) if filiais >= n as usize);
            if achou_todas || sem_nota == SEM_FILIAL {
                break;
            }
            // Erro aqui é o número da própria empresa consultada.
            let Ok(cnpj) = self.pedido.empresa.documento.filial(&ordem.to_string()) else {
                continue;
            };
            if conhecidas.iter().any(|(e, _)| e.documento == cnpj) {
                sem_nota = 0;
                continue;
            }
            self.avisar(Andamento::ProcurandoFilial(cnpj.clone()));
            match self.consultar(&cnpj, 1) {
                Ok(None) => return None,
                Ok(Some(lote)) if lote.is_empty() => {
                    respondeu = true;
                    sem_nota += 1;
                }
                Ok(Some(_)) => {
                    respondeu = true;
                    sem_nota = 0;
                    filiais += usize::from(!cnpj.e_matriz());
                    self.avisar(Andamento::FilialAchada(cnpj.clone()));
                    procura.achadas.push(cnpj);
                }
                // Pode ser só este número, que não existe.
                Err(
                    erro @ (Erro::Portal { .. } | Erro::SemProcuracao | Erro::CertificadoInvalido),
                ) => {
                    sem_nota += 1;
                    recusa.get_or_insert(erro.to_string());
                }
                Err(erro) => {
                    procura.falha = Some(erro.to_string());
                    return Some(procura);
                }
            }
            if !self.esperar(self.portal.intervalo()) {
                return None;
            }
        }
        match recusa {
            Some(motivo) if !respondeu => procura.falha = Some(motivo),
            _ => self.avisar(Andamento::ProcuraConcluida),
        }
        Some(procura)
    }

    /// Dentro da 1 hora não consulta, mas ainda organiza o que já está guardado. Devolve falso
    /// se a pessoa mandou parar.
    fn consultar_se_puder(&mut self, baixadas: &mut Baixadas) -> Resultado<bool> {
        Ok(self.liberado_em().is_some() || self.consultar_tudo(baixadas)?)
    }

    /// Passa as notas de outros estabelecimentos para o controle deles. Devolve todos os que
    /// já apareceram na consulta deste CNPJ, além das que vieram abertas.
    fn separar_filiais(&mut self, mut filiais: BTreeMap<String, Self>) -> Resultado<Vec<Self>> {
        for (cnpj, nome) in &self.controle.filiais {
            if filiais.contains_key(cnpj) {
                continue;
            }
            let empresa = Pessoa {
                documento: Documento(cnpj.clone()),
                nome: nome.clone(),
            };
            filiais.insert(cnpj.clone(), self.filial(empresa)?);
        }

        let desta = self.pedido.empresa.documento.clone();
        let mut mudaram = Vec::new();
        for (chave, competencia) in self.a_organizar()? {
            let Some((nota, xml)) = self.ler_guardada(&chave, competencia)? else {
                continue;
            };
            let outros = xml::outros_estabelecimentos(&nota, &desta);
            // Na nota entre matriz e filial, cada uma fica com a sua cópia.
            if !outros.is_empty() && xml::tipo_para(&nota, &desta).is_none() {
                mudaram.push((chave.clone(), competencia));
            }
            for mut empresa in outros {
                let cnpj = empresa.documento.normalizado();
                if empresa.nome.is_empty() {
                    empresa.nome.clone_from(&self.pedido.empresa.nome);
                }
                let filial = match filiais.entry(cnpj.clone()) {
                    Entry::Occupied(aberta) => aberta.into_mut(),
                    Entry::Vacant(vaga) => {
                        self.controle.filiais.insert(cnpj, empresa.nome.clone());
                        vaga.insert(self.filial(empresa)?)
                    }
                };
                let destino = filial.guardado(competencia, &chave);
                if !destino.exists() {
                    gravar(&destino, &xml)?;
                    filial.controle.pendentes.insert(chave.clone(), competencia);
                    filial.recebeu = true;
                }
            }
        }
        for filial in filiais.values_mut() {
            for (chave, situacao) in &self.controle.situacoes {
                filial.mudar_situacao(chave, *situacao);
            }
            filial.salvar()?;
        }

        // Só sai daqui o que já está anotado no controle da filial.
        for (chave, _) in &mudaram {
            self.controle.pendentes.remove(chave);
        }
        self.salvar()?;
        for (chave, competencia) in mudaram {
            fs::remove_file(self.guardado(competencia, &chave))?;
        }
        Ok(filiais.into_values().collect())
    }

    /// O mesmo pedido, para outro estabelecimento.
    fn filial(&self, empresa: Pessoa) -> Resultado<Self> {
        let pedido = Pedido {
            empresa,
            ..self.pedido.clone()
        };
        Self::abrir(self.meios, self.portal, pedido, self.andamento, self.parar)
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
    fn consultar_tudo(&mut self, baixadas: &mut Baixadas) -> Resultado<bool> {
        let mut conectado = false;
        loop {
            let ultimo = self.controle.ultimo_nsu;
            let Some(lote) = self.consultar(&self.pedido.empresa.documento, ultimo + 1)? else {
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
                    baixadas.total += 1;
                    baixadas.da_competencia += usize::from(competencia == self.pedido.competencia);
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
                total: baixadas.total,
                da_competencia: baixadas.da_competencia,
            });
            if !self.esperar(self.portal.intervalo()) {
                return Ok(false);
            }
        }
    }

    /// Repete enquanto o Portal estiver fora do ar. `None` se a pessoa mandou parar.
    fn consultar(&self, cnpj: &Documento, nsu: u64) -> Resultado<Option<Vec<DocumentoBaixado>>> {
        for tentativa in 1..=TENTATIVAS {
            if self.parou() {
                return Ok(None);
            }
            let erro = match self.portal.consultar(cnpj, nsu) {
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
        self.mudar_situacao(&evento.chave_nota, evento.situacao);
    }

    /// Se a nota já está na pasta da empresa, volta a ficar pendente, para refazer o PDF.
    fn mudar_situacao(&mut self, chave: &str, nova: Situacao) {
        let atual = self.controle.situacoes.entry(chave.into()).or_default();
        // Substituída também é cancelada, e diz mais.
        if *atual == nova || *atual == Situacao::Substituida {
            return;
        }
        *atual = nova;
        if let Some(gravada) = self.controle.gravadas.get(chave) {
            self.controle
                .pendentes
                .insert(chave.into(), gravada.competencia);
        }
    }

    /// Leva os XMLs para a pasta da empresa e vê quais PDFs faltam.
    fn gravar_xmls(&mut self) -> Resultado<Preparo> {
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
        let mut sem_pdf = Vec::new();
        for (i, leitura) in leituras.iter().enumerate() {
            let chave = &leitura.nota.chave;
            if !leitura.pedida && !self.controle.gravadas.contains_key(chave) {
                self.controle.pendentes.remove(chave);
                continue;
            }
            if leitura.nota.competencia != self.pedido.competencia
                && !self.controle.gravadas.contains_key(chave)
            {
                *outros_meses.entry(leitura.nota.competencia).or_default() += 1;
            }
            let caminho = self.caminho(&empresa, leitura);
            if leitura.pedida && self.pedido.arquivos != Arquivos::Pdf {
                criou |= gravar_se_mudou(&com_extensao(&caminho, "xml"), &leitura.xml)?;
            }
            let pdf = com_extensao(&caminho, "pdf");
            if self.falta_pdf(leitura, &pdf) {
                sem_pdf.push((i, pdf));
            } else {
                self.controle.pendentes.remove(chave);
            }
        }
        // Os nomes escolhidos ficam anotados antes da parte demorada.
        self.salvar()?;
        Ok(Preparo {
            leituras,
            sem_pdf,
            outros_meses,
            criou,
            chaves_sem_pdf: Vec::new(),
        })
    }

    /// `feitos` e `total` contam todos os estabelecimentos. Devolve falso se a pessoa mandou
    /// parar.
    fn gerar_pdfs(
        &mut self,
        preparo: &mut Preparo,
        feitos: &mut usize,
        total: usize,
    ) -> Resultado<bool> {
        for (i, destino) in std::mem::take(&mut preparo.sem_pdf) {
            if self.parou() {
                self.salvar()?;
                return Ok(false);
            }
            let nome = destino.file_stem().unwrap_or_default();
            self.avisar(Andamento::GerandoPdf {
                feitos: *feitos,
                total,
                nome: nome.to_string_lossy().into_owned(),
            });
            *feitos += 1;
            let leitura = &preparo.leituras[i];
            let situacao = leitura.nota.situacao;
            let gerado = (self.meios.gerar_pdf)(&leitura.xml, situacao)
                .and_then(|pdf| gravar(&destino, &pdf));
            let chave = &leitura.nota.chave;
            if gerado.is_ok() {
                preparo.criou = true;
                self.controle.pendentes.remove(chave);
                if let Some(gravada) = self.controle.gravadas.get_mut(chave) {
                    gravada.pdf = Some(situacao);
                }
            } else {
                // Continua pendente: a próxima execução tenta de novo.
                preparo.chaves_sem_pdf.push(chave.clone());
            }
        }
        self.salvar()?;
        Ok(true)
    }

    /// Notas da competência e do tipo pedidos.
    fn pedidas<'l>(&self, leituras: &'l [Leitura]) -> impl Iterator<Item = &'l Leitura> {
        let competencia = self.pedido.competencia;
        leituras
            .iter()
            .filter(move |l| l.pedida && l.nota.competencia == competencia)
    }

    /// As pendentes de qualquer mês e todas as guardadas da competência pedida.
    fn a_organizar(&self) -> Resultado<BTreeMap<String, Competencia>> {
        let mut chaves = self.controle.pendentes.clone();
        let Pedido {
            pasta_principal,
            empresa,
            competencia,
            ..
        } = &self.pedido;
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
        let Some((mut nota, xml)) = self.ler_guardada(chave, competencia)? else {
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

    /// `None` se o arquivo sumiu ou foi estragado.
    fn ler_guardada(
        &self,
        chave: &str,
        competencia: Competencia,
    ) -> Resultado<Option<(Nota, Vec<u8>)>> {
        let xml = match fs::read(self.guardado(competencia, chave)) {
            Ok(xml) => xml,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        Ok(xml::ler_nota(&xml).ok().map(|nota| (nota, xml)))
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
