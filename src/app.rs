//! Janela principal: o que está aberto, o que está em andamento e a troca de telas.

use std::cmp::Reverse;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use chrono::Local;
use eframe::egui::{self, Context};

use crate::acervo::{self, Baixada, Guardada};
use crate::baixador::{self, Andamento, Fim, Outro, Pedido, Procurar};
use crate::certificado::{self, Certificado, Validade};
use crate::config::{Config, UltimoDownload};
use crate::dominio::{self, Lancamento, Linha};
use crate::erro::{Erro, Resultado};
use crate::modelo::{Arquivos, Competencia, Documento, FiltroNotas, Pessoa, Tipo};
use crate::pastas;
use crate::servicos::{DoWindows, Servicos};
use crate::tarefa::{Tarefa, terminou};
use crate::telas::{
    self, Tela,
    baixadas::EscolhaBaixada,
    certificados::Importacao,
    escolher::Escolha,
    filiais::{Filiais, Pergunta},
    notas::Visor,
};
use crate::tema::{self, Aparencia};

pub struct App {
    pub(crate) servicos: Arc<dyn Servicos>,
    pub(crate) config: Config,
    pub tela: Tela,
    /// Tela que o menu Baixar abre: a escolha, o download em andamento ou o resultado dele.
    etapa: Tela,
    pub(crate) aviso: Option<Aviso>,
    /// Primeira vez, com a pasta já escolhida e a pessoa ainda na tela de configuração.
    pub(crate) configurando: bool,

    pub(crate) certificados: Resultado<Vec<Certificado>>,
    lendo_certificados: Option<Tarefa<Vec<Certificado>>>,
    pub(crate) escolha: Option<Escolha>,
    /// Janela de matriz e filiais, da empresa escolhida.
    pub(crate) filiais: Option<Filiais>,
    /// Quantas filiais a empresa tem, antes do primeiro download.
    pub(crate) pergunta: Option<Pergunta>,
    pub(crate) importacao: Option<Importacao>,
    escolhendo_pasta: Option<Tarefa<Option<PathBuf>>>,

    pub(crate) empresa: Option<Certificado>,
    /// Baixa também os outros estabelecimentos da empresa, cada um para a sua pasta.
    pub(crate) juntas: bool,
    pub(crate) competencia: Competencia,
    pub(crate) filtro: FiltroNotas,
    pub(crate) arquivos: Arquivos,
    /// Pasta do mês, para mostrar antes de baixar. Procurar a da empresa lê o disco.
    pub(crate) destino: Option<PathBuf>,
    achando_destino: Option<Tarefa<PathBuf>>,
    pub(crate) download: Option<Download>,
    pub(crate) resultado: Option<Concluido>,

    /// Empresa e mês das telas Notas baixadas e Comparar com o Domínio.
    pub(crate) vista: Option<Vista>,
    pub(crate) notas: Vec<Guardada>,
    lendo_notas: Option<Tarefa<Vec<Guardada>>>,
    pub(crate) visor: Visor,
    /// Tudo o que há na pasta principal, para escolher na tela Notas.
    baixadas: Vec<Baixada>,
    lendo_baixadas: Option<Tarefa<Vec<Baixada>>>,
    pub(crate) escolha_baixada: Option<EscolhaBaixada>,
    pub(crate) comparacao: Option<Comparada>,
    lendo_relatorio: Option<Tarefa<Option<Relatorio>>>,
    /// Chaves das notas que bateram com o Domínio.
    marcando: Option<Tarefa<Vec<String>>>,
    trabalhando: Option<Tarefa<()>>,
}

/// Nome do arquivo e o que ele trouxe.
type Relatorio = (String, Vec<Lancamento>);

#[derive(Debug, Clone)]
pub struct Aviso {
    pub erro: bool,
    pub titulo: String,
    pub detalhe: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Vista {
    pub empresa: Pessoa,
    pub competencia: Competencia,
}

pub(crate) struct Comparada {
    pub arquivo: String,
    pub tomadas: usize,
    pub linhas: Vec<Linha>,
    /// Quantas bateram e estão conferidas. `None` enquanto grava.
    pub marcadas: Option<usize>,
}

/// Download em andamento, com o que já se sabe de cada etapa.
pub(crate) struct Download {
    pub pedido: Pedido,
    pub certificado: Certificado,
    /// Outros estabelecimentos pedidos no mesmo download.
    pub outros: Vec<Certificado>,
    /// O que está sendo consultado, quando há mais de um.
    pub consultando: Option<String>,
    achadas: Vec<Documento>,
    procurou: bool,
    /// Quantas a pessoa disse e quantas o Portal tem, se forem menos.
    faltaram: Option<(u32, usize)>,
    pub conectado: bool,
    /// Quando o Portal pediu para esperar.
    pub espera: Option<Duration>,
    /// Novas e, dessas, as da competência.
    pub baixadas: Option<(usize, usize)>,
    pub guardados: Option<Guardados>,
    pub pdfs: Option<(usize, usize, String)>,
    andamento: Receiver<Andamento>,
    parar: Arc<AtomicBool>,
    fim: Option<Tarefa<Fim>>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Guardados {
    pub prestadas: usize,
    pub tomadas: usize,
    pub intermediadas: usize,
    pub outros_meses: usize,
}

/// O que a tela Resultado mostra, ou a hora em que o Portal libera nova consulta.
pub(crate) struct Concluido {
    pub pedido: Pedido,
    pub certificado: Certificado,
    pub outros: Vec<Certificado>,
    /// Filiais que a pessoa disse que a empresa tem e as que têm nota, se forem menos.
    pub faltaram: Option<(u32, usize)>,
    pub fim: Fim,
}

impl Download {
    pub fn parando(&self) -> bool {
        self.parar.load(Ordering::Relaxed)
    }

    fn receber(&mut self) {
        while let Ok(novidade) = self.andamento.try_recv() {
            self.espera = None;
            match novidade {
                Andamento::Consultando(empresa) => {
                    let qual = empresa.documento.estabelecimento().unwrap_or_default();
                    self.consultando = Some(format!("Consultando: {}", qual.to_lowercase()));
                }
                Andamento::ProcurandoFilial(cnpj) => {
                    let qual = cnpj.estabelecimento().unwrap_or_default();
                    let achadas = match self.achadas.len() {
                        0 => String::new(),
                        1 => ", 1 achada".into(),
                        n => format!(", {n} achadas"),
                    };
                    self.consultando = Some(format!(
                        "Procurando filiais no Portal: {}{achadas}",
                        qual.to_lowercase()
                    ));
                }
                Andamento::FilialAchada(cnpj) => self.achadas.push(cnpj),
                Andamento::ProcuraConcluida => self.procurou = true,
                Andamento::Conectado => self.conectado = true,
                Andamento::Aguardando { espera } => self.espera = Some(espera),
                Andamento::NotasBaixadas {
                    total,
                    da_competencia,
                } => self.baixadas = Some((total, da_competencia)),
                Andamento::XmlsGuardados {
                    prestadas,
                    tomadas,
                    intermediadas,
                    outros_meses,
                } => {
                    self.guardados = Some(Guardados {
                        prestadas,
                        tomadas,
                        intermediadas,
                        outros_meses,
                    });
                }
                Andamento::GerandoPdf {
                    feitos,
                    total,
                    nome,
                } => self.pdfs = Some((feitos, total, nome)),
            }
        }
    }
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::com(&cc.egui_ctx, Arc::new(DoWindows))
    }

    /// Com outros serviços no lugar dos do Windows, para testes e demonstração.
    pub fn com(ctx: &Context, servicos: Arc<dyn Servicos>) -> Self {
        let (config, aviso) = match Config::carregar(&servicos.config()) {
            Ok(config) => (config, None),
            Err(_) => (
                Config::default(),
                Some(Aviso {
                    erro: true,
                    titulo: "Não foi possível ler as suas preferências".into(),
                    detalhe: "Escolha de novo a pasta principal. As notas baixadas continuam lá."
                        .into(),
                }),
            ),
        };
        tema::instalar_letras(ctx);
        config.aparencia.aplicar(ctx);
        let mut app = Self {
            tela: if config.pasta_principal.is_some() {
                Tela::Baixar
            } else {
                Tela::Configuracao
            },
            etapa: Tela::Baixar,
            aviso,
            configurando: false,
            certificados: Ok(Vec::new()),
            lendo_certificados: None,
            escolha: None,
            filiais: None,
            pergunta: None,
            importacao: None,
            escolhendo_pasta: None,
            empresa: None,
            juntas: false,
            // Quem baixa costuma fechar o mês que passou.
            competencia: Competencia::de(Local::now().date_naive()).anterior(),
            filtro: FiltroNotas::default(),
            arquivos: Arquivos::default(),
            destino: None,
            achando_destino: None,
            download: None,
            resultado: None,
            vista: None,
            notas: Vec::new(),
            lendo_notas: None,
            visor: Visor::default(),
            baixadas: Vec::new(),
            lendo_baixadas: None,
            escolha_baixada: None,
            comparacao: None,
            lendo_relatorio: None,
            marcando: None,
            trabalhando: None,
            config,
            servicos,
        };
        app.ler_certificados(ctx);
        app
    }

    pub fn desenhar(&mut self, ui: &mut egui::Ui) {
        self.atualizar(ui.ctx());
        telas::janela(self, ui);
    }

    // ---- navegação

    /// Item do menu.
    pub(crate) fn ir_para(&mut self, ctx: &Context, tela: Tela) {
        self.aviso = None;
        self.tela = if tela == Tela::Baixar {
            self.etapa
        } else {
            tela
        };
        match self.tela {
            Tela::Notas => {
                self.ler_notas(ctx);
                self.ler_baixadas(ctx);
            }
            Tela::Certificados | Tela::Configuracao => self.ler_certificados(ctx),
            _ => {}
        }
    }

    /// Volta à escolha de empresa e mês, deixando o resultado para trás.
    pub(crate) fn nova_escolha(&mut self) {
        self.aviso = None;
        self.resultado = None;
        self.etapa = Tela::Baixar;
        self.tela = Tela::Baixar;
    }

    pub(crate) fn primeira_vez(&self) -> bool {
        self.config.pasta_principal.is_none()
    }

    pub(crate) fn ocupado(&self) -> bool {
        self.trabalhando.is_some()
    }

    pub(crate) fn lendo_notas(&self) -> bool {
        self.lendo_notas.is_some() || (self.vista.is_none() && self.lendo_baixadas.is_some())
    }

    fn errou(&mut self, titulo: &str, erro: &Erro) {
        self.aviso = Some(Aviso {
            erro: true,
            titulo: titulo.into(),
            detalhe: erro.to_string(),
        });
    }

    // ---- preferências

    pub(crate) fn trocar_aparencia(&mut self, ctx: &Context, aparencia: Aparencia) {
        self.config.aparencia = aparencia;
        aparencia.aplicar(ctx);
        self.salvar_config();
    }

    pub(crate) fn escolher_pasta(&mut self, ctx: &Context) {
        if self.escolhendo_pasta.is_none() {
            let servicos = self.servicos.clone();
            self.escolhendo_pasta = Some(Tarefa::nova(ctx, move || Ok(servicos.escolher_pasta())));
        }
    }

    pub(crate) fn salvar_config(&mut self) {
        // Na primeira vez, só grava quando a pasta já foi escolhida.
        if self.primeira_vez() {
            return;
        }
        if let Err(e) = self.config.salvar(&self.servicos.config()) {
            self.errou("Não foi possível salvar as suas preferências", &e);
        }
    }

    // ---- certificados

    pub(crate) fn ler_certificados(&mut self, ctx: &Context) {
        if self.lendo_certificados.is_none() {
            let servicos = self.servicos.clone();
            self.lendo_certificados =
                Some(Tarefa::nova(ctx, move || servicos.listar_certificados()));
        }
    }

    /// Abre a lista de empresas. Lê de novo, porque um certificado pode ter sido instalado
    /// com o programa aberto.
    pub(crate) fn trocar_empresa(&mut self, ctx: &Context) {
        self.escolha = Some(Escolha::default());
        self.ler_certificados(ctx);
    }

    pub(crate) fn escolheu_empresa(&mut self, ctx: &Context, certificado: Certificado) {
        self.escolha = None;
        self.empresa = Some(certificado);
        // Escolher a empresa pela matriz já inclui as filiais.
        let todas = self.da_mesma_empresa();
        self.juntas = self.empresa.as_ref().map(|c| &c.cnpj) == todas.first().map(|c| &c.cnpj);
        self.nova_escolha();
        self.mudou_a_escolha(ctx);
    }

    /// O que dá para consultar: a empresa de cada certificado e as filiais cadastradas.
    pub(crate) fn estabelecimentos(&self) -> Vec<Certificado> {
        self.certificados.as_ref().map_or_else(
            |_| Vec::new(),
            |lista| {
                let hoje = Local::now().date_naive();
                let mut validos = lista.clone();
                validos.retain(|c| c.validade_em(hoje) != Validade::Vencido);
                certificado::com_filiais(&validos, &self.config.filiais)
            },
        )
    }

    /// Matriz e filiais da empresa escolhida, uma vez cada.
    pub(crate) fn da_mesma_empresa(&self) -> Vec<Certificado> {
        let Some(atual) = &self.empresa else {
            return Vec::new();
        };
        let mut lista = self.estabelecimentos();
        lista.retain(|c| c.cnpj == atual.cnpj || c.cnpj.e_outro_estabelecimento_de(&atual.cnpj));
        lista.sort_by_key(|c| (c.cnpj.normalizado(), Reverse(c.validade)));
        lista.dedup_by(|a, b| a.cnpj == b.cnpj);
        lista
    }

    /// Os que vão no mesmo download, além da empresa escolhida.
    pub(crate) fn outros(&self) -> Vec<Certificado> {
        let (true, Some(atual)) = (self.juntas, &self.empresa) else {
            return Vec::new();
        };
        let mut lista = self.da_mesma_empresa();
        lista.retain(|c| c.cnpj != atual.cnpj);
        lista
    }

    /// O próximo download também procura filiais que o programa ainda não conhece.
    pub(crate) fn vai_procurar_filiais(&self) -> bool {
        let hoje = Local::now().date_naive();
        self.juntas
            && (self.empresa.as_ref())
                .is_some_and(|c| self.config.falta_procurar_filiais(&c.cnpj, hoje))
    }

    /// Todos os estabelecimentos no mesmo download.
    pub(crate) fn escolheu_todas(&mut self, ctx: &Context) {
        if let Some(primeira) = self.da_mesma_empresa().into_iter().next() {
            self.escolheu_empresa(ctx, primeira);
        }
    }

    /// Só um estabelecimento, mesmo que a empresa tenha outros.
    pub(crate) fn escolheu_so(&mut self, ctx: &Context, certificado: Certificado) {
        self.escolheu_empresa(ctx, certificado);
        self.juntas = false;
    }

    /// Guarda a filial para as próximas vezes e passa a baixar todas juntas.
    pub(crate) fn incluir_filial(&mut self, ctx: &Context, cnpj: Documento) {
        // Quem tem certificado próprio já está na lista, sem cadastrar.
        if !self.da_mesma_empresa().iter().any(|c| c.cnpj == cnpj) {
            self.config.filiais.insert(cnpj.normalizado());
        }
        self.escolheu_todas(ctx);
        self.salvar_config();
    }

    /// Tira da lista a filial escolhida e volta para as outras. As notas dela continuam na pasta.
    pub(crate) fn retirar_filial(&mut self, ctx: &Context) {
        let Some(atual) = &self.empresa else {
            return;
        };
        self.config.filiais.remove(&atual.cnpj.normalizado());
        self.escolheu_todas(ctx);
        self.salvar_config();
    }

    // ---- download

    pub(crate) fn mudar_competencia(&mut self, ctx: &Context, competencia: Competencia) {
        self.competencia = competencia;
        self.mudou_a_escolha(ctx);
    }

    /// A escolha de Baixar vale também para Notas baixadas.
    fn mudou_a_escolha(&mut self, ctx: &Context) {
        self.destino = None;
        self.achando_destino = None;
        let (Some(empresa), Some(principal)) = (self.pessoa(), &self.config.pasta_principal) else {
            return;
        };
        let (principal, competencia) = (principal.clone(), self.competencia);
        self.vista = Some(Vista {
            empresa: empresa.clone(),
            competencia,
        });
        self.achando_destino = Some(Tarefa::nova(ctx, move || {
            let pasta = pastas::pasta_da_empresa(&principal, &empresa)?;
            Ok(pasta.join(competencia.to_string()))
        }));
    }

    fn pessoa(&self) -> Option<Pessoa> {
        self.empresa.as_ref().map(Certificado::pessoa)
    }

    pub(crate) fn baixar(&mut self, ctx: &Context) {
        let Some(cnpj) = self.empresa.as_ref().map(|c| &c.cnpj) else {
            return;
        };
        if !self.vai_procurar_filiais() {
            self.baixar_procurando(ctx, Procurar::Nao);
        } else if self.config.falta_perguntar(cnpj) {
            self.pergunta = Some(Pergunta::default());
        } else {
            let quantas = self.config.quantas_filiais(cnpj);
            self.baixar_procurando(ctx, quantas.map_or(Procurar::Todas, Procurar::Quantas));
        }
    }

    /// `None` se a pessoa não sabe quantas são.
    pub(crate) fn respondeu_quantas(&mut self, ctx: &Context, quantas: Option<u32>) {
        self.pergunta = None;
        if let (Some(quantas), Some(raiz)) =
            (quantas, self.empresa.as_ref().and_then(|c| c.cnpj.raiz()))
        {
            self.config.quantas_filiais.insert(raiz, quantas);
            self.salvar_config();
        }
        self.baixar_procurando(ctx, quantas.map_or(Procurar::Todas, Procurar::Quantas));
    }

    fn baixar_procurando(&mut self, ctx: &Context, procurar_filiais: Procurar) {
        let (Some(certificado), Some(empresa), Some(principal)) = (
            self.empresa.clone(),
            self.pessoa(),
            self.config.pasta_principal.clone(),
        ) else {
            return;
        };
        let pedido = Pedido {
            pasta_principal: principal,
            empresa,
            competencia: self.competencia,
            notas: self.filtro,
            arquivos: self.arquivos,
            procurar_filiais,
        };
        self.iniciar(ctx, pedido, certificado, self.outros());
    }

    /// Repete o último pedido: refaz só os PDFs que faltam.
    pub(crate) fn tentar_de_novo(&mut self, ctx: &Context) {
        if let Some(concluido) = self.resultado.take() {
            let Concluido {
                pedido,
                certificado,
                outros,
                ..
            } = concluido;
            self.iniciar(ctx, pedido, certificado, outros);
        }
    }

    fn iniciar(
        &mut self,
        ctx: &Context,
        pedido: Pedido,
        certificado: Certificado,
        outros: Vec<Certificado>,
    ) {
        if self.download.is_some() {
            return;
        }
        let (envia, recebe) = channel();
        let parar = Arc::new(AtomicBool::new(false));
        let fim = {
            let (servicos, pedido) = (self.servicos.clone(), pedido.clone());
            let (certificado, parar) = (certificado.clone(), parar.clone());
            let outros = outros.clone();
            Tarefa::nova(ctx, move || {
                let portal = servicos.portal(certificado);
                let outros: Vec<Outro> = outros
                    .into_iter()
                    .map(|c| Outro {
                        empresa: c.pessoa(),
                        portal: servicos.portal(c),
                    })
                    .collect();
                baixador::baixar(&*portal, &pedido, &outros, &envia, &parar)
            })
        };
        self.vista = Some(Vista {
            empresa: pedido.empresa.clone(),
            competencia: pedido.competencia,
        });
        self.download = Some(Download {
            pedido,
            certificado,
            outros,
            consultando: None,
            achadas: Vec::new(),
            procurou: false,
            faltaram: None,
            conectado: false,
            espera: None,
            baixadas: None,
            guardados: None,
            pdfs: None,
            andamento: recebe,
            parar,
            fim: Some(fim),
        });
        self.aviso = None;
        self.resultado = None;
        self.etapa = Tela::Baixando;
        self.tela = Tela::Baixando;
    }

    pub(crate) fn parar(&self) {
        if let Some(download) = &self.download {
            download.parar.store(true, Ordering::Relaxed);
        }
    }

    fn terminou_o_download(&mut self, fim: Resultado<Fim>) {
        let Some(mut download) = self.download.take() else {
            return;
        };
        self.guardar_procura(&mut download);
        self.etapa = match fim {
            Ok(Fim::Parado) => {
                self.aviso = Some(Aviso {
                    erro: false,
                    titulo: "Download interrompido".into(),
                    detalhe: "Nada se perdeu. Ao baixar de novo, continua de onde parou.".into(),
                });
                Tela::Baixar
            }
            Err(e) => {
                self.errou("O download não terminou", &e);
                Tela::Baixar
            }
            Ok(fim) => {
                let etapa = if let Fim::Concluido {
                    notas,
                    chaves_sem_pdf,
                    filiais,
                    falhas,
                    falha_da_procura,
                    nao_organizados,
                    ..
                } = &fim
                {
                    let mut anotar = |empresa: &Pessoa, notas: usize, avisos: usize| {
                        self.config.anotar(UltimoDownload {
                            empresa: empresa.nome.clone(),
                            cnpj: empresa.documento.normalizado(),
                            competencia: download.pedido.competencia,
                            notas,
                            avisos,
                            quando: Local::now().naive_local(),
                        });
                    };
                    // A última anotada é a primeira da lista: a empresa consultada.
                    for f in filiais.iter().rev() {
                        anotar(&f.empresa, f.notas.len(), f.chaves_sem_pdf.len());
                    }
                    let avisos = chaves_sem_pdf.len()
                        + falhas.len()
                        + usize::from(falha_da_procura.is_some())
                        + nao_organizados;
                    anotar(&download.pedido.empresa, notas.len(), avisos);
                    self.salvar_config();
                    Tela::Resultado
                } else {
                    Tela::SemNovidade
                };
                self.resultado = Some(Concluido {
                    pedido: download.pedido,
                    certificado: download.certificado,
                    outros: download.outros,
                    faltaram: download.faltaram,
                    fim,
                });
                etapa
            }
        };
        // Quem está em outra tela não é interrompido: o menu Baixar leva ao resultado.
        if self.tela == Tela::Baixando {
            self.tela = self.etapa;
        }
    }

    /// Mesmo se o download parou no meio, as filiais achadas ficam para o próximo.
    fn guardar_procura(&mut self, download: &mut Download) {
        if download.achadas.is_empty() && !download.procurou {
            return;
        }
        for cnpj in std::mem::take(&mut download.achadas) {
            self.config.filiais.insert(cnpj.normalizado());
            download.outros.push(download.certificado.da_filial(cnpj));
        }
        if download.procurou {
            let cnpj = &download.certificado.cnpj;
            let quantas = match download.pedido.procurar_filiais {
                Procurar::Quantas(quantas) => Some(quantas),
                Procurar::Nao | Procurar::Todas => None,
            };
            let hoje = Local::now().date_naive();
            self.config.procurou_filiais(cnpj, hoje);
            let filiais = download.outros.iter().chain([&download.certificado]);
            let com_nota = filiais.filter(|c| !c.cnpj.e_matriz()).count();
            download.faltaram = quantas
                .filter(|quantas| *quantas as usize > com_nota)
                .map(|quantas| (quantas, com_nota));
            download.pedido.procurar_filiais = Procurar::Nao;
        }
        self.salvar_config();
    }

    // ---- notas baixadas

    /// Mostra uma empresa e um mês que já foram baixados.
    pub(crate) fn ver_notas(&mut self, ctx: &Context, vista: Vista) {
        self.vista = Some(vista);
        self.ir_para(ctx, Tela::Notas);
    }

    fn ler_baixadas(&mut self, ctx: &Context) {
        if let Some(principal) = self.config.pasta_principal.clone() {
            self.lendo_baixadas = Some(Tarefa::nova(ctx, move || acervo::baixadas(&principal)));
        }
    }

    pub(crate) fn tem_baixadas(&self) -> bool {
        !self.baixadas.is_empty()
    }

    /// Em ordem alfabética, com a matriz antes das filiais. O nome é o do certificado, quando
    /// a empresa tem um neste computador.
    pub(crate) fn baixadas_com_nome(&self) -> Vec<Baixada> {
        let certificados = self.certificados.as_deref().unwrap_or_default();
        let mut lista = self.baixadas.clone();
        for Baixada { empresa, .. } in &mut lista {
            let cnpj = &empresa.documento;
            let dela = certificados.iter().find(|c| {
                c.cnpj.normalizado() == cnpj.normalizado()
                    || c.cnpj.e_outro_estabelecimento_de(cnpj)
            });
            if let Some(certificado) = dela {
                empresa.nome.clone_from(&certificado.empresa);
            }
        }
        lista.sort_by_cached_key(|b| {
            let Pessoa { documento, nome } = &b.empresa;
            (certificado::simplificar(nome), documento.normalizado())
        });
        lista
    }

    /// Matriz e filiais que têm nota baixada.
    pub(crate) fn baixadas_da_empresa(&self, cnpj: &Documento) -> Vec<Baixada> {
        let mut lista = self.baixadas_com_nome();
        lista.retain(|b| {
            let outro = &b.empresa.documento;
            outro.normalizado() == cnpj.normalizado() || outro.e_outro_estabelecimento_de(cnpj)
        });
        lista.sort_by_key(|b| b.empresa.documento.normalizado());
        lista
    }

    /// Sem mês, continua no que está na tela. Se a empresa não tem esse, abre o mais recente.
    pub(crate) fn olhar(&mut self, ctx: &Context, baixada: &Baixada, mes: Option<Competencia>) {
        let atual = self.vista.as_ref().map(|v| v.competencia);
        let mes = mes
            .or(atual.filter(|mes| baixada.meses.contains(mes)))
            .or(baixada.meses.first().copied());
        if let Some(competencia) = mes {
            let empresa = baixada.empresa.clone();
            self.ver_notas(
                ctx,
                Vista {
                    empresa,
                    competencia,
                },
            );
        }
    }

    /// Quem abre o programa e vai direto a Notas vê o último download.
    fn abrir_a_ultima(&mut self, ctx: &Context) {
        if self.vista.is_some() || self.tela != Tela::Notas {
            return;
        }
        let ultima = self.config.ultimos.iter().find_map(|u| {
            let cnpj = |b: &&Baixada| b.empresa.documento.normalizado() == u.cnpj;
            let baixada = self.baixadas.iter().find(cnpj)?;
            (baixada.meses.contains(&u.competencia)).then(|| Vista {
                empresa: Pessoa {
                    nome: u.empresa.clone(),
                    ..baixada.empresa.clone()
                },
                competencia: u.competencia,
            })
        });
        if ultima.is_some() {
            self.vista = ultima;
            self.ler_notas(ctx);
        }
    }

    fn ler_notas(&mut self, ctx: &Context) {
        let (Some(vista), Some(principal)) =
            (self.vista.clone(), self.config.pasta_principal.clone())
        else {
            return;
        };
        if self.visor.mudou_de(&vista) {
            self.notas.clear();
            self.comparacao = None;
            // O relatório que está sendo lido era da empresa anterior.
            self.lendo_relatorio = None;
            self.marcando = None;
        }
        self.lendo_notas = Some(Tarefa::nova(ctx, move || {
            acervo::listar(&principal, &vista.empresa, vista.competencia)
        }));
    }

    pub(crate) fn marcar_conferida(&mut self, indice: usize) {
        let (Some(vista), Some(principal), Some(nota)) = (
            &self.vista,
            &self.config.pasta_principal,
            self.notas.get_mut(indice),
        ) else {
            return;
        };
        let conferida = !nota.conferida;
        let cnpj = &vista.empresa.documento;
        match acervo::marcar_conferida(principal, cnpj, &nota.nota.chave, conferida) {
            Ok(()) => nota.conferida = conferida,
            Err(e) => self.errou("Não foi possível guardar a marcação", &e),
        }
    }

    pub(crate) fn abrir_pdf(&mut self, ctx: &Context, indice: usize) {
        let (Some(vista), Some(principal), Some(nota)) = (
            self.vista.clone(),
            self.config.pasta_principal.clone(),
            self.notas.get(indice).cloned(),
        ) else {
            return;
        };
        self.trabalhar(ctx, move |servicos| {
            let cnpj = &vista.empresa.documento;
            servicos.abrir(&acervo::pdf_para_abrir(&principal, cnpj, &nota)?)
        });
    }

    /// Abre a pasta do mês ou, se nenhuma nota foi para ela, a pasta principal.
    pub(crate) fn abrir_pasta(&mut self, ctx: &Context, pedido: &Pedido) {
        let pedido = pedido.clone();
        self.trabalhar(ctx, move |servicos| {
            let principal = &pedido.pasta_principal;
            let mes = pastas::pasta_da_empresa(principal, &pedido.empresa)?
                .join(pedido.competencia.to_string());
            servicos.abrir(if mes.is_dir() { &mes } else { principal })
        });
    }

    fn trabalhar(
        &mut self,
        ctx: &Context,
        fazer: impl FnOnce(&dyn Servicos) -> Resultado<()> + Send + 'static,
    ) {
        if self.trabalhando.is_none() {
            let servicos = self.servicos.clone();
            self.trabalhando = Some(Tarefa::nova(ctx, move || fazer(&*servicos)));
        }
    }

    // ---- comparação

    pub(crate) fn escolher_relatorio(&mut self, ctx: &Context) {
        if self.lendo_relatorio.is_some() {
            return;
        }
        let servicos = self.servicos.clone();
        self.lendo_relatorio = Some(Tarefa::nova(ctx, move || {
            let escolhido = servicos.escolher_arquivo(
                "Relatório do Domínio",
                &["xlsx", "xls", "xlsm", "ods", "csv"],
            );
            let Some(arquivo) = escolhido else {
                return Ok(None);
            };
            let lancamentos = dominio::ler_relatorio(&arquivo)?;
            Ok(Some((nome_do(&arquivo), lancamentos)))
        }));
    }

    pub(crate) fn lendo_relatorio(&self) -> bool {
        self.lendo_relatorio.is_some()
    }

    /// Compara e marca como conferidas as que bateram. Nunca desmarca.
    fn comparar(&mut self, ctx: &Context, arquivo: String, lancamentos: &[Lancamento]) {
        let (Some(vista), Some(principal)) = (&self.vista, &self.config.pasta_principal) else {
            return;
        };
        // A pessoa trocou de empresa enquanto o relatório era lido.
        if !self.visor.e_de(vista) {
            return;
        }
        // Todas as tomadas guardadas, mesmo que a pessoa só tenha pedido as prestadas.
        let tomadas: Vec<_> = self
            .notas
            .iter()
            .filter(|g| g.tipo == Tipo::Tomada)
            .map(|g| g.nota.clone())
            .collect();
        let linhas = dominio::comparar(&tomadas, lancamentos);
        let bateram: Vec<String> = linhas
            .iter()
            .filter_map(|l| l.chave_que_bateu().map(String::from))
            .collect();
        self.comparacao = Some(Comparada {
            arquivo,
            tomadas: tomadas.len(),
            linhas,
            marcadas: None,
        });
        let (principal, cnpj) = (principal.clone(), vista.empresa.documento.clone());
        self.marcando = Some(Tarefa::nova(ctx, move || {
            for chave in &bateram {
                acervo::marcar_conferida(&principal, &cnpj, chave, true)?;
            }
            Ok(bateram)
        }));
    }

    fn marcou(&mut self, ctx: &Context, marcadas: Resultado<Vec<String>>) {
        match marcadas {
            Ok(chaves) => {
                for guardada in &mut self.notas {
                    guardada.conferida |= chaves.contains(&guardada.nota.chave);
                }
                if let Some(comparada) = &mut self.comparacao {
                    comparada.marcadas = Some(chaves.len());
                }
                // A leitura em andamento pode ter começado antes das marcações.
                if self.lendo_notas.is_some() {
                    self.ler_notas(ctx);
                }
            }
            Err(e) => {
                self.ler_notas(ctx);
                self.errou("Não foi possível marcar as notas que bateram", &e);
            }
        }
    }

    pub(crate) fn exportar(&mut self, ctx: &Context) {
        let (Some(comparada), Some(vista)) = (&self.comparacao, &self.vista) else {
            return;
        };
        let nome = format!("comparacao-dominio-{}.xlsx", vista.competencia);
        let linhas = comparada.linhas.clone();
        self.trabalhar(ctx, move |servicos| match servicos.salvar_planilha(&nome) {
            Some(destino) => {
                dominio::exportar_planilha(&linhas, &destino)?;
                servicos.abrir(&destino)
            }
            None => Ok(()),
        });
    }

    // ---- o que as outras threads entregaram

    fn atualizar(&mut self, ctx: &Context) {
        if let Some(lidos) = terminou(&mut self.lendo_certificados) {
            self.certificados = lidos;
        }
        match terminou(&mut self.escolhendo_pasta) {
            Some(Ok(Some(pasta))) => telas::configuracao::escolheu(self, ctx, pasta),
            Some(Err(e)) => self.errou("Não foi possível escolher a pasta", &e),
            Some(Ok(None)) | None => {}
        }
        match terminou(&mut self.achando_destino) {
            Some(Ok(destino)) => self.destino = Some(destino),
            Some(Err(e)) => self.errou("A pasta principal não está disponível", &e),
            None => {}
        }
        match terminou(&mut self.lendo_notas) {
            Some(Ok(notas)) => self.notas = notas,
            Some(Err(e)) => self.errou("Não foi possível ler as notas baixadas", &e),
            None => {}
        }
        match terminou(&mut self.lendo_baixadas) {
            Some(Ok(baixadas)) => {
                self.baixadas = baixadas;
                self.abrir_a_ultima(ctx);
            }
            Some(Err(e)) => self.errou("Não foi possível ler a pasta principal", &e),
            None => {}
        }
        if let Some(marcadas) = terminou(&mut self.marcando) {
            self.marcou(ctx, marcadas);
        }
        match terminou(&mut self.lendo_relatorio) {
            Some(Ok(Some((arquivo, lancamentos)))) => self.comparar(ctx, arquivo, &lancamentos),
            Some(Err(e)) => self.errou("O relatório não foi lido", &e),
            Some(Ok(None)) | None => {}
        }
        if let Some(Err(e)) = terminou(&mut self.trabalhando) {
            self.errou("Não foi possível concluir", &e);
        }
        if let Some(download) = &mut self.download {
            let fim = terminou(&mut download.fim);
            download.receber();
            // O andamento chega por um canal que não acorda a janela.
            ctx.request_repaint_after(Duration::from_millis(150));
            if let Some(fim) = fim {
                self.terminou_o_download(fim);
            }
        }
        telas::certificados::atualizar(self, ctx);
    }

    /// Depois de trocar a pasta principal, nada do que estava na tela vale.
    pub(crate) fn mudou_a_pasta(&mut self, ctx: &Context) {
        self.notas.clear();
        self.comparacao = None;
        self.visor = Visor::default();
        self.baixadas.clear();
        self.vista = None;
        self.mudou_a_escolha(ctx);
    }
}

fn nome_do(arquivo: &Path) -> String {
    arquivo
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.desenhar(ui);
    }
}
